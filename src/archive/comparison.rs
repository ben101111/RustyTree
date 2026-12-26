//! Exact relative names are matched under already paired parents. No absolute
//! paths, lowercased strings, file reads or assumptions about enumeration order.
use super::{check, children, invalid, no_memory, snapshot::complete};
use crate::model::{Index, Metric, Node};
use std::io;
use std::path::{Component, Path, Prefix};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChangeKind {
    New,
    Removed,
    Grew,
    Shrank,
    Reassigned,
    Replaced,
    SameSize,
    Unknown,
}

impl ChangeKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::New => "Neu",
            Self::Removed => "Pfad entfernt",
            Self::Grew => "Gewachsen",
            Self::Shrank => "Geschrumpft",
            Self::Reassigned => "Link neu zugeordnet",
            Self::Replaced => "Ersetzt",
            Self::SameSize => "Gleich groß",
            Self::Unknown => "Unklar",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Change {
    pub before: Option<u32>,
    pub now: Option<u32>,
    pub kind: ChangeKind,
    /// Aktueller minus früherer Wert, auch bei entfernten Pfaden mit Vorzeichen.
    /// Bei einer Messlücke gibt es ausdrücklich keine Zahl.
    pub delta: Option<i128>,
}

fn same_root(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let (mut aa, mut bb) = (a.components(), b.components());
    let (Some(Component::Prefix(x)), Some(Component::Prefix(y))) = (aa.next(), bb.next()) else {
        return false;
    };
    match (x.kind(), y.kind()) {
        (Prefix::Disk(l) | Prefix::VerbatimDisk(l), Prefix::Disk(r) | Prefix::VerbatimDisk(r)) => {
            l.eq_ignore_ascii_case(&r) && aa.eq(bb)
        }
        (
            Prefix::UNC(s, t) | Prefix::VerbatimUNC(s, t),
            Prefix::UNC(u, v) | Prefix::VerbatimUNC(u, v),
        ) => s.eq_ignore_ascii_case(u) && t == v && aa.eq(bb),
        _ => false,
    }
}

fn compatible(before: &Index, now: &Index) -> io::Result<()> {
    complete(before)?;
    complete(now)?;
    if !same_root(&before.root, &now.root) {
        return Err(invalid("Die Scanordner stimmen nicht überein"));
    }
    if before.elevated != now.elevated {
        return Err(invalid(
            "Die Scans wurden mit unterschiedlichen Rechten erstellt",
        ));
    }
    if let (Some(old), Some(new)) = (&before.volume, &now.volume)
        && ((old.serial != 0 && new.serial != 0 && old.serial != new.serial)
            || old.remote != new.remote
            || (!old.fs.is_empty() && !new.fs.is_empty() && !old.fs.eq_ignore_ascii_case(&new.fs)))
    {
        return Err(invalid("Unterschiedliche Volumes oder Dateisysteme"));
    }
    if let (Some(a), Some(b)) = (before.nodes[0].id(), now.nodes[0].id())
        && a != b
    {
        return Err(invalid("Die Identität des Scanordners hat sich geändert"));
    }
    Ok(())
}

/// Keep logical lengths comparable when only an allocation or an identity is
/// missing. A local read failure always invalidates its ancestor totals.
struct Side<'a> {
    index: &'a Index,
    gaps: Vec<bool>,
    current_files: bool,
}

impl<'a> Side<'a> {
    fn new(index: &'a Index, metric: Metric, cancel: &AtomicBool) -> io::Result<Self> {
        let mut gaps = Vec::new();
        gaps.try_reserve_exact(index.nodes.len())
            .map_err(no_memory)?;
        gaps.resize(index.nodes.len(), false);
        for (i, n) in index.nodes.iter().enumerate().rev() {
            check(cancel)?;
            if gaps[i]
                || n.skipped()
                || n.has_issue()
                || !n.known(metric)
                || (metric != Metric::Logical && !n.ads_known())
            {
                gaps[i] = true;
                gaps[n.parent as usize] = true;
            }
        }
        Ok(Self {
            index,
            gaps,
            current_files: false,
        })
    }

    fn missing(&self, id: Option<u32>) -> bool {
        id.is_some_and(|id| self.gaps[id as usize])
    }
}

fn classify(
    before: Option<&Node>,
    now: Option<&Node>,
    metric: Metric,
    row: &Change,
    delta: i128,
) -> Option<ChangeKind> {
    let (a, b) = match (before, now) {
        (None, _) => return Some(ChangeKind::New),
        (_, None) => return Some(ChangeKind::Removed),
        (Some(a), Some(b)) => (a, b),
    };
    if a.is_dir() != b.is_dir() || matches!((a.id(), b.id()), (Some(x), Some(y)) if x != y) {
        return Some(ChangeKind::Replaced);
    }
    if metric == Metric::Unique
        && !a.is_dir()
        && (Some(a.owner) == row.before) != (Some(b.owner) == row.now)
    {
        return Some(ChangeKind::Reassigned);
    }
    match delta.cmp(&0) {
        std::cmp::Ordering::Less => Some(ChangeKind::Shrank),
        std::cmp::Ordering::Greater => Some(ChangeKind::Grew),
        std::cmp::Ordering::Equal => None,
    }
}

fn append(
    out: &mut Vec<Change>,
    old: &Side<'_>,
    new: &Side<'_>,
    before: Option<u32>,
    now: Option<u32>,
    uncertain: bool,
    metric: Metric,
) -> io::Result<()> {
    let mut row = Change {
        before,
        now,
        kind: ChangeKind::Unknown,
        delta: None,
    };
    let a = before.map(|id| old.index.node(id));
    let b = now.map(|id| new.index.node(id));
    if new.current_files && b.is_none_or(Node::is_dir) {
        return Ok(());
    }
    if !uncertain && !old.missing(before) && !new.missing(now) {
        let bytes = |n: &Node| i128::from(n.value(metric));
        let delta = b.map_or(0, bytes) - a.map_or(0, bytes);
        row.kind = match classify(a, b, metric, &row, delta) {
            Some(kind) => kind,
            None if new.current_files => ChangeKind::SameSize,
            None => return Ok(()),
        };
        row.delta = Some(delta);
    }
    out.try_reserve(1).map_err(no_memory)?;
    out.push(row);
    Ok(())
}

/// Vergleicht die vollständigen Indizes. Sichtfilter und Sortierung wirken
/// anschließend ausschließlich auf diese Ergebnisliste. Keine Umzugsschätzung.
/// Die Reihenfolge ist offen, die UI kann Änderungen unabhängig sortieren.
pub fn compare(
    before: &Index,
    now: &Index,
    metric: Metric,
    cancel: &AtomicBool,
) -> io::Result<Vec<Change>> {
    compare_view(before, now, metric, cancel, false)
}
pub(crate) fn compare_view(
    before: &Index,
    now: &Index,
    metric: Metric,
    cancel: &AtomicBool,
    current_files: bool,
) -> io::Result<Vec<Change>> {
    check(cancel)?;
    compatible(before, now)?;
    let old = Side::new(before, metric, cancel)?;
    let mut new = Side::new(now, metric, cancel)?;
    new.current_files = current_files;
    let mut pending = vec![(0u32, 0u32)];
    let mut out = Vec::new();
    append(&mut out, &old, &new, Some(0), Some(0), false, metric)?;
    while let Some((a, b)) = pending.pop() {
        check(cancel)?;
        let mut names = children(before, a, cancel)?;
        let old_gap = before.node(a).has_issue() || before.node(a).skipped();
        let new_gap = now.node(b).has_issue() || now.node(b).skipped();
        // Non-root IDs are always positive. Zero means a name was seen in
        // the newer tree, even when it did not occur in the previous one.
        for y in now.children(b) {
            check(cancel)?;
            let name = now.name(y);
            if names.len() == names.capacity() && !names.contains_key(name) {
                names.try_reserve(1).map_err(no_memory)?;
            }
            match names.insert(name, 0) {
                Some(0) => return Err(invalid("Ein aktueller Pfad kommt mehrfach vor")),
                Some(x) => {
                    append(&mut out, &old, &new, Some(x), Some(y), false, metric)?;
                    if before.node(x).is_dir() || now.node(y).is_dir() {
                        pending.try_reserve(1).map_err(no_memory)?;
                        pending.push((x, y));
                    }
                }
                None => {
                    for id in std::iter::once(y).chain(now.descendants(y)) {
                        check(cancel)?;
                        append(&mut out, &old, &new, None, Some(id), old_gap, metric)?;
                    }
                }
            }
        }
        // Every missing subtree inherits its enclosing directory's status.
        if current_files {
            continue;
        }
        for x in before
            .children(a)
            .filter(|&x| names.get(before.name(x)) == Some(&x))
        {
            for id in std::iter::once(x).chain(before.descendants(x)) {
                check(cancel)?;
                append(&mut out, &old, &new, Some(id), None, new_gap, metric)?;
            }
        }
    }
    Ok(out)
}
