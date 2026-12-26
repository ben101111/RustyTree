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
                return Err("Ungültiger Scanpfad".into());
            }
            std::path::Component::ParentDir | std::path::Component::CurDir => {}
            _ => normalized.push(part),
        }
    }
    let mut index = Index::new(normalized);
    index.elevated = elevated();
    let root =
        fs::root_entry(path).map_err(|e| format!("Ordner kann nicht gelesen werden.\n{e}"))?;
    index.set_root(root);
    index.volume = fs::volume(path).ok();
    let remote = index.volume.as_ref().is_none_or(|v| v.remote);
    let workers = if c.workers > 0 {
        c.workers
    } else if remote || fs::seek_penalty(path) == Some(true) {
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
                    index.problem(0,"Wenig Arbeitsspeicher · Erfassung zum Schutz der bisherigen Werte angehalten".into());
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
                index.problem(
                    job.dir,
                    format!("Verzeichnis nicht vollständig gelesen · {e}"),
                );
                if job.top != NONE {
                    p.rows[job.top as usize].partial = true
                }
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
                index.problem(
                    dir,
                    "Abbruch · Verzeichnis nicht vollständig erfasst".into(),
                );
            } else {
                index.mark_incomplete(dir);
            }
            skipped += 1;
        }
        if skipped > 8192 {
            index.problem(
                0,
                format!(
                    "Abbruch · {} weitere Ordner nicht vollständig erfasst",
                    skipped - 8192
                ),
            );
        }
    }
    p.problems = index.problems.len();
    p.finalizing = true;
    progress(&p);
    index.finish();
    if c.cancelled() && !index.cancelled {
        index.cancelled = true;
        index.problem(0, "Abbruch während der Auswertung".into());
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
        return Err("Eine Bestandsdatei kann nicht aktualisiert werden.".into());
    }
    if id as usize >= old.nodes.len() {
        return Err("Unbekannter Ordner".into());
    }
    let id = if old.node(id).is_dir() && !old.node(id).skipped() {
        id
    } else {
        old.node(id).parent
    };
    if id == 0 {
        return scan(&old.root, c, progress);
    }
    let part = scan(&old.path(id), c, &mut progress)?;
    if part.cancelled || c.cancelled() {
        return Err("Aktualisierung abgebrochen. Der vorherige Stand bleibt erhalten.".into());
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
    const MEMORY: &str =
        "Aktualisierung benötigt mehr Arbeitsspeicher. Der vorherige Stand bleibt erhalten.";
    let reserve_error = |_: std::collections::TryReserveError| MEMORY.to_string();
    let verify = || -> Result<(), String> {
        if !c.proceed() {
            return Err("Aktualisierung abgebrochen. Der vorherige Stand bleibt erhalten.".into());
        }
        Ok(())
    };
    let check_root = || -> Result<(), String> {
        let current = fs::root_entry(&old.root)
            .map_err(|e| format!("Scanwurzel nicht mehr zugänglich · {e}"))?;
        if current.identity != old.node(0).id()
            || (current.identity.is_none() && (old.volume.is_none() || part.volume.is_none()))
        {
            return Err(
                "Scanwurzel nicht verifizierbar. Bitte vollständig neu analysieren.".into(),
            );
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
        return Err("Datenträger gewechselt. Bitte vollständig neu analysieren.".into());
    }
    let mut affected = HashSet::new();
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
        if let Some(key) = old.node(child).id() {
            affected.try_reserve(1).map_err(reserve_error)?;
            affected.insert(key);
        }
    }
    for (j, n) in part.nodes.iter().enumerate() {
        if j % 1024 == 0 || c.cancelled() {
            check_memory(&updated)?;
        }
        if let Some(key) = n.id() {
            affected.try_reserve(1).map_err(reserve_error)?;
            affected.insert(key);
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
        if entry.attr & 16 == 0 && entry.identity.is_some_and(|key| affected.contains(&key)) {
            match fs::inspect(&old.path(i as u32)) {
                Ok(mut fresh) if fresh.attr & 16 == 0 => {
                    fresh.name = entry.name;
                    entry = fresh;
                    replaced.try_reserve(1).map_err(reserve_error)?;
                    replaced.insert(i as u32);
                }
                _ => {
                    entry.issue="Hardlink außerhalb des Zweigs nicht erneut lesbar. Bitte vollständig neu analysieren.".into();
                    entry.links = None;
                    entry.allocated = None;
                    entry.ads = None;
                }
            }
        }
        let parent = remap[old.nodes[i].parent as usize];
        remap[i] = updated.push(parent, entry)?;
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
    updated.ended = now();
    Ok(updated)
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
            std::env::temp_dir().join(format!("Tiefgang-Medium-{}-{}", std::process::id(), now()));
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
            std::env::temp_dir().join(format!("Tiefgang-Block-{}-{}", std::process::id(), now()));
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
