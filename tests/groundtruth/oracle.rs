//! Langsame Referenz für stabile, lokal erzeugte NTFS-Testdaten.
//!
//! Dieser Pfad kennt weder Knoten noch Messregeln des Produktcodes. Die Summe
//! wird unmittelbar bei jeder Beobachtung gebildet. Das HashSet beantwortet nur,
//! ob eine lokale NTFS-Datei bereits vorkam, ohne Eigentümer im Baum zu wählen.
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows_sys::Win32::Foundation::{
    ERROR_HANDLE_EOF, GetLastError, HANDLE, INVALID_HANDLE_VALUE, SetLastError,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_ATTRIBUTE_SPARSE_FILE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_STANDARD_INFO, FileStandardInfo, FindClose, FindFirstStreamW,
    FindNextStreamW, FindStreamInfoStandard, GetCompressedFileSizeW, GetFileInformationByHandle,
    GetFileInformationByHandleEx, WIN32_FIND_STREAM_DATA,
};

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub struct Totals {
    pub files: u64,
    pub folders: u64,
    pub identities: u64,
    pub logical: u64,
    pub allocated: u64,
    pub unique: u64,
    pub streams: u64,
    pub skipped: u64,
}

#[derive(Debug)]
pub struct FileSize {
    pub logical: u64,
    pub allocated: u64,
    pub streams: u64,
    pub links: u32,
    pub id: (u32, u64),
}

fn plus(total: &mut u64, amount: u64) {
    *total = total
        .checked_add(amount)
        .expect("Referenzsumme außerhalb von u64");
}

fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

fn path_wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn allocation(path: &Path, file: &File, attr: u32) -> io::Result<u64> {
    if attr & (FILE_ATTRIBUTE_SPARSE_FILE | FILE_ATTRIBUTE_COMPRESSED) != 0 {
        let wide = path_wide(path);
        let mut high = 0;
        // SAFETY: Pfad ist NUL-terminiert und stammt aus kontrolliertem Bestand
        // ohne verfolgte Verweise. Der Rückgabewert 0xffffffff ist mehrdeutig.
        let low = unsafe {
            SetLastError(0);
            let result = GetCompressedFileSizeW(wide.as_ptr(), &mut high);
            if result == u32::MAX && GetLastError() != 0 {
                return Err(io::Error::last_os_error());
            }
            result
        };
        Ok((u64::from(high) << 32) | u64::from(low))
    } else {
        // GetCompressedFileSizeW liefert für normale NTFS-Dateien die logische
        // Länge. Dafür explizit AllocationSize am jeweiligen Stream abfragen.
        let mut standard = FILE_STANDARD_INFO::default();
        // SAFETY: fester, vollständig beschreibbarer Ausgabepuffer, synchroner
        // Aufruf, File hält das geborgte Handle bis nach dessen Ende offen.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileStandardInfo,
                (&raw mut standard).cast(),
                size_of_val(&standard) as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        u64::try_from(standard.AllocationSize).map_err(io::Error::other)
    }
}

struct Search(HANDLE);

impl Drop for Search {
    fn drop(&mut self) {
        // SAFETY: Nur erfolgreiche Suchhandles gelangen in Search.
        unsafe { FindClose(self.0) };
    }
}

fn streams(path: &Path) -> io::Result<u64> {
    let wide = path_wide(path);
    let mut info = WIN32_FIND_STREAM_DATA::default();
    // SAFETY: FindStreamInfoStandard beschreibt genau dieses Ausgabefeld.
    let handle = unsafe {
        FindFirstStreamW(
            wide.as_ptr(),
            FindStreamInfoStandard,
            (&raw mut info).cast(),
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_HANDLE_EOF as i32) {
            return Ok(0);
        }
        return Err(error);
    }
    let search = Search(handle);
    let mut result = 0;
    loop {
        let end = info
            .cStreamName
            .iter()
            .position(|&n| n == 0)
            .expect("Streamname");
        let stream = OsString::from_wide(&info.cStreamName[..end]);
        if stream != "::$DATA" {
            let mut named = path.as_os_str().to_owned();
            named.push(stream);
            let name = Path::new(&named);
            let file = open(name)?;
            let attr = file.metadata()?.file_attributes();
            plus(&mut result, allocation(name, &file, attr)?);
        }
        // SAFETY: Search besitzt das gültige Suchhandle während der gesamten Schleife.
        if unsafe { FindNextStreamW(search.0, (&raw mut info).cast()) } == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_HANDLE_EOF as i32) {
                return Err(error);
            }
            return Ok(result);
        }
    }
}

pub fn file(path: &Path) -> io::Result<FileSize> {
    let file = open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: Das File lebt länger als der Aufruf, info hat die SDK-Größe.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other("Verweis außerhalb des Referenzmodells"));
    }
    let streams = streams(path)?;
    let mut allocated = allocation(path, &file, info.dwFileAttributes)?;
    plus(&mut allocated, streams);
    Ok(FileSize {
        logical: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
        allocated,
        streams,
        links: info.nNumberOfLinks,
        id: (
            info.dwVolumeSerialNumber,
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        ),
    })
}

pub fn scan(path: &Path) -> io::Result<Totals> {
    if fs::symlink_metadata(path)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other("Verweis als Testwurzel"));
    }
    let mut dirs = vec![fs::canonicalize(path)?];
    let mut seen = HashSet::new();
    let mut total = Totals::default();
    while let Some(dir) = dirs.pop() {
        let dir_ads = streams(&dir)?;
        plus(&mut total.streams, dir_ads);
        plus(&mut total.allocated, dir_ads);
        plus(&mut total.unique, dir_ads);
        for item in fs::read_dir(&dir)? {
            let item = item?;
            let meta = item.metadata()?;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                plus(&mut total.skipped, 1);
            } else if meta.is_dir() {
                plus(&mut total.folders, 1);
                dirs.push(item.path());
            } else {
                let f = file(&item.path())?;
                assert!(f.links > 0, "Löschung im stabilen Testbestand");
                plus(&mut total.files, 1);
                plus(&mut total.logical, f.logical);
                plus(&mut total.allocated, f.allocated);
                plus(&mut total.streams, f.streams);
                if seen.insert(f.id) {
                    plus(&mut total.identities, 1);
                    plus(&mut total.unique, f.allocated);
                }
            }
        }
    }
    Ok(total)
}
