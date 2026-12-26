//! Quellen und Volumeinformationen. Nur ausgewählte UNC-Freigaben werden abgefragt.
use super::native::{NoMediaDialogs, open};
use super::{Drive, Volume};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, Prefix};
use std::ptr::null_mut;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::WindowsProgramming::{
    DRIVE_FIXED, DRIVE_NO_ROOT_DIR, DRIVE_REMOTE, DRIVE_UNKNOWN,
};

/// \\?\C:\... und \\?\UNC\Server\Freigabe\... erhalten die gleichen
/// UTF-16-Codeeinheiten wie gewöhnliche absolute Laufwerks- und UNC-Pfade.
pub(super) struct Source {
    pub root: Vec<u16>,
    pub nt: Vec<u16>,
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "Absoluten Ordnerpfad oder UNC-Freigabe angeben",
    )
}
const SEP: u16 = b'\\' as u16;

pub(super) fn simple_name(name: &[u16]) -> bool {
    !name.is_empty()
        && name != [46]
        && name != [46, 46]
        && !name.iter().any(|c| matches!(*c, 0 | 47 | 58 | 92))
}

pub(super) fn parse(path: &Path) -> io::Result<Source> {
    if !path.is_absolute() {
        return Err(invalid());
    }
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(invalid());
    };
    let mut nt = Vec::new();
    nt.extend(r"\??\".encode_utf16());
    let mut root = Vec::new();
    match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) if letter.is_ascii_alphabetic() => {
            root.extend([letter.to_ascii_uppercase() as u16, b':' as u16, SEP]);
            nt.extend_from_slice(&root);
        }
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            let server: Vec<_> = server.encode_wide().collect();
            let share: Vec<_> = share.encode_wide().collect();
            if !simple_name(&server)
                || !simple_name(&share)
                || matches!(
                    String::from_utf16_lossy(&share)
                        .to_ascii_lowercase()
                        .as_str(),
                    "mailslot" | "pipe"
                )
            {
                return Err(invalid());
            }
            root.extend([SEP, SEP]);
            root.extend_from_slice(&server);
            root.push(SEP);
            root.extend_from_slice(&share);
            root.push(SEP);
            nt.extend(r"UNC\".encode_utf16());
            nt.extend_from_slice(&root[2..]);
        }
        _ => return Err(invalid()),
    }
    let root_len = nt.len();
    for c in components {
        match c {
            Component::Normal(name) => {
                if nt.len() > root_len {
                    nt.push(SEP);
                }
                let start = nt.len();
                nt.extend(name.encode_wide());
                if !simple_name(&nt[start..]) {
                    return Err(invalid());
                }
            }
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir if nt.len() > root_len && !prefix.kind().is_verbatim() => {
                let split = nt.iter().rposition(|c| *c == SEP).ok_or_else(invalid)?;
                nt.truncate(split.max(root_len));
            }
            _ => return Err(invalid()),
        }
    }
    root.push(0);
    Ok(Source { root, nt })
}

pub(super) fn fixed(root: &[u16]) -> bool {
    // SAFETY: Nur nul-terminierte native Laufwerkswurzeln.
    root.len() == 4
        && root[3] == 0
        && local_letter(root[0])
        && unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
}

fn local_device(target: &str) -> bool {
    let target = target.to_ascii_lowercase();
    [
        r"\device\harddiskvolume",
        r"\device\cdrom",
        r"\device\floppy",
        r"\device\ramdisk",
    ]
    .iter()
    .any(|prefix| {
        target
            .strip_prefix(prefix)
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|c| c.is_ascii_digit()))
    })
}

/// Ausschließlich die lokale DOS-Zuordnung lesen. Unbekannte Umleitungen
/// erst bei expliziter Auswahl untersuchen, auch bei getrennten Netzlaufwerken.
fn local_letter(c: u16) -> bool {
    let name = [c, b':' as u16, 0];
    let mut device = [0u16; 512];
    // SAFETY: Nul-terminierter Name und lokaler, begrenzter Ausgabepuffer.
    let len = unsafe { QueryDosDeviceW(name.as_ptr(), device.as_mut_ptr(), device.len() as u32) };
    len != 0 && local_device(&terminated(&device))
}

fn remote(root: &[u16]) -> bool {
    if root.len() != 4 || root[3] != 0 {
        return true;
    }
    // SAFETY: Nul-terminierter Laufwerksname, kein Auflisten von Netzwerkzielen.
    matches!(
        unsafe { GetDriveTypeW(root.as_ptr()) },
        DRIVE_REMOTE | DRIVE_NO_ROOT_DIR | DRIVE_UNKNOWN
    )
}

/// Nur vorhandene Buchstaben. Der Aufrufer fragt Details entfernter Quellen
/// separat und erst nach Auswahl an.
pub fn drives() -> Vec<Drive> {
    let _mode = NoMediaDialogs::new();
    // SAFETY: Abfrage ohne Zeigerparameter.
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| {
            let c = b'A' + i;
            Drive {
                root: format!("{}:\\", c as char),
                remote: !local_letter(u16::from(c)),
            }
        })
        .collect()
}

fn terminated(chars: &[u16]) -> String {
    let len = chars.iter().position(|c| *c == 0).unwrap_or(chars.len());
    String::from_utf16_lossy(&chars[..len])
}

fn space(src: &Source) -> io::Result<(u64, u64, u64)> {
    let mut info = DISK_SPACE_INFORMATION::default();
    // SAFETY: Die Wurzel endet mit Slash und NUL, Ausgabe ist die SDK-Struktur.
    if unsafe { GetDiskSpaceInformationW(src.root.as_ptr(), &mut info) } >= 0 {
        let unit = u64::from(info.BytesPerSector) * u64::from(info.SectorsPerAllocationUnit);
        let size = |units: u64| {
            units
                .checked_mul(unit)
                .ok_or_else(|| io::Error::other("Volumewert zu groß"))
        };
        if unit != 0 && info.ActualTotalAllocationUnits >= info.ActualAvailableAllocationUnits {
            return Ok((
                size(info.ActualTotalAllocationUnits)?,
                size(info.ActualAvailableAllocationUnits)?,
                size(info.CallerAvailableAllocationUnits)?,
            ));
        }
    }
    // Ältere Dateisystemtreiber. Der Gesamtwert kann kontingentabhängig sein.
    let (mut total, mut free, mut available) = (0, 0, 0);
    // SAFETY: Drei voneinander unabhängige 64-Bit-Ausgaben, Wurzel wie oben.
    if unsafe { GetDiskFreeSpaceExW(src.root.as_ptr(), &mut available, &mut total, &mut free) } == 0
    {
        return Err(io::Error::last_os_error());
    }
    if total < free || free != available {
        return Err(io::Error::other(
            "Benutzerkontingent – tatsächliche Volumekapazität unbekannt",
        ));
    }
    Ok((total, free, available))
}

/// Nur die Wurzel des Datenträgers abfragen. Keine Auflösung von Unterordnern.
pub fn volume(path: &Path) -> io::Result<Volume> {
    let _mode = NoMediaDialogs::new();
    let src = parse(path)?;
    let (total, free, available) = space(&src)?;
    let (mut label, mut fs, mut serial) = ([0u16; 261], [0u16; 261], 0);
    // SAFETY: Nul-terminierte Wurzel und zwei eigene UTF-16-Puffer.
    if unsafe {
        GetVolumeInformationW(
            src.root.as_ptr(),
            label.as_mut_ptr(),
            label.len() as u32,
            &mut serial,
            null_mut(),
            null_mut(),
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let remote = remote(&src.root);
    let id = open(None, &src.nt, false).and_then(|h| h.id()).ok();
    Ok(Volume {
        root: terminated(&src.root),
        label: terminated(&label),
        fs: terminated(&fs),
        total,
        free,
        available,
        serial: id.map_or(u64::from(serial), |i| i.VolumeSerialNumber),
        remote,
    })
}

/// Optionaler Gerätehinweis, kein Geschwindigkeitstest. Keine Leserechte
/// am Volume anfordern. Bei Netz- und Wechselmedien keine Geräteabfrage.
pub fn seek_penalty(path: &Path) -> Option<bool> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{
        DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
        STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
    };
    let _mode = NoMediaDialogs::new();
    let source = parse(path).ok()?;
    if !fixed(&source.root) {
        return None;
    }
    let path = [SEP, SEP, b'.' as u16, SEP, source.root[0], b':' as u16, 0];
    // SAFETY: Nul-terminierter lokaler Volumename. Zugriff 0 erlaubt
    // ausschließlich Metadaten. Erfolg überträgt Besitz an OwnedHandle.
    let raw = unsafe {
        CreateFileW(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: Einmalige Übernahme des eben geöffneten Handles.
    let drive = unsafe { OwnedHandle::from_raw_handle(raw) };
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    // INTEGER-Puffer statt Rust-bool im Treiber-Ausgabefeld. Auch bei einer
    // unerwarteten Antwort wird kein ungültiger bool-Wert konstruiert.
    let mut result = [0u32; 3];
    const _: () = assert!(size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() == size_of::<[u32; 3]>());
    let mut returned = 0;
    let size = size_of_val(&result) as u32;
    // SAFETY: Synchroner IOCTL, genau die beiden SDK-Strukturen und
    // deren tatsächliche Größen. Keine Zeiger werden aufbewahrt.
    let ok = unsafe {
        DeviceIoControl(
            drive.as_raw_handle(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&raw const query).cast(),
            size_of_val(&query) as u32,
            (&raw mut result).cast(),
            size,
            &mut returned,
            null_mut(),
        )
    };
    (ok != 0 && returned >= size && result[1] >= size).then_some(result[2] & 0xff != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_eager_checks_on_network_or_indirect_drives() {
        assert!(local_device(r"\Device\HarddiskVolume12"));
        assert!(local_device(r"\Device\CdRom0"));
        for target in [
            r"\Device\Mup\Host\Freigabe",
            r"\Device\LanmanRedirector\X:",
            r"\??\UNC\Host\Freigabe",
            r"\??\C:\Verweis",
            r"\Device\HarddiskVolume1\Unterordner",
            r"\Device\UnbekannterTreiber",
            "",
        ] {
            assert!(!local_device(target));
        }
    }
}
