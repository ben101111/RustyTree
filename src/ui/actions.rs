use super::*;
impl App {
    pub fn go(&mut self, focus: u32, mode: Mode) {
        if self.scanning || self.home {
            return;
        }
        self.error.clear();
        let sort = if mode == Mode::Changes {
            Column::Delta
        } else if mode == Mode::Problems {
            Column::Path
        } else {
            Column::Value
        };
        let desc = mode != Mode::Problems;
        self.navigate(
            View {
                focus,
                mode,
                metric: self.view.metric,
                sort,
                desc,
                ..Default::default()
            },
            true,
        );
    }
    pub fn reveal(&mut self, id: u32) {
        let Some(index) = self.index.as_deref() else {
            return;
        };
        self.back.push(self.state());
        self.forward.clear();
        self.navigate(
            View {
                focus: index.node(id).parent,
                metric: self.view.metric,
                selected: vec![u64::from(id)],
                ..View::default()
            },
            false,
        );
    }
    pub fn open(&mut self, row: Option<usize>) {
        if self.home {
            let path = if let Some(row) = row
                && let Some(d) = self.disks.get(row)
            {
                PathBuf::from(&d.root)
            } else {
                PathBuf::from(value(self.ctl(PATH)))
            };
            self.begin(path, None);
            return;
        }
        let Some(index) = self.index.as_deref() else {
            return;
        };
        if self.scanning {
            return;
        }
        let Some(&row) = row
            .or_else(|| self.first_selected())
            .and_then(|i| self.result.rows.get(i))
        else {
            return;
        };
        let key = row.key;
        match &self.view.mode {
            Mode::Age | Mode::Types => {
                let g = &self.result.groups[key as usize];
                self.go(
                    self.view.focus,
                    Mode::Members(g.title.clone(), self.view.mode == Mode::Age),
                );
            }
            Mode::Problems => self.issue_info(key),
            Mode::Changes => {
                let ch = self.result.changes[key as usize];
                if let Some(id) = ch.now {
                    self.reveal(id)
                } else if let Some(id) = ch.before
                    && let Some(old) = self.comparison.as_ref()
                {
                    message(
                        self.window,
                        &phrase!(
                            PREVIOUS,
                            old.path(id).display(),
                            ch.kind.label(),
                            if old.node(id).known(self.view.metric) {
                                bytes(old.node(id).value(self.view.metric), true)
                            } else {
                                word::unknown().into()
                            }
                        ),
                    );
                }
            }
            _ => {
                let n = index.node(key);
                if n.skipped() {
                    self.file_info(key)
                } else if n.is_dir() {
                    self.go(
                        key,
                        if self.view.mode == Mode::Map {
                            Mode::Map
                        } else {
                            Mode::Tree
                        },
                    )
                } else if matches!(self.view.mode, Mode::Tree | Mode::Map) {
                    self.file_info(key)
                } else {
                    self.reveal(key)
                }
            }
        }
    }
    pub fn toggle(&mut self, id: u32) {
        if self.index.as_ref().is_none_or(|i| i.node(id).first == NONE) {
            return;
        }
        let mut s = self.state();
        if !s.expanded.remove(&id) {
            s.expanded.insert(id);
        }
        self.navigate(s, false);
    }
    fn find(&mut self) {
        if self.scanning || self.home {
            return;
        }
        self.finding = true;
        self.filter_hint();
        self.layout();
        focus(self.ctl(FILTER));
        send(self.ctl(FILTER), EM_SETSEL, 0, -1);
    }
    fn search(&mut self) {
        let text = value(self.ctl(FILTER)).to_string_lossy().trim().to_string();
        let mode = if self.view.mode == Mode::Problems {
            Mode::Problems
        } else {
            Mode::Search
        };
        if mode == Mode::Search && text.is_empty() {
            self.act(RESET);
            return;
        }
        self.error.clear();
        self.navigate(
            View {
                focus: self.view.focus,
                mode,
                metric: self.view.metric,
                filter: text,
                ..View::default()
            },
            true,
        );
    }
    pub fn act(&mut self, cmd: usize) {
        match cmd {
            BROWSE => self.folder_dialog(),
            GO if !self.index.as_ref().is_some_and(|i| i.offline) || self.home || self.editing => {
                self.begin(PathBuf::from(value(self.ctl(PATH))), None)
            }
            HOME => {
                self.cancel_previous();
                self.picker += 1;
                self.home = true;
                self.index = None;
                self.error.clear();
                self.scanning = false;
                self.comparison = None;
                self.finding = false;
                self.editing = false;
                self.view = View::default();
                self.back.clear();
                self.forward.clear();
                self.panel.reset();
                self.panel.route.clear();
                self.cli = None;
                self.progress = Progress::default();
                self.result = Arc::default();
                self.clear();
                self.set_count();
                let system = format!(
                    "{}\\",
                    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
                );
                caption(self.ctl(PATH), &system);
                if let Some(ix) = self
                    .disks
                    .iter()
                    .position(|d| d.root.eq_ignore_ascii_case(&system))
                {
                    self.select(ix, true);
                }
                self.layout();
                self.status();
                self.refresh_drives();
                focus(self.ctl(PATH));
            }
            STOP if self.scanning => {
                self.task.cancel();
                enable(self.ctl(PAUSE), false);
                enable(self.ctl(STOP), false);
                let c = self.task.clone();
                spawn_localized(move || c.interrupt_io());
                self.status();
            }
            STOP if self.busy.is_some() => {
                self.cancel_previous();
                self.error = i18n::stopped().into();
                self.status();
            }
            STOP if self.writer.is_some() => {
                if let Some(writer) = &self.writer {
                    writer.cancel();
                }
                self.status();
            }
            PAUSE if self.scanning && !self.task.cancelled() => {
                self.paused = !self.paused;
                self.task.pause(self.paused);
                caption(
                    self.ctl(PAUSE),
                    if self.paused {
                        word::resume()
                    } else {
                        word::pause()
                    },
                );
                self.status();
            }
            MENU => self.main_menu(),
            LANGUAGE => self.language_menu(),
            TAB_EXTRA => {
                let items = [
                    (TREE, word::folders()),
                    (LARGEST, word::largest()),
                    (TYPES, word::types()),
                    (AGE, word::age()),
                    (MAP, word::map()),
                    (FOLLOW, word::follow()),
                ];
                popup(self.window, &items, anchor(self.ctl(MENU)), App::act);
            }
            EXACT => {
                self.exact = !self.exact;
                self.layout();
                invalidate(self.list());
                self.status();
            }
            METRIC if !self.scanning => {
                popup(
                    self.window,
                    &[
                        (1, word::logical()),
                        (2, word::allocated()),
                        (3, word::unique()),
                    ],
                    anchor(self.ctl(METRIC)),
                    App::set_metric,
                );
            }
            REFRESH if self.home => self.refresh_drives(),
            REFRESH if !self.home && self.index.as_ref().is_none_or(|i| !i.offline) => {
                let p = self
                    .index
                    .as_ref()
                    .map(|i| i.root.clone())
                    .or_else(|| self.cli.clone());
                if let Some(path) = p {
                    self.begin(path, None)
                }
            }
            SUBSCAN | RECHECK if !self.scanning => {
                if let Some(i) = self.index.as_ref()
                    && !i.offline
                {
                    let mut id = if cmd == SUBSCAN {
                        self.view.focus
                    } else {
                        self.first_key().unwrap_or(self.view.focus)
                    };
                    if !i.node(id).is_dir() || i.node(id).skipped() {
                        id = i.node(id).parent
                    }
                    self.begin(i.path(id), Some(id));
                }
            }
            BACK | FORWARD if !self.scanning => {
                if let Some(target) = if cmd == BACK {
                    self.back.pop()
                } else {
                    self.forward.pop()
                } {
                    let state = self.state();
                    if cmd == BACK {
                        self.forward.push(state)
                    } else {
                        self.back.push(state)
                    }
                    self.error.clear();
                    self.navigate(target, false)
                }
            }
            TREE | LARGEST | UP | TYPES | AGE | MAP | ISSUES | LINKS
                if !self.home && !self.scanning =>
            {
                let Some(i) = self.index.as_ref() else { return };
                let focus = if cmd == UP {
                    i.node(self.view.focus).parent
                } else if cmd == ISSUES {
                    0
                } else {
                    self.view.focus
                };
                let mode = match cmd {
                    LARGEST => Mode::Largest,
                    TYPES => Mode::Types,
                    AGE => Mode::Age,
                    ISSUES => Mode::Problems,
                    MAP => Mode::Map,
                    UP if self.view.mode == Mode::Map => Mode::Map,
                    LINKS => {
                        let Some(id) = self.first_key() else {
                            return;
                        };
                        Mode::Links(i.node(id).owner)
                    }
                    _ => Mode::Tree,
                };
                self.go(focus, mode);
            }
            UPDATES | TODAY if self.view.mode == Mode::Changes => {
                let mut v = self.state();
                v.sort = if cmd == UPDATES {
                    Column::Delta
                } else {
                    Column::Value
                };
                v.desc = true;
                v.today = cmd == TODAY;
                v.top = 0;
                v.selected.clear();
                v.select_all = false;
                self.navigate(v, false);
            }
            FOLLOW if !self.scanning => {
                let Some(i) = self.index.clone() else { return };
                self.cancel_previous();
                let seq = self.seq;
                let out = self.sender.clone();
                let dir = self.view.focus;
                let metric = self.view.metric;
                spawn_localized(move || {
                    out.send(Event::Route(seq, rustytree::lens::follow(&i, dir, metric)))
                });
            }
            PATH_LIST => self.path_menu(),
            PATH_EDIT => {
                self.editing = true;
                if self.index.as_ref().is_some_and(|i| i.offline) {
                    caption(self.ctl(PATH), "");
                }
                self.layout();
                focus(self.ctl(PATH));
                send(self.ctl(PATH), EM_SETSEL, 0, -1);
            }
            CRUMB if self.scanning => self.act(PATH_EDIT),
            LENS | CRUMB | MAP_AREA => self.activate_panel(cmd),
            LENS_MODE => {
                self.panel.lens = (self.panel.lens + 1) % 3;
                self.layout();
            }
            FIND => self.find(),
            SEARCH => self.search(),
            RESET => {
                caption(self.ctl(FILTER), "");
                self.finding = false;
                let keep_issues = self.view.mode == Mode::Problems && !self.view.filter.is_empty();
                self.go(
                    self.view.focus,
                    if keep_issues {
                        Mode::Problems
                    } else {
                        Mode::Tree
                    },
                );
            }
            FILE_INFO => {
                if self.view.mode == Mode::Problems
                    && let Some(row) = self.first_selected()
                {
                    self.issue_info(self.result.rows[row].key);
                } else if let Some(key) = self.first_key() {
                    self.file_info(key)
                }
            }
            SHOW_TREE => {
                if let Some(key) = self.first_key() {
                    self.reveal(key)
                }
            }
            STATUS if !self.error.is_empty() => {
                message(self.window, &i18n::status_error(&self.error))
            }
            STATUS if self.home => self.folder_dialog(),
            STATUS if self.scanning => self.act(PAUSE),
            STATUS | DETAILS | CAPTION => self.details(),
            EXPLORE | PROPS | COPY => self.send_shell(cmd),
            LOAD | SAVE | COMPARE => self.save_or_load(cmd),
            EXPORT if !self.scanning => self.export(),
            SELECT => self.selection_info(),
            HELP => message(self.window, word::help_text()),
            FILTER_HELP => message(self.window, word::filter_text()),
            STYLE => self.style_menu(),
            COLUMNS => self.columns_menu(),
            _ => {}
        }
    }
    pub fn set_metric(&mut self, choice: usize) {
        let mut v = self.state();
        v.metric = match choice {
            1 => Metric::Logical,
            2 => Metric::Allocated,
            _ => Metric::Unique,
        };
        self.metric_choice = Some(v.metric);
        self.navigate(v, false);
    }
    fn step_focus(&mut self, id: usize, reverse: bool) {
        let order = [
            LIST,
            BACK,
            FORWARD,
            UP,
            PATH,
            CRUMB,
            BROWSE,
            GO,
            LOAD,
            LANGUAGE,
            REFRESH,
            PAUSE,
            STOP,
            FIND,
            METRIC,
            MENU,
            TREE,
            LARGEST,
            TYPES,
            AGE,
            MAP,
            TAB_EXTRA,
            UPDATES,
            TODAY,
            EXPLORE,
            FOLLOW,
            LENS_MODE,
            FILTER,
            SEARCH,
            RESET,
            FILTER_HELP,
            LENS,
            MAP_AREA,
            CAPTION,
            STATUS,
            ISSUES,
        ];
        let at = order.iter().position(|&k| k == id).unwrap_or(0);
        for step in 1..=order.len() {
            let j = order[(at + if reverse { order.len() - step } else { step }) % order.len()];
            let target = self.ctl(j);
            if j == BACK && self.back.is_empty()
                || j == FORWARD && self.forward.is_empty()
                || j == UP && self.view.focus == 0
            {
                continue;
            }
            // SAFETY: Tab only between this window's visible enabled controls.
            if unsafe { IsWindowVisible(target) != 0 && IsWindowEnabled(target) != 0 } {
                focus(target);
                invalidate(target);
                if matches!(j, LENS | CRUMB | MAP_AREA) {
                    self.step_panel(j, 1);
                }
                return;
            }
        }
    }
    pub fn key(&mut self, msg: &MSG) -> bool {
        let key = msg.wParam as u16;
        let ctrl = key_down(VK_CONTROL);
        let alt = key_down(VK_MENU);
        let w = msg.hwnd;
        let edit = w == self.ctl(PATH) || w == self.ctl(FILTER);
        // SAFETY: Control ID query on a window belonging to the current thread.
        let id = unsafe { GetDlgCtrlID(w) } as usize;
        let cmd = match key {
            VK_O if ctrl => BROWSE,
            VK_L if ctrl => PATH_EDIT,
            VK_F if ctrl => FIND,
            VK_S if ctrl => SAVE,
            VK_C if ctrl && !edit => COPY,
            VK_E if ctrl => EXPLORE,
            VK_P if ctrl => SELECT,
            VK_LEFT if alt => BACK,
            VK_RIGHT if alt => FORWARD,
            VK_UP if alt => UP,
            VK_F5 if key_down(VK_SHIFT) => RECHECK,
            VK_F5 => REFRESH,
            VK_F10 if key_down(VK_SHIFT) => {
                self.context(POINT { x: -1, y: -1 });
                return true;
            }
            VK_F10 => MENU,
            VK_F6 if !self.home && !self.scanning && !self.result.lens.is_empty() => {
                if self.panel.lens == 2 {
                    self.panel.lens = 0;
                    self.layout();
                }
                let lens = self.ctl(LENS);
                // SAFETY: These are our main window's child controls.
                if unsafe { IsWindowVisible(lens) } != 0 {
                    focus(lens);
                    defer(self.window, move || {
                        // SAFETY: Ensure the updated geometry exists after expanding the bar.
                        unsafe {
                            UpdateWindow(lens);
                        }
                        access(|a| a.step_panel(LENS, 1));
                    });
                } else {
                    self.path_menu();
                }
                return true;
            }
            VK_ESCAPE if self.scanning || self.busy.is_some() || self.writer.is_some() => STOP,
            VK_ESCAPE if self.editing => {
                self.editing = false;
                self.layout();
                focus(self.list());
                return true;
            }
            VK_ESCAPE if self.finding => RESET,
            VK_ESCAPE => {
                focus(self.list());
                self.status();
                return true;
            }
            VK_RETURN if alt => PROPS,
            VK_RETURN if w == self.ctl(PATH) => GO,
            VK_RETURN if w == self.ctl(FILTER) => SEARCH,
            VK_RETURN if w == self.list() => {
                self.open(self.first_selected());
                return true;
            }
            VK_RETURN if (1..MAX_CONTROL).contains(&id) => id,
            VK_TAB => {
                self.step_focus(id, key_down(VK_SHIFT));
                return true;
            }
            VK_A if ctrl && w == self.list() && !self.home => {
                self.select(usize::MAX, false);
                return true;
            }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if matches!(id, LENS | CRUMB | MAP_AREA) => {
                self.step_panel(
                    id,
                    if matches!(key, VK_LEFT | VK_UP) {
                        -1
                    } else {
                        1
                    },
                );
                return true;
            }
            VK_LEFT | VK_RIGHT if w == self.list() && self.view.mode == Mode::Tree => {
                if let Some(id) = self.first_key()
                    && self.view.expanded.contains(&id) == (key == VK_LEFT)
                {
                    self.toggle(id);
                }
                return true;
            }
            _ => return false,
        };
        post(self.window, WM_COMMAND, cmd, 0);
        true
    }
}
