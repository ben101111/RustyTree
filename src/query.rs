//! All expensive projections operate on an immutable index off the UI thread.
use crate::{
    archive::{self, Change, GroupRow},
    filter::{DAY, Filter},
    i18n::{diagnostic, group_label},
    lens,
    model::{Index, Metric},
};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub enum Column {
    Name,
    #[default]
    Value,
    Share,
    Files,
    Dirs,
    Modified,
    Path,
    Logical,
    Allocated,
    Unique,
    Ads,
    Type,
    Attr,
    System,
    Total,
    Free,
    Fill,
    Cause,
    Delta,
    Before,
    Change,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Tree,
    Largest,
    Types,
    Age,
    Members(String, bool),
    Map,
    Direct,
    More(Arc<Vec<u32>>),
    Search,
    Problems,
    Changes,
    Links(u32),
}
impl Mode {
    pub fn grouped(&self) -> bool {
        matches!(self, Self::Age | Self::Types)
    }
    pub fn individual(&self) -> bool {
        !self.grouped() && !matches!(self, Self::Problems | Self::Changes)
    }
}

#[derive(Clone, Debug)]
pub struct View {
    pub focus: u32,
    pub mode: Mode,
    pub expanded: HashSet<u32>,
    pub sort: Column,
    pub desc: bool,
    pub metric: Metric,
    pub selected: Vec<u64>,
    pub select_all: bool,
    pub today: bool,
    pub top: i32,
    pub filter: String,
}
impl Default for View {
    fn default() -> Self {
        Self {
            focus: 0,
            mode: Mode::Tree,
            expanded: HashSet::new(),
            sort: Column::Value,
            desc: true,
            metric: Metric::Unique,
            selected: vec![],
            select_all: false,
            today: false,
            top: 0,
            filter: String::new(),
        }
    }
}
#[derive(Copy, Clone, Debug, Default)]
pub struct Row {
    pub key: u32,
    pub depth: u32,
}

#[derive(Default, Debug)]
pub struct ResultSet {
    pub rows: Vec<Row>,
    pub groups: Vec<GroupRow>,
    pub changes: Vec<Change>,
    pub total: u64,
    pub partial: bool,
    pub lens: Vec<lens::Level>,
    pub tiles: Vec<lens::Tile>,
}
impl ResultSet {
    /// Persistent row key, also across comparisons with different metrics.
    /// Removed paths and current paths occupy disjoint key spaces.
    pub fn identity(&self, key: u32) -> u64 {
        if let Some(ch) = self.changes.get(key as usize) {
            ch.now.map_or_else(
                || (1u64 << 32) | u64::from(ch.before.unwrap_or(0)),
                u64::from,
            )
        } else {
            u64::from(key)
        }
    }
}

fn extension_slice(name: &[u16]) -> &[u16] {
    if let Some(pos) = name.iter().rposition(|&x| x == 46)
        && pos > 0
        && pos + 1 < name.len()
    {
        return &name[pos..];
    }
    &[]
}
pub fn extension(index: &Index, id: u32) -> String {
    String::from_utf16_lossy(extension_slice(index.name(id))).to_lowercase()
}
fn cmp_ext(a: &[u16], b: &[u16]) -> Ordering {
    let (a, b) = (extension_slice(a), extension_slice(b));
    if a == b {
        return Ordering::Equal;
    }
    if a.iter().chain(b).all(|&v| v < 128) {
        let lower = |&v: &u16| (v as u8).to_ascii_lowercase();
        return a.iter().map(lower).cmp(b.iter().map(lower));
    }
    String::from_utf16_lossy(a)
        .to_lowercase()
        .cmp(&String::from_utf16_lossy(b).to_lowercase())
}

fn cmp_path(index: &Index, a: u32, b: u32) -> Ordering {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    if a == b || a == 0 || b == 0 {
        return a.cmp(&b);
    }
    let (mut x, mut y) = (a, b);
    // Both parent chains are strictly descending. Advance the larger parent
    // until the first divergent names below their common ancestor remain.
    loop {
        let px = index.node(x).parent;
        let py = index.node(y).parent;
        if px == py {
            break;
        }
        if px > py {
            if px == y {
                return Ordering::Greater;
            }
            x = px;
        } else {
            if py == x {
                return Ordering::Less;
            }
            y = py;
        }
    }
    let (left, right) = (index.name(x), index.name(y));
    if left == right {
        return index.path(a).cmp(&index.path(b));
    }
    if left.iter().chain(right).all(|&u| u < 128) {
        left.cmp(right)
    } else {
        OsString::from_wide(left).cmp(&OsString::from_wide(right))
    }
}
#[test]
fn native_path_order_for_all_component_pairs() {
    let mut idx = Index::new(r"C:\Test".into());
    let mut serial = 0u32;
    let mut main = 0;
    for i in 0..400 {
        serial = serial.wrapping_mul(1103515245).wrapping_add(12345);
        let parent = match i % 5 {
            0 => 0,
            1 => main,
            2 => serial % (i + 1),
            3 => i / 3,
            _ => i,
        };
        let first = [
            "A", "a", "Z", "Ä", "ö", "分", "𝌆", "\u{E000}", "AD", "A0", "_",
        ][i as usize % 11];
        let mut name = first.encode_utf16().collect::<Vec<_>>();
        if i % 7 == 0 {
            name.push(0xD800);
        }
        name.extend(format!("-{i:04}").encode_utf16());
        let id = idx
            .push(
                parent,
                crate::fs::Entry {
                    name,
                    attr: 16,
                    ..Default::default()
                },
            )
            .unwrap();
        if i % 5 == 1 {
            main = id;
        }
    }
    let paths: Vec<_> = (0..idx.nodes.len()).map(|i| idx.path(i as u32)).collect();
    for (a, pa) in paths.iter().enumerate() {
        for (b, pb) in paths.iter().enumerate() {
            assert_eq!(cmp_path(&idx, a as u32, b as u32), pa.cmp(pb), "{a}:{b}");
        }
    }
}

fn compare(index: &Index, v: &View, a: u32, b: u32) -> Ordering {
    let (x, y) = (index.node(a), index.node(b));
    let value = |id| index.node(id).value(v.metric);
    let ord = match v.sort {
        Column::Name => index.name(a).cmp(index.name(b)),
        Column::Files => x.files.cmp(&y.files),
        Column::Dirs => x.dirs.cmp(&y.dirs),
        Column::Modified => x.modified.cmp(&y.modified),
        Column::Path => cmp_path(index, a, b),
        Column::Logical => x.logical.cmp(&y.logical),
        Column::Allocated => x.allocated.cmp(&y.allocated),
        Column::Unique => x.unique.cmp(&y.unique),
        Column::Ads => x.ads.cmp(&y.ads),
        Column::Attr => x.attr.cmp(&y.attr),
        Column::Type => cmp_ext(index.name(a), index.name(b)),
        Column::Share => {
            let (da, db) = (value(x.parent), value(y.parent));
            (da != 0).cmp(&(db != 0)).then_with(|| {
                (u128::from(value(a)) * u128::from(db))
                    .cmp(&(u128::from(value(b)) * u128::from(da)))
            })
        }
        _ => value(a).cmp(&value(b)),
    };
    (if v.desc { ord.reverse() } else { ord })
        .then_with(|| index.name(a).cmp(index.name(b)))
        .then_with(|| a.cmp(&b))
}

fn bucket(index: &Index, key: u32, age: bool) -> String {
    if !age {
        let ext = extension(index, key);
        return if ext.is_empty() {
            crate::de::NO_EXTENSION.into()
        } else {
            ext
        };
    }
    let timestamp = index.node(key).modified;
    if timestamp == 0 {
        return crate::de::UNKNOWN.into();
    }
    if timestamp > index.ended {
        return crate::de::FUTURE.into();
    }
    match (index.ended - timestamp) / DAY {
        0 => crate::de::DAY,
        1..=6 => crate::de::WEEK,
        7..=29 => crate::de::MONTH,
        30..=89 => crate::de::QUARTER,
        90..=364 => crate::de::YEAR,
        365..=1094 => crate::de::THREE_YEARS,
        _ => crate::de::OLDER,
    }
    .into()
}

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Relaxed) {
        Err(crate::i18n::cancelled().into())
    } else {
        Ok(())
    }
}

fn order(
    rows: &mut [Row],
    cmp: impl Fn(&Row, &Row) -> Ordering,
    cancel: &AtomicBool,
) -> Result<(), String> {
    // Bound the non-interruptible portion of a very large sort.
    let mut width = 16_384;
    for chunk in rows.chunks_mut(width) {
        check(cancel)?;
        chunk.sort_unstable_by(&cmp);
    }
    if rows.len() <= width {
        return Ok(());
    }
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(rows.len())
        .map_err(|_| crate::i18n::sort_memory())?;
    while width < rows.len() {
        for run in rows.chunks_mut(width * 2) {
            check(cancel)?;
            if run.len() <= width {
                continue;
            }
            let (mut a, mut b) = run.split_at(width);
            if cmp(&a[a.len() - 1], &b[0]) != Ordering::Greater {
                continue;
            }
            buffer.clear();
            while !a.is_empty() && !b.is_empty() {
                if buffer.len() & 4095 == 0 {
                    check(cancel)?
                }
                if cmp(&a[0], &b[0]) != Ordering::Greater {
                    buffer.push(a[0]);
                    a = &a[1..]
                } else {
                    buffer.push(b[0]);
                    b = &b[1..]
                }
            }
            buffer.extend_from_slice(a);
            buffer.extend_from_slice(b);
            run.copy_from_slice(&buffer);
        }
        width *= 2;
    }
    Ok(())
}

pub fn query(index: &Index, view: &View, cancel: &AtomicBool) -> Result<ResultSet, String> {
    project(index, view, None, cancel)
}

pub fn project(
    index: &Index,
    v: &View,
    before: Option<&Index>,
    cancel: &AtomicBool,
) -> Result<ResultSet, String> {
    check(cancel)?;
    let mut r = ResultSet {
        lens: if matches!(v.mode, Mode::Changes | Mode::Problems) {
            vec![]
        } else {
            lens::levels(index, v.focus, v.metric)
        },
        ..Default::default()
    };
    let dir = index.node(v.focus);
    let direction = |cmp: Ordering| if v.desc { cmp.reverse() } else { cmp };
    let by_node = |a: &Row, b: &Row| compare(index, v, a.key, b.key);
    let mut push = |key| r.rows.push(Row { key, depth: 0 });
    match &v.mode {
        Mode::Tree => {
            let mut stack = Vec::new();
            let add = |id, depth, stack: &mut Vec<Row>| {
                let start = stack.len();
                stack.extend(index.children(id).map(|key| Row { key, depth }));
                order(&mut stack[start..], by_node, cancel)?;
                stack[start..].reverse();
                Ok::<_, String>(())
            };
            add(v.focus, 0, &mut stack)?;
            while let Some(row) = stack.pop() {
                check(cancel)?;
                if v.expanded.contains(&row.key) {
                    add(row.key, row.depth + 1, &mut stack)?;
                }
                r.rows.push(row);
            }
            r.total = dir.value(v.metric);
            r.partial = dir.incomplete();
            return Ok(r);
        }
        Mode::Map => {
            r.tiles = lens::treemap(index, v.focus, v.metric);
            if v.metric != Metric::Logical {
                r.total = index.own_ads(v.focus)
            }
            r.partial = dir.incomplete();
            for key in index.children(v.focus) {
                push(key)
            }
        }
        Mode::Direct => {
            for key in index.children(v.focus) {
                if !index.node(key).is_dir() {
                    push(key)
                }
            }
        }
        Mode::More(ids) => {
            for &key in ids.iter() {
                push(key)
            }
        }
        Mode::Links(owner) => {
            for (id, n) in index.nodes.iter().enumerate() {
                check(cancel)?;
                if n.owner == *owner {
                    push(id as u32)
                }
            }
        }
        Mode::Largest | Mode::Search | Mode::Members(..) => {
            let filter = Filter::parse(&v.filter)?;
            for key in index.descendants(v.focus) {
                check(cancel)?;
                let n = index.node(key);
                if n.is_dir() && v.mode != Mode::Search {
                    continue;
                }
                if let Mode::Members(label, age) = &v.mode
                    && bucket(index, key, *age) != *label
                {
                    continue;
                }
                if filter.matches(index, key, v.metric) {
                    push(key)
                }
            }
        }
        Mode::Age | Mode::Types => {
            let by_age = v.mode == Mode::Age;
            let mut groups = HashMap::<String, u32>::new();
            // Age buckets do not overlap. Any observed timestamp in the
            // bucket is a chronological sort key independent of its label.
            let mut times = Vec::new();
            for key in index.descendants(v.focus) {
                check(cancel)?;
                let n = index.node(key);
                if n.is_dir() {
                    continue;
                }
                let name = bucket(index, key, by_age);
                let part = if let Some(&j) = groups.get(&name) {
                    j
                } else {
                    let j = r.groups.len() as u32;
                    groups.insert(name.clone(), j);
                    if by_age {
                        times.push(n.modified);
                    }
                    r.groups.push(GroupRow {
                        title: name,
                        bytes: 0,
                        count: 0,
                        incomplete: false,
                    });
                    push(j);
                    j
                };
                let group = &mut r.groups[part as usize];
                group.bytes = group
                    .bytes
                    .checked_add(n.value(v.metric))
                    .ok_or(crate::i18n::group_overflow())?;
                group.count += 1;
                group.incomplete |= n.incomplete() || !n.known(v.metric);
                r.total = r
                    .total
                    .checked_add(n.value(v.metric))
                    .ok_or(crate::i18n::files_overflow())?;
            }
            r.partial = dir.incomplete();
            order(
                &mut r.rows,
                |x, y| {
                    let a = &r.groups[x.key as usize];
                    let b = &r.groups[y.key as usize];
                    direction(match v.sort {
                        Column::Name if by_age => times[x.key as usize].cmp(&times[y.key as usize]),
                        Column::Name => group_label(&a.title).cmp(group_label(&b.title)),
                        Column::Files => a.count.cmp(&b.count),
                        _ => a.bytes.cmp(&b.bytes),
                    })
                    .then_with(|| group_label(&a.title).cmp(group_label(&b.title)))
                },
                cancel,
            )?;
            return Ok(r);
        }
        Mode::Problems => {
            let needle = v.filter.to_lowercase();
            // Translating compound messages in the comparator would allocate
            // on each comparison. Only cache rendered labels for a cause sort.
            let mut labels = Vec::new();
            if v.sort == Column::Cause {
                labels
                    .try_reserve_exact(index.problems.len())
                    .map_err(|_| crate::i18n::sort_memory())?;
            }
            for (pos, problem) in index.problems.iter().enumerate() {
                check(cancel)?;
                let label = if v.sort == Column::Cause || !needle.is_empty() {
                    diagnostic(&problem.message)
                } else {
                    std::borrow::Cow::Borrowed(problem.message.as_str())
                };
                if index.contains(v.focus, problem.node)
                    && (needle.is_empty()
                        || label.to_lowercase().contains(&needle)
                        || index
                            .path(problem.node)
                            .to_string_lossy()
                            .to_lowercase()
                            .contains(&needle))
                {
                    push(pos as u32)
                }
                if v.sort == Column::Cause {
                    labels.push(label);
                }
            }
            order(
                &mut r.rows,
                |x, y| {
                    let a = &index.problems[x.key as usize];
                    let b = &index.problems[y.key as usize];
                    if v.sort == Column::Cause {
                        direction(labels[x.key as usize].cmp(&labels[y.key as usize]))
                    } else {
                        compare(index, v, a.node, b.node)
                    }
                },
                cancel,
            )?;
            return Ok(r);
        }
        Mode::Changes => {
            let before = before.ok_or(crate::i18n::no_baseline())?;
            r.changes = archive::compare_view(before, index, v.metric, cancel, v.today)
                .map_err(|e| e.to_string())?;
            for pos in 0..r.changes.len() {
                push(pos as u32);
            }
            let val = |i: &Index, id: Option<u32>| id.map(|id| i.node(id).value(v.metric));
            let origin = |c: &Change| {
                if let Some(id) = c.now {
                    (index, id)
                } else {
                    (before, c.before.unwrap_or(0))
                }
            };
            order(
                &mut r.rows,
                |x, y| {
                    let a = &r.changes[x.key as usize];
                    let b = &r.changes[y.key as usize];
                    let (ai, ak) = origin(a);
                    let (bi, bk) = origin(b);
                    let ord = match v.sort {
                        Column::Value => val(index, a.now).cmp(&val(index, b.now)),
                        Column::Before => val(before, a.before).cmp(&val(before, b.before)),
                        Column::Change => a.kind.label().cmp(b.kind.label()),
                        Column::Name => ai.name(ak).cmp(bi.name(bk)),
                        Column::Path => ai.path(ak).cmp(&bi.path(bk)),
                        _ => a.delta.cmp(&b.delta),
                    };
                    direction(ord).then_with(|| ai.name(ak).cmp(bi.name(bk)))
                },
                cancel,
            )?;
            return Ok(r);
        }
    }
    // A search including both a directory and its descendants must not double count.
    if v.mode == Mode::Search && r.rows.iter().any(|row| index.node(row.key).is_dir()) {
        let mut matched = vec![false; index.nodes.len()];
        for row in &r.rows {
            matched[row.key as usize] = true
        }
        for (i, n) in index.nodes.iter().enumerate().skip(1) {
            if matched[n.parent as usize] {
                matched[i] = true
            } else if matched[i] {
                if n.overflowed() {
                    return Err(crate::i18n::folder_overflow().into());
                }
                r.total = r
                    .total
                    .checked_add(n.value(v.metric))
                    .ok_or(crate::i18n::hits_overflow())?;
                r.partial |= n.incomplete();
            }
        }
    } else {
        for row in &r.rows {
            let n = index.node(row.key);
            if n.overflowed() {
                return Err(crate::i18n::folder_overflow().into());
            }
            r.total = r
                .total
                .checked_add(n.value(v.metric))
                .ok_or(crate::i18n::hits_overflow())?;
            r.partial |= n.incomplete() || !n.known(v.metric);
        }
    }
    if v.sort == Column::Path && r.rows.len() >= 4096 && r.rows.len() >= index.nodes.len() / 8 {
        // A lexicographic pre-order produces the same path order without
        // allocating path strings or comparing long common prefixes per row.
        let mut wanted = vec![false; index.nodes.len()];
        for row in &r.rows {
            wanted[row.key as usize] = true
        }
        r.rows.clear();
        let mut pending = vec![Row { key: 0, depth: 0 }];
        while let Some(row) = pending.pop() {
            if wanted[row.key as usize] {
                r.rows.push(row)
            }
            if index.node(row.key).first == crate::model::NONE {
                continue;
            }
            check(cancel)?;
            let pos = pending.len();
            pending.extend(index.children(row.key).map(|key| Row { key, depth: 0 }));
            order(
                &mut pending[pos..],
                |a, b| cmp_path(index, b.key, a.key),
                cancel,
            )?;
        }
        if v.desc {
            r.rows.reverse();
        }
    } else {
        order(&mut r.rows, by_node, cancel)?;
    }
    Ok(r)
}
