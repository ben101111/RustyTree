//! Lesender Standardscan. Pro Verzeichnis eine gepufferte Auflistung.
//! Zusatzwerte werden am selben Dateihandle abgefragt, ohne Inhaltszugriff.
use super::{
    Entry, Identity, links,
    native::{File, NoMediaDialogs, bytes, open},
    records::{self, Item, Layout},
    source::{Source, parse},
};
use std::io;
use std::path::Path;
use windows_sys::Win32::Foundation::{
    ERROR_CALL_NOT_IMPLEMENTED, ERROR_INVALID_FUNCTION, ERROR_INVALID_LEVEL,
    ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, ERROR_NOT_SUPPORTED,
};
use windows_sys::Win32::Storage::FileSystem::*;

fn note(e: &mut Entry, msg: String) {
    if !e.issue.is_empty() {
        e.issue.push_str(" · ");
    }
    e.issue.push_str(&msg);
}

fn id(value: FILE_ID_INFO) -> Option<Identity> {
    let id = value.FileId.Identifier;
    (id != [0; 16] && id != [255; 16]).then_some(Identity {
        volume: value.VolumeSerialNumber,
        id,
    })
}

struct Context<'a> {
    source: &'a Source,
    parent: Option<Identity>,
    named: bool,
    start: u64,
    streams: Vec<u64>,
}

impl<'a> Context<'a> {
    fn new(source: &'a Source, dir: &File) -> Self {
        Self {
            source,
            parent: dir.id().ok().and_then(id),
            named: dir.named_streams() != Some(false),
            start: crate::model::now(),
            streams: vec![0; 64],
        }
    }

    fn measure(&mut self, e: &mut Entry, h: &File, expected: Option<[u8; 16]>) -> io::Result<()> {
        let basic = h.basic()?;
        let attr = basic.FileAttributes;
        let dir = attr & FILE_ATTRIBUTE_DIRECTORY != 0;
        if !e.name.is_empty()
            && (e.attr ^ attr) & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        {
            e.skip = true;
            return Err(io::Error::other("Dateityp während der Erfassung geändert"));
        }
        let tag = if attr & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            h.tag()?.ReparseTag
        } else {
            0
        };
        if links::recall(attr, tag) {
            e.attr = attr;
            links::offline(e, tag, None);
            return Ok(());
        }
        let info = h.standard()?;
        if info.Directory != dir {
            return Err(records::malformed());
        }
        if info.DeletePending {
            note(e, "Während der Erfassung zum Entfernen vorgemerkt".into());
        }
        let logical = if dir {
            0
        } else {
            u64::try_from(info.EndOfFile).map_err(|_| records::malformed())?
        };
        let alloc = if dir {
            0
        } else {
            u64::try_from(info.AllocationSize).map_err(|_| records::malformed())?
        };
        e.identity = h.id().ok().and_then(id);
        if let Some(identity) = e.identity {
            if self.parent.is_some_and(|v| v.volume != identity.volume)
                || expected.is_some_and(|i| i != [0; 16] && i != [255; 16] && i != identity.id)
            {
                e.skip = true;
                e.identity = None;
                return Err(io::Error::other(
                    "Datei oder Volume während der Erfassung ersetzt",
                ));
            }
        } else {
            note(
                e,
                "Datei-ID unbekannt – eindeutige Belegung eingeschränkt".into(),
            );
        }
        e.links = (info.NumberOfLinks > 0).then_some(info.NumberOfLinks);
        if e.links.is_none() && !dir {
            note(
                e,
                "Linkanzahl unbekannt – Freigabe nicht berechenbar".into(),
            );
        }
        let modified = u64::try_from(basic.LastWriteTime).unwrap_or(0);
        // NTFS darf veraltete Metadaten im Namensindex halten (u.a. Hardlinks).
        // Maßgeblich ist das Handle. Nur aktuelle Änderungen kennzeichnen.
        if !e.name.is_empty()
            && u64::try_from(basic.ChangeTime).is_ok_and(|t| t >= self.start)
            && (e.logical != logical || e.modified != modified)
        {
            note(
                e,
                "Abweichende Verzeichnisdaten – Werte vom aktuellen Handle".into(),
            );
        }
        e.modified = modified;
        e.attr = attr;
        e.logical = logical;
        if attr & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            links::mark(e, h, self.source, tag);
        }
        if self.named {
            let main = (!dir).then_some((logical, alloc));
            match records::stream_bytes(h, &mut self.streams, main) {
                Ok(extra) => {
                    e.ads = Some(extra);
                    e.allocated = Some(alloc.checked_add(extra).ok_or_else(records::malformed)?);
                }
                Err(err) => {
                    e.allocated = Some(alloc);
                    note(e, format!("Zusatzströme nicht vollständig erfasst ({err})"));
                }
            }
        } else {
            e.allocated = Some(alloc);
            e.ads = Some(0);
        }
        Ok(())
    }

    fn child(&mut self, dir: &File, item: Item) -> Entry {
        let mut e = item.entry;
        let reparse = e.attr & FILE_ATTRIBUTE_REPARSE_POINT != 0;
        if links::recall(e.attr, item.tag) {
            links::offline(&mut e, item.tag, item.allocation);
            return e;
        }
        let measured =
            open(Some(dir), &e.name, false).and_then(|h| self.measure(&mut e, &h, item.id));
        if let Err(err) = measured {
            if reparse {
                e.skip = true;
                e.kind = "Verweis".into();
            }
            note(&mut e, format!("Metadaten unvollständig ({err})"));
        }
        e
    }
}

/// Ermittelt aktuelle Metadaten eines einzelnen, bereits bekannten Namens.
/// Dient z. B. bei Teilaktualisierung der Nachprüfung anderer Hardlinks.
pub fn inspect(path: &Path) -> io::Result<Entry> {
    let _mode = NoMediaDialogs::new();
    let source = parse(path)?;
    let handle = open(None, &source.nt, false)?;
    let mut ctx = Context::new(&source, &handle);
    let mut e = Entry::default();
    ctx.measure(&mut e, &handle, None)?;
    use std::os::windows::ffi::OsStrExt;
    e.name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .encode_wide()
        .collect();
    Ok(e)
}

/// Verweigert Verweise, Nicht-Ordner und Inhalte, die einen Abruf auslösen könnten.
pub fn root_entry(path: &Path) -> io::Result<Entry> {
    let entry = inspect(path)?;
    if entry.attr & FILE_ATTRIBUTE_DIRECTORY == 0 {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            "Die Quelle ist kein Ordner",
        ));
    }
    if entry.skip || entry.attr & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other(entry.issue));
    }
    Ok(entry)
}

fn unsupported(e: &io::Error) -> bool {
    matches!(
        e.raw_os_error().map(|c| c as u32),
        Some(
            ERROR_INVALID_FUNCTION
                | ERROR_NOT_SUPPORTED
                | ERROR_INVALID_PARAMETER
                | ERROR_INVALID_LEVEL
                | ERROR_CALL_NOT_IMPLEMENTED
        )
    )
}

/// Gibt die direkten Kinder eines Ordners aus. false bricht sofort ab.
/// Jeder Name wird relativ zum selben geöffneten Elternhandle gemessen.
pub fn enumerate(path: &Path, emit: impl FnMut(Entry) -> bool) -> io::Result<()> {
    enumerate_checked(path, None, emit)
}

/// Wie enumerate, mit zusätzlicher Prüfung gegen die vorherige Ordner-ID.
pub fn enumerate_checked(
    path: &Path,
    expected: Option<Identity>,
    emit: impl FnMut(Entry) -> bool,
) -> io::Result<()> {
    read(path, expected, Layout::Extended, emit)
}

pub(super) fn read(
    path: &Path,
    expected: Option<Identity>,
    mut layout: Layout,
    mut emit: impl FnMut(Entry) -> bool,
) -> io::Result<()> {
    let _mode = NoMediaDialogs::new();
    let source = parse(path)?;
    let dir = open(None, &source.nt, true)?;
    let before = dir.basic()?;
    if before.FileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)
        != FILE_ATTRIBUTE_DIRECTORY
        || links::recall(before.FileAttributes, 0)
    {
        return Err(io::Error::other(
            "Keine lokale Ordnerauflistung möglich – Verweis oder Abrufrisiko",
        ));
    }
    let mut context = Context::new(&source, &dir);
    if let Some(identity) = expected
        && context.parent != Some(identity)
    {
        return Err(io::Error::other(
            "Ordner oder Volume zwischenzeitlich ausgetauscht – Inhalt ausgelassen",
        ));
    }
    let mut buffer = vec![0u64; 8192];
    let mut first = true;
    loop {
        match dir.query(layout.class(first), &mut buffer) {
            Ok(()) => {}
            Err(e) if e.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) => break,
            Err(e) if first && unsupported(&e) => {
                layout = layout.fallback().ok_or(e)?;
                continue;
            }
            Err(e) => return Err(e),
        }
        first = false;
        let mut rest = bytes(&buffer);
        while !rest.is_empty() {
            if let Some(item) = records::item(&mut rest, layout)?
                && !emit(context.child(&dir, item))
            {
                return Ok(());
            }
        }
    }
    if dir.basic()?.ChangeTime != before.ChangeTime {
        return Err(io::Error::other(
            "Ordner während der Erfassung geändert – Inhalt erneut prüfen",
        ));
    }
    Ok(())
}
