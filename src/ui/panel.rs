use super::*;
use rustytree::lens::{Segment, Target};
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spot {
    Dir(u32),
    Older,
    Edit,
    Slice(usize, usize),
    Tile(usize),
}
#[derive(Default)]
pub struct Panels {
    pub lens: u8,
    pub hover: usize,
    pub hot_row: Option<usize>,
    pub hover_key: Option<u32>,
    pub route: Vec<u32>,
    spots: Vec<(usize, RECT, Spot)>,
    cursor: Option<(usize, Spot)>,
    keyboard: bool,
    selected: Option<u32>,
    tips: Vec<Vec<u16>>,
    tooltip: HWND,
}

impl Panels {
    pub fn new(window: HWND, controls: &[HWND]) -> Self {
        // SAFETY: Tooltips borrow UTF-16 buffers kept in tips until replaced.
        // Owned popup and child subclasses live no longer than the main window.
        unsafe {
            let tooltip = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                wide("tooltips_class32").as_ptr(),
                null(),
                WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
                0,
                0,
                0,
                0,
                window,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            send(tooltip, TTM_SETMAXTIPWIDTH, 0, 590);
            let mut s = Self {
                tooltip,
                tips: vec![vec![]; MAX_CONTROL],
                ..Default::default()
            };
            for (id, &w) in controls.iter().enumerate() {
                if w.is_null() {
                    continue;
                }
                SetWindowSubclass(w, Some(subclass), id, id);
            }
            s.label_tips(window, controls, true);
            s
        }
    }
    pub fn label_tips(&mut self, window: HWND, controls: &[HWND], create: bool) {
        for (id, label) in buttons() {
            let name = match id {
                BACK => word::back_tip(),
                FORWARD => word::next_tip(),
                UP => word::up_tip(),
                REFRESH => word::refresh_tip(),
                FIND => word::find_tip(),
                MENU => word::menu_tip(),
                STATUS => word::details(),
                LENS_MODE => word::lens_tip(),
                CAPTION => word::info_tip(),
                LANGUAGE => word::language_tip(),
                _ => label,
            };
            self.tip(window, id, controls[id], name, create);
        }
    }
    fn tip(&mut self, window: HWND, id: usize, w: HWND, text: &str, create: bool) {
        let mut data = wide(text);
        let t = TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            hwnd: window,
            uId: w as usize,
            uFlags: TTF_IDISHWND | TTF_SUBCLASS,
            lpszText: data.as_mut_ptr(),
            ..Default::default()
        };
        send(
            self.tooltip,
            if create {
                TTM_ADDTOOLW
            } else {
                TTM_UPDATETIPTEXTW
            },
            0,
            (&raw const t) as isize,
        );
        self.tips[id] = data;
    }
    pub fn reset(&mut self) {
        self.cursor = None;
        self.keyboard = false;
        self.hover_key = None;
        self.hot_row = None;
        self.selected = None;
        self.spots.clear();
        send(self.tooltip, TTM_POP, 0, 0);
    }
    fn selected(&self, id: usize, s: Spot) -> bool {
        self.cursor == Some((id, s))
    }
}

unsafe extern "system" fn subclass(
    w: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    _: usize,
    id: usize,
) -> isize {
    // SAFETY: Installed only on the controls in Panels::new. Header notifications
    // are synchronous. All messages are forwarded to the common-control chain.
    unsafe {
        match msg {
            WM_PAINT | WM_PRINTCLIENT if matches!(id, PATH | FILTER) => {
                let result = DefSubclassProc(w, msg, wp, lp);
                // Keep the native cue for accessibility. On dark backgrounds
                // Windows draws it in the light theme's gray. Repaint just
                // the empty control in our foreground colors, avoiding the caret.
                if GetWindowTextLengthW(w) == 0 {
                    access(|a| {
                        if !a.skin.c.dark && !a.skin.c.hc {
                            return;
                        }
                        let borrowed = msg == WM_PRINTCLIENT;
                        let dc = if borrowed { wp as HDC } else { GetDC(w) };
                        if !dc.is_null() {
                            let mut bounds = rect(w);
                            let draw = Paint(dc);
                            bounds.left += a.px(2);
                            draw.fill(bounds, a.skin.c.paper);
                            draw.text(
                                bounds,
                                a.edit_hint(id),
                                &a.skin.regular,
                                a.skin.c.muted,
                                DT_END_ELLIPSIS,
                            );
                            if !borrowed {
                                ReleaseDC(w, dc);
                            }
                        }
                    });
                }
                return result;
            }
            WM_NOTIFY if id == LIST && lp != 0 => {
                let hdr = &*(lp as *const NMHDR);
                if hdr.code == NM_CUSTOMDRAW
                    && let Some(r) = access(|a| a.header_draw(&*(lp as *const NMCUSTOMDRAW)))
                {
                    return r;
                }
                if hdr.code == HDN_ENDTRACKW {
                    let n = &*(lp as *const NMHEADERW);
                    if !n.pitem.is_null() {
                        let width = (*n.pitem).cxy;
                        access(|a| {
                            if let Some(&(col, _)) = a.columns.get(n.iItem as usize) {
                                a.widths.insert(col, (width * 96 / a.dpi as i32).max(46));
                            }
                        });
                    }
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: w,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                access(|a| {
                    if msg == WM_LBUTTONDOWN {
                        a.panel.keyboard = false;
                        a.panel.cursor = None;
                    }
                    a.point(id, lp as i16 as i32, (lp >> 16) as i16 as i32)
                });
            }
            WM_MOUSELEAVE => {
                access(|a| {
                    if a.panel.hover == id {
                        a.panel.hover = 0;
                        a.panel.hot_row = None;
                        a.panel.hover_key = None;
                        if !a.panel.keyboard && ask_focus() != w {
                            a.panel.cursor = None;
                        }
                        invalidate(w);
                        invalidate(a.ctl(LENS));
                        invalidate(a.ctl(MAP_AREA));
                        invalidate(a.list());
                    }
                });
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                invalidate(w);
                let owner = GetParent(w);
                if matches!(id, PATH | FILTER) {
                    repaint_background(owner);
                }
                if msg == WM_KILLFOCUS && matches!(id, LENS | CRUMB | MAP_AREA) {
                    defer(owner, move || {
                        access(|a| {
                            if !matches!(
                                GetDlgCtrlID(ask_focus()) as usize,
                                LENS | CRUMB | MAP_AREA
                            ) {
                                a.panel.cursor = None;
                                a.panel.keyboard = false;
                                a.panel.hover_key = None;
                                a.status();
                                a.update_panels();
                            }
                            if let Some(i) = a.index.as_ref()
                                && !a.scanning
                                && ask_focus() != a.ctl(CRUMB)
                            {
                                native_caption(a.ctl(CRUMB), i.path(a.view.focus).as_os_str());
                            }
                        });
                    });
                }
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(w, Some(subclass), id);
            }
            _ => {}
        }
        DefSubclassProc(w, msg, wp, lp)
    }
}

impl App {
    pub fn context_label(&self) -> Option<String> {
        let i = self.index.as_ref()?;
        let root = i.path(self.view.focus).display().to_string();
        let s = match &self.view.mode {
            Mode::Age => word::age_caption().into(),
            Mode::Types => word::type_caption().into(),
            Mode::Members(label, _) => phrase!(MEMBERS_CAPTION, i18n::group_label(label)),
            Mode::Direct => word::direct_caption().into(),
            Mode::More(_) => word::more_caption().into(),
            Mode::Links(_) => word::links_caption().into(),
            Mode::Search => phrase!(
                SEARCH_CAPTION,
                root,
                match_count(self.count()),
                bytes(self.result.total, self.exact),
                if self.result.partial { " *" } else { "" }
            ),
            Mode::Problems => phrase!(PROBLEMS_CAPTION, root),
            Mode::Changes if self.view.today => {
                phrase!(TODAY_CAPTION, match_count(self.count()))
            }
            Mode::Changes => phrase!(
                CHANGE_CAPTION,
                date(self.comparison.as_ref()?.ended),
                date(i.ended),
                change_count(self.count())
            ),
            Mode::Map if rect(self.window).right < self.px(680) => word::map_short().into(),
            Mode::Map => word::map_caption().into(),
            _ if self.panel.route.len() > 1
                && self.panel.route.last() == Some(&self.view.focus) =>
            {
                phrase!(
                    FOLLOW_CAPTION,
                    self.panel
                        .route
                        .iter()
                        .map(|&id| i.title(id))
                        .collect::<Vec<_>>()
                        .join("  ›  ")
                )
            }
            _ => return None,
        };
        Some(s)
    }
    pub fn update_panels(&mut self) {
        if self.scanning || self.home {
            return;
        }
        enable(self.ctl(EXPLORE), self.first_key().is_some());
        let Some(index) = self.index.as_deref() else {
            return;
        };
        let row = send(
            self.list(),
            LVM_GETNEXTITEM,
            usize::MAX,
            LVNI_FOCUSED as isize,
        );
        self.panel.selected = self
            .result
            .rows
            .get(row as usize)
            .filter(|_| self.view.mode.individual())
            .map(|r| r.key);
        let name = phrase!(
            LENS_LABEL,
            index.title(self.view.focus),
            share(
                index.node(self.view.focus).value(self.view.metric),
                index.node(0).value(self.view.metric)
            )
        );
        if ask_focus() != self.ctl(LENS) {
            caption(self.ctl(LENS), &name)
        }
        for id in [
            LENS, CRUMB, MAP_AREA, TREE, LARGEST, TYPES, AGE, MAP, BACK, FORWARD, UP, UPDATES,
            TODAY,
        ] {
            invalidate(self.ctl(id));
        }
    }
    pub fn draw_path(&mut self, d: &Paint, r: RECT) {
        let c = self.skin.c;
        let s = &self.skin;
        self.panel.spots.retain(|(id, _, _)| *id != CRUMB);
        d.fill(r, c.band);
        d.frame(r, c.line);
        let Some(index) = self.index.as_deref().filter(|_| !self.scanning) else {
            d.text(
                inset(r, self.px(8), 0),
                &value(self.ctl(CRUMB)).to_string_lossy(),
                &s.regular,
                c.ink,
                DT_PATH_ELLIPSIS,
            );
            return;
        };
        let chain = index.ancestors(self.view.focus);
        let mut parts = Vec::new();
        let mut available = r.right - self.px(46);
        for &id in chain.iter().rev() {
            let name = if id == 0 {
                index.root.display().to_string()
            } else {
                index.title(id)
            };
            let w = d.width(&name, &s.strong) + self.px(19);
            if !parts.is_empty() && w > available {
                break;
            }
            let w = w.min(available.max(0));
            parts.push((id, name, w));
            available -= w;
            if available < self.px(20) {
                break;
            }
        }
        let mut x = self.px(5);
        if parts.len() < chain.len() {
            let button = box_at(x, 2, self.px(25), r.bottom - 4);
            d.text(button, "…", &s.strong, c.accent, DT_CENTER);
            self.panel.spots.push((CRUMB, button, Spot::Older));
            x += self.px(25);
        }
        for (id, name, w) in parts.into_iter().rev() {
            let b = box_at(x, 1, w, r.bottom - 2);
            let zone = Spot::Dir(id);
            if self.panel.selected(CRUMB, zone) {
                d.fill(b, c.hot);
                d.frame(b, c.accent);
            }
            let font = if id == self.view.focus {
                &s.strong
            } else {
                &s.regular
            };
            let text = d.elide(&name, font, w - self.px(13));
            d.text(
                inset(b, self.px(4), 0),
                &text,
                font,
                if id == self.view.focus {
                    c.accent
                } else {
                    c.ink
                },
                0,
            );
            if id != self.view.focus {
                d.text(
                    box_at(x + w - self.px(11), 0, self.px(10), r.bottom),
                    "›",
                    &s.strong,
                    c.muted,
                    DT_CENTER,
                );
            }
            self.panel.spots.push((CRUMB, b, zone));
            x += w;
        }
        self.panel
            .spots
            .push((CRUMB, RECT { left: x, ..r }, Spot::Edit));
        d.text(
            inset(r, self.px(7), 0),
            "\u{e70f}",
            &s.icon,
            c.muted,
            DT_RIGHT,
        );
    }
    pub fn draw_lens(&mut self, d: &Paint, r: RECT) {
        let Some(index) = self.index.as_deref() else {
            return;
        };
        let s = &self.skin;
        let c = s.c;
        let edge = self.px(12);
        let left = (r.right / 5).min(self.px(200));
        let value_width = if self.exact {
            self.result
                .lens
                .iter()
                .map(|level| d.width(&bytes(level.total, true), &s.strong))
                .max()
                .unwrap_or_default()
                + self.px(98)
        } else {
            self.px(178)
        };
        let end = r.right - value_width.min((r.right - left - self.px(62)).max(0));
        let total = index.node(0).value(self.view.metric);
        self.panel.spots.retain(|(id, _, _)| *id != LENS);
        let start = if self.panel.lens == 0 && r.bottom >= self.px(56) {
            0
        } else {
            self.result.lens.len().saturating_sub(1)
        };
        d.fill(box_at(0, 0, r.right, 1), c.line);
        for (pos, level) in self.result.lens.iter().enumerate().skip(start) {
            let compact = r.bottom <= self.px(24);
            let h = self.px(if compact { 23 } else { 26 });
            let y = if compact {
                0
            } else {
                self.px(6) + (pos - start) as i32 * h
            };
            let name = box_at(edge, y, left - edge * 2, h);
            let key = Spot::Dir(level.dir);
            let active = level.dir == self.view.focus;
            let font = if active { &s.strong } else { &s.regular };
            let label = d.elide(&index.title(level.dir), font, name.right - name.left);
            d.text(
                name,
                &label,
                font,
                if active { c.accent } else { c.ink },
                DT_END_ELLIPSIS,
            );
            self.panel.spots.push((LENS, name, key));
            if self.panel.selected(LENS, key) {
                d.frame(name, c.accent);
            }
            let bar = box_at(left, y + self.px(3), end - left, h - self.px(6));
            d.fill(bar, c.band);
            if level.total == 0 {
                let desc = if index.node(level.dir).incomplete() {
                    word::unclear()
                } else if level.segments.is_empty() {
                    word::empty_folder()
                } else {
                    word::zero_folder()
                };
                d.text(inset(bar, 4, 0), desc, &s.regular, c.muted, DT_END_ELLIPSIS);
            }
            let mut used = 0u64;
            let mut x = left;
            for (j, seg) in level.segments.iter().enumerate() {
                used = used.saturating_add(seg.value);
                let right = if level.total == 0 {
                    left
                } else {
                    left + ((u128::from(used) * (end - left).max(0) as u128
                        + u128::from(level.total) / 2)
                        / u128::from(level.total)) as i32
                };
                let box_ = RECT {
                    left: x,
                    right,
                    ..bar
                };
                let key = Spot::Slice(pos, j);
                self.panel.spots.push((LENS, box_, key));
                if right <= x {
                    continue;
                }
                let zoom = level
                    .next
                    .is_some_and(|id| seg.contains(index, level.dir, id));
                let hot = self.panel.selected(LENS, key)
                    || self
                        .panel
                        .hover_key
                        .or(self.panel.selected)
                        .is_some_and(|id| seg.contains(index, level.dir, id));
                let color = if zoom {
                    c.primary
                } else {
                    c.scale[j % c.scale.len()]
                };
                d.fill(box_, color);
                if right - x > self.px(4) && j > 0 {
                    d.fill(box_at(x, bar.top, 1, bar.bottom - bar.top), c.paper);
                }
                if right - x > self.px(55) {
                    let text = seg.label(index);
                    let ink = if zoom {
                        c.on_primary
                    } else if c.hc {
                        if j % 2 == 0 { c.on_selected } else { c.paper }
                    } else {
                        c.ink
                    };
                    d.text(
                        inset(box_, self.px(6), 0),
                        &text,
                        &s.regular,
                        ink,
                        DT_END_ELLIPSIS,
                    );
                }
                if zoom {
                    d.fill(box_at(x, bar.bottom, right - x, self.px(2)), c.accent);
                    d.fill(
                        box_at(x + (right - x) / 2, bar.bottom, 1, self.px(6)),
                        c.accent,
                    );
                }
                if hot {
                    d.frame(box_, c.ink);
                    if right - x > 6 {
                        d.frame(inset(box_, 1, 1), c.paper);
                    }
                }
                x = right;
            }
            let value = format!(
                "{}{}",
                bytes(level.total, self.exact),
                if index.node(level.dir).incomplete() {
                    " *"
                } else {
                    ""
                }
            );
            d.text(
                box_at(end + self.px(4), y, r.right - end - self.px(80), h),
                &value,
                font,
                c.ink,
                DT_RIGHT | DT_END_ELLIPSIS,
            );
            d.text(
                box_at(r.right - self.px(75), y, self.px(63), h),
                &share(level.total, total),
                font,
                c.muted,
                DT_RIGHT | DT_END_ELLIPSIS,
            );
        }
    }
    pub fn draw_map(&mut self, d: &Paint, r: RECT) {
        let Some(index) = self.index.as_deref() else {
            return;
        };
        let s = &self.skin;
        let c = s.c;
        self.panel.spots.retain(|(id, _, _)| *id != MAP_AREA);
        let edge = self.px(10);
        let w = (r.right - 2 * edge).max(0);
        let h = (r.bottom - self.px(2)).max(0);
        if self.result.tiles.is_empty() {
            d.text(r, word::empty_map(), &s.regular, c.muted, DT_CENTER);
        }
        for (j, tile) in self.result.tiles.iter().enumerate() {
            let b = RECT {
                left: edge + (tile.x * w as f64).round() as i32,
                top: (tile.y * h as f64).round() as i32,
                right: edge + ((tile.x + tile.w) * w as f64).round() as i32,
                bottom: ((tile.y + tile.h) * h as f64).round() as i32,
            };
            let zone = Spot::Tile(j);
            self.panel.spots.push((MAP_AREA, b, zone));
            let seg = &tile.segment;
            let hot = self.panel.selected(MAP_AREA, zone)
                || self
                    .panel
                    .hover_key
                    .or(self.panel.selected)
                    .is_some_and(|id| seg.contains(index, self.view.focus, id));
            let fill = c.scale[j % c.scale.len()];
            let ink = if c.hc {
                if j % 2 == 0 { c.on_selected } else { c.paper }
            } else {
                c.ink
            };
            d.fill(b, fill);
            d.frame(b, c.paper);
            if hot {
                d.frame(inset(b, 1, 1), c.ink);
                d.frame(inset(b, 2, 2), c.ink);
            }
            let bw = b.right - b.left;
            let bh = b.bottom - b.top;
            if bw > self.px(75) && bh > self.px(25) {
                let q = inset(b, self.px(8), 0);
                let label = seg.label(index);
                let text = d.elide(&label, &s.strong, bw - self.px(16));
                if bh > self.px(48) {
                    let mid = (b.top + b.bottom) / 2;
                    d.text(
                        RECT {
                            top: mid - self.px(21),
                            bottom: mid,
                            ..q
                        },
                        &text,
                        &s.strong,
                        ink,
                        DT_CENTER | DT_END_ELLIPSIS,
                    );
                    d.text(
                        RECT {
                            top: mid,
                            bottom: mid + self.px(21),
                            ..q
                        },
                        &bytes(seg.value, self.exact),
                        &s.regular,
                        ink,
                        DT_CENTER | DT_END_ELLIPSIS,
                    );
                } else {
                    d.text(q, &text, &s.regular, ink, DT_CENTER | DT_END_ELLIPSIS);
                }
            }
        }
    }
    fn describe_spot(&self, spot: Spot) -> String {
        let Some(i) = self.index.as_deref() else {
            return word::root().into();
        };
        let (dir, seg) = match spot {
            Spot::Older => return word::parents().into(),
            Spot::Edit => return word::path_tip().into(),
            Spot::Dir(id) => {
                return phrase!(
                    SCAN_SHARE,
                    i.path(id).display(),
                    share(
                        i.node(id).value(self.view.metric),
                        i.node(0).value(self.view.metric)
                    )
                );
            }
            Spot::Slice(row, j) => {
                let Some(level) = self.result.lens.get(row) else {
                    return String::new();
                };
                (level.dir, level.segments.get(j))
            }
            Spot::Tile(j) => (
                self.view.focus,
                self.result.tiles.get(j).map(|t| &t.segment),
            ),
        };
        let Some(seg) = seg else { return String::new() };
        let path = if let Target::Item(k) = seg.target {
            i.path(k).display().to_string()
        } else {
            format!("{} · {}", i.path(dir).display(), seg.label(i))
        };
        phrase!(
            SEGMENT_TIP,
            path,
            bytes(seg.value, true),
            if seg.partial { " *" } else { "" },
            share(seg.value, i.node(dir).value(self.view.metric)),
            i.title(dir),
            share(seg.value, i.node(0).value(self.view.metric))
        )
    }
    fn set_spot(&mut self, id: usize, spot: Spot, keyboard: bool) {
        if !keyboard && self.panel.selected(id, spot) {
            return;
        }
        if keyboard || !self.panel.keyboard {
            self.panel.cursor = Some((id, spot));
            self.panel.keyboard = keyboard;
        }
        let text = self.describe_spot(spot);
        self.panel.tip(self.window, id, self.ctl(id), &text, false);
        self.panel.hover_key = match spot {
            Spot::Slice(row, pos) => self
                .result
                .lens
                .get(row)
                .and_then(|l| l.segments.get(pos))
                .and_then(seg_id),
            Spot::Tile(j) => self.result.tiles.get(j).and_then(|t| seg_id(&t.segment)),
            _ => None,
        };
        if keyboard {
            if let Spot::Tile(_) = spot
                && let Some(key) = self.panel.hover_key
            {
                self.select_tile(key);
            }
            caption(self.ctl(id), &text);
            caption(self.ctl(STATUS), &text);
            invalidate(self.ctl(STATUS));
        }
        invalidate(self.list());
        invalidate(self.ctl(id));
    }
    pub fn point(&mut self, id: usize, x: i32, y: i32) {
        if self.panel.hover != id {
            if self.panel.hover != 0 {
                invalidate(self.ctl(self.panel.hover));
            }
            self.panel.hover = id;
            if matches!(id, STATUS | CAPTION) {
                let text = value(self.ctl(id));
                self.panel.tip(
                    self.window,
                    id,
                    self.ctl(id),
                    &text.to_string_lossy(),
                    false,
                );
            }
            invalidate(self.ctl(id));
        }
        if id == LIST {
            let mut probe = LVHITTESTINFO {
                pt: POINT { x, y },
                ..Default::default()
            };
            let pos = send(
                self.list(),
                LVM_SUBITEMHITTEST,
                0,
                (&raw mut probe) as isize,
            );
            let row = (pos >= 0).then_some(pos as usize);
            if row != self.panel.hot_row {
                self.panel.hot_row = row;
                self.panel.hover_key = row
                    .and_then(|i| self.result.rows.get(i))
                    .filter(|_| self.view.mode.individual())
                    .map(|r| r.key);
                invalidate(self.ctl(LENS));
                invalidate(self.ctl(MAP_AREA));
                invalidate(self.list());
            }
        } else if matches!(id, LENS | CRUMB | MAP_AREA) {
            if let Some((_, _, s)) = self
                .panel
                .spots
                .iter()
                .find(|(k, r, _)| *k == id && hit(*r, x, y))
                .copied()
            {
                self.set_spot(id, s, false)
            } else if !self.panel.keyboard {
                self.panel.cursor = None;
                self.panel.hover_key = None;
            }
        }
    }
    pub fn step_panel(&mut self, id: usize, delta: i32) {
        let v: Vec<_> = self
            .panel
            .spots
            .iter()
            .filter(|(k, _, _)| *k == id)
            .map(|(_, _, s)| *s)
            .collect();
        if v.is_empty() {
            return;
        }
        let pos = v
            .iter()
            .position(|&s| self.panel.selected(id, s))
            .map_or(0, |p| {
                (p as i32 + delta).rem_euclid(v.len() as i32) as usize
            });
        self.set_spot(id, v[pos], true);
    }
    pub fn activate_panel(&mut self, id: usize) {
        let Some((current, spot)) = self.panel.cursor else {
            if id == CRUMB {
                self.act(PATH_LIST)
            } else {
                self.step_panel(id, 1)
            }
            return;
        };
        if current != id {
            return;
        }
        match spot {
            Spot::Edit => self.act(PATH_EDIT),
            Spot::Older => self.act(PATH_LIST),
            Spot::Dir(node) => {
                if node == self.view.focus {
                    self.act(if id == CRUMB { PATH_EDIT } else { DETAILS });
                } else {
                    self.go(
                        node,
                        if self.view.mode == Mode::Map {
                            Mode::Map
                        } else {
                            Mode::Tree
                        },
                    )
                }
            }
            Spot::Slice(level, j) => {
                if let Some(l) = self.result.lens.get(level)
                    && let Some(s) = l.segments.get(j)
                {
                    self.enter_segment(l.dir, s.target.clone(), false)
                }
            }
            Spot::Tile(j) => {
                if let Some(t) = self.result.tiles.get(j) {
                    self.enter_segment(self.view.focus, t.segment.target.clone(), true)
                }
            }
        }
    }
    fn select_tile(&mut self, id: u32) -> bool {
        if self.panel.selected == Some(id) {
            return false;
        }
        let Some(row) = self.result.rows.iter().position(|r| r.key == id) else {
            return false;
        };
        self.clear();
        self.select(row, true);
        send(self.list(), LVM_ENSUREVISIBLE, row, 0);
        self.update_panels();
        true
    }
    fn enter_segment(&mut self, dir: u32, target: Target, map: bool) {
        match target {
            Target::Item(id) => {
                if map && self.select_tile(id) {
                    if let Some((_, spot)) = self.panel.cursor {
                        caption(self.ctl(STATUS), &self.describe_spot(spot));
                    }
                } else if self
                    .index
                    .as_ref()
                    .is_some_and(|i| i.node(id).is_dir() && !i.node(id).skipped())
                {
                    self.go(id, if map { Mode::Map } else { Mode::Tree })
                } else {
                    self.file_info(id)
                }
            }
            Target::Direct => self.go(dir, Mode::Direct),
            Target::More(ids) => self.go(dir, Mode::More(ids)),
            Target::Streams => self.file_info(dir),
        }
    }
}
fn seg_id(seg: &Segment) -> Option<u32> {
    if let Target::Item(id) = seg.target {
        Some(id)
    } else {
        None
    }
}
