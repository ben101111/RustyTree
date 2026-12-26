use super::*;
use Column::*;

impl App {
    pub fn draw_control(&mut self, info: &DRAWITEMSTRUCT) {
        let id = info.CtlID as usize;
        let dc = Paint(info.hDC);
        let r = info.rcItem;
        let c = self.skin.c;
        let hovered = self.panel.hover == id;
        let down = info.itemState & ODS_SELECTED != 0;
        let active = matches!(
            (id, &self.view.mode),
            (TREE, Mode::Tree)
                | (LARGEST, Mode::Largest)
                | (TYPES, Mode::Types)
                | (AGE, Mode::Age)
                | (MAP, Mode::Map)
        ) || self.view.mode == Mode::Changes
            && ((id == TODAY && self.view.today) || (id == UPDATES && !self.view.today));
        let primary = matches!(id, GO | SEARCH);
        let disabled = info.itemState & ODS_DISABLED != 0;
        let base = if primary {
            c.primary
        } else if down {
            c.selected
        } else if hovered && !disabled {
            c.hot
        } else if matches!(id, STATUS | ISSUES | CAPTION) {
            c.band
        } else {
            c.paper
        };
        dc.fill(r, base);
        match id {
            LENS => self.draw_lens(&dc, r),
            MAP_AREA => self.draw_map(&dc, r),
            CRUMB => self.draw_path(&dc, r),
            _ => {
                let mut label = value(info.hwndItem).to_string_lossy().to_string();
                let mut icon = glyph(id);
                let mut ink = if primary {
                    c.on_primary
                } else if down {
                    c.on_selected
                } else if active {
                    c.accent
                } else if disabled {
                    c.muted
                } else {
                    c.ink
                };
                if id == ISSUES && self.index.as_ref().is_some_and(|i| !i.problems.is_empty()) {
                    ink = c.signal
                }
                if matches!(id, STATUS | CAPTION | ISSUES) {
                    dc.fill(box_at(0, 0, r.right, 1), c.line);
                    if id == STATUS && self.scanning && !self.paused && !self.task.cancelled() {
                        let span = r.right.max(1);
                        let offset = (self.start.elapsed().as_millis() as u64 % 2300 * span as u64
                            / 2300) as i32;
                        dc.fill(box_at(offset, 0, span / 6, self.px(2)), c.primary);
                    }
                    if id == STATUS || id == CAPTION {
                        if !self.error.is_empty() && id == STATUS {
                            ink = c.signal;
                        }
                        // Compact only the painted copy. The native control
                        // and the tooltip always carry the full status text.
                        let available = r.right - self.px(24);
                        let font = &self.skin.regular;
                        if id == STATUS
                            && self.error.is_empty()
                            && dc.width(&label, font) > available
                        {
                            if label.starts_with(word::offline()) {
                                label = label.replacen(word::offline(), word::offline_short(), 1);
                            }
                            label = label.replace("    ", "  ");
                            if label.ends_with(" s")
                                && dc.width(&label, font) > available
                                && let Some((before, _)) = label.rsplit_once("  ")
                            {
                                label.truncate(before.len());
                            }
                        }
                        dc.text(
                            inset(r, self.px(12), 0),
                            &label,
                            &self.skin.regular,
                            ink,
                            DT_END_ELLIPSIS,
                        );
                        if info.itemState & ODS_FOCUS != 0 {
                            dc.frame(inset(r, 1, 1), c.accent);
                        }
                        return;
                    }
                }
                let font = if active || primary {
                    &self.skin.strong
                } else {
                    &self.skin.regular
                };
                let narrow = r.right < self.px(54);
                if id == TODAY && r.right < self.px(121) {
                    label = word::today_short().into();
                }
                if id == UPDATES && r.right < self.px(140) {
                    label = word::growth_short().into();
                }
                if narrow {
                    label.clear();
                }
                if !narrow && !icon.is_empty() && dc.width(&label, font) + self.px(26) > r.right {
                    icon = "";
                }
                let text_width = dc.width(&label, font);
                let icon_width = if icon.is_empty() { 0 } else { self.px(17) };
                let gap = if label.is_empty() || icon.is_empty() {
                    0
                } else {
                    self.px(7)
                };
                let start = ((r.right - text_width - icon_width - gap) / 2).max(0);
                if !icon.is_empty() {
                    let icon_x = if id == METRIC {
                        r.right - start - icon_width
                    } else {
                        start
                    };
                    dc.text(
                        box_at(icon_x, 0, icon_width, r.bottom),
                        icon,
                        &self.skin.icon,
                        if active || primary || down {
                            ink
                        } else {
                            c.muted
                        },
                        DT_CENTER,
                    );
                }
                if !label.is_empty() {
                    let txt = if id == METRIC {
                        start
                    } else {
                        start + icon_width + gap
                    };
                    dc.text(
                        box_at(txt, 0, (r.right - txt).max(1), r.bottom),
                        &label,
                        font,
                        ink,
                        DT_END_ELLIPSIS,
                    );
                }
                if matches!(id, METRIC | BROWSE | RESET) || c.hc {
                    dc.frame(r, c.line);
                }
                if active {
                    dc.fill(
                        box_at(3, r.bottom - self.px(2), r.right - 6, self.px(2)),
                        c.accent,
                    );
                }
            }
        }
        if info.itemState & ODS_FOCUS != 0 {
            dc.frame(
                inset(r, 1, 1),
                if primary { c.on_primary } else { c.accent },
            );
        }
    }

    pub fn header_draw(&self, n: &NMCUSTOMDRAW) -> isize {
        let d = Paint(n.hdc);
        let colors = self.skin.c;
        match n.dwDrawStage {
            CDDS_PREPAINT => {
                d.fill(n.rc, colors.band);
                (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize
            }
            CDDS_POSTPAINT => {
                let end = self
                    .columns
                    .iter()
                    .enumerate()
                    .map(|(i, _)| send(self.list(), LVM_GETCOLUMNWIDTH, i, 0) as i32)
                    .sum::<i32>();
                d.fill(
                    RECT {
                        left: end,
                        ..rect(n.hdr.hwndFrom)
                    },
                    colors.band,
                );
                0
            }
            CDDS_ITEMPREPAINT => {
                let Some(&(col, _)) = self.columns.get(n.dwItemSpec) else {
                    return 0;
                };
                let text = self.header_title(col);
                let active = col == self.view.sort && !self.home && !self.scanning;
                let r = n.rc;
                d.fill(
                    r,
                    if n.uItemState & CDIS_HOT != 0 {
                        colors.hot
                    } else {
                        colors.band
                    },
                );
                d.fill(
                    box_at(r.right - 1, r.top + 4, 1, r.bottom - r.top - 8),
                    colors.line,
                );
                d.fill(
                    box_at(r.left, r.bottom - 1, r.right - r.left, 1),
                    colors.line,
                );
                d.text(
                    inset(r, self.px(9), 0),
                    &text,
                    &self.skin.strong,
                    if active { colors.accent } else { colors.muted },
                    DT_END_ELLIPSIS | align(col),
                );
                CDRF_SKIPDEFAULT as isize
            }
            _ => 0,
        }
    }

    pub fn row_draw(&self, n: &NMCUSTOMDRAW) -> isize {
        if n.dwDrawStage == CDDS_PREPAINT {
            return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize;
        }
        let d = Paint(n.hdc);
        let c = self.skin.c;
        if n.dwDrawStage == CDDS_POSTPAINT {
            let area = rect(self.list());
            let mut last = RECT::default();
            let top = if self.count() == 0 {
                rect(send(self.list(), LVM_GETHEADER, 0, 0) as HWND).bottom
            } else if send(
                self.list(),
                LVM_GETITEMRECT,
                self.count() - 1,
                (&raw mut last) as isize,
            ) != 0
            {
                last.bottom
            } else {
                area.bottom
            };
            if top >= 0 && top < area.bottom {
                d.fill(RECT { top, ..area }, c.paper);
            }
        }
        if n.dwDrawStage == CDDS_POSTPAINT && self.count() == 0 {
            let mut r = rect(self.list());
            r.top += self.px(29);
            let text = if self.home {
                word::find_drives()
            } else if self.scanning {
                word::read_metadata()
            } else if self.view.mode == Mode::Search {
                word::no_results()
            } else if self.view.mode == Mode::Problems {
                word::no_issues()
            } else if self.view.mode == Mode::Changes {
                word::unchanged()
            } else if let Some(label) = self.busy {
                label()
            } else if self
                .index
                .as_ref()
                .is_some_and(|i| i.node(self.view.focus).incomplete())
            {
                word::partial_folder()
            } else {
                word::empty_view()
            };
            d.text(
                r,
                text,
                &self.skin.regular,
                c.muted,
                DT_CENTER | DT_END_ELLIPSIS,
            );
            return 0;
        }
        let row = n.dwItemSpec;
        if n.dwDrawStage != CDDS_ITEMPREPAINT || row >= self.count() {
            return 0;
        }
        let state = send(
            self.list(),
            LVM_GETITEMSTATE,
            row,
            (LVIS_SELECTED | LVIS_FOCUSED) as isize,
        ) as u32;
        let selected = state & LVIS_SELECTED != 0;
        let focused = state & LVIS_FOCUSED != 0 && ask_focus() == self.list();
        let data = self
            .result
            .rows
            .get(row)
            .filter(|_| !self.home && !self.scanning && self.view.mode.individual());
        let index = self.index.as_deref();
        let node = if self.view.mode == Mode::Changes && !self.scanning && !self.home {
            let ch = &self.result.changes[self.result.rows[row].key as usize];
            if let Some(id) = ch.now {
                index.map(|i| i.node(id))
            } else {
                ch.before
                    .zip(self.comparison.as_ref())
                    .map(|(id, i)| i.node(id))
            }
        } else {
            data.and_then(|r| index.map(|i| i.node(r.key)))
        };
        let hot = self.panel.hot_row == Some(row)
            || data.is_some_and(|r| self.panel.hover_key == Some(r.key));
        let ink = if selected { c.on_selected } else { c.ink };
        let base = if selected {
            c.selected
        } else if hot {
            c.hot
        } else {
            c.paper
        };
        let r = n.rc;
        let height = r.bottom - r.top;
        d.fill(r, base);
        if selected {
            d.fill(
                box_at(r.left, r.top, self.px(3), height),
                if c.hc { ink } else { c.accent },
            );
        }
        let mut x = r.left;
        for (pos, &(col, _)) in self.columns.iter().enumerate() {
            let width = send(self.list(), LVM_GETCOLUMNWIDTH, pos, 0) as i32;
            let mut cell = inset(box_at(x, r.top, width, height), self.px(9), 0);
            x += width;
            if cell.right <= cell.left {
                continue;
            }
            let mut text = self.cell(row, col);
            let mut fg = ink;
            let mut f = &self.skin.regular;
            if col == Name {
                let mut dir = false;
                let symbol = if self.home {
                    "\u{eda2}"
                } else if self.view.mode.grouped() {
                    "\u{e8fd}"
                } else if self.view.mode == Mode::Problems {
                    "\u{e946}"
                } else {
                    dir = node.is_some_and(|n| n.is_dir())
                        || (self.scanning && self.progress.rows.get(row).is_some_and(|p| p.dir));
                    if let Some(data) = data
                        && self.view.mode == Mode::Tree
                    {
                        cell.left += self.branch_indent(data.depth, width);
                        if node.is_some_and(|n| n.first != NONE) {
                            d.text(
                                box_at(cell.left - 2, r.top, self.px(13), height),
                                if self.view.expanded.contains(&data.key) {
                                    "⌄"
                                } else {
                                    "›"
                                },
                                &self.skin.strong,
                                ink,
                                DT_CENTER,
                            );
                        }
                        cell.left += self.px(15);
                    }
                    if dir {
                        "\u{e8b7}"
                    } else if node.is_some_and(|n| n.links > 1) {
                        "\u{e71b}"
                    } else {
                        "\u{e8a5}"
                    }
                };
                if cell.right - cell.left > self.px(45) {
                    d.text(
                        box_at(cell.left, r.top, self.px(18), height),
                        symbol,
                        &self.skin.icon,
                        if selected {
                            ink
                        } else if dir || self.home {
                            c.accent
                        } else {
                            c.muted
                        },
                        DT_CENTER,
                    );
                    cell.left += self.px(25);
                }
                if dir || self.home {
                    f = &self.skin.strong;
                }
            } else if matches!(col, Share | Fill) {
                let ratio = if self.home {
                    self.disks[row]
                        .info
                        .as_ref()
                        .map(|v| (v.total.saturating_sub(v.free), v.total))
                } else if self.scanning {
                    let p = &self.progress.rows[row];
                    (!self.progress.overflow && (p.pending == 0 || p.files > 0))
                        .then_some((p.logical, self.progress.logical))
                } else if self.view.mode.grouped() {
                    Some((
                        self.result.groups[self.result.rows[row].key as usize].bytes,
                        self.result.total,
                    ))
                } else {
                    node.zip(index)
                        .filter(|(n, i)| {
                            n.known(self.view.metric) && i.node(n.parent).known(self.view.metric)
                        })
                        .map(|(n, i)| {
                            (
                                n.value(self.view.metric),
                                i.node(n.parent).value(self.view.metric),
                            )
                        })
                };
                if let Some((num, den)) = ratio
                    && den != 0
                {
                    let w = cell.right - cell.left - self.px(64);
                    let bar = box_at(cell.left, r.top + (height - self.px(7)) / 2, w, self.px(7));
                    d.fill(bar, if selected { c.paper } else { c.line });
                    let fill = ((num as u128 * w.max(0) as u128 + den as u128 / 2) / den as u128)
                        .min(w.max(0) as u128) as i32;
                    d.fill(
                        RECT {
                            right: bar.left + fill,
                            ..bar
                        },
                        if c.hc && selected { ink } else { c.primary },
                    );
                }
            } else if col == Value {
                f = &self.skin.strong
            } else if !selected && matches!(col, Modified | Path | System) {
                fg = c.muted
            }
            if matches!(col, Name | Path) && cell.right > cell.left {
                if col == Name
                    && let Some(n) = node
                    && let Some(row) = data
                    && (n.links > 1 || n.owner != row.key)
                    && d.width(&text, f) > cell.right - cell.left
                    && let Some(i) = index
                {
                    // The chain glyph already identifies the link. Retain the
                    // distinguishing filename suffix and the actual length.
                    text = i.title(row.key);
                    if n.owner != row.key && self.view.metric == Metric::Unique {
                        let suffix = format!(" · {}", bytes(n.logical, self.exact));
                        let available = cell.right - cell.left - d.width(&suffix, f);
                        if available >= self.px(36) {
                            text = format!("{}{suffix}", d.elide(&text, f, available));
                        }
                    }
                }
                text = d.elide(&text, f, cell.right - cell.left);
            }
            d.text(cell, &text, f, fg, DT_END_ELLIPSIS | align(col));
        }
        if focused {
            d.frame(inset(r, 1, 0), if c.hc { ink } else { c.accent });
        }
        CDRF_SKIPDEFAULT as isize
    }
}
fn align(col: Column) -> u32 {
    if matches!(col, Name | Path | System | Cause | Change | Type) {
        DT_LEFT
    } else {
        DT_RIGHT
    }
}
