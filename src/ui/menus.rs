use super::*;
impl App {
    fn file_key(&self, k: u32) -> Option<u32> {
        match self.view.mode {
            Mode::Problems => self
                .index
                .as_ref()?
                .problems
                .get(k as usize)
                .map(|p| p.node),
            Mode::Changes => self.result.changes.get(k as usize)?.now,
            Mode::Types | Mode::Age => None,
            _ => Some(k),
        }
    }
    pub fn first_key(&self) -> Option<u32> {
        if self.scanning || self.home {
            return None;
        }
        self.file_key(self.result.rows.get(self.first_selected()?)?.key)
    }
    pub fn file_keys(&self) -> Vec<u32> {
        if self.scanning || self.home {
            return vec![];
        }
        self.selected_keys()
            .into_iter()
            .filter_map(|k| self.file_key(k))
            .collect()
    }
    pub fn context(&mut self, mut pos: POINT) {
        if self.scanning {
            return;
        }
        if self.home {
            self.main_menu();
            return;
        }
        if pos.x < 0 || pos.y < 0 {
            // SAFETY: Client point translated relative to the list window.
            unsafe {
                pos = POINT {
                    x: self.px(30),
                    y: self.px(50),
                };
                ClientToScreen(self.list(), &mut pos);
            }
        }
        let Some(index) = self.index.as_ref() else {
            return;
        };
        let mut m = Vec::new();
        if let Some(id) = self.first_key() {
            m.push((FILE_INFO, word::ENTRY_DETAILS));
            if self.view.mode != Mode::Tree {
                m.push((SHOW_TREE, word::IN_TREE))
            }
            if !index.offline {
                m.push((EXPLORE, word::OPEN_EXPLORER));
                m.push((PROPS, word::PROPERTIES));
            }
            m.push((COPY, word::COPY_PATH));
            if index.node(id).links > 1 {
                m.push((LINKS, word::ALIASES));
            }
            m.extend([(0, ""), (SELECT, word::REVIEW)]);
            if !index.offline {
                m.push((RECHECK, word::RECHECK));
            }
        }
        if self.view.mode == Mode::Changes
            && self.first_key().is_none()
            && self.first_selected().is_some()
        {
            m.push((COPY, word::COPY_PATH));
        }
        m.push((EXPORT, word::EXPORT));
        if self.view.mode.individual() {
            m.push((COLUMNS, word::COLUMNS));
        }
        m.push((DETAILS, word::DETAILS));
        popup(self.window, &m, pos, App::act);
    }
    pub fn main_menu(&mut self) {
        let mut m = vec![(BROWSE, word::PICK_FOLDER), (PATH_EDIT, word::EDIT_PATH)];
        if !self.home {
            m.insert(0, (HOME, word::DRIVES));
        }
        if !self.scanning {
            m.push((LOAD, word::LOAD));
            if let Some(i) = self.index.as_ref() {
                if !i.cancelled {
                    if !i.offline {
                        m.push((SAVE, word::SAVE));
                    }
                    m.push((COMPARE, word::COMPARE));
                }
                m.extend([
                    (EXPORT, word::EXPORT),
                    (0, ""),
                    (TAB_EXTRA, word::CHOOSE_VIEW),
                    (FIND, word::SEARCH),
                    (ISSUES, word::ISSUES),
                    (DETAILS, word::DETAILS),
                ]);
                if !i.offline {
                    m.push((SUBSCAN, word::RELOAD_FOLDER));
                }
                if self.view.mode.individual() {
                    m.push((SELECT, word::REVIEW));
                }
                m.push((0, ""));
                if self.view.mode == Mode::Changes {
                    m.extend([(UPDATES, word::GROWTH), (TODAY, word::TODAY)]);
                }
                if self.view.mode.individual() {
                    m.push((COLUMNS, word::COLUMNS));
                }
                if !self.result.lens.is_empty() {
                    m.push((LENS_MODE, word::LENS_MODE));
                }
                m.push((EXACT, if self.exact { word::IEC } else { word::EXACT }));
            }
        }
        m.extend([(STYLE, word::STYLE), (HELP, word::HELP)]);
        popup(self.window, &m, anchor(self.ctl(MENU)), App::act);
    }
    pub fn columns_menu(&mut self) {
        use Column::*;
        let mut cols = vec![Logical, Allocated, Unique, Ads, Dirs, Attr, Type];
        // The location column is integral to ranking, groups' members,
        // search and hardlink results. Offer only genuinely optional columns.
        if matches!(
            self.view.mode,
            Mode::Tree | Mode::Map | Mode::More(_) | Mode::Direct
        ) {
            cols.push(Path);
        }
        let labels: Vec<_> = cols
            .iter()
            .map(|&c| {
                format!(
                    "{} {}",
                    if self.extra.contains(&c) { "✓" } else { "  " },
                    self.title(c)
                )
            })
            .collect();
        let mut items: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(i, s)| (i + 1, s.as_str()))
            .collect();
        items.extend([(0, ""), (100, word::RESTORE_COLUMNS)]);
        popup(self.window, &items, anchor(self.ctl(MENU)), move |a, k| {
            if k == 100 {
                a.extra.clear();
                a.widths.clear();
            } else {
                let col = cols[k - 1];
                if a.extra.contains(&col) {
                    a.extra.retain(|&c| c != col)
                } else {
                    a.extra.insert(0, col);
                }
            }
            a.layout();
        });
    }
    pub fn style_menu(&mut self) {
        popup(
            self.window,
            &[
                (1, word::SYSTEM_THEME),
                (2, word::LIGHT),
                (3, word::DARK),
                (4, word::HIGH_CONTRAST),
                (0, ""),
                (10, word::SYSTEM_DPI),
                (100, "100 %"),
                (125, "125 %"),
                (150, "150 %"),
                (200, "200 %"),
                (0, ""),
                (9, word::RESET),
            ],
            anchor(self.ctl(MENU)),
            App::apply_style,
        );
    }
    pub fn apply_style(&mut self, p: usize) {
        match p {
            1..=4 => self.restyle(
                [Theme::Auto, Theme::Light, Theme::Dark, Theme::Contrast][p - 1],
                self.zoom,
            ),
            9 => {
                self.extra.clear();
                self.widths.clear();
                self.panel.lens = 0;
                self.exact = false;
                self.metric_choice = None;
                self.restyle(Theme::Auto, 0)
            }
            10 => self.restyle(self.theme, 0),
            100 | 125 | 150 | 200 => self.restyle(self.theme, p as u32),
            _ => {}
        }
    }
    pub fn path_menu(&mut self) {
        self.path_page(usize::MAX);
    }
    fn path_page(&mut self, limit: usize) {
        let Some(i) = self.index.as_ref() else { return };
        let ids = i.ancestors(self.view.focus);
        let end = ids.len().min(limit);
        let start = end.saturating_sub(18);
        let labels: Vec<_> = ids[start..end]
            .iter()
            .map(|&k| {
                if k == 0 {
                    i.root.display().to_string()
                } else {
                    i.title(k)
                }
                .replace('&', "&&")
            })
            .collect();
        let mut items: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(n, s)| (n + 1, s.as_str()))
            .collect();
        if start > 0 {
            items.insert(0, (100, word::OLDER));
        }
        items.extend([(0, ""), (101, word::CHANGE_PATH)]);
        let seq = self.seq;
        popup(
            self.window,
            &items,
            anchor(self.ctl(CRUMB)),
            move |a, id| {
                if a.seq != seq {
                    return;
                }
                match id {
                    100 => a.path_page(start),
                    101 => a.act(PATH_EDIT),
                    _ => a.go(ids[start + id - 1], Mode::Tree),
                }
            },
        );
    }
    pub fn details(&self) {
        let Some(i) = self.index.as_ref() else { return };
        let n = i.node(0);
        let exact = |v| bytes(v, true);
        let total = |v| {
            if n.overflowed() {
                word::OVERFLOW.into()
            } else {
                exact(v)
            }
        };
        let mut s = format!(
            template!(SCAN_DETAILS),
            i.root.display(),
            date(i.started),
            date(i.ended),
            if i.elevated { word::ADMIN } else { word::USER },
            if i.cancelled {
                word::STOPPED_SCAN
            } else if n.incomplete() {
                word::INCOMPLETE_SCAN
            } else {
                word::FINISHED_SCAN
            },
            number(n.files as u64),
            number(i.identities as u64),
            number(n.dirs as u64),
            number(i.unidentified as u64),
            total(n.logical),
            total(n.allocated),
            total(n.ads),
            total(n.unique)
        );
        if let Some(v) = i.volume.as_ref() {
            let used = v.total.saturating_sub(v.free);
            s.push_str(&format!(
                template!(VOLUME),
                v.root,
                v.label,
                v.fs,
                exact(v.total),
                exact(used),
                exact(v.free),
                exact(v.available)
            ));
            if i.root.parent().is_none() && n.known(Metric::Unique) {
                let diff = used as i128 - n.unique as i128;
                s.push_str(&format!(
                    template!(VOLUME_DIFF),
                    if diff >= 0 { "+" } else { "−" },
                    exact(diff.unsigned_abs() as u64)
                ));
            } else if i.root.parent().is_some() {
                s.push_str(word::NOT_VOLUME);
            } else {
                s.push_str(word::UNCLEAR_DIFF);
            }
        } else {
            s.push_str(word::NO_VOLUME);
        }
        s.push_str(word::LIMITS);
        message(self.window, &s);
    }
    pub fn issue_info(&self, key: u32) {
        let Some(i) = self.index.as_deref() else {
            return;
        };
        let Some(p) = i.problems.get(key as usize) else {
            return;
        };
        let n = i.node(p.node);
        let effect = if n.skipped() {
            word::LINK_IMPACT
        } else if n.is_dir() {
            word::DIR_IMPACT
        } else {
            word::FILE_IMPACT
        };
        let retry = if i.offline {
            word::OFFLINE_RETRY
        } else {
            word::RETRY
        };
        message(
            self.window,
            &format!(
                "{}\n\n{}\n\n{}\n\n{}",
                i.path(p.node).display(),
                p.message,
                effect,
                retry
            ),
        );
    }
    pub fn file_info(&self, id: u32) {
        let Some(i) = self.index.as_ref() else { return };
        let n = i.node(id);
        let val = |m| {
            if n.known(m) {
                bytes(n.value(m), true)
            } else {
                word::UNKNOWN.into()
            }
        };
        let mut s = format!(
            template!(ENTRY_INFO),
            i.path(id).display(),
            if !i.kind(id).is_empty() {
                i.kind(id)
            } else if n.is_dir() {
                word::FOLDERS
            } else {
                word::FILE
            },
            n.attr,
            val(Metric::Logical),
            val(Metric::Allocated),
            val(Metric::Unique),
            if n.ads_known() {
                bytes(n.ads, true)
            } else {
                word::UNKNOWN.into()
            },
            if n.ads_known() {
                bytes(i.own_ads(id), true)
            } else {
                word::UNKNOWN.into()
            },
            date(n.modified)
        );
        if !n.is_dir() {
            s.push_str(&format!(
                template!(LINK_INFO),
                if n.links == 0 {
                    word::UNKNOWN.into()
                } else {
                    n.links.to_string()
                },
                n.id().map_or_else(
                    || word::UNKNOWN.into(),
                    |x| format!("{:016X} / {:032X}", x.volume, u128::from_le_bytes(x.id))
                )
            ));
            if n.owner != id {
                s.push_str(&format!(template!(CHARGED_TO), i.path(n.owner).display()));
            }
        }
        if n.incomplete() {
            s.push_str(word::PARTIAL_VALUES);
        }
        if n.has_issue() {
            for p in i.problems.iter().filter(|p| p.node == id).take(4) {
                s.push('\n');
                s.push_str(&p.message)
            }
        }
        message(self.window, &s);
    }
    pub fn selection_info(&mut self) {
        let Some(i) = self.index.clone() else { return };
        let ids = self.file_keys();
        if ids.is_empty() {
            message(self.window, word::SELECT_FIRST);
            return;
        }
        self.cancel_previous();
        self.busy = word::ESTIMATING.into();
        self.status();
        let seq = self.seq;
        let output = self.sender.clone();
        thread::spawn(move || {
            let s = i.selection(&ids);
            let b = |x| bytes(x, true);
            let result = if s.overflow {
                word::ESTIMATE_OVERFLOW.to_string()
            } else {
                format!(
                    template!(ESTIMATE),
                    marks(ids.len()),
                    s.nested,
                    b(s.allocated),
                    b(s.duplicates),
                    b(s.retained),
                    b(s.uncertain),
                    b(s.releasable),
                    paths(s.unknown),
                    if s.partial || i.cancelled {
                        word::INCOMPLETE_DATA
                    } else {
                        word::ESTIMATE_ONLY
                    }
                )
            };
            output.send(Event::Notice(seq, Ok(result)));
        });
    }
}
