//! Verweise und abrufgefährdete Objekte bleiben Blätter.
use super::Entry;
use super::native::{File, open};
use super::records::{field, malformed, wide};
use super::source::{Source, fixed, simple_name};
use std::io;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::SystemServices::*;

fn cloud(tag: u32) -> bool {
    tag & !IO_REPARSE_TAG_CLOUD_MASK == IO_REPARSE_TAG_CLOUD
        || matches!(
            tag,
            IO_REPARSE_TAG_ONEDRIVE | IO_REPARSE_TAG_FILE_PLACEHOLDER
        )
}

pub(super) fn recall(attr: u32, tag: u32) -> bool {
    attr & (FILE_ATTRIBUTE_RECALL_ON_OPEN
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
        | FILE_ATTRIBUTE_OFFLINE)
        != 0
        || cloud(tag)
        || matches!(tag, IO_REPARSE_TAG_HSM | IO_REPARSE_TAG_HSM2)
}

pub(super) fn offline(e: &mut Entry, tag: u32, allocation: Option<u64>) {
    e.skip = true;
    e.kind = if cloud(tag) {
        "Cloud-Platzhalter"
    } else {
        "Offline / Abruf möglich"
    }
    .into();
    e.issue = if e.attr & FILE_ATTRIBUTE_DIRECTORY != 0 {
        format!("{} – zum Schutz vor einem Abruf ausgelassen", e.kind)
    } else {
        e.allocated = allocation;
        format!(
            "{} – nur Verzeichnisdaten, lokale Belegung und Zusatzströme nicht am Handle geprüft",
            e.kind
        )
    };
}

/// REPARSE_DATA_BUFFER. Offset und Länge beziehen sich in Bytes auf
/// PathBuffer, nicht auf den Struktur- oder Unionsanfang.
fn substitute(data: &[u8], tag: u32) -> io::Result<(Vec<u16>, bool)> {
    if u32::from_le_bytes(field(data, 0)?) != tag {
        return Err(malformed());
    }
    let body_len = usize::from(u16::from_le_bytes(field(data, 4)?));
    let body = data.get(8..8 + body_len).ok_or_else(malformed)?;
    let offset = usize::from(u16::from_le_bytes(field(body, 0)?));
    let length = usize::from(u16::from_le_bytes(field(body, 2)?));
    if !offset.is_multiple_of(2) || !length.is_multiple_of(2) || length == 0 {
        return Err(malformed());
    }
    let (base, relative) = if tag == IO_REPARSE_TAG_SYMLINK {
        (12, u32::from_le_bytes(field(body, 8)?) & 1 != 0)
    } else {
        (8, false)
    };
    let span = body
        .get(base + offset..base + offset + length)
        .ok_or_else(malformed)?;
    Ok((wide(span), relative))
}

fn is_volume(target: &[u16]) -> bool {
    let n = String::from_utf16_lossy(target).to_ascii_lowercase();
    let Some(guid) = n
        .strip_prefix(r"\??\volume{")
        .and_then(|s| s.strip_suffix(r"}\"))
    else {
        return false;
    };
    guid.len() == 36
        && guid.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

fn local_target(src: &Source, target: &[u16], relative: bool) -> Option<Vec<u16>> {
    if !fixed(&src.root) {
        return None;
    }
    let sep = b'\\' as u16;
    let mut path = if relative {
        src.nt.clone()
    } else {
        let start = src.nt.get(..7)?;
        let head = target.get(..7)?;
        if head[..4] != start[..4]
            || head[5..] != start[5..]
            || head[4] > 127
            || !(head[4] as u8).eq_ignore_ascii_case(&(start[4] as u8))
        {
            return None;
        }
        start.to_vec()
    };
    let tail = if relative { target } else { target.get(7..)? };
    if tail.first() == Some(&sep) {
        return None;
    }
    for part in tail.split(|c| *c == sep) {
        if part.is_empty() || part == [46] {
            continue;
        }
        if part == [46, 46] {
            if path.len() <= 7 {
                return None;
            }
            path.truncate(path.iter().rposition(|c| *c == sep)?.max(7));
        } else {
            if !simple_name(part) {
                return None;
            }
            if path.last() != Some(&sep) {
                path.push(sep);
            }
            path.extend_from_slice(part);
        }
    }
    Some(path)
}

fn classify(h: &File, src: &Source, tag: u32) -> io::Result<(&'static str, &'static str)> {
    let (target, relative) = substitute(&h.reparse()?, tag)?;
    if tag == IO_REPARSE_TAG_MOUNT_POINT && is_volume(&target) {
        return Ok(("Volume-Mountpoint", "anderes Volume nicht betreten"));
    }
    let kind = if tag == IO_REPARSE_TAG_MOUNT_POINT {
        "Junction"
    } else {
        "Symbolischer Link"
    };
    let Some(target) = local_target(src, &target, relative) else {
        return Ok((kind, "Ziel nicht geprüft, Verweis nicht verfolgt"));
    };
    // Nur ein Existenztest auf demselben lokalen Laufwerk. Kein Listing,
    // kein Auflösen weiterer Verweise, keine Prüfung entfernter Ziele.
    let msg = match open(None, &target, false) {
        Ok(_)
            if src.nt.starts_with(&target)
                && (src.nt.len() == target.len()
                    || src.nt[target.len()] == 92
                    || target.len() == 7) =>
        {
            "zeigt auf übergeordneten Ordner, nicht verfolgt"
        }
        Ok(_) => "Ziel vorhanden, nicht verfolgt",
        Err(e) if e.kind() == io::ErrorKind::NotFound => "defekt – Ziel fehlt, nicht verfolgt",
        Err(_) => "Ziel nicht prüfbar, nicht verfolgt",
    };
    Ok((kind, msg))
}

pub(super) fn mark(e: &mut Entry, h: &File, src: &Source, tag: u32) {
    match tag {
        IO_REPARSE_TAG_MOUNT_POINT | IO_REPARSE_TAG_SYMLINK => {
            e.skip = true;
            match classify(h, src, tag) {
                Ok((kind, msg)) => {
                    e.kind = kind.into();
                    e.issue = format!("{kind} – {msg}");
                }
                Err(err) => {
                    e.kind = if tag == IO_REPARSE_TAG_SYMLINK {
                        "Symbolischer Link"
                    } else {
                        "Junction / Mountpoint"
                    }
                    .into();
                    e.issue = format!("{} – Verweis nicht lesbar ({err}), nicht verfolgt", e.kind);
                }
            }
        }
        _ => {
            e.kind = match tag {
                IO_REPARSE_TAG_WOF => "Windows-Komprimierung".into(),
                IO_REPARSE_TAG_DEDUP => "Deduplizierung".into(),
                IO_REPARSE_TAG_APPEXECLINK => "App-Verweis".into(),
                _ => format!("Reparse-Punkt 0x{tag:08X}"),
            };
            e.skip = true;
            e.issue = format!(
                "{} – nur eigene Metadaten, Ziel und geteilte Bereiche nicht erfasst",
                e.kind
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simulated_cloud_is_left_closed() {
        for tag in [
            IO_REPARSE_TAG_CLOUD,
            IO_REPARSE_TAG_CLOUD_A,
            IO_REPARSE_TAG_ONEDRIVE,
        ] {
            assert!(recall(FILE_ATTRIBUTE_REPARSE_POINT, tag));
            let mut e = Entry {
                logical: 10_000,
                ..Entry::default()
            };
            offline(&mut e, tag, Some(0));
            assert_eq!(e.logical, 10_000);
            assert_eq!(e.allocated, Some(0));
            assert!(e.ads.is_none() && e.skip && !e.issue.is_empty());
        }
        assert!(recall(FILE_ATTRIBUTE_RECALL_ON_OPEN, 0));
        assert!(recall(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, 0));
        assert!(!recall(
            FILE_ATTRIBUTE_REPARSE_POINT,
            IO_REPARSE_TAG_MOUNT_POINT
        ));
    }

    #[test]
    fn mountpoint_format() {
        let guid = r"\??\Volume{00000000-1111-2222-3333-444444444444}\";
        assert!(is_volume(&guid.encode_utf16().collect::<Vec<_>>()));
        assert!(!is_volume(
            &format!("{guid}foo").encode_utf16().collect::<Vec<_>>()
        ));
    }

    #[test]
    fn remote_and_other_volume_targets_are_never_probed() {
        use super::super::source::parse;
        use std::path::Path;
        let remote = parse(Path::new(r"\\host\share\branch")).unwrap();
        let local = parse(Path::new(r"C:\branch")).unwrap();
        for (target, relative) in [
            (r"\??\UNC\netz\freigabe\Extern", false),
            (r"\??\Z:\Extern", false),
            (r"\Device\Harddisk0", false),
            (r"\\netz\freigabe", true),
            (r"Datei:Strom", true),
            (r"C:\Extern", true),
        ] {
            let target: Vec<_> = target.encode_utf16().collect();
            assert!(local_target(&local, &target, relative).is_none());
            assert!(local_target(&remote, &target, relative).is_none());
        }
    }
}
