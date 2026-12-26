use super::*;

pub struct Disk {
    pub root: String,
    pub remote: bool,
    pub info: Option<fs::Volume>,
    pub waiting: bool,
}

pub enum Event {
    Drives(Vec<fs::Drive>),
    Volume(String, Option<fs::Volume>),
    Update(u64, Progress),
    Done(u64, Result<Index, String>),
    Rows(u64, Result<ResultSet, String>, View),
    Compared(u64, Result<(Arc<Index>, ResultSet), String>, View),
    Notice(u64, Result<String, String>),
    Written(Result<String, String>),
    Copy(u64, u32, Result<Vec<u16>, String>),
    Document(u64, transfer::Document, Result<Option<PathBuf>, String>),
    Route(u64, Vec<u32>),
    Picked(u64, Option<PathBuf>),
}

#[derive(Clone)]
pub struct Sender {
    pub tx: mpsc::SyncSender<Event>,
    pub hwnd: usize,
}
impl Sender {
    pub fn send(&self, event: Event) {
        if self.tx.send(event).is_ok() {
            post(self.hwnd as HWND, READY, 0, 0);
        }
    }
}

pub struct App {
    pub window: HWND,
    pub save_language: bool,
    pub controls: [HWND; MAX_CONTROL],
    pub dpi: u32,
    pub skin: Skin,
    pub theme: Theme,
    pub zoom: u32,
    pub panel: panel::Panels,
    pub comparison: Option<Arc<Index>>,
    pub editing: bool,
    pub finding: bool,
    pub busy: Option<fn() -> &'static str>,
    pub extra: Vec<Column>,
    pub widths: std::collections::HashMap<Column, i32>,
    pub refresh_path: Option<PathBuf>,
    pub cli: Option<PathBuf>,
    pub compact: Option<(i32, i32)>,
    pub disks: Vec<Disk>,
    pub home: bool,
    pub scanning: bool,
    pub paused: bool,
    pub start: Instant,
    pub last_refresh: Option<std::time::Duration>,
    pub progress: Progress,
    pub index: Option<Arc<Index>>,
    pub result: Arc<ResultSet>,
    pub view: View,
    pub back: Vec<View>,
    pub forward: Vec<View>,
    pub task: Arc<Control>,
    pub writer: Option<Arc<Control>>,
    pub closing: bool,
    pub seq: u64,
    // Completing a scan advances seq to project its first view. A folder
    // chooser already open at that point still represents the user's intent.
    pub picker: u64,
    pub sender: Sender,
    pub rx: mpsc::Receiver<Event>,
    pub columns: Vec<(Column, i32)>,
    pub error: String,
    pub exact: bool,
    pub metric_choice: Option<Metric>,
}
impl App {
    pub fn new(window: HWND) -> Self {
        // SAFETY: This top-level window has just been created on the UI thread.
        let dpi = unsafe { GetDpiForWindow(window) }.max(96);
        let mut controls = [null_mut(); MAX_CONTROL];
        for (id, label) in buttons() {
            controls[id] = child(window, id, "Button", label, BS_OWNERDRAW as u32);
        }
        let edit = child(window, PATH, "Edit", "", ES_AUTOHSCROLL as u32);
        controls[PATH] = edit;
        controls[FILTER] = child(window, FILTER, "Edit", "", ES_AUTOHSCROLL as u32);
        for (id, label) in [(PATH, word::path_hint()), (FILTER, word::filter_hint())] {
            send(
                controls[id],
                EM_SETCUEBANNER,
                1,
                wide(label).as_ptr() as isize,
            );
            send(controls[id], EM_SETLIMITTEXT, 32767, 0);
        }
        let list = child(
            window,
            LIST,
            "SysListView32",
            word::results(),
            LVS_REPORT | LVS_OWNERDATA | LVS_SHOWSELALWAYS | LVS_SHAREIMAGELISTS,
        );
        controls[LIST] = list;
        send(
            list,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            0,
            (LVS_EX_DOUBLEBUFFER | LVS_EX_FULLROWSELECT | LVS_EX_LABELTIP) as isize,
        );
        let skin = Skin::new(window, &controls, Theme::Auto, dpi);
        let panel = panel::Panels::new(window, &controls);
        let (tx, rx) = mpsc::sync_channel(48);
        let sender = Sender {
            tx,
            hwnd: window as usize,
        };
        let drives = sender.clone();
        spawn_localized(move || drives.send(Event::Drives(fs::drives())));
        let sys = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        caption(edit, &format!("{sys}\\"));
        Self {
            window,
            save_language: true,
            controls,
            dpi,
            skin,
            theme: Theme::Auto,
            zoom: 0,
            panel,
            comparison: None,
            editing: false,
            finding: false,
            busy: None,
            extra: Vec::new(),
            widths: Default::default(),
            refresh_path: None,
            cli: None,
            compact: None,
            disks: vec![],
            home: true,
            scanning: false,
            paused: false,
            start: Instant::now(),
            last_refresh: None,
            progress: Progress::default(),
            index: None,
            result: Arc::default(),
            view: View::default(),
            back: Vec::new(),
            forward: Vec::new(),
            task: Arc::new(Control::default()),
            writer: None,
            closing: false,
            seq: 0,
            picker: 0,
            sender,
            rx,
            columns: vec![],
            error: String::new(),
            exact: false,
            metric_choice: None,
        }
    }
    pub fn restyle(&mut self, theme: Theme, zoom: u32) {
        self.theme = theme;
        self.zoom = zoom;
        // SAFETY: Query only our own top-level window.
        self.dpi = if zoom == 0 {
            unsafe { GetDpiForWindow(self.window) }.max(96)
        } else {
            96 * zoom / 100
        };
        self.skin = Skin::new(self.window, &self.controls, theme, self.dpi);
        self.layout();
        for &w in &self.controls {
            invalidate(w);
        }
    }
    pub fn ctl(&self, id: usize) -> HWND {
        self.controls[id]
    }
    pub fn refresh_drives(&self) {
        let out = self.sender.clone();
        spawn_localized(move || out.send(Event::Drives(fs::drives())));
    }
    pub fn read_volume(&self, root: String) {
        let out = self.sender.clone();
        spawn_localized(move || {
            let info = fs::volume(Path::new(&root)).ok();
            out.send(Event::Volume(root, info));
        });
    }
    pub fn list(&self) -> HWND {
        self.ctl(LIST)
    }
    pub fn edit_hint(&self, id: usize) -> &'static str {
        if id == PATH {
            word::path_hint()
        } else if self.view.mode == Mode::Problems {
            word::issue_hint()
        } else {
            word::filter_hint()
        }
    }
    pub fn filter_hint(&self) {
        send(
            self.ctl(FILTER),
            EM_SETCUEBANNER,
            1,
            wide(self.edit_hint(FILTER)).as_ptr() as isize,
        );
    }
    pub fn px(&self, n: i32) -> i32 {
        (n * self.dpi as i32 + 48) / 96
    }
    pub fn count(&self) -> usize {
        if self.home {
            self.disks.len()
        } else if self.scanning {
            self.progress.rows.len()
        } else {
            self.result.rows.len()
        }
    }
    pub fn set_count(&self) {
        send(
            self.list(),
            LVM_SETITEMCOUNT,
            self.count(),
            LVSICF_NOSCROLL as isize,
        );
        invalidate(self.list());
    }
    pub fn selection(&self) -> Vec<usize> {
        let mut r = vec![];
        let mut i = usize::MAX;
        loop {
            let next = send(self.list(), LVM_GETNEXTITEM, i, LVNI_SELECTED as isize);
            if next < 0 || next as usize >= self.count() {
                break;
            }
            i = next as usize;
            r.push(i);
        }
        r
    }
    pub fn first_selected(&self) -> Option<usize> {
        for flags in [LVNI_FOCUSED | LVNI_SELECTED, LVNI_SELECTED] {
            let i = send(self.list(), LVM_GETNEXTITEM, usize::MAX, flags as isize);
            if i >= 0 && (i as usize) < self.count() {
                return Some(i as usize);
            }
        }
        None
    }
    pub fn selected_keys(&self) -> Vec<u32> {
        if send(self.list(), LVM_GETSELECTEDCOUNT, 0, 0) as usize == self.count() {
            return self.result.rows.iter().map(|r| r.key).collect();
        }
        self.selection()
            .into_iter()
            .filter_map(|i| self.result.rows.get(i).map(|row| row.key))
            .collect()
    }
    pub fn select(&self, row: usize, focus: bool) {
        let flags = LVIS_SELECTED | if focus { LVIS_FOCUSED } else { 0 };
        let item = LVITEMW {
            state: flags,
            stateMask: flags,
            ..Default::default()
        };
        send(
            self.list(),
            LVM_SETITEMSTATE,
            row,
            (&raw const item) as isize,
        );
    }
    pub fn clear(&self) {
        let item = LVITEMW {
            stateMask: LVIS_SELECTED | LVIS_FOCUSED,
            ..Default::default()
        };
        send(
            self.list(),
            LVM_SETITEMSTATE,
            usize::MAX,
            (&raw const item) as isize,
        );
    }
    pub fn state(&self) -> View {
        let mut s = self.view.clone();
        s.top = send(self.list(), LVM_GETTOPINDEX, 0, 0) as i32;
        s.select_all = self.count() > 1
            && send(self.list(), LVM_GETSELECTEDCOUNT, 0, 0) as usize == self.count();
        s.selected = if s.select_all {
            vec![]
        } else {
            self.selected_keys()
                .into_iter()
                .map(|k| self.result.identity(k))
                .collect()
        };
        s
    }
    pub fn cancel_previous(&mut self) {
        self.task.cancel();
        if self.scanning {
            let old = self.task.clone();
            spawn_localized(move || old.interrupt_io());
        }
        self.seq += 1;
        self.task = Arc::new(Control::default());
        self.busy = None;
    }
    pub fn begin(&mut self, path: PathBuf, part: Option<u32>) {
        if path.as_os_str().is_empty() {
            return;
        }
        self.cancel_previous();
        self.picker += 1;
        self.start = Instant::now();
        self.editing = false;
        self.finding = false;
        self.comparison = None;
        self.refresh_path = part.map(|_| path.clone());
        self.cli = Some(path.clone());
        self.panel.reset();
        self.panel.route.clear();
        if let Some((w, h)) = self.compact.take() {
            expand_start(self.window, w, h, self.dpi);
        }
        // SAFETY: Timer 1 is owned by this window, stopped when the scan ends.
        unsafe {
            SetTimer(self.window, 1, 125, None);
        }
        self.paused = false;
        self.scanning = true;
        self.home = false;
        self.progress = Progress {
            current: path.clone(),
            ..Progress::default()
        };
        self.error.clear();
        self.back.clear();
        self.forward.clear();
        self.result = Arc::default();
        self.view = View {
            metric: Metric::Logical,
            ..Default::default()
        };
        if part.is_none() {
            self.index = None
        }
        let old = self.index.clone();
        let c = self.task.clone();
        let out = self.sender.clone();
        let seq = self.seq;
        native_caption(self.ctl(PATH), path.as_os_str());
        native_caption(self.ctl(CRUMB), path.as_os_str());
        caption(self.ctl(METRIC), word::logical());
        caption(self.ctl(PAUSE), word::pause());
        self.clear();
        self.set_count();
        self.layout();
        self.status();
        focus(self.list());
        spawn_localized(move || {
            let update = |p: &Progress| out.send(Event::Update(seq, p.clone()));
            let result = if part.is_none()
                && path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("tfg"))
                && fs::inspect(&path).is_ok_and(|e| e.attr & 16 == 0 && !e.skip)
            {
                archive::load(&path, &c.stop).map_err(|e| e.to_string())
            } else if let (Some(id), Some(index)) = (part, old) {
                scan::refresh(&index, id, &c, update)
            } else {
                scan::scan(&path, &c, update)
            };
            out.send(Event::Done(seq, result));
        });
    }
    pub fn navigate(&mut self, mut target: View, history: bool) {
        if self.scanning {
            return;
        }
        let Some(index) = self.index.clone() else {
            return;
        };
        if history {
            self.back.push(self.state());
            self.forward.clear();
            target.selected.clear();
            target.select_all = false;
            target.top = 0;
        }
        self.cancel_previous();
        let seq = self.seq;
        let before = self.comparison.clone();
        let c = self.task.clone();
        self.busy = Some(word::projecting);
        self.status();
        let out = self.sender.clone();
        spawn_localized(move || {
            let rows = query::project(&index, &target, before.as_deref(), &c.stop);
            if !c.cancelled() {
                out.send(Event::Rows(seq, rows, target));
            }
        });
    }
    fn receive(&mut self, event: Event) {
        match event {
            Event::Drives(drives) => {
                self.disks.clear();
                for drive in drives {
                    if !drive.remote {
                        self.read_volume(drive.root.clone());
                    }
                    self.disks.push(Disk {
                        root: drive.root,
                        remote: drive.remote,
                        info: None,
                        waiting: !drive.remote,
                    });
                }
                if self.home {
                    self.clear();
                    self.set_count();
                    let sys = value(self.ctl(PATH));
                    if let Some(i) = self
                        .disks
                        .iter()
                        .position(|d| Path::new(&d.root) == Path::new(&sys))
                    {
                        self.select(i, true)
                    }
                }
            }
            Event::Volume(root, info) => {
                if let Some(d) = self.disks.iter_mut().find(|d| d.root == root) {
                    d.info = info;
                    d.waiting = false
                }
                if self.home {
                    invalidate(self.list());
                }
            }
            Event::Update(seq, p) if seq == self.seq => {
                self.progress = p;
                self.set_count();
                self.status();
            }
            Event::Done(seq, r) if seq == self.seq => {
                let selected = if self.refresh_path.is_none() {
                    self.selection()
                        .into_iter()
                        .filter_map(|row| self.progress.rows.get(row).map(|p| u64::from(p.id)))
                        .collect()
                } else {
                    vec![]
                };
                self.scanning = false;
                self.clear();
                self.progress = Progress::default();
                match r {
                    Ok(index) => {
                        self.last_refresh =
                            self.refresh_path.as_ref().map(|_| self.start.elapsed());
                        let metric = self.metric_choice.unwrap_or_else(|| index.preferred());
                        let focus = self
                            .refresh_path
                            .take()
                            .and_then(|path| {
                                let mut cur = 0;
                                let relative = path.strip_prefix(&index.root).ok()?;
                                for part in relative.iter() {
                                    use std::os::windows::ffi::OsStrExt;
                                    cur = index.children(cur).find(|&id| {
                                        index.name(id).iter().copied().eq(part.encode_wide())
                                    })?;
                                }
                                Some(cur)
                            })
                            .unwrap_or(0);
                        self.index = Some(Arc::new(index));
                        self.result = Arc::default();
                        self.view = View {
                            focus,
                            metric,
                            selected,
                            ..View::default()
                        };
                        self.set_count();
                        caption(self.ctl(METRIC), metric.label());
                        self.layout();
                        self.navigate(self.view.clone(), false);
                    }
                    Err(e) => {
                        self.error = e;
                        self.home = self.index.is_none();
                        self.set_count();
                        self.layout();
                        self.status();
                        if !self.home {
                            self.navigate(View::default(), false)
                        }
                    }
                }
            }
            Event::Document(seq, action, result) if seq == self.seq => match result {
                Ok(Some(path)) => self.document(action, path),
                Ok(None) => {}
                Err(e) => message(self.window, &e),
            },
            Event::Copy(seq, clip, data) if seq == self.seq => {
                self.busy = None;
                self.status();
                if let Err(e) = data.and_then(|data| transfer::clipboard(self.window, clip, &data))
                {
                    message(self.window, &e);
                }
            }
            Event::Written(res) => {
                self.writer = None;
                self.status();
                if self.closing {
                    post(self.window, WM_CLOSE, 0, 0);
                } else {
                    message(self.window, &res.unwrap_or_else(|e| e));
                }
            }
            Event::Notice(seq, res) if seq == self.seq => {
                self.busy = None;
                self.layout();
                self.status();
                match res {
                    Ok(s) if !s.is_empty() => message(self.window, &s),
                    Err(s) => message(self.window, &s),
                    _ => {}
                }
            }
            Event::Route(seq, route) if seq == self.seq => {
                if route.len() <= 1 {
                    message(self.window, word::no_larger_folder());
                    return;
                }
                if let Some(&id) = route.last() {
                    self.navigate(
                        View {
                            focus: id,
                            metric: self.view.metric,
                            ..View::default()
                        },
                        true,
                    );
                    self.panel.route = route;
                }
            }
            Event::Picked(id, Some(path)) if id == self.picker => self.begin(path, None),
            Event::Compared(seq, r, view) if seq == self.seq => match r {
                Ok((before, table)) => {
                    self.back.retain(|v| v.mode != Mode::Changes);
                    self.comparison = Some(before);
                    if self.view.mode != Mode::Changes {
                        self.back.push(self.state());
                    }
                    self.forward.clear();
                    self.receive(Event::Rows(seq, Ok(table), view));
                }
                Err(e) => {
                    self.busy = None;
                    self.error = e;
                    self.layout();
                    self.status();
                }
            },
            Event::Rows(seq, r, view) if seq == self.seq => {
                self.busy = None;
                match r {
                    Ok(table) => {
                        self.clear();
                        self.result = Arc::new(table);
                        self.finding = matches!(view.mode, Mode::Search | Mode::Problems);
                        self.view = view;
                        if self.finding {
                            self.filter_hint();
                            caption(self.ctl(FILTER), &self.view.filter);
                        }
                        self.editing = false;
                        self.panel.reset();
                        self.set_count();
                        self.layout();
                        if let Some(i) = self.index.as_deref() {
                            let path = i.path(self.view.focus);
                            native_caption(self.ctl(PATH), path.as_os_str());
                            native_caption(self.ctl(CRUMB), path.as_os_str());
                        }
                        caption(self.ctl(METRIC), self.view.metric.label());
                        self.restore();
                        self.status();
                        focus(self.list());
                        self.update_panels();
                    }
                    Err(e) => {
                        self.error = e;
                        self.status();
                    }
                }
            }
            _ => {}
        }
    }
    pub fn drain(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            self.receive(event)
        }
    }
    pub fn restore(&self) {
        if self.count() == 0 {
            return;
        }
        let mut first = true;
        let mut found = None;
        if self.view.select_all {
            self.select(usize::MAX, false);
            self.select(0, true);
            first = false;
        } else if !self.view.selected.is_empty() {
            let ids: std::collections::HashSet<_> = self.view.selected.iter().copied().collect();
            let mut pending = ids.len();
            for (i, row) in self.result.rows.iter().enumerate() {
                if ids.contains(&self.result.identity(row.key)) {
                    if first {
                        found = Some(i);
                    }
                    self.select(i, first);
                    first = false;
                    pending -= 1;
                    if pending == 0 {
                        break;
                    }
                }
            }
        }
        if first {
            self.select(0, true)
        }
        let top = self.view.top.max(0).min(self.count() as i32 - 1);
        let page = send(self.list(), LVM_GETCOUNTPERPAGE, 0, 0).max(1) as usize;
        send(
            self.list(),
            LVM_ENSUREVISIBLE,
            (top as usize + page - 1).min(self.count() - 1),
            0,
        );
        send(self.list(), LVM_ENSUREVISIBLE, top as usize, 0);
        if let Some(row) = found
            && top == 0
            && row >= page
        {
            send(self.list(), LVM_ENSUREVISIBLE, row, 0);
        }
    }
    pub fn status(&self) {
        let s = if !self.error.is_empty() {
            i18n::status_error(&self.error).into_owned()
        } else if self.home {
            word::home_prompt().into()
        } else if self.scanning {
            let p = &self.progress;
            let name = if self.task.cancelled() {
                word::cancel_request()
            } else if self.paused {
                word::paused()
            } else if p.merging {
                word::merging()
            } else if p.finalizing {
                word::finalizing()
            } else if p.rechecking_root {
                word::recheck_root()
            } else {
                word::scanning()
            };
            phrase!(
                PROGRESS,
                name,
                file_count(p.files as u64),
                folder_count(p.dirs as u64),
                decimal(format!("{:.1}", self.start.elapsed().as_secs_f32())),
                issue_count(p.problems),
                p.current.display()
            )
        } else if let Some(label) = self.busy {
            label().to_owned()
        } else if let Some(i) = self.index.as_deref() {
            let n = i.node(0);
            let name = if i.cancelled {
                word::cancelled()
            } else if i.offline && n.incomplete() {
                word::file_incomplete()
            } else if i.offline {
                word::offline()
            } else if n.incomplete() {
                word::incomplete()
            } else {
                word::complete()
            };
            let summary = if self.view.mode == Mode::Changes && self.view.today {
                current_count(self.count())
            } else if self.view.mode == Mode::Changes {
                change_count(self.count())
            } else if self.view.mode == Mode::Problems {
                issue_count(self.count())
            } else if !matches!(self.view.mode, Mode::Tree | Mode::Map) {
                phrase!(
                    MATCH_COUNT,
                    match_count(self.count()),
                    bytes(self.result.total, self.exact),
                    if self.result.partial { " *" } else { "" }
                )
            } else {
                phrase!(
                    TOTALS,
                    if n.known(self.view.metric) {
                        bytes(n.value(self.view.metric), self.exact)
                    } else {
                        "—".into()
                    },
                    file_count(n.files as u64),
                    folder_count(n.dirs as u64)
                )
            };
            let seconds = if let Some(duration) = self.last_refresh {
                decimal(phrase!(REFRESHED, duration.as_secs_f64()))
            } else {
                decimal(format!(
                    "{:.2}",
                    i.ended.saturating_sub(i.started) as f64 / 1e7
                ))
            };
            phrase!(TIME_SUMMARY, name, summary, seconds)
        } else {
            word::evaluating().into()
        };
        let s = if let Some(c) = &self.writer {
            if c.cancelled() {
                word::cancel_write().into()
            } else {
                phrase!(WRITING, s)
            }
        } else {
            s
        };
        caption(self.ctl(STATUS), &s);
        if let Some(index) = &self.index {
            caption(self.ctl(ISSUES), &issue_count(index.problems.len()));
        }
        invalidate(self.ctl(STATUS));
        invalidate(self.ctl(ISSUES));
    }
}
