//! Erzeugt ausschließlich neue Dateien in einem neuen, lokalen Testverzeichnis.
//! Kein Test verwendet Daten aus Benutzerprofilen oder angeschlossenen Freigaben.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, SystemTime};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, GetDiskFreeSpaceExW,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    FSCTL_SET_COMPRESSION, FSCTL_SET_REPARSE_POINT, FSCTL_SET_SPARSE,
};

pub const MIB: u64 = 1 << 20;
pub const GIB: u64 = 1 << 30;
pub const MASS: &str = "01-Mengen";
pub const LINKS: &str = "02-Hardlinks";
pub const SPECIAL: &str = "03-Sonderfälle";
pub const COMPARE: &str = "04-Vergleich";
pub const LENS: &str = "05-Pfadlupe";
pub const EMPTY: &str = "06-Leer";
pub const REPARSE: &str = "07-Verweise";
pub const WIDE: &str = "08-Breit";

pub fn checked_space(path: &Path, minimum: u64) -> io::Result<()> {
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0;
    // SAFETY: NUL-terminierter Pfad und lokaler u64 sind während des Aufrufs gültig.
    if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, null_mut(), null_mut()) } == 0 {
        Err(io::Error::last_os_error())
    } else if available < minimum {
        Err(io::Error::other(
            "Zu wenig freier Speicher für den Testbestand",
        ))
    } else {
        Ok(())
    }
}

/// Gemeinsamer Testbereich. Vorhandene Verweise werden abgelehnt.
pub fn area() -> io::Result<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let mut root = std::env::current_dir()?;
    for component in ["qa", "ref"] {
        root.push(component);
        match fs::create_dir(&root) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        let meta = fs::symlink_metadata(&root)?;
        if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other(
                "Testpfad ist kein lokaler Ordner ohne Verweise",
            ));
        }
    }
    Ok(root)
}

fn ioctl(file: &File, code: u32, data: &[u16]) -> io::Result<()> {
    let mut used = 0;
    let bytes = u32::try_from(size_of_val(data)).expect("kleiner Steuerpuffer");
    let src = if data.is_empty() {
        null()
    } else {
        data.as_ptr().cast()
    };
    // SAFETY: synchroner Aufruf auf einem geborgten Handle. Byteanzahl ist die
    // tatsächliche Puffergröße. Diese drei Steuerbefehle brauchen keinen Ausgabepuffer.
    if unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            code,
            src,
            bytes,
            null_mut(),
            0,
            &mut used,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn sparse(path: &Path, logical: u64, data: usize) -> io::Result<File> {
    assert!(data as u64 <= logical);
    let mut file = File::create_new(path)?;
    ioctl(&file, FSCTL_SET_SPARSE, &[])?;
    file.set_len(logical)?;
    let mut remaining = data;
    const BLOCK: [u8; 8192] = [31; 8192];
    while remaining > 0 {
        let chunk = BLOCK.len().min(remaining);
        file.write_all(&BLOCK[..chunk])?;
        remaining -= chunk;
    }
    file.sync_all()?;
    Ok(file)
}

fn junction(link: &Path, dest: &Path) -> io::Result<()> {
    // Der Zielpfad gehört immer zum gerade frisch angelegten Testbestand.
    let name = dest
        .as_os_str()
        .to_str()
        .ok_or_else(|| io::Error::other("Testpfad nicht Unicode"))?;
    let name = name.strip_prefix(r"\\?\").unwrap_or(name);
    if !name.as_bytes().get(1..3).is_some_and(|s| s == b":\\") {
        return Err(io::Error::other(
            "Die Junction-Probe braucht einen absoluten lokalen Pfad",
        ));
    }
    let substitute = format!(r"\??\{name}");
    let a = substitute.encode_utf16().count() * 2;
    let b = name.encode_utf16().count() * 2;
    let length = a + b + 12;
    if length + 8 > 16_384 {
        return Err(io::Error::other("Zu langer Testpfad für Reparse-Puffer"));
    }
    // REPARSE_DATA_BUFFER.MountPointReparseBuffer mit zwei NUL-terminierten Namen.
    let mut input = vec![
        3,
        0xA000,
        length as u16,
        0,
        0,
        a as u16,
        (a + 2) as u16,
        b as u16,
    ];
    input.extend(substitute.encode_utf16().chain([0]));
    input.extend(name.encode_utf16().chain([0]));
    fs::create_dir(link)?;
    let dir = OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(link)?;
    ioctl(&dir, FSCTL_SET_REPARSE_POINT, &input)
}

pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    File::create_new(path)?.write_all(bytes)
}

/// Erstellt den Bestand mit bekannten logischen Summen. Der Zielordner darf nicht existieren.
pub fn sample(root: &Path) -> io::Result<()> {
    checked_space(root.parent().expect("Pfad mit Elternordner"), 512 * MIB)?;
    fs::create_dir(root)?;
    for folder in [MASS, LINKS, SPECIAL, COMPARE, LENS, EMPTY, REPARSE, WIDE] {
        fs::create_dir(root.join(folder))?;
    }
    let mass = root.join(MASS);
    let many = mass.join("Bauteile");
    let one = mass.join("Entwurf");
    fs::create_dir(&many)?;
    fs::create_dir(&one)?;
    for n in 1..=100 {
        sparse(&many.join(format!("Bauteil-{n:03}.stp")), 10 * MIB, 4096)?;
    }
    sparse(&one.join("Hauptentwurf.dwg"), 700 * MIB, 70 * 65536)?;

    let links = root.join(LINKS);
    fs::create_dir(links.join("Archiv"))?;
    fs::create_dir(links.join("Projekt"))?;
    let target = links.join(r"Projekt\Luftaufnahme.tif");
    File::create_new(&target)?.set_len(64 * MIB)?;
    fs::hard_link(&target, links.join(r"Archiv\Kopie.tif"))?;

    let special = root.join(SPECIAL);
    let mut deep = special.join("Tiefer Bestand");
    fs::create_dir(&deep)?;
    write_new(&special.join("Tiefer Bestand:Kommentar"), &[4; 9104])?;
    write_new(&root.join(format!("{SPECIAL}:Archiv")), &[8; 7201])?;
    for n in 1..=32 {
        deep.push(format!("Vorgang Nummer {n:02}"));
        fs::create_dir(&deep)?;
    }
    write_new(&deep.join("Schluss – 日本語 & äöü.txt"), &[7; 4123])?;
    File::create_new(special.join("Null"))?;
    write_new(&special.join("README"), b"Test")?;
    write_new(
        &special.join("Sicherung 12,5 %; vorläufig.xlsx"),
        &[0x21; 20_001],
    )?;
    write_new(&special.join("=1+1.csv"), &[0x11; 1025])?;
    write_new(&special.join("@Notiz.notiz"), &[22; 57])?;
    write_new(&special.join(" +2+2.txt"), &[22; 57])?;
    write_new(&special.join("−Gedankenstrich.dat"), &[0x11; 4096])?;
    write_new(&special.join("🎼.dat"), &[0x11; 4097])?;
    write_new(&special.join("Daten.bin"), &[3; 4097])?;
    write_new(&special.join("Daten.bin:Vorschau"), &[4; 8193])?;
    write_new(&special.join("Daten.bin:Version"), &[1; 2048])?;
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .attributes(FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)
        .open(special.join("Systemdatei.sys"))?
        .set_len(8314)?;
    let mut compressed = File::create_new(special.join("Protokoll.log"))?;
    ioctl(&compressed, FSCTL_SET_COMPRESSION, &[1])?;
    for _ in 0..256 {
        compressed.write_all(&[b'X'; 8192])?;
    }
    compressed.sync_all()?;
    drop(compressed);
    sparse(&special.join("Datenbank.vhdx"), 16 * GIB + 31, 101_000)?;

    let changes = root.join(COMPARE);
    sparse(&changes.join("Bilder.zip"), 100 * MIB, 4096)?;
    sparse(&changes.join("Verlauf.sqlite"), 50 * MIB, 4096)?;

    let lens = root.join(LENS);
    // Hauptordner in ganzen GiB. Je GiB belegen wir tatsächlich eine Sparse-Einheit,
    // damit die Anteile auf NTFS auch unter der Standardmetrik gut erkennbar sind.
    for (n, (path, gib)) in [
        (r"Benutzer\Ben\Projekte\Nordkai\Geländemodell.tif", 39_u64),
        (r"Benutzer\Ben\Projekte\Nordkai\Planungsstand.rvt", 13),
        (r"Benutzer\Ben\Projekte\Fährterminal\Messreihe.bin", 16),
        (r"Benutzer\Ben\Fotos\Rohdaten.zip", 21),
        (r"Benutzer\Ben\Downloads\Datenträgerabbild.iso", 14),
        (r"Benutzer\Ben\Dokumente\Bautagebuch.pdf", 8),
        (r"Benutzer\Ben\Videos\Hafenbecken.mp4", 5),
        (r"Benutzer\Ben\Pläne 2026.dwg", 3),
        (r"Benutzer\Ben\Schriftverkehr.pst", 1),
        (r"Benutzer\Marie\Ansichten.zip", 79),
        (r"Benutzer\Öffentlich\Grundlagen.gdb", 41),
        (r"Sicherungen\Archiv Q3.bak", 90),
        (r"Anwendungen\Modellbibliothek.pak", 35),
        (r"System\Wiederherstellung.wim", 21),
        (r"Protokolle\Server.log", 9),
        (r"Zwischenspeicher\Cache.db", 4),
        (r"Handbuch.pdf", 1),
    ]
    .into_iter()
    .enumerate()
    {
        let file_path = lens.join(path);
        fs::create_dir_all(file_path.parent().expect("Pfad mit Elternordner"))?;
        let file = sparse(&file_path, gib * GIB, gib as usize * 65536)?;
        file.set_modified(SystemTime::now() - Duration::from_secs((n * n * 180_000) as u64))?;
    }
    let links = root.join(REPARSE);
    let branch = links.join("Unterordner");
    fs::create_dir(&branch)?;
    write_new(&branch.join("Einmal.txt"), &[5; 8192])?;
    junction(&branch.join("Zurück"), &links)?;
    junction(&branch.join("Defekt"), &links.join("Nicht vorhanden"))?;
    let wide = root.join(WIDE);
    for n in 0..4096 {
        File::create_new(wide.join(format!("Messung-{n:04}.csv")))?.set_len(n)?;
    }
    Ok(())
}
