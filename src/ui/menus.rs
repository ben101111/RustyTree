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
            m.push((FILE_INFO, word::entry_details()));
            if self.view.mode != Mode::Tree {
                m.push((SHOW_TREE, word::in_tree()))
            }
            if !index.offline {
                m.push((EXPLORE, word::open_explorer()));
                m.push((PROPS, word::properties()));
            }
            m.push((COPY, word::copy_path()));
            if index.node(id).links > 1 {
                m.push((LINKS, word::aliases()));
            }
            m.extend([(0, ""), (SELECT, word::review())]);
            if !index.offline {
                m.push((RECHECK, word::recheck()));
            }
        }
        if self.view.mode == Mode::Changes
            && self.first_key().is_none()
            && self.first_selected().is_some()
        {
            m.push((COPY, word::copy_path()));
        }
        m.push((EXPORT, word::export()));
        if self.view.mode.individual() {
            m.push((COLUMNS, word::columns()));
        }
        m.push((DETAILS, word::details()));
        popup(self.window, &m, pos, App::act);
    }
    pub fn main_menu(&mut self) {
        let mut m = vec![
            (BROWSE, word::pick_folder()),
            (PATH_EDIT, word::edit_path()),
        ];
        if !self.home {
            m.insert(0, (HOME, word::drives()));
        }
        if !self.scanning {
            m.push((LOAD, word::load()));
            if let Some(i) = self.index.as_ref() {
                if !i.cancelled {
                    if !i.offline {
                        m.push((SAVE, word::save()));
                    }
                    m.push((COMPARE, word::compare()));
                }
                m.extend([
                    (EXPORT, word::export()),
                    (0, ""),
                    (TAB_EXTRA, word::choose_view()),
                    (FIND, word::search()),
                    (ISSUES, word::issues()),
                    (DETAILS, word::details()),
                ]);
                if !i.offline {
                    m.push((SUBSCAN, word::reload_folder()));
                }
                if self.view.mode.individual() {
                    m.push((SELECT, word::review()));
                }
                m.push((0, ""));
                if self.view.mode == Mode::Changes {
                    m.extend([(UPDATES, word::growth()), (TODAY, word::today())]);
                }
                if self.view.mode.individual() {
                    m.push((COLUMNS, word::columns()));
                }
                if !self.result.lens.is_empty() {
                    m.push((LENS_MODE, word::lens_mode()));
                }
                m.push((
                    EXACT,
                    if self.exact {
                        word::iec()
                    } else {
                        word::exact()
                    },
                ));
            }
        }
        m.extend([
            (STYLE, word::style()),
            (LANGUAGE, word::language()),
            (HELP, word::help()),
        ]);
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
        items.extend([(0, ""), (100, word::restore_columns())]);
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
                (1, word::system_theme()),
                (2, word::light()),
                (3, word::dark()),
                (4, word::high_contrast()),
                (0, ""),
                (10, word::system_dpi()),
                (100, i18n::text("100%", "100 %")),
                (125, i18n::text("125%", "125 %")),
                (150, i18n::text("150%", "150 %")),
                (200, i18n::text("200%", "200 %")),
                (0, ""),
                (9, word::reset()),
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
            items.insert(0, (100, word::older()));
        }
        items.extend([(0, ""), (101, word::change_path())]);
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
                word::overflow().into()
            } else {
                exact(v)
            }
        };
        let mut s = phrase!(
            SCAN_DETAILS,
            i.root.display(),
            date(i.started),
            date(i.ended),
            if i.elevated {
                word::admin()
            } else {
                word::user()
            },
            if i.cancelled {
                word::stopped_scan()
            } else if n.incomplete() {
                word::incomplete_scan()
            } else {
                word::finished_scan()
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
            s.push_str(&phrase!(
                VOLUME,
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
                s.push_str(&phrase!(
                    VOLUME_DIFF,
                    if diff >= 0 { "+" } else { "−" },
                    exact(diff.unsigned_abs() as u64)
                ));
            } else if i.root.parent().is_some() {
                s.push_str(word::not_volume());
            } else {
                s.push_str(word::unclear_diff());
            }
        } else {
            s.push_str(word::no_volume());
        }
        s.push_str(word::limits());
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
            word::link_impact()
        } else if n.is_dir() {
            word::dir_impact()
        } else {
            word::file_impact()
        };
        let retry = if i.offline {
            word::offline_retry()
        } else {
            word::retry()
        };
        message(
            self.window,
            &format!(
                "{}\n\n{}\n\n{}\n\n{}",
                i.path(p.node).display(),
                i18n::diagnostic(&p.message),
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
                word::unknown().into()
            }
        };
        let kind = i18n::diagnostic(i.kind(id));
        let mut s = phrase!(
            ENTRY_INFO,
            i.path(id).display(),
            if !kind.is_empty() {
                kind.as_ref()
            } else if n.is_dir() {
                word::folder()
            } else {
                word::file()
            },
            n.attr,
            val(Metric::Logical),
            val(Metric::Allocated),
            val(Metric::Unique),
            if n.ads_known() {
                bytes(n.ads, true)
            } else {
                word::unknown().into()
            },
            if n.ads_known() {
                bytes(i.own_ads(id), true)
            } else {
                word::unknown().into()
            },
            date(n.modified)
        );
        if !n.is_dir() {
            s.push_str(&phrase!(
                LINK_INFO,
                if n.links == 0 {
                    word::unknown().into()
                } else {
                    n.links.to_string()
                },
                n.id().map_or_else(
                    || word::unknown().into(),
                    |x| format!("{:016X} / {:032X}", x.volume, u128::from_le_bytes(x.id))
                )
            ));
            if n.owner != id {
                s.push_str(&phrase!(CHARGED_TO, i.path(n.owner).display()));
            }
        }
        if n.incomplete() {
            s.push_str(word::partial_values());
        }
        if n.has_issue() {
            for p in i.problems.iter().filter(|p| p.node == id).take(4) {
                s.push('\n');
                s.push_str(&i18n::diagnostic(&p.message))
            }
        }
        message(self.window, &s);
    }
    pub fn selection_info(&mut self) {
        let Some(i) = self.index.clone() else { return };
        let ids = self.file_keys();
        if ids.is_empty() {
            message(self.window, word::select_first());
            return;
        }
        self.cancel_previous();
        self.busy = Some(word::estimating);
        self.status();
        let seq = self.seq;
        let output = self.sender.clone();
        spawn_localized(move || {
            let s = i.selection(&ids);
            let b = |x| bytes(x, true);
            let result = if s.overflow {
                word::estimate_overflow().to_string()
            } else {
                phrase!(
                    ESTIMATE,
                    marks(ids.len()),
                    s.nested,
                    b(s.allocated),
                    b(s.duplicates),
                    b(s.retained),
                    b(s.uncertain),
                    b(s.releasable),
                    paths(s.unknown),
                    if s.partial || i.cancelled {
                        word::incomplete_data()
                    } else {
                        word::estimate_only()
                    }
                )
            };
            output.send(Event::Notice(seq, Ok(result)));
        });
    }
}
