//! Lokale Bestandsdateien und Berichte. Nur auf ausdrücklichen Benutzerwunsch
//! aus einem Hintergrundthread aufrufen. Kein Datenpfad im Index wird geöffnet.
mod comparison;
mod report;
mod snapshot;

pub use comparison::{Change, ChangeKind, compare};
pub use report::{Format, GroupRow, Scope, export};
pub use snapshot::{load, save};

use crate::model::Index;
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, BufWriter, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, Prefix};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::GENERIC_WRITE;
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle,
};

const BUFFER: usize = 128 * 1024;

fn check(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(io::Error::new(io::ErrorKind::Interrupted, "Abgebrochen"))
    } else {
        Ok(())
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn no_memory(_: std::collections::TryReserveError) -> io::Error {
    io::Error::new(io::ErrorKind::OutOfMemory, "Zu wenig Speicher")
}

/// Transient exact-name table shared by validation and comparison. Store
/// node numbers only. The existing index owns both names and parents.
struct Names<'a> {
    index: &'a Index,
    hash: RandomState,
    slots: Vec<u32>,
}

impl<'a> Names<'a> {
    fn new(index: &'a Index, cancel: &AtomicBool) -> io::Result<Self> {
        // The root (0) is never inserted and doubles as the empty sentinel.
        // Two slots per node guarantee a terminating empty slot, even if all
        // hashes collide. RandomState avoids predictable input clustering.
        let count = index.nodes.len().max(1) * 2;
        let mut slots = Vec::new();
        slots.try_reserve_exact(count).map_err(no_memory)?;
        slots.resize(count, 0);
        let mut names = Self {
            index,
            hash: RandomState::new(),
            slots,
        };
        for (id, node) in index.nodes.iter().enumerate().skip(1) {
            check(cancel)?;
            let slot = names.slot(node.parent, index.name(id as u32));
            if names.slots[slot] != 0 {
                return Err(invalid("Ein Pfad kommt mehrfach im Bestand vor"));
            }
            names.slots[slot] = id as u32;
        }
        Ok(names)
    }

    fn slot(&self, parent: u32, name: &[u16]) -> usize {
        let mut i = self.hash.hash_one((parent, name)) as usize % self.slots.len();
        loop {
            let id = self.slots[i];
            if id == 0 || (self.index.node(id).parent == parent && self.index.name(id) == name) {
                return i;
            }
            i += 1;
            if i == self.slots.len() {
                i = 0;
            }
        }
    }

    fn get(&self, parent: u32, name: &[u16]) -> Option<u32> {
        let id = self.slots[self.slot(parent, name)];
        (id != 0).then_some(id)
    }
}

fn device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "AUX" | "NUL" | "CON" | "PRN" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|n| {
            matches!(
                n,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

/// Keine Geräte, Named Pipes oder Datenströme als Ziel. Insbesondere wäre
/// "Datei:Bericht" trotz CREATE_NEW eine Änderung an einer vorhandenen Datei.
fn document_path(path: &Path) -> io::Result<()> {
    if path.file_name().is_none()
        || path.components().any(|part| match part {
            Component::Prefix(prefix) => match prefix.kind() {
                Prefix::DeviceNS(_) | Prefix::Verbatim(_) => true,
                Prefix::UNC(_, share) | Prefix::VerbatimUNC(_, share) => {
                    share.eq_ignore_ascii_case("pipe") || share.eq_ignore_ascii_case("mailslot")
                }
                _ => false,
            },
            Component::Normal(name) => {
                let name = name.to_string_lossy();
                name.contains([':', '\0']) || device_name(&name)
            }
            _ => false,
        })
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Bitte eine reguläre Datei wählen",
        ));
    }
    Ok(())
}

fn write_new(
    path: &Path,
    cancel: &AtomicBool,
    write: impl FnOnce(&mut BufWriter<&File>) -> io::Result<()>,
) -> io::Result<()> {
    check(cancel)?;
    document_path(path)?;
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .access_mode(GENERIC_WRITE | DELETE)
        .share_mode(0)
        .open(path)
        .map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => io::Error::new(
                e.kind(),
                "Datei existiert bereits. Bitte einen anderen Namen wählen.",
            ),
            _ => e,
        })?;
    let result = (|| {
        let mut buf = BufWriter::with_capacity(BUFFER, &file);
        write(&mut buf)?;
        buf.flush()?;
        file.sync_all()?;
        check(cancel)
    })();
    if let Err(e) = result {
        // SAFETY: File hält das exklusive, eben erzeugte Handle mit DELETE.
        // Der synchrone Aufruf borgt genau diese Struktur für seine Dauer.
        // Kein Pfad wird für die Bereinigung ein zweites Mal aufgelöst.
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        let success = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                std::ptr::from_ref(&info).cast(),
                size_of_val(&info) as u32,
            )
        };
        if success == 0 {
            return Err(io::Error::new(
                e.kind(),
                format!("{e} · Unvollständige Ausgabedatei prüfen"),
            ));
        }
        return Err(e);
    }
    Ok(())
}
