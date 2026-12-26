//! User-initiated file dialogs and read-only shell operations.
use super::*;
use archive::{Format, Scope};
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use windows_sys::Win32::{
    System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT},
    UI::Controls::Dialogs::*,
};

fn file_dialog(owner: HWND, save: bool, ext: &str, title: &str) -> Result<Option<PathBuf>, String> {
    let filter = wide(format!(
        "{} (*.{ext})\0*.{ext}\0\0",
        match ext {
            "tfg" => word::snapshot(),
            "csv" => word::csv(),
            _ => word::json(),
        }
    ));
    let def = wide(ext);
    let title = wide(title);
    let mut buffer = vec![0u16; 32768];
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrDefExt: def.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT
            | OFN_NOTESTFILECREATE
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | if save { 0 } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    // SAFETY: All backing strings and the destination live for the modal
    // call. nMaxFile is a capacity in u16. The dialog does not open output.
    unsafe {
        let ok = if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        };
        if ok == 0 {
            let error = CommDlgExtendedError();
            if error != 0 {
                return Err(phrase!(DIALOG_ERROR, error));
            }
            return Ok(None);
        }
    }
    let n = buffer
        .iter()
        .position(|&x| x == 0)
        .ok_or(word::long_filename())?;
    let path = PathBuf::from(OsString::from_wide(&buffer[..n]));
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
    {
        return Err(phrase!(EXT_REQUIRED, ext));
    }
    Ok(Some(path))
}

pub fn clipboard(owner: HWND, clip: u32, data: &[u16]) -> Result<(), String> {
    // SAFETY: Exactly data.len() UTF-16 values including NUL are copied.
    // Clipboard ownership transfers only if SetClipboardData succeeds.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        if memory.is_null() {
            return Err(word::low_memory().into());
        }
        let buffer = GlobalLock(memory);
        if !buffer.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), buffer.cast(), data.len());
            GlobalUnlock(memory);
            if OpenClipboard(owner) != 0 {
                let ok = GetClipboardSequenceNumber() == clip
                    && EmptyClipboard() != 0
                    && !SetClipboardData(CF_UNICODETEXT as u32, memory).is_null();
                CloseClipboard();
                if ok {
                    return Ok(());
                }
            }
        }
        GlobalFree(memory);
        Err(word::clip_busy().into())
    }
}

fn shell(path: &Path, properties: bool) -> Result<(), String> {
    let path = wide(path);
    // SAFETY: Called on a standalone STA, never executes an item. Shell takes
    // an absolute PIDL with zero child count to select the specified object.
    // Free its COM allocation even when the folder cannot be shown.
    let ok = unsafe {
        if properties {
            SHObjectProperties(null_mut(), SHOP_FILEPATH as u32, path.as_ptr(), null()) != 0
        } else {
            let mut item = null_mut();
            if SHParseDisplayName(path.as_ptr(), null_mut(), &mut item, 0, null_mut()) < 0
                || item.is_null()
            {
                false
            } else {
                let hr = SHOpenFolderAndSelectItems(item, 0, null(), 0);
                CoTaskMemFree(item.cast());
                hr >= 0
            }
        }
    };
    if ok {
        Ok(())
    } else {
        Err(word::shell_error().into())
    }
}

struct Apartment;
impl Apartment {
    fn new() -> Option<Self> {
        // SAFETY: Called at most once on each dedicated shell worker thread.
        (unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0).then(|| Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: Balanced successful CoInitializeEx on this same thread.
        unsafe { CoUninitialize() }
    }
}
pub enum Document {
    Snapshot(usize),
    Report(usize, usize, Format),
}

impl App {
    pub fn folder_dialog(&mut self) {
        self.picker += 1;
        let id = self.picker;
        let output = self.sender.clone();
        spawn_localized(move || {
            let _apt = Apartment::new();
            let result = browse(output.hwnd as HWND);
            output.send(Event::Picked(id, result));
        });
    }
    pub fn send_shell(&mut self, cmd: usize) {
        let Some(index) = self.index.clone() else {
            return;
        };
        if self.scanning {
            return;
        }
        if cmd == COPY {
            self.copy_paths(index);
            return;
        }
        if index.offline {
            message(self.window, word::no_live_paths());
            return;
        }
        let Some(id) = self.first_key() else { return };
        let path = index.path(id);
        let seq = self.seq;
        let output = self.sender.clone();
        spawn_localized(move || {
            let _apt = Apartment::new();
            if let Err(err) = shell(&path, cmd == PROPS) {
                output.send(Event::Notice(seq, Err(err)));
            }
        });
    }
    fn copy_paths(&mut self, index: Arc<Index>) {
        let keys = self.selected_keys();
        let focus = self.view.focus;
        let mode = self.view.mode.clone();
        let result = self.result.clone();
        let before = self.comparison.clone();
        self.cancel_previous();
        let c = self.task.clone();
        let output = self.sender.clone();
        let seq = self.seq;
        self.busy = Some(word::prepare_copy);
        self.status();
        // SAFETY: Read a generation number, never any existing clipboard data.
        let clip = unsafe { GetClipboardSequenceNumber() };
        spawn_localized(move || {
            let build = || -> Result<Vec<u16>, String> {
                let mut data = Vec::new();
                if keys.is_empty() || mode.grouped() {
                    data.extend(index.path(focus).as_os_str().encode_wide());
                } else {
                    for key in keys {
                        if c.cancelled() {
                            return Err(word::copy_stopped().into());
                        }
                        let path = match mode {
                            Mode::Changes => {
                                let ch = result.changes[key as usize];
                                if let Some(id) = ch.now {
                                    index.path(id)
                                } else {
                                    before
                                        .as_ref()
                                        .ok_or(word::no_previous())?
                                        .path(ch.before.ok_or(word::no_path())?)
                                }
                            }
                            Mode::Problems => index.path(index.problems[key as usize].node),
                            _ => index.path(key),
                        };
                        if !data.is_empty() {
                            data.extend([13, 10]);
                        }
                        data.extend(path.as_os_str().encode_wide());
                        if data.len() > 8 * 1024 * 1024 {
                            return Err(word::copy_limit().into());
                        }
                    }
                }
                data.push(0);
                Ok(data)
            };
            output.send(Event::Copy(seq, clip, build()));
        });
    }
    fn choose_document(
        &self,
        action: Document,
        save: bool,
        ext: &'static str,
        title: &'static str,
    ) {
        if save && self.writer.is_some() {
            message(self.window, word::write_active());
            return;
        }
        let seq = self.seq;
        let output = self.sender.clone();
        spawn_localized(move || {
            let _apt = Apartment::new();
            let result = file_dialog(output.hwnd as HWND, save, ext, title);
            output.send(Event::Document(seq, action, result));
        });
    }

    pub fn save_or_load(&mut self, cmd: usize) {
        if self.scanning
            || (cmd != LOAD
                && self
                    .index
                    .as_ref()
                    .is_none_or(|i| i.cancelled || (cmd == SAVE && i.offline)))
        {
            return;
        }
        let title = match cmd {
            SAVE => word::save_title(),
            COMPARE => word::compare_title(),
            _ => word::open_title(),
        };
        self.choose_document(Document::Snapshot(cmd), cmd == SAVE, "tfg", title);
    }

    pub fn document(&mut self, action: Document, path: PathBuf) {
        match action {
            Document::Snapshot(LOAD) => self.begin(path, None),
            Document::Snapshot(SAVE) => {
                let Some(index) = self.index.clone() else {
                    return;
                };
                self.write_file(move |c| {
                    archive::save(&path, &index, &c.stop)
                        .map(|_| phrase!(SAVED, path.display()))
                        .map_err(|e| e.to_string())
                });
            }
            Document::Snapshot(_) => self.compare_file(path),
            Document::Report(which, typ, fmt) => self.export_file(which, typ, fmt, path),
        }
    }

    fn write_file(
        &mut self,
        write: impl FnOnce(&Control) -> Result<String, String> + Send + 'static,
    ) {
        if self.writer.is_some() || self.closing {
            return;
        }
        let control = Arc::new(Control::default());
        self.writer = Some(control.clone());
        self.status();
        let out = self.sender.clone();
        spawn_localized(move || {
            out.send(Event::Written(write(&control)));
        });
    }

    fn compare_file(&mut self, path: PathBuf) {
        self.error.clear();
        let Some(index) = self.index.clone() else {
            return;
        };
        self.cancel_previous();
        let c = self.task.clone();
        let out = self.sender.clone();
        let seq = self.seq;
        let metric = self.view.metric;
        self.busy = Some(word::comparing);
        self.status();
        spawn_localized(move || {
            let v = View {
                mode: Mode::Changes,
                metric,
                sort: Column::Delta,
                ..Default::default()
            };
            let r = archive::load(&path, &c.stop)
                .map_err(|e| e.to_string())
                .and_then(|old| {
                    let data = query::project(&index, &v, Some(&old), &c.stop)?;
                    Ok((Arc::new(old), data))
                });
            out.send(Event::Compared(seq, r, v));
        });
    }

    pub fn export(&mut self) {
        if self.index.is_none() || self.scanning {
            return;
        }
        let pos = anchor(self.ctl(MENU));
        let options = if send(self.list(), LVM_GETSELECTEDCOUNT, 0, 0) > 0 {
            vec![
                (1, word::current_view()),
                (2, word::selection()),
                (3, word::everything()),
            ]
        } else {
            vec![(1, word::current_view()), (3, word::everything())]
        };
        let seq = self.seq;
        popup(self.window, &options, pos, move |a, which| {
            if seq != a.seq {
                return;
            }
            popup(
                a.window,
                &[
                    (1, word::csv_clear()),
                    (2, word::json_clear()),
                    (0, ""),
                    (3, word::csv_anon()),
                    (4, word::json_anon()),
                ],
                pos,
                move |a, typ| {
                    if seq != a.seq {
                        return;
                    }
                    let (fmt, ext) = if typ % 2 == 1 {
                        (Format::Csv, "csv")
                    } else {
                        (Format::Json, "json")
                    };
                    a.choose_document(
                        Document::Report(which, typ, fmt),
                        true,
                        ext,
                        word::export_title(),
                    );
                },
            );
        });
    }
    fn export_file(&mut self, which: usize, typ: usize, fmt: Format, path: PathBuf) {
        let Some(index) = self.index.clone() else {
            return;
        };
        let selected = if which == 2 {
            self.selected_keys()
        } else {
            vec![]
        };
        let result = self.result.clone();
        let mode = self.view.mode.clone();
        let metric = self.view.metric;
        let old = self.comparison.clone();
        self.write_file(move |c| {
            let keys: Vec<u32> = if which == 1 {
                result.rows.iter().map(|r| r.key).collect()
            } else {
                selected
            };
            let groups;
            let changes;
            let scope = match which {
                3 => Scope::All,
                _ if mode.grouped() => {
                    groups = keys
                        .iter()
                        .map(|&k| result.groups[k as usize].clone())
                        .collect::<Vec<_>>();
                    if which == 2 {
                        Scope::SelectedGroups(&groups)
                    } else {
                        Scope::Groups(&groups)
                    }
                }
                2 if mode == Mode::Problems => Scope::SelectedProblems(&keys),
                _ if mode == Mode::Problems => Scope::Problems(&keys),
                _ if mode == Mode::Changes => {
                    changes = keys
                        .iter()
                        .map(|&k| result.changes[k as usize])
                        .collect::<Vec<_>>();
                    let old = old.as_deref().ok_or(word::no_compare())?;
                    if which == 2 {
                        Scope::SelectedChanges(old, &changes)
                    } else {
                        Scope::Compare(old, &changes)
                    }
                }
                2 => Scope::Selection(&keys),
                _ => Scope::View(&keys),
            };
            archive::export(&path, &index, scope, fmt, typ >= 3, metric, &c.stop)
                .map(|_| phrase!(EXPORTED, path.display()))
                .map_err(|e| e.to_string())
        });
    }
}
