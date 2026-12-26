use super::native::open;
use super::source::{drives, parse, volume};
use std::io;
use std::path::Path;

#[test]
fn metadata_handles_and_quota() -> io::Result<()> {
    let path = std::env::current_dir()?;
    let loc = parse(&path)?;
    let dir = open(None, &loc.nt, true)?;
    assert!(dir.standard()?.Directory);
    let rel: Vec<u16> = "Cargo.toml".encode_utf16().collect();
    let item = open(Some(&dir), &rel, false)?;
    assert_eq!(
        item.standard()?.EndOfFile as u64,
        std::fs::metadata("Cargo.toml")?.len()
    );
    let drive = volume(&path)?;
    assert!(drive.total >= drive.free);
    assert!(drive.total >= drive.available);
    assert!(!drive.fs.is_empty());
    assert_eq!(item.id()?.VolumeSerialNumber, drive.serial);
    assert!(drives().iter().any(|d| d.root == drive.root));
    Ok(())
}

#[test]
fn source_paths_preserve_names() {
    for (p, n) in [
        (r"\\srv\dir\", r"\??\UNC\srv\dir\"),
        (r"\\?\UNC\srv\dir\file", r"\??\UNC\srv\dir\file"),
        (r"\\?\C:\file. ", r"\??\C:\file. "),
        (r"C:\a\..\b\日本語\", r"\??\C:\b\日本語"),
        (r"c:/a", r"\??\C:\a"),
    ] {
        assert_eq!(
            parse(Path::new(p)).unwrap().nt,
            n.encode_utf16().collect::<Vec<_>>()
        );
    }
    for p in [
        r"relative",
        r"C:p",
        r"\\.\PhysicalDrive0",
        r"\\?\GLOBALROOT\Device",
        r"C:\test:ads",
        r"\\.\pipe\test",
        r"\\host\pipe\test",
        "C:\\a\0b",
    ] {
        assert!(parse(Path::new(p)).is_err(), "{p}");
    }
}

// Jeder Test erhält eine neue, leere Wurzel. Nur die einzeln angelegten
// Dateien und zuletzt das leere Verzeichnis werden wieder entfernt.
struct Fixture {
    root: std::path::PathBuf,
    files: Vec<std::path::PathBuf>,
}

impl Fixture {
    fn new() -> io::Result<Self> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let suffix = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "fs-test-{}-{}-{suffix}",
            std::process::id(),
            crate::model::now()
        ));
        std::fs::create_dir(&root)?;
        Ok(Self {
            root,
            files: Vec::new(),
        })
    }

    fn file(
        &mut self,
        name: impl AsRef<std::ffi::OsStr>,
        n: usize,
    ) -> io::Result<std::path::PathBuf> {
        use std::io::Write;
        let path = self.root.join(Path::new(name.as_ref()));
        let mut f = std::fs::File::create_new(&path)?;
        self.files.push(path.clone());
        f.write_all(&vec![1; n])?;
        Ok(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        use std::os::windows::fs::MetadataExt;
        if !self
            .root
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)
        {
            return;
        }
        for p in &self.files {
            let _ = std::fs::remove_file(p);
        }
        let _ = std::fs::remove_dir(&self.root);
    }
}

#[test]
fn ads_buffer_expands_and_directory_stream_counts() -> io::Result<()> {
    let mut t = Fixture::new()?;
    if !super::volume(&t.root)?.fs.eq_ignore_ascii_case("NTFS") {
        return Ok(());
    }
    let file = t.file("Messung", 9_001)?;
    let dir_ads = std::path::PathBuf::from(format!("{}:Ressource", t.root.display()));
    std::fs::write(&dir_ads, [2; 9_000])?;
    let allocated = |p: &Path| -> io::Result<u64> {
        use std::os::windows::ffi::OsStrExt;
        let mut nt: Vec<u16> = r"\??\".encode_utf16().collect();
        nt.extend(p.as_os_str().encode_wide());
        Ok(open(None, &nt, false)?.standard()?.AllocationSize as u64)
    };
    let dir = super::root_entry(&t.root)?;
    assert_eq!(dir.ads, Some(allocated(&dir_ads)?));
    assert_eq!(dir.allocated, dir.ads);
    let mut sum = 0;
    for i in 0..32 {
        let path = std::path::PathBuf::from(format!("{}:Zusatzstrom-{i}", file.display()));
        std::fs::write(&path, [3; 4_073])?;
        sum += allocated(&path)?;
    }
    let e = super::inspect(&file)?;
    assert_eq!(e.logical, 9_001);
    assert_eq!(e.ads, Some(sum), "{e:?}");
    assert_eq!(e.allocated, Some(allocated(&file)? + sum));
    assert!(e.issue.is_empty(), "{e:?}");
    Ok(())
}

#[test]
fn enumerate_checks_parent_and_can_stop() -> io::Result<()> {
    let mut t = Fixture::new()?;
    t.file("A", 1)?;
    t.file("B", 2)?;
    let before = super::root_entry(&t.root)?;
    if let Some(mut id) = before.identity {
        id.id[0] ^= 1;
        assert!(
            super::enumerate_checked(&t.root, Some(id), |_| panic!("Falscher Ordner")).is_err()
        );
    }
    let mut count = 0;
    super::enumerate_checked(&t.root, before.identity, |_| {
        count += 1;
        false
    })?;
    assert_eq!(count, 1);
    Ok(())
}

#[test]
fn all_directory_formats_return_the_same_files() -> io::Result<()> {
    use super::records::Layout;
    let mut t = Fixture::new()?;
    for (name, len) in [
        ("Ωmega und 東京.csv", 3),
        ("Test.dat", 514),
        ("Leere Datei", 0),
    ] {
        t.file(name, len)?;
    }
    let mut benchmark = None;
    for layout in [Layout::Extended, Layout::Full, Layout::Both] {
        let mut rows = Vec::new();
        super::scan::read(&t.root, None, layout, |e| {
            assert!(e.issue.is_empty(), "{e:?}");
            rows.push((e.name, e.logical, e.allocated, e.identity, e.attr));
            true
        })?;
        rows.sort();
        assert_eq!(rows.len(), 3);
        assert_eq!(benchmark.get_or_insert_with(|| rows.clone()), &rows);
    }
    Ok(())
}

#[test]
fn exclusive_directory_is_reported() -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    let mut t = Fixture::new()?;
    t.file("Zugriff", 500)?;
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&t.root)?;
    let error = super::enumerate(&t.root, |_| panic!("Exklusivsperre ignoriert")).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(32));
    drop(lock);
    let mut found = false;
    super::enumerate(&t.root, |e| {
        found = e.logical == 500;
        true
    })?;
    assert!(found);
    Ok(())
}

#[test]
fn detects_directory_mutation() -> io::Result<()> {
    let mut t = Fixture::new()?;
    t.file("Vorher", 100)?;
    let path = t.root.clone();
    let mut inserted = false;
    let err = super::enumerate(&path, |_| {
        if !inserted {
            // Zwei NTFS-Änderungen innerhalb desselben Systemticks können
            // denselben ChangeTime tragen. Die Probe trennt sie bewusst.
            std::thread::sleep(std::time::Duration::from_millis(32));
            t.file("Nachher", 200).unwrap();
            inserted = true;
        }
        true
    })
    .unwrap_err();
    assert!(inserted && err.to_string().contains("geändert"));
    Ok(())
}

#[test]
fn native_name_roundtrip_and_exclusive_writer() -> io::Result<()> {
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::fs::OpenOptionsExt;
    let mut t = Fixture::new()?;
    if !super::volume(&t.root)?.fs.eq_ignore_ascii_case("NTFS") {
        return Ok(());
    }
    let name = [0x6587, 0xd801, 0x45];
    let path = t.file(std::ffi::OsString::from_wide(&name), 100)?;
    let _writer = std::fs::OpenOptions::new()
        .write(true)
        .share_mode(0)
        .open(&path)?;
    let check = super::inspect(&path)?;
    let mut count = 0;
    super::enumerate(&t.root, |e| {
        assert_eq!(e.name, name);
        assert_eq!(e.logical, 100);
        assert_eq!(e.allocated, check.allocated);
        assert_eq!(e.identity, check.identity);
        assert!(e.allocated.is_some() && e.issue.is_empty());
        count += 1;
        true
    })?;
    assert_eq!(count, 1);
    Ok(())
}
