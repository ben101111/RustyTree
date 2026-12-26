//! Lokaler API-Vergleich für Windows 11 / NTFS.
//! Aufruf über fsProfile.ps1 nach Erzeugung der Referenzdaten.
//! Kein Teil des Produkts, keine Änderungen an den untersuchten Objekten.
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_ALL_INFORMATION, FILE_STAT_INFORMATION, FileAllInformation, FileStatInformation,
    NtQueryInformationFile,
};
use windows_sys::Win32::Foundation::{GENERIC_READ, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::{DeviceIoControl, IO_STATUS_BLOCK};
use windows_sys::Win32::System::Ioctl::{
    FSCTL_ENUM_USN_DATA, FSCTL_QUERY_USN_JOURNAL, IOCTL_STORAGE_QUERY_PROPERTY, MFT_ENUM_DATA_V0,
    PropertyStandardQuery, STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
    USN_JOURNAL_DATA_V0,
};

fn status(ok: i32) -> u32 {
    if ok == 0 {
        io::Error::last_os_error().raw_os_error().unwrap_or(-1) as u32
    } else {
        0
    }
}

fn usn(drive: u8) {
    if !drive.is_ascii_alphabetic() {
        return;
    }
    let root = [u16::from(drive), 58, 92, 0];
    // SAFETY: Nul-terminierter lokaler Laufwerksname.
    if unsafe { GetDriveTypeW(root.as_ptr()) }
        != windows_sys::Win32::System::WindowsProgramming::DRIVE_FIXED
    {
        return;
    }
    let path = [92, 92, 46, 92, u16::from(drive), 58, 0];
    for rights in [0, GENERIC_READ] {
        // SAFETY: Keine Schreibrechte, keine asynchrone E/A und keine
        // Änderung des USN-Journals. Alle Puffer leben bis zur Rückkehr.
        unsafe {
            let raw = CreateFileW(
                path.as_ptr(),
                rights,
                7,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            );
            if raw == INVALID_HANDLE_VALUE {
                println!(
                    "Volumezugriff 0x{rights:08X}, CreateFileW-Fehler {}",
                    status(0)
                );
                continue;
            }
            let device = OwnedHandle::from_raw_handle(raw);
            let mut n = 0;
            let mut journal = USN_JOURNAL_DATA_V0::default();
            let query = status(DeviceIoControl(
                device.as_raw_handle(),
                FSCTL_QUERY_USN_JOURNAL,
                null(),
                0,
                (&raw mut journal).cast(),
                size_of_val(&journal) as u32,
                &mut n,
                null_mut(),
            ));
            let param = MFT_ENUM_DATA_V0 {
                HighUsn: i64::MAX,
                ..Default::default()
            };
            // Nur Platz für die nächste Referenznummer. Es können weder
            // Dateinamen noch vollständige Journal-Einträge gelesen werden.
            let mut next = 0u64;
            let enumeration = status(DeviceIoControl(
                device.as_raw_handle(),
                FSCTL_ENUM_USN_DATA,
                (&raw const param).cast(),
                size_of_val(&param) as u32,
                (&raw mut next).cast(),
                size_of_val(&next) as u32,
                &mut n,
                null_mut(),
            ));
            let seek = STORAGE_PROPERTY_QUERY {
                PropertyId: StorageDeviceSeekPenaltyProperty,
                QueryType: PropertyStandardQuery,
                ..Default::default()
            };
            let mut result = [0u32; 3];
            let st = status(DeviceIoControl(
                device.as_raw_handle(),
                IOCTL_STORAGE_QUERY_PROPERTY,
                (&raw const seek).cast(),
                size_of_val(&seek) as u32,
                result.as_mut_ptr().cast(),
                size_of_val(&result) as u32,
                &mut n,
                null_mut(),
            ));
            println!(
                "Volumezugriff 0x{rights:08X}, Fehler QUERY_USN={query}, ENUM_USN={enumeration}, SeekPenalty={st}, Seek-Antwort {n} Bytes / {result:?}"
            );
        }
    }
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
struct Meta {
    id: i64,
    allocation: i64,
    logical: i64,
    links: u32,
    attr: u32,
    write: i64,
    change: i64,
}

fn separate(f: &File) -> io::Result<Meta> {
    let mut basic = FILE_BASIC_INFO::default();
    let mut standard = FILE_STANDARD_INFO::default();
    let mut id = FILE_ID_INFO::default();
    // SAFETY: Die drei SDK-Ausgaben liegen auf dem Stack. Das synchrone
    // Dateihandle gehört dem Aufrufer. Laufzeit des Borrows deckt den Aufruf.
    unsafe {
        if GetFileInformationByHandleEx(
            f.as_raw_handle(),
            FileBasicInfo,
            (&raw mut basic).cast(),
            size_of_val(&basic) as u32,
        ) == 0
            || GetFileInformationByHandleEx(
                f.as_raw_handle(),
                FileStandardInfo,
                (&raw mut standard).cast(),
                size_of_val(&standard) as u32,
            ) == 0
            || GetFileInformationByHandleEx(
                f.as_raw_handle(),
                FileIdInfo,
                (&raw mut id).cast(),
                size_of_val(&id) as u32,
            ) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    if id.FileId.Identifier[8..] != [0; 8] {
        return Err(io::Error::other("Kein NTFS-Vergleich möglich"));
    }
    Ok(Meta {
        id: i64::from_le_bytes(id.FileId.Identifier[..8].try_into().unwrap()),
        allocation: standard.AllocationSize,
        logical: standard.EndOfFile,
        links: standard.NumberOfLinks,
        attr: basic.FileAttributes,
        write: basic.LastWriteTime,
        change: basic.ChangeTime,
    })
}

fn stat(f: &File) -> Result<Meta, i32> {
    let mut m = FILE_STAT_INFORMATION::default();
    let mut iosb = IO_STATUS_BLOCK::default();
    // SAFETY: Synchroner Metadatenzugriff mit genau der SDK-Zielstruktur.
    let st = unsafe {
        NtQueryInformationFile(
            f.as_raw_handle(),
            &mut iosb,
            (&raw mut m).cast(),
            size_of_val(&m) as u32,
            FileStatInformation,
        )
    };
    if st != 0 || iosb.Information < size_of_val(&m) {
        return Err(st);
    }
    Ok(Meta {
        id: m.FileId,
        allocation: m.AllocationSize,
        logical: m.EndOfFile,
        links: m.NumberOfLinks,
        attr: m.FileAttributes,
        write: m.LastWriteTime,
        change: m.ChangeTime,
    })
}

#[repr(C)]
struct Full {
    first: FILE_ALL_INFORMATION,
    rest: [u16; 32768],
}

fn all(f: &File, out: &mut Full) -> Result<Meta, i32> {
    let mut iosb = IO_STATUS_BLOCK::default();
    // SAFETY: Zusatzpuffer nimmt das variable Ende des Dateinamens auf.
    let st = unsafe {
        NtQueryInformationFile(
            f.as_raw_handle(),
            &mut iosb,
            (out as *mut Full).cast(),
            size_of_val(out) as u32,
            FileAllInformation,
        )
    };
    if st != 0 || iosb.Information < size_of_val(&out.first) {
        return Err(st);
    }
    let s = out.first.StandardInformation;
    let b = out.first.BasicInformation;
    Ok(Meta {
        id: out.first.InternalInformation.IndexNumber,
        allocation: s.AllocationSize,
        logical: s.EndOfFile,
        links: s.NumberOfLinks,
        attr: b.FileAttributes,
        write: b.LastWriteTime,
        change: b.ChangeTime,
    })
}

fn run(root: &Path) -> io::Result<()> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if dir.symlink_metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            continue;
        }
        for elem in std::fs::read_dir(dir)? {
            let e = elem?;
            let m = e.metadata()?;
            if m.file_attributes()
                & (FILE_ATTRIBUTE_REPARSE_POINT
                    | FILE_ATTRIBUTE_OFFLINE
                    | FILE_ATTRIBUTE_RECALL_ON_OPEN
                    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
                != 0
            {
                continue;
            }
            if m.is_dir() {
                stack.push(e.path());
            } else {
                files.push(e.path());
            }
        }
    }
    let mut full = Full {
        first: FILE_ALL_INFORMATION::default(),
        rest: [0; 32768],
    };
    for run in 0..3 {
        let mut elapsed = [Duration::ZERO; 3];
        let mut errors = [0u32; 3];
        let mut mismatch = [0u32; 3];
        let mut open_time = Duration::ZERO;
        let mut stream_time = Duration::ZERO;
        let mut stream_buf = [0u64; 64];
        for (i, p) in files.iter().enumerate() {
            let start = Instant::now();
            let f = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
                .share_mode(7)
                .custom_flags(
                    FILE_FLAG_OPEN_NO_RECALL
                        | FILE_FLAG_OPEN_REPARSE_POINT
                        | FILE_FLAG_BACKUP_SEMANTICS,
                )
                .open(p)?;
            open_time += start.elapsed();
            let mut values = [None; 3];
            for v in 0..3 {
                // Startmethode pro Datei und Durchlauf rotieren.
                let mode = (i + run + v) % 3;
                let start = Instant::now();
                let result = match mode {
                    0 => Ok(separate(&f)?),
                    1 => stat(&f),
                    _ => all(&f, &mut full),
                };
                elapsed[mode] += start.elapsed();
                match result {
                    Ok(m) => values[mode] = Some(m),
                    Err(code) => {
                        if errors[mode] == 0 {
                            eprintln!("Variante {mode}, NTSTATUS 0x{code:X}");
                        }
                        errors[mode] += 1;
                    }
                }
            }
            for mode in [1, 2] {
                if values[mode].is_some() && values[mode] != values[0] {
                    mismatch[mode] += 1;
                }
            }
            let start = Instant::now();
            // SAFETY: 8-Byte-ausgerichteter Puffer, begrenzt auf 512 Bytes.
            let ok = unsafe {
                GetFileInformationByHandleEx(
                    f.as_raw_handle(),
                    FileStreamInfo,
                    stream_buf.as_mut_ptr().cast(),
                    size_of_val(&stream_buf) as u32,
                )
            };
            stream_time += start.elapsed();
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        let ns = |t: Duration| t.as_nanos() / files.len().max(1) as u128;
        println!(
            "{} Dateien / Lauf {} / ns je Datei, Open={}, (Basic+Standard+Id)={}, Stat={}, All={}, Stream={}, Fehler={errors:?}, abweichend={mismatch:?}",
            files.len(),
            run + 1,
            ns(open_time),
            ns(elapsed[0]),
            ns(elapsed[1]),
            ns(elapsed[2]),
            ns(stream_time)
        );
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let base = std::env::current_dir()?;
    if let Some(std::path::Component::Prefix(p)) = base.components().next()
        && let std::path::Prefix::Disk(drive) = p.kind()
    {
        usn(drive);
    }
    run(&base.join(r"qa\ref\Daten"))?;
    let group = base.join(r"qa\ref\Bestand\Gruppe-00");
    if group.exists() {
        run(&group)?;
    }
    Ok(())
}
