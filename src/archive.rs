//! Local snapshots and reports. The UI starts this work on a background
//! thread at the user's request. No path stored in the index is opened.
mod comparison;
mod report;
mod snapshot;

pub(crate) use comparison::compare_view;
pub use comparison::{Change, ChangeKind, compare};
pub use report::{Format, GroupRow, Scope, export};
pub use snapshot::{load, save};

use crate::i18n::{cancelled, text};
use crate::model::Index;
use std::fs::{File, OpenOptions};

use std::io;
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
        Err(io::Error::new(io::ErrorKind::Interrupted, cancelled()))
    } else {
        Ok(())
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn no_memory(_: std::collections::TryReserveError) -> io::Error {
    io::Error::new(io::ErrorKind::OutOfMemory, crate::i18n::low_memory())
}

/// Validate exact native sibling names under one directory at a time.
/// The temporary map borrows names from the existing UTF-16 pool.
fn children<'a>(
    index: &'a Index,
    id: u32,
    cancel: &AtomicBool,
) -> io::Result<std::collections::HashMap<&'a [u16], u32>> {
    let mut map = std::collections::HashMap::new();
    let mut len = 0;
    for _ in index.children(id) {
        check(cancel)?;
        len += 1;
    }
    map.try_reserve(len).map_err(no_memory)?;
    for child in index.children(id) {
        check(cancel)?;
        if map.insert(index.name(child), child).is_some() {
            return Err(invalid(crate::i18n::snapshot_duplicate()));
        }
    }
    Ok(map)
}

fn validate_names(index: &Index, cancel: &AtomicBool) -> io::Result<u32> {
    let mut units = 0usize;
    for (i, n) in index.nodes.iter().enumerate() {
        check(cancel)?;
        if i != 0 {
            units += index.name(i as u32).len();
        }
        if n.is_dir() {
            children(index, i as u32, cancel)?;
        }
    }
    u32::try_from(units).map_err(|_| invalid(crate::i18n::too_many_names()))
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

/// Reject devices, named pipes and alternate streams. Opening "file:report"
/// would change an existing file even with CREATE_NEW.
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
            crate::i18n::regular_file(),
        ));
    }
    Ok(())
}

fn write_new(
    path: &Path,
    cancel: &AtomicBool,
    write: impl FnOnce(&File) -> io::Result<()>,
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
                text(
                    "This file already exists. Choose a different name.",
                    "Datei existiert bereits. Bitte einen anderen Namen wählen.",
                ),
            ),
            _ => e,
        })?;
    let result = (|| {
        write(&file)?;
        check(cancel)?;
        file.sync_all()?;
        check(cancel)
    })();
    if let Err(e) = result {
        // SAFETY: File owns the new exclusive handle with DELETE rights.
        // The synchronous call borrows this struct only for its duration.
        // Cleanup never resolves the destination path a second time.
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
                format!(
                    "{e} · {}",
                    text(
                        "Check the incomplete output file",
                        "Unvollständige Ausgabedatei prüfen"
                    )
                ),
            ));
        }
        return Err(e);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn simulated_disk_full_removes_only_the_new_file() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "{}-Volume-{}-{}",
            crate::PRODUCT,
            std::process::id(),
            crate::model::now()
        ));
        std::fs::create_dir(&dir)?;
        let cancel = AtomicBool::new(false);
        let path = dir.join("Messung.csv");
        let problem = write_new(&path, &cancel, |mut file| {
            file.write_all(b"prefix")?;
            Err(io::Error::from_raw_os_error(112))
        })
        .unwrap_err();
        assert_eq!(problem.raw_os_error(), Some(112));
        assert!(!path.try_exists()?);
        write_new(&path, &cancel, |mut file| file.write_all(b"Original"))?;
        assert_eq!(
            write_new(&path, &cancel, |_| panic!("existing file reopened"))
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(std::fs::read(&path)?, b"Original");
        std::fs::remove_file(path)?;
        std::fs::remove_dir(dir)
    }
}
