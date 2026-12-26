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
    assert_eq!(item.standard()?.EndOfFile as u64, std::fs::metadata("Cargo.toml")?.len());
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
    for (p,n) in [
        (r"\\srv\dir\", r"\??\UNC\srv\dir\"),
        (r"\\?\UNC\srv\dir\file", r"\??\UNC\srv\dir\file"),
        (r"\\?\C:\file. ", r"\??\C:\file. "),
        (r"C:\a\..\b\日本語\", r"\??\C:\b\日本語"),
        (r"c:/a", r"\??\C:\a"),
    ] {
        assert_eq!(parse(Path::new(p)).unwrap().nt, n.encode_utf16().collect::<Vec<_>>());
    }
    for p in [r"relative", r"C:p", r"\\.\PhysicalDrive0", r"\\?\GLOBALROOT\Device", r"C:\test:ads", r"\\.\pipe\test", r"\\host\pipe\test", "C:\\a\0b"] {
        assert!(parse(Path::new(p)).is_err(), "{p}");
    }
}

