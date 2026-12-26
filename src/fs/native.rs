//! Windows-API-Grenze. Alle Handles gehören jeweils einem OwnedHandle.
//! Alle Operationen laufen synchron, kein Puffer überlebt den Aufruf.
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_OPEN_NO_RECALL, FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT, NtOpenFile,
};
use windows_sys::Win32::Foundation::{
    ERROR_HANDLE_EOF, GetLastError, INVALID_HANDLE_VALUE, OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE,
    RtlNtStatusToDosError, STATUS_REPARSE_POINT_ENCOUNTERED, UNICODE_STRING,
};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Diagnostics::Debug::{
    GetThreadErrorMode, SEM_FAILCRITICALERRORS, SetThreadErrorMode,
};
use windows_sys::Win32::System::IO::{DeviceIoControl, IO_STATUS_BLOCK};
use windows_sys::Win32::System::Ioctl::FSCTL_GET_REPARSE_POINT;

/// Keine interaktiven „Datenträger einlegen“-Dialoge auf dem Worker-Thread.
/// Der alte Modus gilt bei Rückgabe bzw. Fehler wieder.
pub(super) struct NoMediaDialogs(u32, std::marker::PhantomData<*mut ()>);
impl NoMediaDialogs {
    pub fn new() -> Self {
        // SAFETY: Betrifft nur den aufrufenden Thread, kein Ausgabezeiger.
        unsafe {
            let old = GetThreadErrorMode();
            SetThreadErrorMode(old | SEM_FAILCRITICALERRORS, null_mut());
            Self(old, std::marker::PhantomData)
        }
    }
}
impl Drop for NoMediaDialogs {
    fn drop(&mut self) {
        // SAFETY: !Send und !Sync, deshalb immer derselbe Thread.
        unsafe {
            SetThreadErrorMode(self.0, null_mut());
        }
    }
}

pub(super) struct File(OwnedHandle);

/// Absolut mit NT-Präfix oder einzelner enumerierter Name relativ zum offenen
/// Elternordner. Nur vorhandene Objekte öffnen, keine Nutzdaten anfordern.
pub(super) fn open(parent: Option<&File>, name: &[u16], list: bool) -> io::Result<File> {
    let len = u16::try_from(size_of_val(name)).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Pfad überschreitet das Windows-Limit",
        )
    })?;
    let unicode = UNICODE_STRING {
        Length: len,
        MaximumLength: len,
        Buffer: name.as_ptr().cast_mut(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.map_or(null_mut(), |p| p.0.as_raw_handle()),
        ObjectName: &unicode,
        // Respektiert bei relativen Namen auch Groß-/Kleinschreibung.
        Attributes: OBJ_DONT_REPARSE
            | if parent.is_none() {
                OBJ_CASE_INSENSITIVE
            } else {
                0
            },
        ..Default::default()
    };
    let mut raw = null_mut();
    let mut iosb = IO_STATUS_BLOCK::default();
    // SAFETY: Name und Elternhandle bleiben bis zur synchronen Rückkehr
    // erhalten. UNICODE_STRING ist nur lesend, seine Länge ist geprüft.
    // NT meldet im Erfolgsfall genau ein neues, zu schließendes Handle.
    let status = unsafe {
        NtOpenFile(
            &mut raw,
            FILE_READ_ATTRIBUTES | SYNCHRONIZE | if list { FILE_LIST_DIRECTORY } else { 0 },
            &attributes,
            &mut iosb,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            FILE_OPEN_REPARSE_POINT | FILE_OPEN_NO_RECALL | FILE_SYNCHRONOUS_IO_NONALERT,
        )
    };
    if status == STATUS_REPARSE_POINT_ENCOUNTERED {
        return Err(io::Error::other("Verweis im Pfad – nicht verfolgt"));
    }
    if status < 0 {
        // SAFETY: Reine Konvertierung des zurückgegebenen Statuswerts.
        return Err(io::Error::from_raw_os_error(
            unsafe { RtlNtStatusToDosError(status) } as i32,
        ));
    }
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::other("Kein gültiges Dateihandle erhalten"));
    }
    // SAFETY: Exklusiver Besitz des von NtOpenFile erzeugten Handles.
    Ok(File(unsafe { OwnedHandle::from_raw_handle(raw) }))
}

// Keine beliebigen Typen für GetFileInformationByHandleEx zulassen.
// Jedes feste Ergebnis hat die vom SDK für die jeweilige Klasse geforderte Größe.
macro_rules! info {
    ($name:ident, $typ:ty, $class:expr) => {
        pub fn $name(&self) -> io::Result<$typ> {
            let mut out = <$typ>::default();
            // SAFETY: Lebendes Handle und exakt passender SDK-Ausgabepuffer.
            let ok = unsafe {
                GetFileInformationByHandleEx(
                    self.0.as_raw_handle(),
                    $class,
                    (&raw mut out).cast(),
                    size_of::<$typ>() as u32,
                )
            };
            if ok == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(out)
            }
        }
    };
}

// BOOLEAN im SDK bedeutet null oder ungleich null. Beim Empfang der
// Treiberantwort dürfen daher keine beliebigen Bytes in Rust-bool landen.
#[derive(Default)]
#[repr(C)]
struct RawStandard {
    allocated: i64,
    logical: i64,
    links: u32,
    pending: u8,
    directory: u8,
}
const _: () = assert!(
    size_of::<RawStandard>() == size_of::<FILE_STANDARD_INFO>()
        && std::mem::offset_of!(RawStandard, directory)
            == std::mem::offset_of!(FILE_STANDARD_INFO, Directory)
);

impl File {
    info!(basic, FILE_BASIC_INFO, FileBasicInfo);
    info!(id, FILE_ID_INFO, FileIdInfo);
    info!(tag, FILE_ATTRIBUTE_TAG_INFO, FileAttributeTagInfo);

    pub fn standard(&self) -> io::Result<FILE_STANDARD_INFO> {
        let mut raw = RawStandard::default();
        // SAFETY: Layout und Größe entsprechen FILE_STANDARD_INFO. Erst nach
        // erfolgreicher synchroner Abfrage werden die BOOLEANs umgewandelt.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                self.0.as_raw_handle(),
                FileStandardInfo,
                (&raw mut raw).cast(),
                size_of_val(&raw) as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(FILE_STANDARD_INFO {
            AllocationSize: raw.allocated,
            EndOfFile: raw.logical,
            NumberOfLinks: raw.links,
            DeletePending: raw.pending != 0,
            Directory: raw.directory != 0,
        })
    }

    /// Variable Antwort mit 8-Byte-Ausrichtung. Längen und Offsets werden
    /// nochmals beim Dekodieren der Liste geprüft.
    pub fn query(&self, class: FILE_INFO_BY_HANDLE_CLASS, data: &mut [u64]) -> io::Result<()> {
        let size =
            u32::try_from(size_of_val(data)).map_err(|_| io::Error::other("Puffer zu groß"))?;
        // Leere Antworten dürfen keinen alten Eintrag erneut liefern.
        // Wort 0 enthält StreamNameLength, Wort 7 FileNameLength.
        if data.len() < 8 {
            return Err(io::Error::other("Puffer zu klein"));
        }
        data[0] = 0;
        if class != FileStreamInfo {
            data[7] = 0;
        }
        // SAFETY: Synchroner Schreibzugriff auf data, in Bytes begrenzt.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                self.0.as_raw_handle(),
                class,
                data.as_mut_ptr().cast(),
                size,
            )
        };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else if class==FileStreamInfo && data[0]==0 &&
            // SAFETY: Laut SDK kann auch ein erfolgreicher, leerer Aufruf
            // FileStreamInfo über GetLastError das Listenende angeben.
            unsafe {GetLastError()}==ERROR_HANDLE_EOF
        {
            Err(io::Error::from_raw_os_error(ERROR_HANDLE_EOF as i32))
        } else {
            Ok(())
        }
    }

    pub fn named_streams(&self) -> Option<bool> {
        let mut flags = 0;
        // SAFETY: Gültiger DWORD-Ausgabepuffer, alle übrigen Ausgaben optional.
        let ok = unsafe {
            GetVolumeInformationByHandleW(
                self.0.as_raw_handle(),
                null_mut(),
                0,
                null_mut(),
                null_mut(),
                &mut flags,
                null_mut(),
                0,
            )
        };
        (ok != 0)
            .then_some(flags & windows_sys::Win32::System::SystemServices::FILE_NAMED_STREAMS != 0)
    }

    pub fn reparse(&self) -> io::Result<Vec<u8>> {
        let mut data = vec![0u8; 16 * 1024];
        let mut n = 0;
        // SAFETY: Keine Eingabe. Ausgabe auf die Länge des Vektors
        // beschränkt. Kein OVERLAPPED, da das Handle synchron ist.
        let ok = unsafe {
            DeviceIoControl(
                self.0.as_raw_handle(),
                FSCTL_GET_REPARSE_POINT,
                null(),
                0,
                data.as_mut_ptr().cast(),
                data.len() as u32,
                &mut n,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        data.truncate(n as usize);
        Ok(data)
    }
}

/// Nur Sicht auf bereits initialisierte Wörter, keine Ausrichtung nötig.
pub(super) fn bytes(words: &[u64]) -> &[u8] {
    // SAFETY: [u64] besitzt keine Padding-Bytes, der Borrow bindet
    // Länge und Lebensdauer des Bytefensters an dieselbe Allokation.
    unsafe { std::slice::from_raw_parts(words.as_ptr().cast(), size_of_val(words)) }
}
