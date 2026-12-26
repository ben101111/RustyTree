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
            "tfg" => "Tiefgang-Bestand",
            "csv" => "CSV-Tabelle",
            _ => "JSON-Daten",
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
                return Err(format!("Dateiauswahl fehlgeschlagen ({error})"));
            }
            return Ok(None);
        }
    }
    let n = buffer
        .iter()
        .position(|&x| x == 0)
        .ok_or("Dateiname zu lang")?;
    let path = PathBuf::from(OsString::from_wide(&buffer[..n]));
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
    {
        return Err(format!("Bitte einen Namen mit der Endung .{ext} angeben."));
    }
    Ok(Some(path))
}

fn clipboard(owner: HWND, paths: &[PathBuf]) -> Result<(), String> {
    let mut data = Vec::new();
    for p in paths {
        if !data.is_empty() {
            data.extend([13, 10]);
        }
        data.extend(p.as_os_str().encode_wide());
    }
    data.push(0);
    // SAFETY: Exactly data.len() UTF-16 values including NUL are copied.
    // Clipboard ownership transfers only if SetClipboardData succeeds.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        if memory.is_null() {
            return Err("Zu wenig Speicher".into());
        }
        let buffer = GlobalLock(memory);
        if !buffer.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), buffer.cast(), data.len());
            GlobalUnlock(memory);
            if OpenClipboard(owner) != 0 {
                let ok = EmptyClipboard() != 0
                    && !SetClipboardData(CF_UNICODETEXT as u32, memory).is_null();
                CloseClipboard();
                if ok {
                    return Ok(());
                }
            }
        }
        GlobalFree(memory);
        Err("Zwischenablage ist belegt".into())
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
        Err("Windows konnte den Pfad nicht anzeigen. Er ist möglicherweise zu lang oder nicht mehr vorhanden.".into())
    }
}

struct Apartment;
impl Apartment {
    fn new() -> Option<Self> {
        // SAFETY: Called at most once on each dedicated shell worker thread.
        (unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0).then_some(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: Balanced successful CoInitializeEx on this same thread.
        unsafe { CoUninitialize() }
    }
}
impl App {
    pub fn folder_dialog(&self) {
        let seq = self.seq;
        let output = self.sender.clone();
        thread::spawn(move || {
            let _apt = Apartment::new();
            let result = browse(output.hwnd as HWND);
            output.send(Event::Picked(seq, result));
        });
    }
    pub fn send_shell(&self, cmd: usize) {
        let Some(index) = self.index.clone() else {
            return;
        };
        if self.scanning {
            return;
        }
        let ids = self.file_keys();
        if cmd == COPY {
            let paths = if ids.is_empty() {
                vec![index.path(self.view.focus)]
            } else {
                ids.iter().map(|&id| index.path(id)).collect()
            };
            if let Err(e) = clipboard(self.window, &paths) {
                message(self.window, &e)
            }
            return;
        }
        if index.offline {
            message(
                self.window,
                "Offline-Bestand · Kein Zugriff auf gespeicherte Pfade.",
            );
            return;
        }
        let Some(&id) = ids.first() else { return };
        let path = index.path(id);
        let seq = self.seq;
        let output = self.sender.clone();
        thread::spawn(move || {
            let _apt = Apartment::new();
            if let Err(err) = shell(&path, cmd == PROPS) {
                output.send(Event::Notice(seq, Err(err)));
            }
        });
    }
    pub fn save_or_load(&mut self, cmd: usize) {
        if self.scanning {
            return;
        }
        let title = match cmd {
            SAVE => "Bestand in neuer Datei speichern",
            COMPARE => "Früheren Bestand zum Vergleich wählen",
            _ => "Bestand öffnen",
        };
        let path = match file_dialog(self.window, cmd == SAVE, "tfg", title) {
            Ok(Some(p)) => p,
            Ok(None) => return,
            Err(e) => {
                message(self.window, &e);
                return;
            }
        };
        if cmd == LOAD {
            self.begin(path, None);
            return;
        }
        let Some(index) = self.index.clone() else {
            return;
        };
        self.cancel_previous();
        let c = self.task.clone();
        let out = self.sender.clone();
        let seq = self.seq;
        let metric = self.view.metric;
        self.busy = if cmd == SAVE {
            "Bestand wird gespeichert …"
        } else {
            "Bestände werden verglichen …"
        }
        .into();
        self.status();
        thread::spawn(move || {
            if cmd == SAVE {
                let r = archive::save(&path, &index, &c.stop)
                    .map(|_| format!("Bestand gespeichert\n{}", path.display()))
                    .map_err(|e| e.to_string());
                out.send(Event::Notice(seq, r));
            } else {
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
            }
        });
    }

    pub fn export(&mut self) {
        let Some(index) = self.index.clone() else {
            return;
        };
        let pos = anchor(self.ctl(MENU));
        let options = if self.view.mode.individual() && !self.selection().is_empty() {
            vec![
                (1, "Aktuelle Ansicht"),
                (2, "Nur Auswahl"),
                (3, "Gesamter Scan"),
            ]
        } else {
            vec![(1, "Aktuelle Ansicht"), (3, "Gesamter Scan")]
        };
        let which = popup(self.window, &options, pos);
        if which == 0 {
            return;
        }
        let typ = popup(
            self.window,
            &[
                (1, "CSV · mit Pfaden"),
                (2, "JSON · mit Pfaden"),
                (0, ""),
                (3, "CSV · anonymisiert"),
                (4, "JSON · anonymisiert"),
            ],
            pos,
        );
        if typ == 0 {
            return;
        }
        let (fmt, ext) = if typ % 2 == 1 {
            (Format::Csv, "csv")
        } else {
            (Format::Json, "json")
        };
        let path = match file_dialog(self.window, true, ext, "Bericht in neue Datei exportieren") {
            Ok(Some(p)) => p,
            Ok(None) => return,
            Err(e) => {
                message(self.window, &e);
                return;
            }
        };
        let keys: Vec<u32> = match which {
            1 => self.result.rows.iter().map(|r| r.key).collect(),
            2 => self.selected_keys(),
            _ => vec![],
        };
        let mode = self.view.mode.clone();
        let groups: Vec<_> = if mode.grouped() && which == 1 {
            keys.iter()
                .map(|&k| self.result.groups[k as usize].clone())
                .collect()
        } else {
            vec![]
        };
        let changes: Vec<_> = if mode == Mode::Changes && which == 1 {
            keys.iter()
                .map(|&k| self.result.changes[k as usize])
                .collect()
        } else {
            vec![]
        };
        let metric = self.view.metric;
        let old = self.comparison.clone();
        self.cancel_previous();
        self.busy = "Bericht wird geschrieben …".into();
        self.status();
        let c = self.task.clone();
        let out = self.sender.clone();
        let seq = self.seq;
        thread::spawn(move || {
            let scope = match which {
                2 => Scope::Selection(&keys),
                3 => Scope::All,
                _ if mode.grouped() => Scope::Groups(&groups),
                _ if mode == Mode::Problems => Scope::Problems(&keys),
                _ if mode == Mode::Changes => {
                    Scope::Compare(old.as_deref().unwrap_or(&index), &changes)
                }
                _ => Scope::View(&keys),
            };
            let r = archive::export(&path, &index, scope, fmt, typ >= 3, metric, &c.stop)
                .map(|_| format!("Bericht gespeichert\n{}", path.display()))
                .map_err(|e| e.to_string());
            out.send(Event::Notice(seq, r));
        });
    }
}
