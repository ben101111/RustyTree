//! TFG v1 stores observations, never a trusted in-memory representation.
//! Scalars are little endian. Fields are length-delimited, without padding.
//! See docs/Bestand.md for the format and resource bounds.
use super::{BUFFER, check, document_path, invalid, no_memory, validate_names, write_new};
use crate::fs::{Entry, Volume};
use crate::i18n::diagnostic;
use crate::model::{Identity, Index};
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::{self, BufReader, BufWriter, Read, Seek, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::AtomicBool;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_SEQUENTIAL_SCAN,
    FILE_SHARE_READ,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const MAGIC: &[u8; 8] = b"TFGIDX\r\n";
const VERSION: u16 = 1;
const METHOD: u16 = 1;
const ALLOCATED: u8 = 1;
const ADS: u8 = 2;
const IDENTITY: u8 = 4;
const SKIPPED: u8 = 8;
const KIND: u8 = 16;
const MAX_PATH_UNITS: usize = 32767;

fn invalid_snapshot() -> io::Error {
    invalid(crate::i18n::invalid_snapshot())
}

fn insufficient_memory() -> io::Error {
    io::Error::new(io::ErrorKind::OutOfMemory, crate::i18n::snapshot_memory())
}

fn index_error(message: String) -> io::Error {
    io::Error::other(diagnostic(&message).into_owned())
}

fn guard(condition: bool) -> io::Result<()> {
    condition.then_some(()).ok_or_else(invalid_snapshot)
}

// CRC-32/ISO-HDLC checks accidental damage only. A matching checksum is
// never a substitute for validating inputs from an untrusted file.
static CRC_TABLE: [[u32; 256]; 8] = {
    let mut table = [[0; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut x = i as u32;
        let mut j = 0;
        while j < 8 {
            x = (x >> 1) ^ if x & 1 == 0 { 0 } else { 0xedb88320 };
            j += 1;
        }
        table[0][i] = x;
        i += 1;
    }
    let mut r = 1;
    while r < 8 {
        i = 0;
        while i < 256 {
            let x = table[r - 1][i];
            table[r][i] = (x >> 8) ^ table[0][x as u8 as usize];
            i += 1;
        }
        r += 1;
    }
    table
};

fn update_crc(mut crc: u32, bytes: &[u8]) -> u32 {
    let (blocks, tail) = bytes.as_chunks::<8>();
    for b in blocks {
        let [a, b, c, d, e, f, g, h] = (u64::from_le_bytes(*b) ^ u64::from(crc)).to_le_bytes();
        crc = CRC_TABLE[7][a as usize]
            ^ CRC_TABLE[6][b as usize]
            ^ CRC_TABLE[5][c as usize]
            ^ CRC_TABLE[4][d as usize]
            ^ CRC_TABLE[3][e as usize]
            ^ CRC_TABLE[2][f as usize]
            ^ CRC_TABLE[1][g as usize]
            ^ CRC_TABLE[0][h as usize];
    }
    for b in tail {
        crc = (crc >> 8) ^ CRC_TABLE[0][(crc as u8 ^ b) as usize];
    }
    crc
}

struct Checksum<W> {
    out: W,
    crc: u32,
}

impl<W: Write> Write for Checksum<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let n = self.out.write(data)?;
        self.crc = update_crc(self.crc, &data[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

struct Encoder<W>(W);

impl<W: Write> Encoder<W> {
    fn raw(&mut self, data: &[u8]) -> io::Result<()> {
        self.0.write_all(data)
    }

    fn count(&mut self, length: usize) -> io::Result<()> {
        let n = u16::try_from(length).map_err(|_| invalid(crate::i18n::snapshot_text()))?;
        self.raw(&n.to_le_bytes())
    }

    fn text(&mut self, s: &str) -> io::Result<()> {
        guard(!s.contains('\0'))?;
        self.count(s.len())?;
        self.raw(s.as_bytes())
    }

    fn wide(&mut self, name: &[u16]) -> io::Result<()> {
        self.count(name.len())?;
        for c in name {
            self.raw(&c.to_le_bytes())?;
        }
        Ok(())
    }

    fn volume(&mut self, v: &Volume) -> io::Result<()> {
        self.text(&v.root)?;
        self.text(&v.label)?;
        self.text(&v.fs)?;
        self.raw(&v.total.to_le_bytes())?;
        self.raw(&v.free.to_le_bytes())?;
        self.raw(&v.available.to_le_bytes())?;
        self.raw(&v.serial.to_le_bytes())?;
        self.raw(&[u8::from(v.remote)])
    }

    fn entry(&mut self, parent: u32, e: &Entry) -> io::Result<()> {
        let flags = (u8::from(e.allocated.is_some()) * ALLOCATED)
            | (u8::from(e.ads.is_some()) * ADS)
            | (u8::from(e.identity.is_some()) * IDENTITY)
            | (u8::from(e.skip) * SKIPPED)
            | (u8::from(!e.kind.is_empty()) * KIND);
        self.raw(&parent.to_le_bytes())?;
        self.raw(&e.attr.to_le_bytes())?;
        self.raw(&e.modified.to_le_bytes())?;
        self.raw(&e.logical.to_le_bytes())?;
        self.raw(&e.links.unwrap_or(0).to_le_bytes())?;
        self.raw(&[flags])?;
        self.wide(&e.name)?;
        if let Some(size) = e.allocated {
            self.raw(&size.to_le_bytes())?;
        }
        if let Some(ads) = e.ads {
            self.raw(&ads.to_le_bytes())?;
        }
        if let Some(identity) = e.identity {
            self.raw(&identity.volume.to_le_bytes())?;
            self.raw(&identity.id)?;
        }
        if !e.kind.is_empty() {
            self.text(&e.kind)?;
        }
        Ok(())
    }
}

struct Decoder<R>(R);

impl<R: Read> Decoder<R> {
    fn raw<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.0.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn boolean(&mut self) -> io::Result<bool> {
        match self.raw::<1>()?[0] {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(invalid_snapshot()),
        }
    }

    fn word(&mut self) -> io::Result<u16> {
        Ok(u16::from_le_bytes(self.raw()?))
    }

    fn dword(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.raw()?))
    }

    fn qword(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.raw()?))
    }

    fn text(&mut self) -> io::Result<String> {
        // The on-disk u16 already bounds this allocation to 65,535 bytes.
        let mut buf = vec![0; self.word()? as usize];
        self.0.read_exact(&mut buf)?;
        guard(!buf.contains(&0))?;
        String::from_utf8(buf).map_err(|_| invalid_snapshot())
    }

    fn wide(&mut self) -> io::Result<Vec<u16>> {
        let n = self.word()? as usize;
        guard(n <= MAX_PATH_UNITS)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.word()?);
        }
        Ok(out)
    }

    fn volume(&mut self) -> io::Result<Volume> {
        Ok(Volume {
            root: self.text()?,
            label: self.text()?,
            fs: self.text()?,
            total: self.qword()?,
            free: self.qword()?,
            available: self.qword()?,
            serial: self.qword()?,
            remote: self.boolean()?,
        })
    }

    fn entry(&mut self) -> io::Result<(u32, Entry)> {
        let parent = self.dword()?;
        let attr = self.dword()?;
        let modified = self.qword()?;
        let logical = self.qword()?;
        let links = self.dword()?;
        let flags = self.raw::<1>()?[0];
        guard(flags & !(ALLOCATED | ADS | IDENTITY | SKIPPED | KIND) == 0)?;
        let name = self.wide()?;
        let allocated = (flags & ALLOCATED != 0).then(|| self.qword()).transpose()?;
        let ads = (flags & ADS != 0).then(|| self.qword()).transpose()?;
        let identity = if flags & IDENTITY != 0 {
            Some(Identity {
                volume: self.qword()?,
                id: self.raw()?,
            })
        } else {
            None
        };
        let kind = if flags & KIND != 0 {
            let kind = self.text()?;
            guard(!kind.is_empty())?;
            kind
        } else {
            String::new()
        };
        Ok((
            parent,
            Entry {
                name,
                attr,
                modified,
                logical,
                allocated,
                ads,
                identity,
                links: (links != 0).then_some(links),
                kind,
                skip: flags & SKIPPED != 0,
                issue: String::new(),
            },
        ))
    }
}

fn root_ok(path: &Path) -> bool {
    if !path.is_absolute() || path.as_os_str().encode_wide().any(|c| c == 0) {
        return false;
    }
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let allowed = match prefix.kind() {
        Prefix::Disk(_) | Prefix::VerbatimDisk(_) => true,
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            !server.is_empty()
                && !share.is_empty()
                && !share.eq_ignore_ascii_case("pipe")
                && !share.eq_ignore_ascii_case("mailslot")
        }
        Prefix::Verbatim(name) => {
            let name = name.to_string_lossy();
            name.len() == 44
                && name.starts_with("Volume{")
                && name.ends_with('}')
                && name.as_bytes()[7..43].iter().enumerate().all(|(i, b)| {
                    if matches!(i, 8 | 13 | 18 | 23) {
                        *b == b'-'
                    } else {
                        b.is_ascii_hexdigit()
                    }
                })
        }
        Prefix::DeviceNS(_) => false,
    };
    allowed
        && parts.all(|part| match part {
            Component::RootDir => true,
            Component::Normal(name) => !name.to_string_lossy().contains([':', '/', '\\']),
            _ => false,
        })
}

fn check_entry(
    index: &Index,
    id: u32,
    parent: u32,
    entry: &Entry,
    lengths: &mut Vec<u16>,
) -> io::Result<()> {
    guard(entry.attr & 0x10 == 0 || entry.logical == 0)?;
    guard(!matches!((entry.ads, entry.allocated), (Some(ads), Some(total)) if ads > total))?;
    let n = if id == 0 {
        guard(parent == 0 && entry.attr & 0x10 != 0 && entry.name.is_empty())?;
        index.root.as_os_str().encode_wide().count()
    } else {
        guard(parent < id && index.node(parent).is_dir() && !index.node(parent).skipped())?;
        let name = &entry.name;
        guard(!name.is_empty() && name != &[46] && name != &[46, 46])?;
        guard(!name.iter().any(|u| matches!(*u, 0 | 47 | 58 | 92)))?;
        lengths[parent as usize] as usize + 1 + name.len()
    };
    guard(n <= MAX_PATH_UNITS)?;
    lengths.push(n as u16);
    Ok(())
}

fn encode(out: impl Write, index: &Index, cancel: &AtomicBool) -> io::Result<()> {
    let mut sum = Checksum { out, crc: u32::MAX };
    let mut dst = Encoder(BufWriter::with_capacity(BUFFER, &mut sum));
    let entries = u32::try_from(index.nodes.len()).map_err(|_| invalid_snapshot())?;
    let problems = u32::try_from(index.problems.len()).map_err(|_| invalid_snapshot())?;
    guard(entries > 0 && root_ok(&index.root))?;
    let units = validate_names(index, cancel)?;
    dst.raw(MAGIC)?;
    dst.raw(&VERSION.to_le_bytes())?;
    dst.raw(&METHOD.to_le_bytes())?;
    dst.raw(&0u32.to_le_bytes())?; // reserved, no persisted filters
    dst.raw(&entries.to_le_bytes())?;
    dst.raw(&problems.to_le_bytes())?;
    dst.raw(&units.to_le_bytes())?;
    dst.raw(&index.started.to_le_bytes())?;
    dst.raw(&index.ended.to_le_bytes())?;
    dst.raw(&[u8::from(index.elevated), u8::from(index.volume.is_some())])?;
    dst.wide(&index.root.as_os_str().encode_wide().collect::<Vec<_>>())?;
    if let Some(v) = &index.volume {
        guard(v.free <= v.total && root_ok(Path::new(&v.root)))?;
        dst.volume(v)?;
    }
    let mut lengths = Vec::new();
    lengths
        .try_reserve_exact(entries as usize)
        .map_err(no_memory)?;
    for id in 0..entries {
        check(cancel)?;
        let mut e = index.entry(id);
        if id == 0 {
            e.name.clear();
        }
        let parent = index.nodes[id as usize].parent;
        check_entry(index, id, parent, &e, &mut lengths)?;
        dst.entry(parent, &e)?;
    }
    for p in &index.problems {
        check(cancel)?;
        guard(p.node < entries)?;
        dst.raw(&p.node.to_le_bytes())?;
        dst.text(&p.message)?;
    }
    dst.0.flush()?;
    drop(dst);
    sum.out.write_all(&(!sum.crc).to_le_bytes())
}

/// Save the full completed scan regardless of the current view.
/// Always create a new file to keep previous snapshots and source files safe.
pub fn save(path: &Path, index: &Index, cancel: &AtomicBool) -> io::Result<()> {
    complete(index)?;
    write_new(path, cancel, |out| encode(out, index, cancel))
}

pub(super) fn complete(index: &Index) -> io::Result<()> {
    if index.cancelled || index.ended == 0 || index.started > index.ended || index.nodes.is_empty()
    {
        Err(invalid(crate::i18n::completed_scan()))
    } else {
        Ok(())
    }
}

fn budget() -> io::Result<u64> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: GlobalMemoryStatusEx receives the exact, initialized struct
    // including its size and writes only for the duration of this call.
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(status.ullAvailPhys.min(status.ullAvailPageFile) / 2)
}

fn decode(file: impl Read, len: u64, cancel: &AtomicBool) -> io::Result<Index> {
    let mut src = Decoder(file);
    guard(&src.raw::<8>()? == MAGIC)?;
    if src.word()? != VERSION || src.word()? != METHOD || src.dword()? != 0 {
        return Err(invalid(crate::i18n::snapshot_version()));
    }
    let entries = src.dword()?;
    let problems = src.dword()?;
    let units = src.dword()?;
    // Even the shortest record takes 31 bytes, a problem at least 6 bytes.
    // Header-controlled values cannot cause an allocation beyond these bounds.
    guard(
        entries > 0
            && 48 + 31 * u64::from(entries) + 6 * u64::from(problems) + 2 * u64::from(units) <= len,
    )?;
    let required = len
        .saturating_mul(2)
        .saturating_add(288 * u64::from(entries) + 64 * u64::from(problems));
    if required > budget()? {
        return Err(insufficient_memory());
    }
    let started = src.qword()?;
    let ended = src.qword()?;
    guard(ended != 0 && started <= ended)?;
    let elevated = src.boolean()?;
    let has_volume = src.boolean()?;
    let root = PathBuf::from(OsString::from_wide(&src.wide()?));
    guard(root_ok(&root))?;
    let mut index = Index::new(root);
    index.elevated = elevated;
    index.offline = true;
    if has_volume {
        let v = src.volume()?;
        guard(v.free <= v.total && root_ok(Path::new(&v.root)))?;
        index.volume = Some(v);
    }
    index
        .reserve(entries as usize - 1, units as usize)
        .map_err(index_error)?;
    index
        .problems
        .try_reserve_exact(problems as usize)
        .map_err(no_memory)?;
    let mut lengths = Vec::new();
    lengths
        .try_reserve_exact(entries as usize)
        .map_err(no_memory)?;
    for id in 0..entries {
        check(cancel)?;
        let (parent, e) = src.entry()?;
        check_entry(&index, id, parent, &e, &mut lengths)?;
        if id == 0 {
            index.set_root(e);
        } else {
            let inserted = index.push(parent, e).map_err(index_error)?;
            guard(inserted == id)?;
        }
    }
    drop(lengths);
    for _ in 0..problems {
        check(cancel)?;
        let node = src.dword()?;
        guard(node < entries)?;
        index.problem(node, src.text()?);
    }
    guard(src.0.read(&mut [0u8])? == 0)?;
    guard(validate_names(&index, cancel)? == units)?;
    check(cancel)?;
    index.finish();
    index.started = started;
    index.ended = ended;
    check(cancel)?;
    Ok(index)
}

fn verify(mut file: impl Read, mut len: u64, cancel: &AtomicBool) -> io::Result<()> {
    let mut crc = u32::MAX;
    let mut buf = vec![0; BUFFER];
    while len > 0 {
        check(cancel)?;
        let n = len.min(BUFFER as u64) as usize;
        file.read_exact(&mut buf[..n])?;
        crc = update_crc(crc, &buf[..n]);
        len -= n as u64;
    }
    let mut sum = [0u8; 4];
    file.read_exact(&mut sum)?;
    if u32::from_le_bytes(sum) != !crc {
        return Err(invalid(crate::i18n::checksum_mismatch()));
    }
    Ok(())
}

/// Load offline. Verify the file before validating its tree. The model
/// recomputes totals and assigns hard links independently of display language.
pub fn load(path: &Path, cancel: &AtomicBool) -> io::Result<Index> {
    check(cancel)?;
    document_path(path)?;
    let remote = FILE_ATTRIBUTE_OFFLINE
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
        | FILE_ATTRIBUTE_RECALL_ON_OPEN;
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_attributes() & remote != 0 {
        return Err(invalid(crate::i18n::local_snapshot()));
    }
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(
            FILE_FLAG_SEQUENTIAL_SCAN | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_OPEN_REPARSE_POINT,
        )
        .open(path)?;
    let meta = file.metadata()?;
    guard(meta.is_file() && meta.file_attributes() & remote == 0 && meta.len() >= 4 + 48 + 31)?;
    let len = meta.len() - 4;
    if len > budget()? / 2 {
        return Err(insufficient_memory());
    }
    let mut magic = [0u8; 8];
    file.read_exact(&mut magic)?;
    guard(&magic == MAGIC)?;
    file.rewind()?;
    verify(&file, len, cancel)?;
    file.rewind()?;
    decode(
        BufReader::with_capacity(BUFFER, file.take(len)),
        len,
        cancel,
    )
    .map_err(|e| {
        if e.kind() == io::ErrorKind::UnexpectedEof {
            invalid_snapshot()
        } else {
            e
        }
    })
}
