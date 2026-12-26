//! Public-API acceptance tests. No paths from the fixture index are accessed.
use rustytree::archive::{ChangeKind, Format, GroupRow, Scope, compare, export, load, save};
use rustytree::fs::{Entry, Volume};
use rustytree::i18n::{Language, with_language};
use rustytree::model::{Identity, Index, Metric};
use rustytree::scan::{Control, scan};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

static GO: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(true);
const MIB: u64 = 1 << 20;
const ROOT: &str = r"C:\Testdaten\Projekt Wolkenfalter";
const WHEN: u64 = 116_444_736_001_234_567;

struct Data(PathBuf);

impl Data {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        use std::os::windows::fs::MetadataExt;
        let mut parent = std::env::current_dir().unwrap();
        for component in ["qa", "archive"] {
            parent.push(component);
            match fs::create_dir(&parent) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                other => other.unwrap(),
            }
            let meta = fs::symlink_metadata(&parent).unwrap();
            assert!(meta.is_dir() && meta.file_attributes() & 0x400 == 0);
        }
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let base = parent.join(format!("Prüfung {}-{id}", std::process::id()));
        fs::create_dir(&base).unwrap();
        Self(base)
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        // This unique test directory contains only our files. Never descend
        // into any directory or reparse point during test cleanup.
        for item in fs::read_dir(&self.0).unwrap().flatten() {
            if item.file_type().is_ok_and(|t| t.is_file()) {
                fs::remove_file(item.path()).unwrap();
            }
        }
        fs::remove_dir(&self.0).unwrap();
    }
}

fn file(name: &str, stable_id: u8, size: u64) -> Entry {
    Entry {
        name: name.encode_utf16().collect(),
        identity: Some(Identity {
            volume: 126,
            id: [stable_id; 16],
        }),
        links: Some(1),
        modified: WHEN,
        logical: size,
        allocated: Some(size),
        ads: Some(0),
        ..Default::default()
    }
}

fn dir(name: &str, stable_id: u8) -> Entry {
    Entry {
        attr: 16,
        ..file(name, stable_id, 0)
    }
}

fn collection() -> Index {
    let mut idx = Index::new(ROOT.into());
    idx.volume = Some(Volume {
        fs: "NTFS".into(),
        label: "Datenträger Nachtblau".into(),
        root: r"C:\".into(),
        serial: 126,
        total: 225 * MIB,
        free: 48 * MIB,
        available: 24 * MIB,
        remote: false,
    });
    let mut root = dir("", 1);
    root.ads = Some(1024);
    root.allocated = root.ads;
    idx.set_root(root);
    idx.started = WHEN;
    idx.ended = WHEN + 17_000_000;
    idx
}

fn example() -> Index {
    let mut idx = collection();
    let folder = idx.push(0, dir("Montag", 2)).unwrap();
    let mut link = file("Zukunft.bin", 3, 64 * MIB);
    link.links = Some(2);
    link.ads = Some(4096);
    link.allocated = Some(8192);
    idx.push(folder, link.clone()).unwrap();
    link.name = "Änderung.Δ".encode_utf16().collect();
    idx.push(0, link).unwrap();
    let mut f = file("Mohn.秘密", 4, 17);
    f.name.push(0xd802); // Valid NTFS metadata, not Unicode scalar text.
    idx.push(0, f).unwrap();
    let mut d = dir("Übersprungen", 5);
    d.skip = true;
    d.kind = "Verweis".into();
    d.issue = "Zugriff auf Wolkenfalter verweigert".into();
    idx.push(0, d).unwrap();
    let mut u = file("Zusatz", 6, 112);
    u.links = None;
    u.identity = None;
    u.ads = None;
    u.allocated = None;
    idx.push(0, u).unwrap();
    idx.finish();
    idx
}

#[test]
fn offline_round_trip_native_names_links_streams_gaps_and_volume() {
    let tmp = Data::new();
    let index = example();
    let path = tmp.0.join("Älterer Bestand.tfg");
    save(&path, &index, &GO).unwrap();
    let original = fs::read(&path).unwrap();
    assert_eq!(
        save(&path, &index, &GO).unwrap_err().kind(),
        ErrorKind::AlreadyExists
    );
    assert_eq!(original, fs::read(&path).unwrap());
    let saved = load(&path, &GO).unwrap();
    assert!(saved.offline);
    assert_eq!(saved.root, index.root);
    assert_eq!(saved.started, WHEN);
    assert_eq!(saved.ended, index.ended);
    assert_eq!(saved.identities, index.identities);
    assert_eq!(saved.unidentified, 1);
    assert_eq!(saved.volume.as_ref().unwrap().available, 24 * MIB);
    assert_eq!(saved.problems[0].message, index.problems[0].message);
    assert_eq!(saved.node(0).ads, 9216);
    assert_eq!(saved.node(0).unique, 1024 + 8192 + 17);
    assert_eq!(saved.node(0).allocated, 1024 + 2 * 8192 + 17);
    assert!(saved.node(0).incomplete());
    assert_eq!(saved.nodes.len(), index.nodes.len());
    for id in 0..index.nodes.len() as u32 {
        assert_eq!(saved.path(id), index.path(id));
        assert_eq!(saved.name(id), index.name(id));
        assert_eq!(saved.kind(id), index.kind(id));
        let (a, b) = (index.node(id), saved.node(id));
        assert_eq!(a.id(), b.id());
        assert_eq!(a.owner, b.owner);
        assert_eq!(a.flags, b.flags);
        assert_eq!(a.logical, b.logical);
        assert_eq!(a.allocated, b.allocated);
        assert_eq!(a.unique, b.unique);
        assert_eq!(a.ads, b.ads);
    }
    let copy = tmp.0.join("Wiederholt.tfg");
    save(&copy, &saved, &GO).unwrap();
    assert_eq!(fs::read(copy).unwrap(), original);
}

#[test]
fn absolute_paths_deep_nesting_and_case_sensitive_names() {
    let tmp = Data::new();
    for (i, root) in [
        r"C:\",
        r"\\?\D:\Daten\",
        r"\\server.invalid\share\dummy",
        r"\\?\UNC\server.invalid\share\dummy",
        r"\\?\Volume{8137a9e3-1ad1-447c-823c-ab61775facd3}\",
    ]
    .iter()
    .enumerate()
    {
        let mut idx = Index::new((*root).into());
        let mut parent = 0;
        for _ in 0..400 {
            parent = idx.push(parent, dir("Pfad", 1)).unwrap();
        }
        idx.push(parent, file("Markdown", 10, 7)).unwrap();
        idx.push(parent, file("markdown", 11, 6)).unwrap();
        idx.finish();
        let path = tmp.0.join(format!("Pfad-{i}.tfg"));
        save(&path, &idx, &GO).unwrap();
        let loaded = load(&path, &GO).unwrap();
        assert_eq!(loaded.node(0).dirs, 400);
        assert_eq!(loaded.node(0).files, 2);
        assert_eq!(loaded.node(0).logical, 13);
        assert!(
            compare(&idx, &loaded, Metric::Logical, &GO)
                .unwrap()
                .is_empty()
        );
    }
}

fn changes(reversed: bool, later: bool) -> Index {
    let mut idx = collection();
    let p = idx.push(0, dir("Daten", 20)).unwrap();
    let mut entries = [
        file("Wachstum", 21, if later { 300 * MIB } else { 50 * MIB }),
        file("Schwund", 22, if later { 30 * MIB } else { 70 * MIB }),
    ];
    if reversed {
        entries.reverse();
    }
    for e in entries {
        idx.push(p, e).unwrap();
    }
    idx.finish();
    idx
}

#[test]
fn signed_deltas_250_minus_40_and_path_matching_across_different_orders() {
    let old = changes(false, false);
    let same = changes(true, false);
    let now = changes(true, true);
    for metric in [Metric::Logical, Metric::Allocated, Metric::Unique] {
        assert!(compare(&old, &same, metric, &GO).unwrap().is_empty());
        let rows = compare(&old, &now, metric, &GO).unwrap();
        assert_eq!(rows.len(), 4);
        for (old_id, new_id, expected, kind) in [
            (0, 0, 210, ChangeKind::Grew),
            (1, 1, 210, ChangeKind::Grew),
            (2, 3, 250, ChangeKind::Grew),
            (3, 2, -40, ChangeKind::Shrank),
        ] {
            let item = rows.iter().find(|r| r.before == Some(old_id)).unwrap();
            assert_eq!(item.now, Some(new_id));
            assert_eq!(item.kind, kind);
            assert_eq!(item.delta, Some(i128::from(expected) * i128::from(MIB)));
        }
    }
}

#[test]
fn missing_subtrees_never_imply_freed_bytes() {
    let mut old = collection();
    let d = old.push(0, dir("Gesperrt", 10)).unwrap();
    let child = old.push(d, dir("Unterordner", 11)).unwrap();
    old.push(child, file("Vorhanden", 12, 550 * MIB)).unwrap();
    old.push(0, file("Sichtbar", 20, 72)).unwrap();
    old.finish();
    let mut now = collection();
    let denied = now.push(0, dir("Gesperrt", 10)).unwrap();
    now.problem(denied, "Zugriff verweigert".into());
    now.push(0, file("Sichtbar", 20, 400)).unwrap();
    now.finish();
    for metric in [Metric::Logical, Metric::Allocated, Metric::Unique] {
        for (a, b) in [(&old, &now), (&now, &old)] {
            let rows = compare(a, b, metric, &GO).unwrap();
            assert_eq!(rows.len(), 5);
            assert_eq!(
                rows.iter()
                    .filter(|r| r.kind == ChangeKind::Unknown && r.delta.is_none())
                    .count(),
                4
            );
            assert!(rows.iter().any(|r| r.delta.is_some_and(|d| d.abs() == 328)));
            assert!(
                !rows
                    .iter()
                    .any(|r| matches!(r.kind, ChangeKind::New | ChangeKind::Removed))
            );
        }
    }
}

#[test]
fn identity_gap_does_not_invalidate_logical_lengths() {
    let mut old = collection();
    let mut now = collection();
    let mut f = file("Ohne-ID", 5, 600);
    f.identity = None;
    old.push(0, f.clone()).unwrap();
    f.logical = 1100;
    now.push(0, f).unwrap();
    old.finish();
    now.finish();
    let logical = compare(&old, &now, Metric::Logical, &GO).unwrap();
    assert_eq!(logical.len(), 2);
    assert!(logical.iter().all(|row| row.delta == Some(500)));
    let unique = compare(&old, &now, Metric::Unique, &GO).unwrap();
    assert_eq!(unique.len(), 2);
    assert!(unique.iter().all(|row| row.delta.is_none()));
}

#[test]
fn hardlink_reassignment_differs_from_growth() {
    let mut old = collection();
    let mut now = collection();
    let mut f = file("Spät", 5, 100);
    now.push(0, f.clone()).unwrap();
    f.links = Some(2);
    old.push(0, f.clone()).unwrap();
    f.name = "Früh".encode_utf16().collect();
    old.push(0, f).unwrap();
    old.finish();
    now.finish();
    let rows = compare(&old, &now, Metric::Unique, &GO).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .any(|r| r.kind == ChangeKind::Reassigned && r.delta == Some(100))
    );
    assert!(
        rows.iter()
            .any(|r| r.kind == ChangeKind::Removed && r.delta == Some(-100))
    );
    assert_eq!(old.node(0).unique, now.node(0).unique);
}

#[test]
fn same_file_id_alone_is_not_proof_of_a_move() {
    let mut old = collection();
    let mut now = collection();
    old.push(0, file("Archiv", 6, 8)).unwrap();
    now.push(0, file("archiv", 6, 8)).unwrap();
    old.push(0, file("Wechsel", 10, 100)).unwrap();
    now.push(0, file("Wechsel", 11, 120)).unwrap();
    old.finish();
    now.finish();
    let rows = compare(&old, &now, Metric::Logical, &GO).unwrap();
    assert!(
        rows.iter()
            .any(|r| r.kind == ChangeKind::New && r.delta == Some(8))
    );
    assert!(
        rows.iter()
            .any(|r| r.kind == ChangeKind::Removed && r.delta == Some(-8))
    );
    assert!(
        rows.iter()
            .any(|r| r.kind == ChangeKind::Replaced && r.delta == Some(20))
    );
}

#[test]
fn different_privileges_roots_volumes_and_cancelled_scans_are_rejected() {
    let old = changes(false, false);
    let mut now = changes(true, true);
    now.elevated = true;
    assert!(compare(&old, &now, Metric::Logical, &GO).is_err());
    now.elevated = false;
    now.root = r"D:\Abweichend".into();
    assert!(compare(&old, &now, Metric::Logical, &GO).is_err());
    now.root = ROOT.into();
    now.volume.as_mut().unwrap().serial += 1;
    assert!(compare(&old, &now, Metric::Logical, &GO).is_err());
    now.volume.as_mut().unwrap().serial -= 1;
    now.cancelled = true;
    assert!(compare(&old, &now, Metric::Logical, &GO).is_err());
    let tmp = Data::new();
    let path = tmp.0.join("Abgebrochen.tfg");
    assert!(save(&path, &now, &GO).is_err());
    assert!(!path.exists());
    assert_eq!(
        save(&path, &old, &STOP).unwrap_err().kind(),
        ErrorKind::Interrupted
    );
    assert_eq!(
        load(&path, &STOP).unwrap_err().kind(),
        ErrorKind::Interrupted
    );
    assert_eq!(
        compare(&old, &old, Metric::Unique, &STOP)
            .unwrap_err()
            .kind(),
        ErrorKind::Interrupted
    );
    assert!(!path.exists());
}

// Independent bit-at-a-time checksum to test malformed payloads whose checksum
// and magic are nonetheless valid. A valid checksum is not a trust boundary.
fn seal(data: &mut [u8]) {
    let (body, footer) = data.split_at_mut(data.len() - 4);
    let mut crc = u32::MAX;
    for b in body {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 0 { 0 } else { 0xedb88320 };
        }
    }
    footer.copy_from_slice(&(!crc).to_le_bytes());
}

#[test]
fn rejects_corrupt_truncated_and_structurally_impossible_files() {
    let tmp = Data::new();
    let path = tmp.0.join("Muster.tfg");
    let mut index = Index::new(r"C:\X".into());
    index.push(0, file("Aa", 8, 40)).unwrap();
    index.push(0, file("Bb", 10, 20)).unwrap();
    index.finish();
    save(&path, &index, &GO).unwrap();
    let mut raw = fs::read(&path).unwrap();
    let original = raw.clone();
    seal(&mut raw);
    assert_eq!(raw, original);
    let damaged = tmp.0.join("Defekt.tfg");
    let bad = |payload: &[u8]| {
        fs::write(&damaged, payload).unwrap();
        assert!(load(&damaged, &GO).is_err());
    };
    for n in [0, 4, 32, raw.len() - 1] {
        bad(&raw[..n]);
    }
    raw[21] ^= 0x40;
    bad(&raw);
    let root = 48 + 2 * 4;
    let first = root + 31 + 16;
    let second = first + 31 + 4 + 16 + 24;
    let cases: &[(usize, &[u8])] = &[
        (0, b"FOREIGN"),      // magic
        (8, &[2]),            // version
        (10, &[3]),           // method
        (12, &[1]),           // filtered subset
        (16, &[255; 4]),      // count
        (20, &[255; 4]),      // issue count
        (24, &[255; 4]),      // name count
        (28, &[255; 8]),      // time reversed
        (44, &[2]),           // invalid boolean
        (46, &[255; 2]),      // root length
        (48, &[0; 2]),        // embedded NUL
        (root + 4, &[0]),     // root is not a directory
        (first, &[2]),        // invalid forward reference
        (first + 28, &[128]), // unknown flags
        (first + 31, b".\0.\0"),
        (first + 31, b":\0"),
        (first + 31, b"\\\0"),
        (first + 31, b"/\0"),
        (first + 31 + 4 + 8, &[255]), // ADS greater than allocation
        (second, &[1]),               // file has children
        (second + 31, b"A\0a\0"),     // duplicate exact path
    ];
    for &(offset, replacement) in cases {
        let mut data = original.clone();
        data[offset..offset + replacement.len()].copy_from_slice(replacement);
        seal(&mut data);
        bad(&data);
    }
    let mut trailing = original;
    trailing.push(0);
    seal(&mut trailing);
    bad(&trailing);
}

#[test]
fn anonymous_support_reports_never_emit_any_source_text() {
    let mut old = example();
    old.push(0, file("Verschollen.bin", 9, 44)).unwrap();
    old.finish();
    let now = example();
    let tmp = Data::new();
    let diff = compare(&old, &now, Metric::Logical, &GO).unwrap();
    let groups = [GroupRow {
        title: "privat.foobar".into(),
        bytes: 42,
        count: 4,
        incomplete: true,
    }];
    for (i, scope) in [
        Scope::All,
        Scope::Selection(&[0, 2, 3, 4]),
        Scope::View(&[1, 3, 2]),
        Scope::Problems(&[0]),
        Scope::Compare(&old, &diff),
        Scope::Groups(&groups),
        Scope::SelectedProblems(&[0]),
        Scope::SelectedChanges(&old, &diff),
        Scope::SelectedGroups(&groups),
    ]
    .into_iter()
    .enumerate()
    {
        for (locale, header) in [
            (Language::English, "PathsAnonymized"),
            (Language::German, "PfadeAnonymisiert"),
        ] {
            for format in [Format::Json, Format::Csv] {
                let path = tmp.0.join(format!("{i}-{locale:?}-{format:?}"));
                with_language(locale, || {
                    export(&path, &now, scope, format, true, Metric::Logical, &GO)
                })
                .unwrap();
                let raw = fs::read_to_string(path).unwrap();
                for private in [
                    "Wolkenfalter",
                    "Nachtblau",
                    "Montag",
                    "Zukunft",
                    "Änderung.",
                    ".bin",
                    "Mohn",
                    "秘密",
                    "Zugriff",
                    "Zusatz",
                    "Verschollen",
                    "privat",
                    "foobar",
                    "Testdaten",
                    "C:",
                    "D802",
                    "NTFS",
                ] {
                    assert!(!raw.contains(private), "leak {private} in {i}-{format:?}");
                }
                assert!(raw.contains(header));
                assert!(raw.contains("1970-01-01T00:00:00.1234567Z"));
            }
        }
    }
}

#[test]
fn invalid_report_cleans_only_its_own_output_and_rejects_alt_streams() {
    let idx = example();
    let tmp = Data::new();
    let output = tmp.0.join("Ausgabe.csv");
    let run = |path, ids| {
        export(
            path,
            &idx,
            Scope::View(ids),
            Format::Csv,
            false,
            Metric::Unique,
            &GO,
        )
    };
    assert!(run(&output, &[0, 1, u32::MAX]).is_err());
    assert!(!output.exists());
    run(&output, &[0, 1]).unwrap();
    let original = fs::read(&output).unwrap();
    assert_eq!(
        run(&output, &[3]).unwrap_err().kind(),
        ErrorKind::AlreadyExists
    );
    let stream = tmp.0.join("Ausgabe.csv:ADS");
    assert_eq!(
        run(&stream, &[3]).unwrap_err().kind(),
        ErrorKind::InvalidInput
    );
    assert!(!stream.exists());
    assert_eq!(fs::read(output).unwrap(), original);
}

fn read_report(index: &Index, scope: Scope<'_>, format: Format) -> String {
    let tmp = Data::new();
    let path = tmp.0.join("Report");
    export(&path, index, scope, format, false, Metric::Logical, &GO).unwrap();
    fs::read_to_string(path).unwrap()
}

#[test]
fn english_default_and_german_export_schema_match_in_csv_and_json() {
    const EN: &str = concat!(
        "Scope,Rows,Method,Metric,Root,StartUTC,EndUTC,BaselineStartUTC,BaselineEndUTC,",
        "Elevated,Cancelled,ScanIncomplete,TotalIssues,PathsAnonymized,",
        "Kind,Name,Path,PathUTF16Hex,Bytes,LogicalBytes,AllocatedBytes,UniqueBytes,ADSBytes,",
        "Files,Folders,Attributes,ModifiedUTC,Links,Reference,Skipped,Incomplete,Issue,",
        "Change,BeforeBytes,NowBytes,DeltaBytes"
    );
    const DE: &str = concat!(
        "Umfang;Zeilen;Methode;Metrik;Wurzel;BeginnUTC;EndeUTC;ReferenzBeginnUTC;ReferenzEndeUTC;",
        "Erhoeht;Abgebrochen;ScanUnvollstaendig;HinweiseGesamt;PfadeAnonymisiert;",
        "Art;Name;Pfad;PfadUTF16Hex;Bytes;LogischBytes;BelegtBytes;EindeutigBytes;DavonADSBytes;",
        "Dateien;Ordner;Attribute;GeaendertUTC;Links;Verweis;Uebersprungen;Unvollstaendig;Hinweis;",
        "Aenderung;VorherBytes;JetztBytes;DeltaBytes"
    );
    let old = changes(false, false);
    let now = changes(true, true);
    let diff = compare(&old, &now, Metric::Logical, &GO).unwrap();
    let scope = Scope::Compare(&old, &diff);
    let verify = |header: &str, sep: char, array: &str, metric: &str, change: &str| {
        let csv = read_report(&now, scope, Format::Csv);
        let json = read_report(&now, scope, Format::Json);
        let (first, rows) = csv
            .strip_prefix('\u{feff}')
            .unwrap()
            .split_once("\r\n")
            .unwrap();
        assert_eq!(first, header);
        assert_eq!(rows.lines().count(), diff.len());
        for line in rows.lines() {
            let mut quoted = false;
            let separators = line
                .chars()
                .filter(|&ch| {
                    if ch == '"' {
                        quoted = !quoted;
                    }
                    !quoted && ch == sep
                })
                .count();
            assert!(!quoted);
            assert_eq!(separators, header.matches(sep).count());
        }
        for key in header.split(sep) {
            assert!(json.contains(&format!("\"{key}\":")), "{key}");
        }
        assert!(json.contains(&format!("\"{array}\":[")));
        assert!(json.contains(metric) && json.contains(change));
        assert!(json.contains("\"DeltaBytes\":-41943040"));
        assert!(json.contains("\"DeltaBytes\":220200960"));
        assert!(json.contains("\"Name\":\"Wachstum\""));
    };
    verify(
        EN,
        ',',
        "Entries",
        "\"Metric\":\"Size\"",
        "\"Change\":\"Grew\"",
    );
    with_language(Language::German, || {
        verify(
            DE,
            ';',
            "Eintraege",
            "\"Metrik\":\"Größe\"",
            "\"Aenderung\":\"Gewachsen\"",
        );
    });
    assert!(read_report(&now, Scope::View(&[]), Format::Csv).contains("\"Empty view\""));
}

#[test]
fn changing_language_localizes_diagnostics_without_altering_snapshot_bytes_or_filenames() {
    let tmp = Data::new();
    let input = tmp.0.join("Eingang.tfg");
    let output = tmp.0.join("Output.tfg");
    let mut index = collection();
    let mut entry = file("Symbolischer Link", 2, 1024);
    entry.issue = "Junction – defekt – Ziel fehlt, nicht verfolgt".into();
    index.push(0, entry).unwrap();
    index.finish();
    with_language(Language::German, || save(&input, &index, &GO)).unwrap();
    let restored = load(&input, &GO).unwrap();
    let issues = Scope::Problems(&[0]);
    let en = read_report(&restored, issues, Format::Json);
    assert!(en.contains("\"Issue\":\"Junction – broken link – target missing, link skipped\""));
    assert!(en.contains("\"Name\":\"Symbolischer Link\""));
    let de = with_language(Language::German, || {
        read_report(&restored, issues, Format::Json)
    });
    assert!(de.contains("\"Hinweis\":\"Junction – defekt – Ziel fehlt, nicht verfolgt\""));
    save(&output, &restored, &GO).unwrap();
    assert_eq!(fs::read(input).unwrap(), fs::read(output).unwrap());
}

#[test]
fn translated_groups_keep_extensions_and_exact_byte_totals() {
    let index = example();
    let groups = ["Ohne Erweiterung", "Letzte 24 Stunden", ".Unbekannt"].map(|title| GroupRow {
        title: title.into(),
        bytes: 42,
        count: 4,
        incomplete: false,
    });
    let scope = Scope::Groups(&groups);
    let en = read_report(&index, scope, Format::Json);
    assert!(en.contains("\"Name\":\"No extension\""));
    assert!(en.contains("\"Name\":\"Last 24 hours\""));
    let de = with_language(Language::German, || {
        read_report(&index, scope, Format::Json)
    });
    assert!(de.contains("\"Name\":\"Ohne Erweiterung\""));
    assert!(de.contains("\"Name\":\"Letzte 24 Stunden\""));
    for data in [en, de] {
        assert!(data.contains("\"Name\":\".Unbekannt\""));
        assert_eq!(data.matches("\"Bytes\":42,").count(), 3);
    }
}

#[test]
fn localized_errors_retain_their_machine_readable_error_kinds() {
    let tmp = Data::new();
    let path = tmp.0.join("Broken.tfg");
    fs::write(&path, b"broken").unwrap();
    let verify = |bad: &str, exists: &str| {
        let error = load(&path, &GO).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert_eq!(error.to_string(), bad);
        let error = save(&path, &example(), &GO).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(error.to_string(), exists);
    };
    verify(
        "Invalid or damaged snapshot",
        "This file already exists. Choose a different name.",
    );
    with_language(Language::German, || {
        verify(
            "Ungültige oder beschädigte Bestandsdatei",
            "Datei existiert bereits. Bitte einen anderen Namen wählen.",
        );
    });
    assert_eq!(fs::read(path).unwrap(), b"broken");
}

#[test]
fn csv_formula_protection_and_json_exactness() {
    let mut idx = collection();
    let titles = [
        "=1+2",
        "+2",
        "-3",
        "@B",
        "＝1",
        "＋1",
        "－1",
        "＠1",
        "\t=1",
        "  =1",
        "\r=1",
        "\n=1",
        "\u{feff}=1",
        "\u{200b}=1",
        "\u{202e}=1",
        "a\";=Z",
        "a\",=Z",
    ];
    for (i, name) in titles.into_iter().enumerate() {
        idx.push(0, file(name, i as u8 + 4, 9_007_199_254_740_993))
            .unwrap();
    }
    idx.finish();
    for locale in [Language::English, Language::German] {
        with_language(locale, || {
            let csv = read_report(&idx, Scope::All, Format::Csv);
            let json = read_report(&idx, Scope::All, Format::Json);
            for data in [&csv, &json] {
                assert!(data.contains("9007199254740993"));
                assert!(data.contains("1970-01-01T00:00:00.1234567Z"));
            }
            assert!(csv.starts_with('\u{feff}'));
            assert_eq!(csv.lines().count(), titles.len() + 2);
            assert_eq!(csv.matches("\"Text · ").count(), titles.len() - 2);
            assert!(csv.contains("\"a\"\";=Z\""));
            assert!(csv.contains("\"a\"\",=Z\""));
            assert!(json.starts_with('{') && json.trim_end().ends_with("]}"));
            assert!(json.contains("\"Name\":\"a\\\";=Z\""));
            assert!(json.contains("\"Name\":\"a\\\",=Z\""));
            assert!(json.contains("\"Name\":\"\\t=1\""));
            assert!(json.contains("\"Name\":\"\\n=1\""));
            assert!(json.contains("\"Bytes\":9007199254740993,"));
            assert!(json.contains("\"Name\":\"=1+2\""));
        });
    }
}

#[test]
fn genuine_ntfs_scan_can_be_reopened_and_compared_after_source_disappears() {
    let output = Data::new();
    let before = output.0.join("Vorher.tfg");
    let after = output.0.join("Nachher.tfg");
    {
        let corpus = Data::new();
        let root = fs::canonicalize(&corpus.0).unwrap();
        let a = root.join("Wächst.csv");
        let b = root.join("Schrumpft.bin");
        fs::write(&a, [3; 50]).unwrap();
        fs::write(&b, [7; 70]).unwrap();
        fs::hard_link(&a, root.join("Zweiter Name")).unwrap();
        let capture = |path: &std::path::Path| {
            let idx = scan(&root, &Control::default(), |_| {}).unwrap();
            assert!(!idx.cancelled);
            assert_eq!(idx.node(0).files, 3);
            assert_eq!(idx.identities, 2);
            save(path, &idx, &GO).unwrap();
        };
        capture(&before);
        fs::write(&a, [8; 300]).unwrap();
        fs::write(&b, [9; 30]).unwrap();
        capture(&after);
    }
    let old = load(&before, &GO).unwrap();
    let now = load(&after, &GO).unwrap();
    assert!(!now.root.exists());
    assert!(old.offline && now.offline);
    assert_eq!(old.node(0).logical, 170);
    assert_eq!(now.node(0).logical, 630);
    let mut deltas: Vec<i128> = compare(&old, &now, Metric::Logical, &GO)
        .unwrap()
        .iter()
        .map(|r| r.delta.unwrap())
        .collect();
    deltas.sort_unstable();
    assert_eq!(deltas, [-40, 250, 250, 460]);
}

/// Default covers multiple 128 KiB I/O blocks. An explicit benchmark run
/// scales the same round trip to a million synthetic files, never a million
/// filesystem objects. Only one snapshot is on the test volume at a time.
#[test]
fn buffered_snapshot_round_trip() {
    let tmp = Data::new();
    let config = std::env::var("TFG_ARCHIVE_BENCH").unwrap_or_default();
    let (dirs, count, passes) = match config.as_str() {
        "normal" => (10_000u32, 100u32, 3),
        "wide" => (1, 1_000_000, 3),
        _ => (25, 100, 1),
    };
    if passes > 1 {
        let volume = rustytree::fs::volume(&fs::canonicalize(&tmp.0).unwrap()).unwrap();
        assert!(
            volume.available > 512 * MIB,
            "Mindestens 512 MiB freier Testplatz erforderlich"
        );
    }
    let mut idx = Index::new(r"C:\Analyse\Wald".into());
    idx.reserve(
        (dirs * (count + 1)) as usize,
        (dirs * (count * 16 + 12)) as usize,
    )
    .unwrap();
    for i in 0..dirs {
        let p = idx.push(0, dir(&format!("Baum{i:08}"), 1)).unwrap();
        for j in 0..count {
            let id = (u64::from(j) * 8111 % u64::from(count)) as u32;
            let serial = i * count + id + dirs + 1;
            let mut f = file(
                &format!("Fall{id:08}.dat"),
                0,
                (u64::from(serial) % 53 + 1) * 4096,
            );
            f.identity.as_mut().unwrap().id[..4].copy_from_slice(&serial.to_le_bytes());
            idx.push(p, f).unwrap();
        }
    }
    idx.finish();
    let path = tmp.0.join("Blocktest.tfg");
    for run in 1..=passes {
        let start = Instant::now();
        save(&path, &idx, &GO).unwrap();
        let write = start.elapsed();
        let bytes = fs::metadata(&path).unwrap().len();
        assert!(bytes > 128 * 1024);
        let start = Instant::now();
        let other = load(&path, &GO).unwrap();
        let read = start.elapsed();
        fs::remove_file(&path).unwrap();
        assert_eq!(idx.node(0).unique, other.node(0).unique);
        assert_eq!(idx.nodes.len(), other.nodes.len());
        let start = Instant::now();
        let delta = compare(&idx, &other, Metric::Unique, &GO).unwrap();
        let compare_time = start.elapsed();
        assert!(delta.is_empty());
        println!(
            "Lauf {run} · {} Knoten · {bytes} B · Speichern {write:.2?} · Laden {read:.2?} · Vergleich {compare_time:.2?}",
            idx.nodes.len()
        );
    }
}
#[test]
fn today_includes_large_unchanged_files_and_retains_keys() {
    use rustytree::query::{Column, Mode, View, project};
    let mut old = collection();
    let mut new = collection();
    for index in [&mut old, &mut new] {
        index.push(0, file("Konstant.iso", 2, 3_000 * MIB)).unwrap();
    }
    old.push(0, file("Verloren A", 3, 10)).unwrap();
    old.push(0, file("Verloren B", 4, 10)).unwrap();
    old.push(0, file("Wachstum", 5, 1)).unwrap();
    new.push(0, file("Wachstum", 5, 4096)).unwrap();
    old.finish();
    new.finish();
    let mut view = View {
        mode: Mode::Changes,
        metric: Metric::Logical,
        sort: Column::Delta,
        ..Default::default()
    };
    let diff = project(&new, &view, Some(&old), &GO).unwrap();
    let id = |r: &rustytree::query::ResultSet, previous| {
        r.identity(
            r.changes
                .iter()
                .position(|c| c.before == Some(previous))
                .unwrap() as u32,
        )
    };
    let id_a = id(&diff, 2);
    let id_b = id(&diff, 3);
    assert_ne!(id_a, id_b);
    assert_ne!(id_a, id(&diff, 4));
    assert!(!diff.changes.iter().any(|c| c.now == Some(1)));
    for metric in [Metric::Unique, Metric::Allocated, Metric::Logical] {
        view.metric = metric;
        view.sort = Column::Value;
        let sorted = project(&new, &view, Some(&old), &GO).unwrap();
        assert_eq!(id(&sorted, 2), id_a);
        assert_eq!(id(&sorted, 3), id_b);
        view.today = true;
        let today = project(&new, &view, Some(&old), &GO).unwrap();
        assert_eq!(today.rows.len(), 2);
        let big = today.changes[today.rows[0].key as usize];
        assert_eq!(
            (big.now, big.kind, big.delta),
            (Some(1), ChangeKind::SameSize, Some(0))
        );
        assert!(today.changes.iter().all(|c| c.now.is_some()));
        view.today = false;
    }
}
