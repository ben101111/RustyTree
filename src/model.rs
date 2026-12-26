#[derive(Copy, Clone, Default, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Identity {
    pub volume: u64,
    pub id: [u8; 16],
}
use crate::fs::{Entry, Volume};
use std::{
    collections::HashMap,
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub const NONE: u32 = u32::MAX;
const NO_ALLOCATION: u32 = 1;
const NO_ADS: u32 = 2;
const NO_ID: u32 = 4;
const SKIPPED: u32 = 8;
const HAS_ISSUE: u32 = 16;
const PARTIAL: u32 = 32;
const AMBIGUOUS: u32 = 64;
const OVERFLOW: u32 = 128;
const DYNAMIC: u32 = PARTIAL | AMBIGUOUS | OVERFLOW;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Metric {
    Logical,
    Allocated,
    #[default]
    Unique,
}
impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Logical => "Größe",
            Self::Allocated => "Belegt",
            Self::Unique => "Eindeutig belegt",
        }
    }
}

#[derive(Default, Copy, Clone, Debug)]
pub struct Node {
    pub identity: Identity,
    pub logical: u64,
    pub allocated: u64,
    pub ads: u64,
    pub unique: u64,
    pub modified: u64,
    pub parent: u32,
    pub first: u32,
    pub next: u32,
    start: u32,
    pub attr: u32,
    pub flags: u32,
    pub links: u32,
    pub files: u32,
    pub dirs: u32,
    pub owner: u32,
}

impl Node {
    pub fn overflowed(&self) -> bool {
        self.flags & OVERFLOW != 0
    }
    pub fn has_issue(&self) -> bool {
        self.flags & HAS_ISSUE != 0
    }
    pub fn is_dir(&self) -> bool {
        self.attr & 16 != 0
    }
    pub fn skipped(&self) -> bool {
        self.flags & SKIPPED != 0
    }
    pub fn incomplete(&self) -> bool {
        self.flags & (HAS_ISSUE | SKIPPED | DYNAMIC) != 0
    }
    pub fn value(&self, metric: Metric) -> u64 {
        match metric {
            Metric::Logical => self.logical,
            Metric::Allocated => self.allocated,
            Metric::Unique => self.unique,
        }
    }
    pub fn id(&self) -> Option<Identity> {
        (self.flags & NO_ID == 0).then_some(self.identity)
    }
    pub fn known(&self, metric: Metric) -> bool {
        if self.overflowed() {
            return false;
        }
        if self.is_dir() {
            return !self.skipped();
        }
        match metric {
            Metric::Logical => true,
            Metric::Allocated => self.flags & NO_ALLOCATION == 0,
            Metric::Unique => self.flags & (NO_ALLOCATION | NO_ID | AMBIGUOUS) == 0,
        }
    }
    pub fn ads_known(&self) -> bool {
        self.flags & NO_ADS == 0
    }
    fn new(id: u32, parent: u32, start: u32, e: &Entry) -> Self {
        let dir = e.attr & 16 != 0;
        let mut flags = 0;
        if e.allocated.is_none() {
            flags |= NO_ALLOCATION
        }
        if e.ads.is_none() {
            flags |= NO_ADS
        }
        if e.identity.is_none() {
            flags |= NO_ID
        }
        if e.skip {
            flags |= SKIPPED
        }
        Self {
            identity: e.identity.unwrap_or_default(),
            logical: if dir { 0 } else { e.logical },
            allocated: e.allocated.unwrap_or(0),
            ads: e.ads.unwrap_or(0),
            unique: 0,
            modified: e.modified,
            parent,
            first: NONE,
            next: NONE,
            start,
            attr: e.attr,
            flags,
            links: e.links.unwrap_or(0),
            files: u32::from(!dir),
            dirs: 0,
            owner: id,
        }
    }
}

pub fn now() -> u64 {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    t.as_nanos().saturating_div(100) as u64 + 116_444_736_000_000_000
}

#[derive(Debug, Clone)]
pub struct Problem {
    pub node: u32,
    pub message: String,
}

#[derive(Debug)]
pub struct Index {
    pub root: PathBuf,
    pub nodes: Vec<Node>,
    names: Vec<u16>,
    kinds: HashMap<u32, String>,
    // Only directories with their own named data streams need an entry.
    dir_streams: HashMap<u32, u64>,
    pub problems: Vec<Problem>,
    pub volume: Option<Volume>,
    pub started: u64,
    pub ended: u64,
    pub cancelled: bool,
    pub elevated: bool,
    pub offline: bool,
    pub identities: u32,
    pub unidentified: u32,
    unassigned_bytes: u64,
    unreliable_names: u32,
}

impl Index {
    pub fn new(root: PathBuf) -> Self {
        let root_entry = Entry {
            attr: 16,
            allocated: Some(0),
            ads: Some(0),
            ..Entry::default()
        };
        let names = root
            .file_name()
            .unwrap_or(root.as_os_str())
            .encode_wide()
            .collect();
        Self {
            root,
            nodes: vec![Node::new(0, 0, 0, &root_entry)],
            names,
            kinds: HashMap::new(),
            dir_streams: HashMap::new(),
            problems: Vec::new(),
            volume: None,
            started: now(),
            ended: 0,
            cancelled: false,
            elevated: false,
            offline: false,
            identities: 0,
            unidentified: 0,
            unassigned_bytes: 0,
            unreliable_names: 0,
        }
    }

    pub fn set_root(&mut self, entry: Entry) {
        let first = self.nodes[0].first;
        self.nodes[0] = Node::new(0, 0, 0, &entry);
        self.nodes[0].first = first;
        self.extra(0, entry);
    }

    fn extra(&mut self, id: u32, e: Entry) {
        if !e.kind.is_empty() {
            self.kinds.insert(id, e.kind);
        }
        if e.attr & 16 != 0 && e.ads.unwrap_or(0) > 0 {
            self.dir_streams.insert(id, e.ads.unwrap_or(0));
        }
        if !e.issue.is_empty() {
            self.problem(id, e.issue);
        }
    }

    pub fn reserve(&mut self, n: usize, units: usize) -> Result<(), String> {
        self.nodes
            .try_reserve_exact(n)
            .and_then(|_| self.names.try_reserve_exact(units))
            .map_err(|_| "Zu wenig Arbeitsspeicher für den Index".into())
    }

    pub(crate) fn reserved_bytes(&self) -> usize {
        self.nodes.capacity() * size_of::<Node>() + self.names.capacity() * size_of::<u16>()
    }

    pub(crate) fn mark_incomplete(&mut self, id: u32) {
        self.nodes[id as usize].flags |= HAS_ISSUE;
    }

    pub fn push(&mut self, parent: u32, e: Entry) -> Result<u32, String> {
        let id = self.nodes.len();
        if id >= NONE as usize || self.names.len() + e.name.len() > u32::MAX as usize {
            return Err("Indexgrenze erreicht".into());
        }
        let Some(p) = self.nodes.get(parent as usize) else {
            return Err("Ungültiger Elternordner".into());
        };
        if !p.is_dir() || e.name.is_empty() {
            return Err("Ungültiger Indexeintrag".into());
        }
        let mut n = Node::new(id as u32, parent, self.names.len() as u32, &e);
        n.next = p.first;
        // Avoid doubling a multi-million-entry arena at the next power of two.
        let reserve = if self.nodes.len() == self.nodes.capacity() && id >= 1_048_576 {
            self.nodes.try_reserve_exact(id / 4)
        } else {
            self.nodes.try_reserve(1)
        };
        reserve
            .and_then(|_| self.names.try_reserve(e.name.len()))
            .map_err(|_| "Arbeitsspeicher erschöpft".to_string())?;
        self.names.extend_from_slice(&e.name);
        self.nodes[parent as usize].first = id as u32;
        self.nodes.push(n);
        if !e.kind.is_empty() || !e.issue.is_empty() || (n.is_dir() && n.ads != 0) {
            self.extra(id as u32, e);
        }
        Ok(id as u32)
    }

    pub fn node(&self, id: u32) -> &Node {
        &self.nodes[id as usize]
    }
    pub fn name(&self, id: u32) -> &[u16] {
        let end = self
            .nodes
            .get(id as usize + 1)
            .map_or(self.names.len(), |n| n.start as usize);
        &self.names[self.node(id).start as usize..end]
    }
    pub fn title(&self, id: u32) -> String {
        String::from_utf16_lossy(self.name(id))
    }
    pub fn kind(&self, id: u32) -> &str {
        self.kinds.get(&id).map_or("", String::as_str)
    }
    pub fn own_ads(&self, id: u32) -> u64 {
        if self.node(id).is_dir() {
            self.dir_streams.get(&id).copied().unwrap_or(0)
        } else {
            self.node(id).ads
        }
    }
    pub fn entry(&self, id: u32) -> Entry {
        let n = self.node(id);
        let ads = self.own_ads(id);
        Entry {
            name: self.name(id).to_vec(),
            attr: n.attr,
            modified: n.modified,
            logical: if n.is_dir() { 0 } else { n.logical },
            allocated: (n.flags & NO_ALLOCATION == 0).then_some(if n.is_dir() {
                ads
            } else {
                n.allocated
            }),
            ads: n.ads_known().then_some(ads),
            identity: n.id(),
            links: (n.links != 0).then_some(n.links),
            skip: n.skipped(),
            kind: self.kind(id).to_string(),
            issue: String::new(),
        }
    }

    pub fn problem(&mut self, id: u32, message: String) {
        self.nodes[id as usize].flags |= HAS_ISSUE;
        self.problems.push(Problem { node: id, message });
    }

    pub fn ancestors(&self, mut id: u32) -> Vec<u32> {
        let mut chain = vec![id];
        while id != 0 {
            id = self.node(id).parent;
            chain.push(id)
        }
        chain.reverse();
        chain
    }
    pub fn path(&self, id: u32) -> PathBuf {
        let mut p = self.root.clone();
        for part in self.ancestors(id).into_iter().skip(1) {
            p.push(OsString::from_wide(self.name(part)))
        }
        p
    }
    pub fn children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        let mut next = self.node(id).first;
        std::iter::from_fn(move || {
            if next == NONE {
                return None;
            }
            let current = next;
            next = self.node(current).next;
            Some(current)
        })
    }
    pub fn contains(&self, dir: u32, mut id: u32) -> bool {
        while id > dir {
            id = self.node(id).parent;
        }
        id == dir
    }
    pub fn descendants(&self, dir: u32) -> impl Iterator<Item = u32> + '_ {
        // Non-recursive depth-first traversal. No allocation even on very wide nodes.
        let mut id = self.node(dir).first;
        std::iter::from_fn(move || {
            if id == NONE {
                return None;
            }
            let result = id;
            if self.node(id).first != NONE {
                id = self.node(id).first;
            } else {
                while id != dir && self.node(id).next == NONE {
                    id = self.node(id).parent
                }
                id = if id == dir { NONE } else { self.node(id).next };
            }
            Some(result)
        })
    }
    pub fn preferred(&self) -> Metric {
        // A handful of unreadable entries on a large system volume should
        // not silently switch all well-identified hardlinks to per-path sums.
        let root = self.node(0);
        if u64::from(self.unreliable_names) * 100 > u64::from(root.files)
            || u128::from(self.unassigned_bytes) * 100 > u128::from(root.allocated)
        {
            Metric::Allocated
        } else {
            Metric::Unique
        }
    }

    pub fn finish(&mut self) {
        if self.ended == 0 {
            self.ended = now();
        }
        self.identities = 0;
        self.unidentified = 0;
        self.unassigned_bytes = 0;
        self.unreliable_names = 0;
        let mut ids = Vec::new();
        let enough = ids.try_reserve_exact(self.nodes.len()).is_ok();
        if !enough {
            self.problem(
                0,
                "Zu wenig Speicher für die Bereinigung der Identitäten".into(),
            );
        }
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let id = i as u32;
            n.flags &= !DYNAMIC;
            n.owner = id;
            n.dirs = 0;
            n.files = u32::from(!n.is_dir());
            if n.is_dir() {
                n.logical = 0;
                n.ads = self.dir_streams.get(&id).copied().unwrap_or(0);
                n.allocated = n.ads;
                n.unique = n.allocated;
            } else if n.id().is_some() && enough {
                ids.push(id);
                n.unique = n.allocated;
            } else {
                self.unidentified += 1;
                n.unique = 0;
                n.flags |= AMBIGUOUS;
            }
            if n.flags & (NO_ALLOCATION | NO_ADS) != 0 {
                n.flags |= PARTIAL
            }
        }
        // Sorting a compact ID list also catches duplicate observations with stale link counts.
        ids.sort_unstable_by_key(|&id| self.node(id).identity);
        let mut start = 0;
        while start < ids.len() {
            let mut end = start + 1;
            while end < ids.len() && self.node(ids[start]).identity == self.node(ids[end]).identity
            {
                end += 1;
            }
            let group = &ids[start..end];
            start = end;
            self.identities += 1;
            if group.len() == 1 {
                continue;
            }
            let owner = group
                .iter()
                .copied()
                .map(|id| {
                    (
                        self.path(id).as_os_str().encode_wide().collect::<Vec<_>>(),
                        id,
                    )
                })
                .min()
                .unwrap()
                .1;
            let base = *self.node(owner);
            let mismatch = group.iter().any(|&id| {
                let n = self.node(id);
                n.allocated != base.allocated
                    || n.logical != base.logical
                    || n.ads != base.ads
                    || n.links != base.links
                    || (n.links > 0 && n.links < group.len() as u32)
                    || n.known(Metric::Allocated) != base.known(Metric::Allocated)
                    || n.ads_known() != base.ads_known()
                    || n.skipped() != base.skipped()
                    || n.has_issue() != base.has_issue()
                    || n.modified != base.modified
            });
            for &id in group {
                let n = &mut self.nodes[id as usize];
                n.owner = owner;
                if id != owner {
                    n.unique = 0
                }
                if mismatch {
                    n.unique = 0;
                    n.flags |= AMBIGUOUS
                }
            }
            if mismatch && base.flags & HAS_ISSUE == 0 {
                self.problem(owner,"Abweichende Metadaten mehrerer Namen. Datei während der Erfassung möglicherweise geändert.".into());
            }
        }
        drop(ids);
        let mut overflow = false;
        for i in (1..self.nodes.len()).rev() {
            let child = self.nodes[i];
            if !child.is_dir() && !child.known(Metric::Unique) {
                self.unreliable_names += 1;
                self.unassigned_bytes = self.unassigned_bytes.saturating_add(child.allocated);
            }
            let p = &mut self.nodes[child.parent as usize];
            if child.incomplete() {
                p.flags |= PARTIAL;
            }
            if child.flags & OVERFLOW != 0 {
                p.flags |= OVERFLOW;
            }
            p.files += child.files;
            p.dirs += child.dirs + u32::from(child.is_dir());
            for (dest, amount) in [
                (&mut p.logical, child.logical),
                (&mut p.allocated, child.allocated),
                (&mut p.ads, child.ads),
                (&mut p.unique, child.unique),
            ] {
                *dest = dest.checked_add(amount).unwrap_or_else(|| {
                    overflow = true;
                    p.flags |= OVERFLOW;
                    u64::MAX
                });
            }
        }
        if overflow
            && !self
                .problems
                .iter()
                .any(|p| p.message.starts_with("Summenüberlauf"))
        {
            self.problem(
                0,
                "Summenüberlauf · Betroffene Werte nicht darstellbar".into(),
            );
        }
        if self.cancelled {
            self.nodes[0].flags |= PARTIAL;
        }
    }

    pub fn links(&self, id: u32) -> Vec<u32> {
        let owner = self.node(id).owner;
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| (n.owner == owner).then_some(i as u32))
            .collect()
    }

    pub fn selection(&self, ids: &[u32]) -> Selection {
        let mut chosen = vec![false; self.nodes.len()];
        for &id in ids {
            chosen[id as usize] = true
        }
        let mut count = vec![0u32; self.nodes.len()];
        let mut s = Selection::default();
        for (i, n) in self.nodes.iter().enumerate() {
            if i > 0 && chosen[n.parent as usize] {
                if chosen[i] {
                    s.nested += 1;
                }
                chosen[i] = true;
            }
            if !chosen[i] {
                continue;
            }
            if n.incomplete() {
                s.partial = true
            }
            if n.is_dir() {
                let own = self.own_ads(i as u32);
                s.add(Part::Allocated, own);
                if n.skipped() || !n.ads_known() || n.id().is_none() {
                    s.add(Part::Uncertain, own);
                } else {
                    s.add(Part::Releasable, own)
                }
                continue;
            }
            s.add(Part::Allocated, n.allocated);
            if !n.known(Metric::Allocated) {
                s.unknown += 1;
            }
            // Contradictory link observations have no representative size.
            // Deduct each observed path's own contribution as uncertain.
            if n.flags & AMBIGUOUS != 0 {
                s.add(Part::Uncertain, n.allocated);
                continue;
            }
            let c = &mut count[n.owner as usize];
            *c += 1;
            if *c > 1 {
                s.add(Part::Duplicates, n.allocated)
            }
        }
        for (i, c) in count.iter().copied().enumerate() {
            if c == 0 {
                continue;
            }
            let n = &self.nodes[i];
            let part = if n.links == 0 || n.links < c || !n.known(Metric::Unique) || n.incomplete()
            {
                s.partial = true;
                Part::Uncertain
            } else if c < n.links {
                Part::Retained
            } else {
                Part::Releasable
            };
            s.add(part, n.allocated)
        }
        s
    }
}

enum Part {
    Allocated,
    Duplicates,
    Retained,
    Uncertain,
    Releasable,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub allocated: u64,
    pub duplicates: u64,
    pub retained: u64,
    pub uncertain: u64,
    pub releasable: u64,
    pub unknown: u32,
    pub nested: u32,
    pub partial: bool,
    pub overflow: bool,
}
impl Selection {
    fn add(&mut self, part: Part, amount: u64) {
        let dst = match part {
            Part::Allocated => &mut self.allocated,
            Part::Duplicates => &mut self.duplicates,
            Part::Retained => &mut self.retained,
            Part::Uncertain => &mut self.uncertain,
            Part::Releasable => &mut self.releasable,
        };
        *dst = dst.checked_add(amount).unwrap_or_else(|| {
            self.partial = true;
            self.overflow = true;
            u64::MAX
        });
    }
}
