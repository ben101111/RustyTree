//! Geometry is independent of DPI. Never enlarge tiny segments to make them
//! clickable. All segments, including zero-sized ones, are keyboard targets.
use crate::model::{Index, Metric};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    Item(u32),
    Direct,
    More(Arc<Vec<u32>>),
    Streams,
}
#[derive(Clone, Debug)]
pub struct Segment {
    pub target: Target,
    pub value: u64,
    pub partial: bool,
}
impl Segment {
    pub fn label(&self, index: &Index) -> String {
        match &self.target {
            Target::Item(id) => index.title(*id),
            Target::Direct => crate::i18n::direct().to_string(),
            Target::More(ids) => crate::i18n::more(ids.len()),
            Target::Streams => crate::i18n::streams().to_string(),
        }
    }
    pub fn contains(&self, index: &Index, dir: u32, id: u32) -> bool {
        if index.node(id).parent != dir {
            return false;
        }
        match &self.target {
            Target::Item(n) => *n == id,
            Target::Direct => !index.node(id).is_dir(),
            Target::More(v) => v.binary_search(&id).is_ok(),
            Target::Streams => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Level {
    pub dir: u32,
    pub total: u64,
    pub next: Option<u32>,
    pub segments: Vec<Segment>,
}

pub fn levels(index: &Index, focus: u32, metric: Metric) -> Vec<Level> {
    if !index.node(0).known(metric) {
        return Vec::new();
    }
    let chain = index.ancestors(focus);
    let mut result = Vec::new();
    for pos in chain.len().saturating_sub(3)..chain.len() {
        let dir = chain[pos];
        let next = chain.get(pos + 1).copied();
        let total = index.node(dir).value(metric);
        let mut segments = Vec::new();
        let mut direct = Segment {
            target: Target::Direct,
            value: 0,
            partial: false,
        };
        let mut files = 0usize;
        let mut small = Vec::new();
        let mut others = 0u64;
        let mut partial = false;
        for id in index.children(dir) {
            let n = index.node(id);
            let value = n.value(metric);
            if !n.is_dir() {
                direct.value = direct.value.saturating_add(value);
                direct.partial |= n.incomplete();
                files += 1;
            } else if Some(id) != next && (value == 0 || u128::from(value) * 80 < u128::from(total))
            {
                small.push(id);
                others = others.saturating_add(value);
                partial |= n.incomplete();
            } else {
                segments.push(Segment {
                    target: Target::Item(id),
                    value,
                    partial: n.incomplete(),
                });
            }
        }
        if files != 0 {
            segments.push(direct)
        }
        if metric != Metric::Logical && index.own_ads(dir) > 0 {
            segments.push(Segment {
                target: Target::Streams,
                value: index.own_ads(dir),
                partial: false,
            });
        }
        segments.sort_by(|x, y| {
            y.value
                .cmp(&x.value)
                .then_with(|| match (&x.target, &y.target) {
                    (Target::Item(a), Target::Item(b)) => index.name(*a).cmp(index.name(*b)),
                    _ => x.target.cmp(&y.target),
                })
        });
        if !small.is_empty() {
            small.sort_unstable();
            segments.push(Segment {
                target: Target::More(Arc::new(small)),
                value: others,
                partial,
            });
        }
        result.push(Level {
            dir,
            total,
            next,
            segments,
        });
    }
    result
}

pub fn follow(index: &Index, mut dir: u32, metric: Metric) -> Vec<u32> {
    let mut route = vec![dir];
    loop {
        let mut biggest = None;
        let mut files = if metric == Metric::Logical {
            0
        } else {
            index.own_ads(dir)
        };
        for child in index.children(dir) {
            let n = index.node(child);
            if !n.known(metric) {
                continue;
            }
            let size = n.value(metric);
            if !n.is_dir() {
                files = files.saturating_add(size)
            } else if size > 0
                && biggest.is_none_or(|(value, id)| {
                    size > value || (size == value && index.name(child) < index.name(id))
                })
            {
                biggest = Some((size, child))
            }
        }
        let Some((size, child)) = biggest else { break };
        if files >= size {
            break;
        }
        dir = child;
        route.push(dir);
    }
    route
}

#[derive(Debug)]
pub struct Tile {
    pub segment: Segment,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
/// Ordered binary partition along the longer axis. Normalized coordinates keep
/// the exact area fraction independent of device pixels and window size.
pub fn treemap(index: &Index, dir: u32, metric: Metric) -> Vec<Tile> {
    let total = index.node(dir).value(metric);
    if total == 0 || !index.node(dir).known(metric) {
        return Vec::new();
    }
    let mut members = Vec::new();
    let mut tiny = Vec::new();
    let mut rest = 0u64;
    let mut partial = false;
    for id in index.children(dir) {
        let n = index.node(id);
        let value = n.value(metric);
        if value == 0 {
            continue;
        }
        if u128::from(value) * 400 < u128::from(total) {
            tiny.push(id);
            rest = rest.saturating_add(value);
            partial |= n.incomplete();
        } else {
            members.push(Segment {
                target: Target::Item(id),
                value,
                partial: n.incomplete(),
            });
        }
    }
    if metric != Metric::Logical && index.own_ads(dir) > 0 {
        members.push(Segment {
            target: Target::Streams,
            value: index.own_ads(dir),
            partial: false,
        });
    }
    if !tiny.is_empty() {
        tiny.sort_unstable();
        members.push(Segment {
            target: Target::More(Arc::new(tiny)),
            value: rest,
            partial,
        });
    }
    members.sort_by_key(|s| std::cmp::Reverse(s.value));
    let mut out = Vec::with_capacity(members.len());
    fn split(items: &[Segment], x: f64, y: f64, w: f64, h: f64, out: &mut Vec<Tile>) {
        if items.len() == 1 {
            out.push(Tile {
                segment: items[0].clone(),
                x,
                y,
                w,
                h,
            });
            return;
        }
        if items.is_empty() {
            return;
        }
        let sum = items.iter().map(|s| s.value as f64).sum::<f64>();
        let mut left = items[0].value as f64;
        let mut split_at = 1;
        while split_at + 1 < items.len() && left + items[split_at].value as f64 * 0.5 < sum * 0.5 {
            left += items[split_at].value as f64;
            split_at += 1;
        }
        let (a, b) = items.split_at(split_at);
        let f = left / sum;
        if w * 3. > h {
            split(a, x, y, w * f, h, out);
            split(b, x + w * f, y, w * (1. - f), h, out);
        } else {
            split(a, x, y, w, h * f, out);
            split(b, x, y + h * f, w, h * (1. - f), out);
        }
    }
    split(&members, 0., 0., 1., 1., &mut out);
    out
}
