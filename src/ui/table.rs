use super::*;
use Column::*;

impl App {
    pub fn layout(&mut self) {
        let area = rect(self.window);
        let width = area.right;
        let h = self.px(31);
        let gap = self.px(5);
        let outer = self.px(10);
        let mut x = outer;
        let mut visible = vec![LIST, STATUS];
        let place_row = |id, w: i32, y: i32, x: &mut i32, visible: &mut Vec<usize>| {
            place(self.ctl(id), *x, y, w, h);
            *x += w + self.px(3);
            visible.push(id);
        };
        let narrow = width < self.px(720);
        enable(self.ctl(BACK), !self.back.is_empty());
        enable(self.ctl(FORWARD), !self.forward.is_empty());
        enable(self.ctl(UP), self.view.focus != 0);
        enable(self.ctl(PAUSE), !self.task.cancelled());
        enable(self.ctl(STOP), !self.task.cancelled());
        enable(
            self.ctl(FOLLOW),
            self.index
                .as_ref()
                .is_some_and(|i| i.node(self.view.focus).first != NONE),
        );
        let icon = self.px(32);
        let y = gap;
        let mut right = width - outer;
        let mut end = |id: usize, w: i32| {
            right -= w;
            place(self.ctl(id), right, y, w, h);
            visible.push(id);
            right -= self.px(4);
        };
        end(MENU, icon);
        if self.home {
            end(GO, self.px(if narrow { 103 } else { 126 }));
            end(BROWSE, if narrow { icon } else { self.px(111) });
        } else {
            if !self.scanning {
                end(METRIC, self.px(if narrow { 130 } else { 153 }));
                end(FIND, icon);
            } else {
                end(STOP, self.px(98));
                end(PAUSE, self.px(90));
            }
            if self.index.as_ref().is_none_or(|i| !i.offline) && !self.scanning {
                end(REFRESH, icon);
            }
            if !self.scanning {
                for id in [BACK, FORWARD, UP] {
                    place_row(id, icon, y, &mut x, &mut visible);
                }
            }
        }
        let edit = self.home || self.editing;
        if edit {
            place(
                self.ctl(super::PATH),
                x + self.px(7),
                y + self.px(6),
                right - x - self.px(14),
                self.px(20),
            );
            visible.push(super::PATH);
        } else {
            place(self.ctl(CRUMB), x, y, right - x, h);
            visible.push(CRUMB);
        }
        let mut top = y + h + gap + 1;
        if self.home {
            x = outer;
            place_row(LOAD, self.px(176), top, &mut x, &mut visible);
            let lang_width = self.px(112);
            place(
                self.ctl(LANGUAGE),
                width - outer - lang_width,
                top,
                lang_width,
                h,
            );
            visible.push(LANGUAGE);
            top += h + gap;
        } else if !self.scanning {
            x = outer;
            let mut add = |id, w| place_row(id, self.px(w), top, &mut x, &mut visible);
            add(TREE, 83);
            add(LARGEST, 133);
            let mode = &self.view.mode;
            let explorer = !matches!(
                mode,
                Mode::Tree | Mode::Map | Mode::Types | Mode::Age | Mode::Changes
            ) && self.index.as_ref().is_some_and(|i| !i.offline);
            if *mode == Mode::Changes {
                if width < self.px(605) {
                    add(UPDATES, 96);
                    add(TODAY, 77);
                } else {
                    add(UPDATES, 160);
                    add(TODAY, 143);
                }
            } else if width >= self.px(805) {
                add(TYPES, 106);
                add(AGE, 72);
                add(MAP, 130);
            } else {
                add(TAB_EXTRA, 32);
            }
            let reserve = if *mode == Mode::Map {
                self.px(184)
            } else {
                self.px(110)
            };
            let bar_top = top + h + 1 + if self.finding { h + gap * 2 } else { 0 };
            let lens_fits =
                bar_top + self.px(23) + reserve < area.bottom && !self.result.lens.is_empty();
            let mut edge = width - outer;
            if lens_fits {
                edge -= icon;
                place(self.ctl(LENS_MODE), edge, top, icon, h);
                visible.push(LENS_MODE);
                edge -= gap;
            }
            if *mode != Mode::Changes {
                let id = if explorer { EXPLORE } else { FOLLOW };
                let w = if edge - x >= self.px(179) {
                    self.px(179)
                } else {
                    icon
                };
                if edge - w >= x {
                    place(self.ctl(id), edge - w, top, w, h);
                    visible.push(id);
                }
            }
            top += h + 1;
            if self.finding {
                let extra = self.px(225);
                x = width - extra;
                top += gap;
                place(
                    self.ctl(FILTER),
                    outer + gap,
                    top + self.px(6),
                    x - outer - 3 * gap,
                    self.px(20),
                );
                visible.push(FILTER);
                for (id, w) in [(SEARCH, 72), (RESET, 100), (FILTER_HELP, 30)] {
                    place_row(id, self.px(w), top, &mut x, &mut visible);
                }
                top += h + gap;
            }
            if lens_fits && self.panel.lens != 2 {
                let full = self.px(self.result.lens.len() as i32 * 26 + 12);
                let height = if self.panel.lens == 0 && top + full + reserve < area.bottom {
                    full
                } else {
                    self.px(23)
                };
                place(self.ctl(LENS), 0, top, width, height);
                visible.push(LENS);
                top += height;
            }
            if *mode == Mode::Map {
                let remain = area.bottom - top - h;
                let height = (remain * 46 / 100)
                    .min(remain - self.px(123))
                    .max(self.px(36));
                place(self.ctl(MAP_AREA), 0, top, width, height);
                visible.push(MAP_AREA);
                top += height;
            }
            if let Some(text) = self.context_label()
                && top + self.px(143) < area.bottom
            {
                caption(self.ctl(CAPTION), &text);
                place(self.ctl(CAPTION), 0, top, width, self.px(25));
                visible.push(CAPTION);
                top += self.px(25);
            }
        } else {
            top += self.px(3)
        }
        let status_width = if !self.home && !self.scanning {
            width - self.px(135)
        } else {
            width
        };
        if status_width != width {
            place(
                self.ctl(ISSUES),
                status_width,
                area.bottom - h,
                width - status_width,
                h,
            );
            visible.push(ISSUES);
        }
        for (id, &w) in self.controls.iter().enumerate() {
            if !w.is_null() && !visible.contains(&id) {
                show(w, false)
            }
        }
        place(self.list(), 0, top, width, area.bottom - top - h);
        place(self.ctl(STATUS), 0, area.bottom - h, status_width, h);
        let usable = width - self.px(21);
        let value = if self.exact { 167 } else { 146 };
        let mut cols = if self.home {
            if self.exact {
                vec![(Total, 153), (Free, 153), (System, 102), (Fill, 140)]
            } else if width < self.px(586) {
                vec![(Total, 95), (Free, 91), (System, 97), (Fill, 119)]
            } else if width < self.px(760) {
                vec![(System, 96), (Total, 99), (Free, 98), (Fill, 133)]
            } else {
                vec![(System, 105), (Total, 112), (Free, 110), (Fill, 193)]
            }
        } else if self.view.mode == Mode::Problems {
            // Reserve enough room for both the name and the reason. The
            // complete path stays accessible in the selected issue's details.
            if width < self.px(734) {
                vec![(
                    Cause,
                    ((usable * 96 / self.dpi as i32) - 181).clamp(128, 345),
                )]
            } else {
                vec![(Cause, 345), (Path, 240)]
            }
        } else if self.view.mode == Mode::Changes && narrow {
            vec![
                (Value, if self.exact { 162 } else { 141 }),
                (Delta, if self.exact { 154 } else { 112 }),
                (Change, 119),
            ]
        } else if self.view.mode == Mode::Changes {
            vec![
                (Delta, 134),
                (Value, 144),
                (Change, 145),
                (Before, 120),
                (Path, 215),
            ]
        } else if self.view.mode.grouped() {
            if width < self.px(value + 486) {
                vec![(Value, value), (Files, 92)]
            } else {
                vec![(Value, value), (Share, 177), (Files, 110)]
            }
        } else if !matches!(
            self.view.mode,
            Mode::Tree | Mode::Map | Mode::More(_) | Mode::Direct
        ) {
            vec![(Value, value), (Path, 300), (Modified, 153)]
        } else {
            vec![(Value, value), (Share, 170), (Files, 98), (Modified, 153)]
        };
        if !self.home && !self.scanning && self.view.mode.individual() {
            for &extra in self.extra.iter().rev() {
                if !cols.iter().any(|&(col, _)| col == extra) {
                    cols.insert(1, (extra, if extra == Path { 285 } else { 126 }));
                }
            }
        }
        let mut rest = usable - cols.iter().map(|(_, w)| self.px(*w)).sum::<i32>();
        while rest < self.px(180) && cols.len() > 1 {
            if self.view.mode == Mode::Changes && cols.len() == 2 && rest >= self.px(105) {
                break;
            }
            if cols.len() == 2 && cols[1].0 == Path && usable >= self.px(cols[0].1 + 235) {
                cols[1].1 = (cols[1].1 + (rest - self.px(180)) * 96 / self.dpi as i32).max(125);
                rest = usable - cols.iter().map(|(_, w)| self.px(*w)).sum::<i32>();
                break;
            }
            if let Some((_, w)) = cols.pop() {
                rest += self.px(w);
            }
        }
        if cols.len() == 1 && rest < self.px(140) {
            cols[0].1 = cols[0].1.min(160);
            rest = usable - self.px(cols[0].1);
        }
        let mut columns = vec![(Name, rest.max(40))];
        columns.extend(cols.into_iter().map(|(c, w)| (c, self.px(w))));
        for (col, w) in &mut columns {
            if let Some(user) = self.widths.get(col) {
                *w = self.px(*user);
            }
        }
        if columns != self.columns {
            self.set_columns(columns);
        } else {
            for (i, &(col, _)) in self.columns.iter().enumerate() {
                let mut text = wide(self.header_title(col));
                let column = LVCOLUMNW {
                    mask: LVCF_TEXT,
                    pszText: text.as_mut_ptr(),
                    ..Default::default()
                };
                send(self.list(), LVM_SETCOLUMNW, i, (&raw const column) as isize);
            }
        }
        self.update_panels();
        repaint_background(self.window);
    }
    pub fn title(&self, column: Column) -> &'static str {
        match column {
            Name => {
                if self.home {
                    word::drive()
                } else if self.view.mode == Mode::Types {
                    word::extension()
                } else if self.view.mode == Mode::Age {
                    word::last_change()
                } else {
                    word::name()
                }
            }
            Value if self.scanning => word::live_size(),
            Value => self.view.metric.label(),
            Share => {
                if self.scanning {
                    word::live_share()
                } else if self.view.mode.grouped() {
                    word::file_share()
                } else {
                    word::in_folder()
                }
            }
            Files => word::files(),
            Dirs => word::folders(),
            Modified => word::modified(),
            Path if matches!(
                self.view.mode,
                Mode::Tree
                    | Mode::Map
                    | Mode::Changes
                    | Mode::Problems
                    | Mode::More(_)
                    | Mode::Direct
            ) =>
            {
                word::full_path()
            }
            Path => word::location(),
            Logical => word::logical(),
            Allocated => word::allocated(),
            Unique => word::unique_short(),
            Ads => word::ads(),
            Type => word::file_type(),
            Attr => word::attributes(),
            System => word::file_system(),
            Total => word::capacity(),
            Free => word::free(),
            Fill => word::used(),
            Cause => word::issue(),
            Delta => word::delta(),
            Before => word::previous_value(),
            Change => word::change(),
        }
    }
    pub fn header_title(&self, col: Column) -> String {
        let mut s = self.title(col).to_string();
        if col == self.view.sort && !self.home && !self.scanning {
            s.push_str(if self.view.desc { "  ↓" } else { "  ↑" });
        }
        s
    }
    pub fn set_columns(&mut self, columns: Vec<(Column, i32)>) {
        let w = self.list();
        send(w, WM_SETREDRAW, 0, 0);
        for _ in 0..self.columns.len() {
            send(w, LVM_DELETECOLUMN, 0, 0);
        }
        self.columns = columns;
        for (i, &(col, width)) in self.columns.iter().enumerate() {
            let mut text = wide(self.header_title(col));
            let format = match col {
                Name | Path | System | Cause | Change | Type => LVCFMT_LEFT,
                _ => LVCFMT_RIGHT,
            };
            let column = LVCOLUMNW {
                mask: LVCF_FMT | LVCF_TEXT | LVCF_WIDTH | LVCF_SUBITEM,
                fmt: format,
                cx: width,
                pszText: text.as_mut_ptr(),
                iSubItem: i as i32,
                ..Default::default()
            };
            send(w, LVM_INSERTCOLUMNW, i, (&raw const column) as isize);
        }
        send(w, WM_SETREDRAW, 1, 0);
        invalidate(w);
    }
    pub fn cell(&self, row: usize, col: Column) -> String {
        let size = |n| bytes(n, self.exact);
        if self.home {
            let Some(d) = self.disks.get(row) else {
                return String::new();
            };
            let Some(v) = d.info.as_ref() else {
                return match col {
                    Name => d.root.clone(),
                    System => if d.waiting {
                        word::reading()
                    } else if d.remote {
                        word::on_demand()
                    } else {
                        word::not_ready()
                    }
                    .into(),
                    _ => "—".into(),
                };
            };
            return match col {
                Name => format!(
                    "{}  {}",
                    d.root,
                    if v.label.is_empty() {
                        word::local_disk()
                    } else {
                        &v.label
                    }
                ),
                System => v.fs.clone(),
                Total => size(v.total),
                Free => size(v.free),
                Fill => share(v.total.saturating_sub(v.free), v.total),
                _ => String::new(),
            };
        }
        if self.scanning {
            let Some(p) = self.progress.rows.get(row) else {
                return String::new();
            };
            return match col {
                Name => p.name.clone(),
                Value if p.overflow => "—".into(),
                Value | Files | Share if p.pending > 0 && p.files == 0 => "…".into(),
                Value => format!(
                    "{}{}{}",
                    size(p.logical),
                    if p.partial { " *" } else { "" },
                    if p.pending > 0 { " …" } else { "" }
                ),
                Files => number(p.files as u64),
                Modified => date(p.modified),
                Share if p.overflow || self.progress.overflow => "—".into(),
                Share => share(p.logical, self.progress.logical),
                _ => String::new(),
            };
        }
        let Some(i) = self.index.as_deref() else {
            return String::new();
        };
        let Some(row) = self.result.rows.get(row) else {
            return String::new();
        };
        if self.view.mode.grouped() {
            let g = &self.result.groups[row.key as usize];
            return match col {
                Name => i18n::group_label(&g.title).to_owned(),
                Value => format!("{}{}", size(g.bytes), if g.incomplete { " *" } else { "" }),
                Share => share(g.bytes, self.result.total),
                Files => number(g.count as u64),
                _ => String::new(),
            };
        }
        if self.view.mode == Mode::Problems {
            let p = &i.problems[row.key as usize];
            return match col {
                Name => i.title(p.node),
                Cause => i18n::diagnostic(&p.message).into_owned(),
                Path => i.path(p.node).display().to_string(),
                _ => String::new(),
            };
        }
        if self.view.mode == Mode::Changes {
            let Some(old) = self.comparison.as_deref() else {
                return String::new();
            };
            let ch = &self.result.changes[row.key as usize];
            let (idx, key) = if let Some(id) = ch.now {
                (i, id)
            } else {
                (old, ch.before.unwrap_or(0))
            };
            let amount = |idx: &Index, id: Option<u32>| {
                id.filter(|&k| idx.node(k).known(self.view.metric))
                    .map_or("—".into(), |k| {
                        format!(
                            "{}{}",
                            size(idx.node(k).value(self.view.metric)),
                            if idx.node(k).incomplete() { " *" } else { "" }
                        )
                    })
            };
            return match col {
                Name => idx.title(key),
                Path => idx.path(key).display().to_string(),
                Change => ch.kind.label().into(),
                Before => amount(old, ch.before),
                Value => amount(i, ch.now),
                Delta => ch.delta.map_or("—".into(), |v| {
                    format!(
                        "{}{}",
                        if v < 0 {
                            "−"
                        } else if v > 0 {
                            "+"
                        } else {
                            ""
                        },
                        size(v.unsigned_abs() as u64)
                    )
                }),
                _ => String::new(),
            };
        }
        let id = row.key;
        let n = i.node(id);
        let measure = |metric: Metric| {
            if n.known(metric) {
                let mut s = size(n.value(metric));
                if n.incomplete() {
                    s.push_str(" *")
                }
                s
            } else {
                "—".to_string()
            }
        };
        match col {
            Name => {
                let mut s = i.title(id);
                if n.owner != id || n.links > 1 {
                    s.push_str(word::link_suffix());
                    if n.owner != id && self.view.metric == Metric::Unique {
                        s.push_str(&phrase!(SIZE_SUFFIX, measure(Metric::Logical)));
                    }
                }
                if !i.kind(id).is_empty() {
                    s.push_str("  ·  ");
                    s.push_str(&i18n::diagnostic(i.kind(id)));
                }
                s
            }
            Value => measure(self.view.metric),
            Logical => measure(Metric::Logical),
            Allocated => measure(Metric::Allocated),
            Unique => measure(Metric::Unique),
            Ads => {
                if n.ads_known() {
                    size(n.ads)
                } else {
                    "—".into()
                }
            }
            Files => number(n.files as u64),
            Dirs => number(n.dirs as u64),
            Modified => date(n.modified),
            Path if matches!(
                self.view.mode,
                Mode::Tree | Mode::Map | Mode::More(_) | Mode::Direct
            ) =>
            {
                i.path(id).display().to_string()
            }
            Path => i.path(n.parent).display().to_string(),
            Share => {
                if n.known(self.view.metric) && i.node(n.parent).known(self.view.metric) {
                    share(
                        n.value(self.view.metric),
                        i.node(n.parent).value(self.view.metric),
                    )
                } else {
                    "—".into()
                }
            }
            Attr => format!("0x{:04X}", n.attr),
            Type => {
                if n.is_dir() {
                    word::folders().into()
                } else {
                    query::extension(i, id)
                }
            }
            _ => String::new(),
        }
    }
    pub fn sort(&mut self, col: usize) {
        if self.scanning || self.home {
            return;
        }
        let Some(&(sort, _)) = self.columns.get(col) else {
            return;
        };
        let mut s = self.state();
        s.desc = if s.sort == sort {
            !s.desc
        } else {
            !matches!(sort, Name | Path | Type)
        };
        s.sort = sort;
        self.navigate(s, false);
    }
    pub fn branch_indent(&self, depth: u32, width: i32) -> i32 {
        self.px(16 * depth.min(25) as i32).min((width / 2).max(0))
    }
    fn arrow_hit(&self, row: usize, depth: u32, x: i32) -> bool {
        let mut r = RECT::default();
        if send(self.list(), LVM_GETITEMRECT, row, (&raw mut r) as isize) == 0 {
            return false;
        }
        let width = send(self.list(), LVM_GETCOLUMNWIDTH, 0, 0) as i32;
        let start = r.left + self.branch_indent(depth, width);
        (start + self.px(3)..start + self.px(26)).contains(&x) && x < r.left + width
    }
    pub fn click(&mut self, row: usize, x: i32) {
        if self.home {
            if let Some(d) = self.disks.get(row) {
                caption(self.ctl(super::PATH), &d.root);
            }
        } else if !self.scanning && self.view.mode.grouped() {
            self.open(Some(row));
        } else if !self.scanning
            && self.view.mode == Mode::Tree
            && let Some(r) = self.result.rows.get(row)
            && self.arrow_hit(row, r.depth, x)
        {
            self.toggle(r.key);
        }
    }
}
