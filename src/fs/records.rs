//! Nicht vertrauenswürdige Längen aus Dateisystemtreibern prüfen. Eine
//! Antwort ist eine verkettete Liste innerhalb eines begrenzten Puffers.
use super::{
    Entry,
    native::{File, bytes},
    source::simple_name,
};
use std::io;
use std::mem::offset_of;
use windows_sys::Win32::Foundation::{
    ERROR_HANDLE_EOF, ERROR_INSUFFICIENT_BUFFER, ERROR_MORE_DATA,
};
use windows_sys::Win32::Storage::FileSystem::*;

pub(super) fn malformed() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Ungültige Metadaten vom Dateisystem",
    )
}

pub(super) fn field<const N: usize>(data: &[u8], at: usize) -> io::Result<[u8; N]> {
    data.get(at..)
        .and_then(|d| d.first_chunk())
        .copied()
        .ok_or_else(malformed)
}

fn dword(data: &[u8], at: usize) -> io::Result<u32> {
    Ok(u32::from_le_bytes(field(data, at)?))
}

fn length(data: &[u8], at: usize) -> io::Result<u64> {
    u64::try_from(i64::from_le_bytes(field(data, at)?)).map_err(|_| malformed())
}

fn pop<'a>(rest: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let next = dword(rest, 0)? as usize;
    if next == 0 {
        return Ok(std::mem::take(rest));
    }
    if !next.is_multiple_of(8) || next >= rest.len() {
        return Err(malformed());
    }
    let (current, more) = rest.split_at(next);
    *rest = more;
    Ok(current)
}

fn name(data: &[u8], start: usize, len: u32) -> io::Result<&[u8]> {
    if len == 0 || !len.is_multiple_of(2) {
        return Err(malformed());
    }
    data.get(start..)
        .and_then(|s| s.get(..len as usize))
        .ok_or_else(malformed)
}

pub(super) fn wide(s: &[u8]) -> Vec<u16> {
    s.as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes(*p))
        .collect()
}

pub(super) struct Item {
    pub entry: Entry,
    pub tag: u32,
    pub id: Option<[u8; 16]>,
    pub allocation: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    Extended,
    Full,
    Both,
}

impl Layout {
    pub fn fallback(self) -> Option<Self> {
        match self {
            Self::Extended => Some(Self::Full),
            Self::Full => Some(Self::Both),
            Self::Both => None,
        }
    }

    pub fn class(self, first: bool) -> FILE_INFO_BY_HANDLE_CLASS {
        match (self, first) {
            (Self::Extended, true) => FileIdExtdDirectoryRestartInfo,
            (Self::Extended, false) => FileIdExtdDirectoryInfo,
            (Self::Full, true) => FileFullDirectoryRestartInfo,
            (Self::Full, false) => FileFullDirectoryInfo,
            (Self::Both, true) => FileIdBothDirectoryRestartInfo,
            (Self::Both, false) => FileIdBothDirectoryInfo,
        }
    }
}

pub(super) fn item(rest: &mut &[u8], layout: Layout) -> io::Result<Option<Item>> {
    type E = FILE_ID_EXTD_DIR_INFO;
    type F = FILE_FULL_DIR_INFO;
    type B = FILE_ID_BOTH_DIR_INFO;
    // Die drei Windows-SDK-Layouts besitzen bis einschließlich EaSize denselben Kopf.
    const _: () = assert!(offset_of!(E, EaSize) == offset_of!(F, EaSize));
    const _: () = assert!(offset_of!(E, EaSize) == offset_of!(B, EaSize));
    let extended = layout == Layout::Extended;
    let raw = pop(rest)?;
    let start = match layout {
        Layout::Extended => offset_of!(E, FileName),
        Layout::Full => offset_of!(F, FileName),
        Layout::Both => offset_of!(B, FileName),
    };
    let n = name(raw, start, dword(raw, offset_of!(E, FileNameLength))?)?;
    if n == b".\0" || n == b".\0.\0" {
        return Ok(None);
    }
    let name = wide(n);
    if !simple_name(&name) {
        return Err(malformed());
    }
    let attr = dword(raw, offset_of!(E, FileAttributes))?;
    let logical = if attr & FILE_ATTRIBUTE_DIRECTORY == 0 {
        length(raw, offset_of!(E, EndOfFile))?
    } else {
        0
    };
    let allocation = length(raw, offset_of!(E, AllocationSize)).ok();
    let modified = length(raw, offset_of!(E, LastWriteTime)).unwrap_or(0);
    let tag = if extended {
        dword(raw, offset_of!(E, ReparsePointTag))?
    } else {
        0
    };
    let id = if extended {
        Some(field(raw, offset_of!(E, FileId))?)
    } else {
        None
    };
    Ok(Some(Item {
        entry: Entry {
            name,
            attr,
            logical,
            modified,
            ..Entry::default()
        },
        tag,
        id,
        allocation,
    }))
}

/// Kein Hauptstrom in der Summe der benannten $DATA-Ströme.
/// Kleine residente Zuordnungen gehen mit dem NTFS-Messwert ein.
fn ads(mut rest: &[u8], main: Option<(u64, u64)>) -> io::Result<u64> {
    type S = FILE_STREAM_INFO;
    const DATA: &[u8] = b":\0$\0D\0A\0T\0A\0";
    let mut total = 0u64;
    let mut seen = false;
    while !rest.is_empty() {
        let rec = pop(&mut rest)?;
        let n = name(
            rec,
            offset_of!(S, StreamName),
            dword(rec, offset_of!(S, StreamNameLength))?,
        )?;
        let size = length(rec, offset_of!(S, StreamSize))?;
        let allocation = length(rec, offset_of!(S, StreamAllocationSize))?;
        if !n.starts_with(b":\0") || n.len() <= DATA.len() {
            return Err(malformed());
        }
        if !n[n.len() - DATA.len()..].eq_ignore_ascii_case(DATA) {
            // Metadaten wie $INDEX_ALLOCATION gehören nicht zu $DATA.
            continue;
        }
        if n.len() == DATA.len() + 2 {
            if seen || main.is_some_and(|m| m != (size, allocation)) {
                return Err(io::Error::other(
                    "Hauptstrom während der Erfassung geändert",
                ));
            }
            seen = true;
        } else {
            total = total.checked_add(allocation).ok_or_else(malformed)?;
        }
    }
    if main.is_some() && !seen {
        return Err(malformed());
    }
    Ok(total)
}

pub(super) fn stream_bytes(
    h: &File,
    buf: &mut Vec<u64>,
    main: Option<(u64, u64)>,
) -> io::Result<u64> {
    loop {
        match h.query(FileStreamInfo, buf) {
            Ok(()) => return ads(bytes(buf), main),
            Err(e) if e.raw_os_error() == Some(ERROR_HANDLE_EOF as i32) && main.is_none() => {
                return Ok(0);
            }
            Err(e)
                if matches!(
                    e.raw_os_error().map(|n| n as u32),
                    Some(ERROR_MORE_DATA | ERROR_INSUFFICIENT_BUFFER)
                ) =>
            {
                if buf.len() >= (16 << 20) / size_of::<u64>() {
                    return Err(io::Error::other("Stromliste größer als 16 MiB"));
                }
                let more = buf.len();
                buf.try_reserve_exact(more)
                    .map_err(|_| io::Error::other("Zu wenig Speicher für Stromliste"))?;
                buf.resize(more * 2, 0);
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_bad_lengths_and_offsets() {
        for n in 0..128 {
            let r = vec![0u8; n];
            assert!(item(&mut r.as_slice(), Layout::Extended).is_err());
            assert!(ads(&r, Some((0, 0))).is_err());
        }
        for offset in [1u32, 3, 5, 64, 128, u32::MAX] {
            let mut r = [0u8; 64];
            r[..4].copy_from_slice(&offset.to_le_bytes());
            assert!(pop(&mut r.as_slice()).is_err());
        }
    }
}
