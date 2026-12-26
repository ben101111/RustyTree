//! Bounded metadata pipeline. Only the coordinator writes to the compact index.
use crate::{
    fs::{self, Entry},
    model::{Index, NONE, now},
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle},
    Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
    System::{
        IO::CancelSynchronousIo,
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{GetCurrentProcess, GetCurrentThread, OpenProcessToken},
    },
};

#[derive(Default)]
pub struct Control {
    pub stop: AtomicBool,
    paused: Mutex<bool>,
    ready: Condvar,
    workers: usize,
    budget: Option<usize>,
    active: Mutex<HashMap<thread::ThreadId, OwnedHandle>>,
    // Test-only seam for unavailable SMB and removable devices.
    #[cfg(test)]
    before_read: Option<SimulatedDevice>,
}
#[cfg(test)]
type SimulatedDevice = Box<dyn Fn(&Path) -> std::io::Result<()> + Send + Sync>;

impl Control {
    fn read_dir(&self, job: &Job, visit: impl FnMut(Entry) -> bool) -> std::io::Result<()> {
        #[cfg(test)]
        if let Some(before_read) = &self.before_read {
            before_read(&job.path)?;
        }
        if self.cancelled() {
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        fs::enumerate_checked(&job.path, job.expected, visit)
    }
}

struct Worker<'a>(&'a Control);
impl Drop for Worker<'_> {
    fn drop(&mut self) {
        self.0
            .active
            .lock()
            .unwrap()
            .remove(&thread::current().id());
    }
}
impl Control {
    /// Optional byte budget for the primary arrays, useful for reproducing
    /// pressure on a small machine without consuming the host's free RAM.
    pub fn with_index_budget(bytes: usize) -> Self {
        Self {
            budget: Some(bytes),
            ..Self::default()
        }
    }
    fn enough_memory(&self, index: &Index) -> bool {
        if self
            .budget
            .is_some_and(|budget| index.reserved_bytes() > budget)
        {
            return false;
        }
        let mut status = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: Fixed-size, initialized output structure. If no reading is
        // available, the index still uses fallible reservations on both arrays.
        if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
            return true;
        }
        let margin = 64 * 1024 * 1024 + (index.nodes.len() as u64) * 12;
        status.ullAvailPageFile > margin && status.ullAvailPhys > 64 * 1024 * 1024
    }
    pub fn with_workers(workers: usize) -> Self {
        Self {
            workers: workers.clamp(1, 16),
            ..Self::default()
        }
    }
    fn register(&self) -> Worker<'_> {
        // SAFETY: Duplicate the pseudo-handle while this thread is alive. OwnedHandle
        // closes it on removal, serialized with cancellation by the registry lock.
        unsafe {
            let mut handle = null_mut();
            if DuplicateHandle(
                GetCurrentProcess(),
                GetCurrentThread(),
                GetCurrentProcess(),
                &mut handle,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            ) != 0
            {
                self.active
                    .lock()
                    .unwrap()
                    .insert(thread::current().id(), OwnedHandle::from_raw_handle(handle));
            }
        }
        Worker(self)
    }
    pub fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    pub fn pause(&self, pause: bool) {
        *self.paused.lock().unwrap() = pause;
        if !pause {
            self.ready.notify_all()
        }
    }
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Release);
        self.pause(false);
    }
    /// May wait for a driver. Never called by the window procedure.
    pub fn interrupt_io(&self) {
        for h in self.active.lock().unwrap().values() {
            // SAFETY: The guard keeps each duplicated thread handle live.
            unsafe {
                CancelSynchronousIo(h.as_raw_handle());
            }
        }
    }
    fn proceed(&self) -> bool {
        let mut p = self.paused.lock().unwrap();
        while *p && !self.cancelled() {
            p = self.ready.wait(p).unwrap();
        }
        !self.cancelled()
    }
}

fn elevated() -> bool {
    // SAFETY: Owned token with query access only. Output is a fixed-size
    // TOKEN_ELEVATION, for which the exact byte capacity is supplied.
    unsafe {
        let mut raw = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) == 0 {
            return false;
        }
        let token = OwnedHandle::from_raw_handle(raw);
        let mut result = TOKEN_ELEVATION::default();
        let mut n = 0;
        GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            (&raw mut result).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut n,
        ) != 0
            && result.TokenIsElevated != 0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Preview {
    pub id: u32,
    pub name: String,
    pub dir: bool,
    pub logical: u64,
    pub allocated: u64,
    pub files: u32,
    /// Outstanding traversals in this top-level entry, including itself.
    /// Distinguish an empty directory from a directory still awaiting a read.
    pub pending: u32,
    pub modified: u64,
    pub partial: bool,
    pub overflow: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub files: u32,
    pub dirs: u32,
    pub problems: usize,
    pub current: PathBuf,
    pub logical: u64,
    pub allocated: u64,
    pub overflow: bool,
    pub rows: Vec<Preview>,
    pub finalizing: bool,
    pub merging: bool,
    /// A subtree update discovered a change outside its boundary.
    pub rechecking_root: bool,
    pub workers: usize,
}

#[derive(Clone)]
struct Job {
    expected: Option<crate::model::Identity>,
    dir: u32,
    path: PathBuf,
    top: u32,
}
struct Batch {
    worker: usize,
    entries: Vec<Entry>,
    done: Option<std::io::Result<()>>,
}

fn directory(
    worker: usize,
    job: &Job,
    tx: &std::sync::mpsc::SyncSender<Batch>,
    c: &Control,
) -> bool {
    let mut entries = Vec::with_capacity(128);
    let mut tick = Instant::now();
    if !c.proceed() {
        return false;
    }
    let result = c.read_dir(job, |e| {
        entries.push(e);
        if (entries.len() >= 128 || tick.elapsed() >= Duration::from_millis(60)) && !c.cancelled() {
            if !c.proceed() {
                return false;
            }
            let chunk = std::mem::replace(&mut entries, Vec::with_capacity(128));
            if tx
                .send(Batch {
                    worker,
                    entries: chunk,
                    done: None,
                })
                .is_err()
            {
                return false;
            }
            tick = Instant::now();
        }
        !c.cancelled()
    });
    tx.send(Batch {
        worker,
        entries,
        done: Some(result),
    })
    .is_ok()
}

fn add_row(p: &mut Progress, index: &Index, id: u32, job: &Job) -> u32 {
    let n = index.node(id);
    p.files += u32::from(!n.is_dir());
    p.dirs += u32::from(n.is_dir());
    if let Some(sum) = p.logical.checked_add(n.logical) {
        p.logical = sum;
    } else {
        p.overflow = true;
    }
    p.allocated = p.allocated.saturating_add(n.allocated);
    let top = if job.dir == 0 && p.rows.len() < 512 {
        p.rows.push(Preview {
            id,
            name: index.title(id),
            dir: n.is_dir(),
            modified: n.modified,
            ..Preview::default()
        });
        (p.rows.len() - 1) as u32
    } else {
        job.top
    };
    if top != NONE {
        let row = &mut p.rows[top as usize];
        if let Some(sum) = row.logical.checked_add(n.logical) {
            row.logical = sum;
        } else {
            row.overflow = true;
        }
        row.allocated = row.allocated.saturating_add(n.allocated);
        row.files += u32::from(!n.is_dir());
        row.pending += u32::from(n.is_dir() && !n.skipped());
        row.partial |= n.incomplete();
    }
    top
}

pub fn scan(
    path: &Path,
    c: &Control,
    mut progress: impl FnMut(&Progress),
) -> Result<Index, String> {
    let _coordinator = c.register();
    // Keep the stored root in the same lexical form that was scanned.
    // No canonicalize() call, which would traverse reparse points.
    let mut normalized = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir if !normalized.pop() => {
                return Err(crate::de::INVALID_PATH.into());
            }
            std::path::Component::ParentDir | std::path::Component::CurDir => {}
            _ => normalized.push(part),
        }
    }
    let mut index = Index::new(normalized);
    index.elevated = elevated();
    if !c.proceed() {
        return Err(crate::de::CANCELLED.into());
    }
    let root = fs::root_entry(path).map_err(|e| crate::de::read_root(&e))?;
    index.set_root(root);
    if c.proceed() {
        index.volume = fs::volume(path).ok();
    }
    let remote = index.volume.as_ref().is_none_or(|v| v.remote);
    let workers = if c.workers > 0 {
        c.workers
    } else if remote || !c.proceed() || fs::seek_penalty(path) == Some(true) {
        1
    } else {
        4
    };
    let mut p = Progress {
        workers,
        allocated: index.node(0).allocated,
        current: path.to_path_buf(),
        ..Progress::default()
    };
    let mut timer = Instant::now();
    let mut first = true;
    let mut memory_check_at = 1;
    let mut pending = VecDeque::from([(0, NONE)]);
    let mut busy = vec![None; workers];
    thread::scope(|scope| {
        let (tx, rx) = sync_channel::<Batch>(workers * 2);
        // Each worker owns at most one directory. The pending queue stores
        // just two integers per directory; nested paths are built on demand.
        let mut senders = Vec::new();
        for worker in 0..workers {
            let tx = tx.clone();
            let (work, requests) = channel::<Job>();
            senders.push(work);
            scope.spawn(move || {
                let _guard = c.register();
                while let Ok(job) = requests.recv() {
                    if !directory(worker, &job, &tx, c) {
                        break;
                    }
                }
            });
        }
        drop(tx);
        'collect: loop {
            if !c.proceed() {
                break;
            }
            for (worker, current) in busy.iter_mut().enumerate() {
                if current.is_some() {
                    continue;
                }
                let Some((dir, top)) = pending.pop_front() else {
                    break;
                };
                let job = Job {
                    expected: index.node(dir).id(),
                    dir,
                    top,
                    path: index.path(dir),
                };
                if senders[worker].send(job.clone()).is_err() {
                    break 'collect;
                }
                *current = Some(job);
            }
            if busy.iter().all(Option::is_none) {
                break;
            }
            let batch = match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(b) => b,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            };
            let job = busy[batch.worker].as_ref().unwrap();
            if index.nodes.len() >= memory_check_at {
                if !c.enough_memory(&index) {
                    index.problem(0, crate::de::LOW_MEMORY.into());
                    c.cancel();
                    break 'collect;
                }
                memory_check_at = index.nodes.len() + if c.budget.is_some() { 1 } else { 4096 };
            }
            for entry in batch.entries {
                let id = match index.push(job.dir, entry) {
                    Ok(id) => id,
                    Err(message) => {
                        index.problem(job.dir, message);
                        c.cancel();
                        break 'collect;
                    }
                };
                let top = add_row(&mut p, &index, id, job);
                let n = index.node(id);
                if n.is_dir() && !n.skipped() {
                    pending.push_back((id, top));
                }
            }
            if let Some(Err(e)) = &batch.done {
                index.problem(job.dir, crate::de::read_partial(e));
                if job.top != NONE {
                    p.rows[job.top as usize].partial = true
                }
            }
            if batch.done.is_some() && job.top != NONE {
                p.rows[job.top as usize].pending -= 1;
            }
            if first || timer.elapsed() >= Duration::from_millis(100) {
                p.current.clone_from(&job.path);
                p.problems = index.problems.len();
                progress(&p);
                first = false;
                timer = Instant::now();
            }
            if batch.done.is_some() {
                busy[batch.worker] = None;
            }
        }
        // Closing the receivers also releases blocked batch sends on cancellation.
    });
    index.cancelled = c.cancelled() || !pending.is_empty() || busy.iter().any(Option::is_some);
    if index.cancelled {
        let mut skipped = 0u32;
        for (dir, _) in pending
            .into_iter()
            .chain(busy.into_iter().flatten().map(|j| (j.dir, j.top)))
        {
            if skipped < 8192 {
                index.problem(dir, crate::de::UNFINISHED.into());
            } else {
                index.mark_incomplete(dir);
            }
            skipped += 1;
        }
        if skipped > 8192 {
            index.problem(0, crate::de::missed_folders(skipped - 8192));
        }
    }
    p.problems = index.problems.len();
    p.finalizing = true;
    progress(&p);
    index.finish();
    if c.cancelled() && !index.cancelled {
        index.cancelled = true;
        index.problem(0, crate::de::STOPPED_EVALUATION.into());
    }
    index.ended = now();
    Ok(index)
}
/// Replaces one subtree in a new index. Existing readers keep their immutable
/// view until the replacement has been validated and aggregated.
pub fn refresh(
    old: &Index,
    id: u32,
    c: &Control,
    mut progress: impl FnMut(&Progress),
) -> Result<Index, String> {
    if old.offline {
        return Err(crate::de::STATIC_SNAPSHOT.into());
    }
    if id as usize >= old.nodes.len() {
        return Err(crate::de::FOLDER_UNKNOWN.into());
    }
    let id = if old.node(id).is_dir() && !old.node(id).skipped() {
        id
    } else {
        old.node(id).parent
    };
    if id == 0 {
        return scan(&old.root, c, progress);
    }
    if !old.cancelled
        && let Some(updated) = refresh_branch(old, id, c, &mut progress)?
    {
        return Ok(updated);
    }
    // A name outside the branch was replaced, moved or became inaccessible.
    // Re-enumerate the *same* root. Do not retain a stale name or infer a
    // deletion from a failed open. Drop the intermediate arrays before scanning.
    if c.cancelled() {
        return Err(crate::de::STOPPED_REFRESH.into());
    }
    let result = scan(&old.root, c, |p| {
        let mut p = p.clone();
        p.rechecking_root = true;
        progress(&p);
    })?;
    if result.cancelled || c.cancelled() {
        return Err(crate::de::STOPPED_REFRESH.into());
    }
    if result.node(0).id() != old.node(0).id()
        || old
            .volume
            .as_ref()
            .zip(result.volume.as_ref())
            .is_some_and(|(a, b)| a.serial != b.serial)
    {
        return Err(crate::de::ROOT_UNCERTAIN.into());
    }
    Ok(result)
}

fn refresh_branch(
    old: &Index,
    id: u32,
    c: &Control,
    mut progress: impl FnMut(&Progress),
) -> Result<Option<Index>, String> {
    let part = scan(&old.path(id), c, &mut progress)?;
    if part.cancelled || c.cancelled() {
        return Err(crate::de::STOPPED_REFRESH.into());
    }
    let _worker = c.register();
    progress(&Progress {
        current: old.path(id),
        files: part.node(0).files,
        dirs: part.node(0).dirs,
        finalizing: true,
        merging: true,
        problems: part.problems.len(),
        ..Default::default()
    });
    const MEMORY: &str = crate::de::REFRESH_MEMORY;
    let reserve_error = |_: std::collections::TryReserveError| MEMORY.to_string();
    let verify = || -> Result<(), String> {
        if !c.proceed() {
            return Err(crate::de::STOPPED_REFRESH.into());
        }
        Ok(())
    };
    let check_root = || -> Result<(), String> {
        let current = fs::root_entry(&old.root).map_err(|e| crate::de::lost_root(&e))?;
        if current.identity != old.node(0).id()
            || (current.identity.is_none() && (old.volume.is_none() || part.volume.is_none()))
        {
            return Err(crate::de::ROOT_UNCERTAIN.into());
        }
        Ok(())
    };
    verify()?;
    check_root()?;
    if !c.enough_memory(&part) {
        return Err(MEMORY.into());
    }
    if old
        .volume
        .as_ref()
        .zip(part.volume.as_ref())
        .is_some_and(|(a, b)| a.serial != b.serial)
    {
        return Err(crate::de::DEVICE_CHANGED.into());
    }
    // Keep only potential hardlink groups, not a second hash table of
    // every ordinary file. A new alias may replace an unrelated name in
    // another branch, so looking up just the previously known paths isn't
    // sufficient when a reported external name cannot be located.
    #[derive(Default)]
    struct Group {
        new_count: u32,
        new_links: u32,
        verified_outside: u32,
    }
    let mut affected = HashMap::<_, Group>::new();
    let mut removed = Vec::new();
    removed
        .try_reserve_exact(old.nodes.len())
        .map_err(reserve_error)?;
    removed.resize(old.nodes.len(), false);
    removed[id as usize] = true;
    let mut updated = Index::new(old.root.clone());
    let check_memory = |updated: &Index| -> Result<(), String> {
        verify()?;
        if !c.enough_memory(updated) {
            return Err(MEMORY.into());
        }
        Ok(())
    };
    for (j, child) in old.descendants(id).enumerate() {
        if j % 1024 == 0 || c.cancelled() {
            check_memory(&updated)?;
        }
        removed[child as usize] = true;
        let n = old.node(child);
        if !n.is_dir()
            && n.links != 1
            && let Some(key) = n.id()
        {
            affected.try_reserve(1).map_err(reserve_error)?;
            affected.entry(key).or_default();
        }
    }
    for (j, n) in part.nodes.iter().enumerate() {
        if j % 1024 == 0 || c.cancelled() {
            check_memory(&updated)?;
        }
        if !n.is_dir()
            && let Some(key) = n.id()
            && (n.links != 1 || affected.contains_key(&key))
        {
            affected.try_reserve(1).map_err(reserve_error)?;
            let group = affected.entry(key).or_default();
            group.new_count += 1;
            group.new_links = group.new_links.max(n.links);
        }
    }
    updated.set_root(old.entry(0));
    updated.volume = part.volume.clone();
    updated.elevated = part.elevated;
    updated.started = old.started;
    updated.cancelled = old.cancelled;
    let mut remap = Vec::new();
    remap
        .try_reserve_exact(old.nodes.len())
        .map_err(reserve_error)?;
    remap.resize(old.nodes.len(), NONE);
    let mut replaced = HashSet::new();
    remap[0] = 0;
    for i in 1..old.nodes.len() {
        if i % 1024 == 0 || c.cancelled() {
            check_memory(&updated)?;
        }
        if removed[i] {
            continue;
        }
        let mut entry = old.entry(i as u32);
        if entry.attr & 16 == 0
            && let Some(group) = entry.identity.and_then(|key| affected.get_mut(&key))
        {
            verify()?;
            match fs::inspect(&old.path(i as u32)) {
                Ok(mut fresh) if fresh.attr & 16 == 0 && fresh.identity == entry.identity => {
                    group.verified_outside += 1;
                    group.new_links = group.new_links.max(fresh.links.unwrap_or(0));
                    fresh.name = entry.name;
                    entry = fresh;
                    replaced.try_reserve(1).map_err(reserve_error)?;
                    replaced.insert(i as u32);
                }
                _ => return Ok(None),
            }
        }
        let parent = remap[old.nodes[i].parent as usize];
        remap[i] = updated.push(parent, entry)?;
    }
    if affected
        .values()
        .any(|g| g.new_links.saturating_sub(g.new_count) > g.verified_outside)
    {
        return Ok(None);
    }
    for issue in &old.problems {
        if c.cancelled() {
            verify()?;
        }
        let node = remap[issue.node as usize];
        if node != NONE && !replaced.contains(&issue.node) {
            updated.problem(node, issue.message.clone())
        }
    }
    drop(affected);
    drop(removed);
    drop(replaced);
    let mut fresh_map = Vec::new();
    fresh_map
        .try_reserve_exact(part.nodes.len())
        .map_err(reserve_error)?;
    for (i, n) in part.nodes.iter().enumerate() {
        if i % 1024 == 0 || c.cancelled() {
            check_memory(&updated)?;
        }
        let mut entry = part.entry(i as u32);
        let parent = if i == 0 {
            entry.name = old.name(id).to_vec();
            remap[old.node(id).parent as usize]
        } else {
            fresh_map[n.parent as usize]
        };
        fresh_map.push(updated.push(parent, entry)?);
    }
    for issue in part.problems {
        if c.cancelled() {
            verify()?;
        }
        updated.problem(fresh_map[issue.node as usize], issue.message);
    }
    check_memory(&updated)?;
    check_root()?;
    updated.finish();
    verify()?;
    // A formerly unlinked file can have been moved *into* this subtree.
    // Its source name is left in the unchanged part of the old index.
    // Never present both names when a single-link observation contradicts them.
    if updated
        .nodes
        .iter()
        .enumerate()
        .any(|(i, n)| n.owner != i as u32 && (n.links == 1 || updated.node(n.owner).links == 1))
    {
        return Ok(None);
    }
    updated.ended = now();
    Ok(Some(updated))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        archive::{ChangeKind, compare},
        model::Metric,
    };
    use std::fs;

    #[test]
    fn simulated_disconnection_does_not_turn_stored_names_into_deletions() {
        let root =
            std::env::temp_dir().join(format!("RustyTree-Medium-{}-{}", std::process::id(), now()));
        let folder = root.join("Zweig");
        let file = folder.join("Zugriff.bin");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&folder).unwrap();
        fs::File::create_new(&file).unwrap().set_len(10).unwrap();
        let old = scan(&root, &Control::default(), |_| {}).unwrap();
        for code in [64, 1167, 21] {
            // ERROR_NETNAME_DELETED, DEVICE_NOT_CONNECTED, NOT_READY
            let device = Control {
                before_read: Some(Box::new(move |path| {
                    if path.ends_with("Zweig") {
                        Err(std::io::Error::from_raw_os_error(code))
                    } else {
                        Ok(())
                    }
                })),
                ..Control::default()
            };
            let new = scan(&root, &device, |_| {}).unwrap();
            assert!(new.node(0).incomplete());
            assert!(
                new.problems
                    .iter()
                    .any(|issue| new.title(issue.node) == "Zweig")
            );
            let changes = compare(&old, &new, Metric::Logical, &device.stop).unwrap();
            assert!(changes.iter().any(|r| r.before == Some(2)
                && r.kind == ChangeKind::Unknown
                && r.delta.is_none()));
            assert!(!changes.iter().any(|r| r.kind == ChangeKind::Removed));
        }
        fs::remove_file(file).unwrap();
        fs::remove_dir(folder).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn simulated_stuck_driver_cannot_serialize_the_next_local_scan() {
        let root =
            std::env::temp_dir().join(format!("RustyTree-Block-{}-{}", std::process::id(), now()));
        fs::create_dir(&root).unwrap();
        let file = root.join("Lokal");
        fs::File::create_new(&file).unwrap().set_len(42).unwrap();
        let (ready, entered) = sync_channel(1);
        let (release, gate) = sync_channel(1);
        let gate = Mutex::new(gate);
        let blocked = Control {
            before_read: Some(Box::new(move |_| {
                ready.send(()).unwrap();
                gate.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(30))
                    .unwrap();
                Ok(())
            })),
            ..Control::default()
        };
        thread::scope(|s| {
            let first = s.spawn(|| scan(&root, &blocked, |_| {}));
            entered.recv_timeout(Duration::from_secs(15)).unwrap();
            blocked.cancel();
            let next = scan(&root, &Control::default(), |_| {});
            let active = !first.is_finished();
            release.send(()).unwrap();
            let old = first.join().unwrap().unwrap();
            assert!(old.cancelled && active);
            let next = next.unwrap();
            assert_eq!(next.node(0).logical, 42);
            assert!(!next.cancelled && !next.node(0).incomplete());
        });
        fs::remove_file(file).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
