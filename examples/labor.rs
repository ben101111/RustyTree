//! Ausschließlich synthetische, deterministische GUI-Testdaten.
//! Kein Pfad aus den Indexeinträgen wird im Dateisystem aufgerufen.
use rustytree::{
    archive::{self, ChangeKind},
    fs::{Entry, Volume},
    i18n::Language,
    lens,
    model::{Identity, Index, Metric},
    query::{self, Column, Mode, View},
};
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

const KIB: u64 = 1 << 10;
const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;
const SEC: u64 = 10_000_000;
const DAY: u64 = 86_400 * SEC;
const FIRST: u64 = 134_421_454_020_000_000; // 19.12.2026 09:16:42 UTC
const SECOND: u64 = 134_427_502_240_000_000; // 26.12.2026 09:17:04 UTC
const SERIAL: u64 = 0x5446_474c_4142_0001;
static STOP: AtomicBool = AtomicBool::new(false);

fn directory() -> io::Result<PathBuf> {
    let mut dst = std::env::current_dir()?;
    for name in ["qa", "labor"] {
        dst.push(name);
        match std::fs::create_dir(&dst) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        let m = dst.symlink_metadata()?;
        if !m.is_dir() || m.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other(
                "Laborordner ist ein Verweis oder ungeeignet",
            ));
        }
    }
    Ok(dst)
}

fn seed(id: u64) -> u64 {
    // Gleiche Größen und Alter auch bei wiederholtem Erzeugen.
    let x = id
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    x ^ (x >> 23) ^ (x << 13)
}

fn modified(id: u64) -> u64 {
    let n = seed(id);
    let age = match n % 10 {
        0 => 0,
        1 => 1 + n % 6,
        2 | 3 => 7 + n % 22,
        4 | 5 => 30 + n % 59,
        6 | 7 => 90 + n % 270,
        8 => 365 + n % 730,
        _ => 1095 + n % 365,
    };
    FIRST - age * DAY - (1_800 + n % 79_200) * SEC
}

fn item(name: &str, key: u64, bytes: u64, folder: bool) -> Entry {
    Entry {
        name: name.encode_utf16().collect(),
        identity: Some(Identity {
            volume: SERIAL,
            id: u128::from(key).to_le_bytes(),
        }),
        attr: if folder { 16 } else { 32 },
        modified: modified(key),
        logical: bytes,
        allocated: Some(bytes),
        ads: Some(0),
        links: Some(1),
        ..Entry::default()
    }
}

fn base(new: bool, large: bool, language: Language) -> Index {
    let (root, label) = match language {
        Language::English => (r"T:\Archive", "Archive · Demo"),
        Language::German => (r"T:\Archiv", "Archiv · Labor"),
    };
    let mut i = Index::new(root.into());
    i.set_root(item("", 1, 0, true));
    i.ended = if new { SECOND } else { FIRST };
    i.started = i.ended - if large { 8 * SEC } else { SEC / 2 };
    let (total, free) = if large {
        (32_768 * GIB, 8_192 * GIB)
    } else {
        (512 * GIB, 96 * GIB - u64::from(new) * 210 * MIB)
    };
    i.volume = Some(Volume {
        root: r"T:\".into(),
        label: label.into(),
        fs: "NTFS".into(),
        total,
        free,
        available: free,
        serial: SERIAL,
        remote: false,
    });
    i
}

fn push(i: &mut Index, parent: u32, e: Entry) -> u32 {
    i.push(parent, e).expect("Synthetischer Eintrag")
}

fn folder(i: &mut Index, parent: u32, name: &str) -> u32 {
    let key = i.nodes.len() as u64 + 1;
    push(i, parent, item(name, key, 0, true))
}

fn file(i: &mut Index, parent: u32, name: &str, size: u64) -> u32 {
    let key = i.nodes.len() as u64 + 1;
    push(i, parent, item(name, key, size, false))
}

fn series(i: &mut Index, parent: u32, prefix: &str, ext: &str, total: u64, count: u64) {
    // Kumulierte Grenzen in ganzen 4-KiB-Einheiten. Die letzte Datei
    // schließt den Rest exakt, auch wenn Größen unterschiedlich ausfallen.
    assert!(total.is_multiple_of(4096));
    let blocks = total / 4096;
    let mut previous = 0;
    for n in 1..=count {
        let boundary = if n == count {
            blocks
        } else {
            let jitter = seed(n) % (blocks / count / 2).max(1);
            n * blocks / count + jitter
        };
        let name = format!("{prefix} {n:04}.{ext}");
        file(i, parent, &name, (boundary - previous) * 4096);
        previous = boundary;
    }
}

fn batch(i: &mut Index, parent: u32, name: &str, prefix: &str, ext: &str, mib: u64, n: u64) -> u32 {
    let id = folder(i, parent, name);
    series(i, id, prefix, ext, mib * MIB, n);
    id
}

fn demo(new: bool, language: Language) -> Index {
    // Fixture names are generated explicitly, independent of the UI language.
    // Both sets share the exact same identities, dates, structure and sizes.
    let name = |en: &'static str, de: &'static str| match language {
        Language::English => en,
        Language::German => de,
    };
    let mut i = base(new, false, language);
    i.reserve(24_000, 650_000).unwrap();
    let users = folder(&mut i, 0, name("Users", "Benutzer"));
    let ben = folder(&mut i, users, "Ben");
    let projects = folder(&mut i, ben, name("Projects", "Projekte"));
    let quay = folder(&mut i, projects, name("North Quay", "Nordkai"));
    let survey = folder(&mut i, quay, name("Survey", "Vermessung"));
    batch(
        &mut i,
        survey,
        name("Orthophotos", "Orthofotos"),
        name("North Shore tile", "Kachel Nordufer"),
        "tif",
        14 * 1024,
        8192,
    );
    batch(
        &mut i,
        survey,
        name("Point clouds", "Punktwolken"),
        name("Survey area", "Messbereich"),
        "laz",
        6 * 1024,
        24,
    );
    batch(
        &mut i,
        quay,
        name("Drawings", "Planunterlagen"),
        name("Phase", "Bauabschnitt"),
        "dwg",
        6 * 1024,
        84,
    );
    let release = folder(&mut i, quay, name("Approvals", "Freigaben"));
    let a = file(
        &mut i,
        release,
        name(
            "North section – Approval with review notes.pdf",
            "Bauabschnitt Nord – Freigabe mit Prüfvermerken.pdf",
        ),
        if new { 510 * MIB } else { 260 * MIB },
    );
    let b = file(
        &mut i,
        release,
        name(
            "Progress update for the site team.pptx",
            "Projektstand für die Bauleitung.pptx",
        ),
        if new { 58 * MIB } else { 98 * MIB },
    );
    if new {
        i.nodes[a as usize].modified = SECOND - 1_275 * SEC;
        i.nodes[b as usize].modified = SECOND - 13_200 * SEC;
    }
    series(
        &mut i,
        release,
        name("Inspection report", "Prüfprotokoll"),
        "pdf",
        (3 * 1024 - 358) * MIB,
        89,
    );
    batch(
        &mut i,
        projects,
        name("Ferry Terminal", "Fährterminal"),
        name("Detail drawing", "Detailzeichnung"),
        "dwg",
        10 * 1024,
        190,
    );
    batch(
        &mut i,
        projects,
        name("City Gardens", "Stadtgarten"),
        name("Site plan", "Übersichtsplan"),
        "pdf",
        5 * 1024,
        340,
    );

    batch(
        &mut i,
        ben,
        name("Pictures", "Bilder"),
        name("Photo", "Aufnahme"),
        "jpg",
        21 * 1024,
        1400,
    );
    batch(
        &mut i,
        ben,
        "Videos",
        name("Site visit", "Begehung"),
        "mp4",
        16 * 1024,
        19,
    );
    let downloads = folder(&mut i, ben, "Downloads");
    file(
        &mut i,
        downloads,
        name(
            "Toolkit – Offline installer.iso",
            "Werkzeugpaket – Offline-Installation.iso",
        ),
        8 * GIB,
    );
    series(
        &mut i,
        downloads,
        name("Delivery", "Lieferung"),
        "zip",
        3 * GIB,
        36,
    );
    batch(
        &mut i,
        ben,
        name("Documents", "Dokumente"),
        name("Site diary", "Bautagebuch"),
        "pdf",
        8 * 1024,
        325,
    );
    let vm = folder(&mut i, ben, name("Virtual Machines", "Virtuelle Maschinen"));
    file(
        &mut i,
        vm,
        name("Test machine.vhdx", "Testsystem.vhdx"),
        6 * GIB,
    );
    let mail = folder(&mut i, ben, name("Mailboxes", "Postfächer"));
    file(&mut i, mail, name("Projects.pst", "Projekte.pst"), 3 * GIB);
    file(
        &mut i,
        mail,
        name("Suppliers.pst", "Lieferanten.pst"),
        2 * GIB,
    );
    batch(&mut i, ben, "Audio", "Interview", "flac", 3 * 1024, 180);
    batch(
        &mut i,
        ben,
        "Desktop",
        name("Concept sketch", "Vorentwurf"),
        "skp",
        2 * 1024,
        23,
    );
    batch(
        &mut i,
        ben,
        name("Maps", "Karten"),
        name("Coastline", "Küstenabschnitt"),
        "gpkg",
        1536,
        64,
    );
    batch(
        &mut i,
        ben,
        name("Meetings", "Besprechungen"),
        name("Weekly meeting", "Jour fixe"),
        "pptx",
        1024,
        82,
    );
    batch(
        &mut i,
        ben,
        name("Templates", "Vorlagen"),
        name("Letterhead", "Briefbogen"),
        "dotx",
        768,
        410,
    );
    batch(
        &mut i,
        ben,
        name("Drafts", "Entwürfe"),
        name("Working copy", "Arbeitsstand"),
        "odt",
        512,
        191,
    );
    batch(
        &mut i,
        ben,
        name("Notes", "Notizen"),
        name("Meeting notes", "Gesprächsnotiz"),
        "docx",
        256,
        390,
    );
    folder(&mut i, ben, name("Inbox", "Eingang"));

    batch(
        &mut i,
        users,
        "Marie",
        name("Raw photo", "Rohaufnahme"),
        "dng",
        64 * 1024,
        1832,
    );
    batch(
        &mut i,
        users,
        "Sophie",
        name("Walkthrough", "Rundgang"),
        "mov",
        32 * 1024,
        81,
    );
    batch(
        &mut i,
        users,
        name("Public", "Öffentlich"),
        name("Project archive", "Projektarchiv"),
        "zip",
        18 * 1024,
        27,
    );
    batch(
        &mut i,
        users,
        name("Guest", "Gast"),
        name("Drawing", "Zeichnung"),
        "pdf",
        6 * 1024,
        147,
    );
    let backup = folder(&mut i, 0, name("Backups", "Sicherungen"));
    file(
        &mut i,
        backup,
        name(
            "North office – December system image.vhdx",
            "Büro Nord – Systemabbild Dezember.vhdx",
        ),
        54 * GIB,
    );
    series(
        &mut i,
        backup,
        name("Monthly backup", "Monatssicherung"),
        "7z",
        14 * GIB,
        12,
    );
    batch(
        &mut i,
        0,
        name("Projects", "Projekte"),
        name("Terrain model", "Geländemodell"),
        "rvt",
        36 * 1024,
        40,
    );
    batch(
        &mut i,
        0,
        name("Media", "Medien"),
        name("Drone footage", "Drohnenflug"),
        "mp4",
        20 * 1024,
        47,
    );
    batch(
        &mut i,
        0,
        name("Applications", "Anwendungen"),
        name("Installer", "Installationspaket"),
        "msi",
        15 * 1024,
        65,
    );
    batch(
        &mut i,
        0,
        name("Shared Documents", "Gemeinsame Dokumente"),
        name("Scope of work", "Leistungsbeschreibung"),
        "docx",
        8 * 1024,
        852,
    );
    batch(
        &mut i,
        0,
        name("Databases", "Datenbanken"),
        name("Survey data", "Messreihe"),
        "sqlite",
        5 * 1024,
        20,
    );
    batch(
        &mut i,
        0,
        name("Temporary Files", "Temporäre Dateien"),
        name("Autosave", "Zwischenstand"),
        "tmp",
        3 * 1024,
        476,
    );
    batch(
        &mut i,
        0,
        name("Logs", "Protokolle"),
        name("Log", "Protokoll"),
        "log",
        2 * 1024,
        1080,
    );
    let import = folder(&mut i, 0, name("Imports", "Import"));
    for (old, current, size) in [
        (
            name("November draft.zip", "Entwurf November.zip"),
            name("December draft.zip", "Entwurf Dezember.zip"),
            150,
        ),
        (
            name("November survey.dwg", "Aufmaß November.dwg"),
            name("December survey.dwg", "Aufmaß Dezember.dwg"),
            36,
        ),
    ] {
        let key = i.nodes.len() as u64 + 1 + u64::from(new) * 1_000_000;
        let mut e = item(if new { current } else { old }, key, size * MIB, false);
        if new {
            e.modified = SECOND - 4_920 * SEC;
        }
        push(&mut i, import, e);
    }
    series(
        &mut i,
        import,
        name("Packing list", "Lieferliste"),
        "xlsx",
        (1536 - 186) * MIB,
        120,
    );
    batch(
        &mut i,
        0,
        name("Templates", "Vorlagen"),
        name("Wiring diagram", "Schaltplan"),
        "svg",
        768,
        623,
    );
    batch(
        &mut i,
        0,
        name("Tools", "Werkzeuge"),
        name("Configuration", "Konfiguration"),
        "xml",
        512,
        484,
    );
    file(
        &mut i,
        0,
        name("Inventory.zip", "Bestandsdaten.zip"),
        256 * MIB,
    );

    i.finish();
    assert!(i.problems.is_empty() && !i.node(0).incomplete());
    assert_eq!(i.node(0).files, 17_955);
    assert_eq!(i.node(0).dirs, 40);
    assert_eq!(i.node(ben).files, 12_045);
    let diff = u64::from(new) * 210 * MIB;
    for metric in [Metric::Logical, Metric::Allocated, Metric::Unique] {
        assert_eq!(i.node(0).value(metric), 400 * GIB + diff);
        assert_eq!(i.node(users).value(metric), 240 * GIB + diff);
        assert_eq!(i.node(ben).value(metric), 120 * GIB + diff);
        let levels = lens::levels(&i, ben, metric);
        let segment = levels[1]
            .segments
            .iter()
            .find(|s| s.target == lens::Target::Item(ben))
            .unwrap();
        assert_eq!(segment.value, 120 * GIB + diff);
        if !new {
            assert_eq!(segment.value * 2, levels[1].total);
        }
    }
    assert_eq!(
        lens::follow(&i, 0, Metric::Unique)
            .iter()
            .map(|&id| i.title(id))
            .collect::<Vec<_>>(),
        match language {
            Language::English => [
                "Archive",
                "Users",
                "Ben",
                "Projects",
                "North Quay",
                "Survey",
                "Orthophotos"
            ],
            Language::German => [
                "Archiv",
                "Benutzer",
                "Ben",
                "Projekte",
                "Nordkai",
                "Vermessung",
                "Orthofotos"
            ],
        }
    );
    i
}

fn validate_demo(old: &Index, new: &Index) -> io::Result<()> {
    for metric in [Metric::Logical, Metric::Allocated, Metric::Unique] {
        let deltas = archive::compare(old, new, metric, &STOP)?;
        assert_eq!(
            deltas
                .iter()
                .filter(|c| c.kind == ChangeKind::Removed)
                .count(),
            2
        );
        assert_eq!(
            deltas.iter().filter(|c| c.kind == ChangeKind::New).count(),
            2
        );
        assert!(
            deltas
                .iter()
                .any(|c| c.delta == Some(i128::from(250 * MIB)))
        );
        assert!(
            deltas
                .iter()
                .any(|c| c.delta == Some(-i128::from(40 * MIB)))
        );
        assert!(
            deltas
                .iter()
                .any(|c| c.now == Some(0) && c.delta == Some(i128::from(210 * MIB)))
        );
        assert!(!deltas.iter().any(|c| c.kind == ChangeKind::Unknown));
    }
    let largest = query::query(
        old,
        &View {
            mode: Mode::Largest,
            metric: Metric::Unique,
            sort: Column::Value,
            ..View::default()
        },
        &STOP,
    )
    .map_err(io::Error::other)?;
    assert_eq!(old.node(largest.rows[0].key).unique, 54 * GIB);
    Ok(())
}

fn write_once(path: &Path, index: &Index) -> io::Result<()> {
    match archive::save(path, index, &STOP) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let other = archive::load(path, &STOP)?;
            if other.root != index.root
                || other.started != index.started
                || other.ended != index.ended
                || index.nodes.len() != other.nodes.len()
                || index.nodes.iter().enumerate().any(|(position, n)| {
                    let id = position as u32;
                    let old = other.node(id);
                    old.id() != n.id()
                        || old.parent != n.parent
                        || other.name(id) != index.name(id)
                        || old.logical != n.logical
                        || old.allocated != n.allocated
                        || old.unique != n.unique
                        || old.modified != n.modified
                        || old.attr != n.attr
                        || old.links != n.links
                        || old.ads != n.ads
                })
            {
                return Err(io::Error::other(
                    "Abweichende vorhandene Datei. Kein Überschreiben.",
                ));
            }
            eprintln!("Vorhandene identische Testdaten bestätigt.");
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn make_demo(dst: &Path, language: Language) -> io::Result<()> {
    let [before, after] = match language {
        Language::English => ["Demo-en.tfg", "Demo-en-new.tfg"],
        Language::German => ["Demo.tfg", "Demo-neu.tfg"],
    };
    let mut loaded = Vec::new();
    for (name, new) in [(before, false), (after, true)] {
        let index = demo(new, language);
        let path = dst.join(name);
        write_once(&path, &index)?;
        let offline = archive::load(&path, &STOP)?;
        assert!(offline.offline);
        assert_eq!(index.node(0).unique, offline.node(0).unique);
        println!(
            "{name} · {} Dateien, {} Ordner, {} Bytes, {} Bytes TFG",
            offline.node(0).files,
            offline.node(0).dirs,
            offline.node(0).unique,
            path.metadata()?.len()
        );
        loaded.push(offline);
    }
    validate_demo(&loaded[0], &loaded[1])
}

const GROUPS: [&str; 20] = [
    "Abrechnung",
    "Angebote",
    "Bauleitung",
    "Dokumentation",
    "Entwicklung",
    "Forschung",
    "Geodaten",
    "Handbücher",
    "Instandhaltung",
    "Konstruktion",
    "Lager",
    "Medien",
    "Nachweise",
    "Organisation",
    "Planung",
    "Qualität",
    "Rohdaten",
    "Schulungen",
    "Verwaltung",
    "Werkstatt",
];

/// Namensstamm, Erweiterung, obere Grenze der logischen Länge in KiB.
const KINDS: [(&str, &str, u64); 20] = [
    ("Bericht", ".pdf", 2048),
    ("Protokoll", ".log", 256),
    ("Rechnung", ".pdf", 1024),
    ("Scan", ".tif", 12288),
    ("Zeichnung", ".dwg", 40960),
    ("Auswertung", ".xlsx", 512),
    ("Aufnahme", ".jpg", 8192),
    ("Entwurf", ".odt", 768),
    ("Messwerte", ".csv", 1536),
    ("Projekt", ".zip", 65536),
    ("Abnahme", ".docx", 512),
    ("Übersicht", ".svg", 256),
    ("Begehung", ".mp4", 131072),
    ("Abschnitt", ".ifc", 16384),
    ("Karte", ".png", 4096),
    ("Protokoll", ".txt", 48),
    ("Tabelle", ".ods", 1536),
    ("Aufmaß", ".dxf", 12288),
    ("Parameter", ".xml", 64),
    ("README", "", 8),
];

fn large_entry(n: u64) -> Entry {
    // Je zwei benachbarte Monate teilen sich den ersten Bericht, der
    // jeweils zweite Eintrag besitzt einen weiteren Namen außerhalb.
    let key = 2_000_000 + if n % 2000 == 1000 { n - 1000 } else { n };
    let (stem, ext, limit) = KINDS[(n % 20) as usize];
    let name = if n == 986_003 {
        "Entwicklungsserver – Systemabbild.vhdx".to_owned()
    } else if n % 10_000 == 710 {
        format!(
            "Freigabe Bauabschnitt West – Sitzung des Prüfungsausschusses – Fassung {n:06}{ext}"
        )
    } else {
        format!("{stem}-{n:06}{ext}")
    };
    let random = seed(key);
    let len = if n == 986_003 {
        96 * GIB
    } else if key % 8191 == 121 {
        0
    } else {
        1 + random % (limit * KIB)
    };
    // Synthetisches 4-KiB-Layout, keine Messheuristik des Produkts.
    let mut e = item(&name, key, len, false);
    let mut main = if len < 704 {
        len.next_multiple_of(8)
    } else {
        len.next_multiple_of(4096)
    };
    if key % 20 == 1 && main >= 32 * KIB {
        e.attr |= 0x800;
        main = (main / 4).next_multiple_of(4096);
    }
    if n == 986_003 {
        e.attr |= 0x200;
        main = 54 * GIB;
    }
    let streams = if key % 257 == 9 { 3 * 4096 } else { 0 };
    e.ads = Some(streams);
    e.allocated = Some(main + streams);
    if n % 1000 <= 1 {
        e.links = Some(2);
    }
    if key % 499 == 219 {
        e.attr |= 2;
    }
    e
}

fn large_index() -> Index {
    let mut i = base(true, true, Language::German);
    i.reserve(1_001_020, 21_000_000).unwrap();
    let mut n = 0;
    for name in GROUPS {
        let group = folder(&mut i, 0, name);
        for month in 0..50 {
            let at = 2022 * 12 + 10 + month;
            let block = folder(&mut i, group, &format!("{:04}-{:02}", at / 12, at % 12 + 1));
            for _ in 0..1000 {
                push(&mut i, block, large_entry(n));
                n += 1;
            }
        }
    }
    i.finish();
    i
}

fn validate_large(i: &Index) {
    assert_eq!(i.root, Path::new(r"T:\Archiv"));
    assert_eq!(i.started, SECOND - 8 * SEC);
    assert_eq!(i.ended, SECOND);
    assert_eq!(i.nodes.len(), 1_001_021);
    assert_eq!(i.node(0).files, 1_000_000);
    assert_eq!(i.node(0).dirs, 1_020);
    assert_eq!(i.identities, 999_500);
    assert_eq!(i.unidentified, 0);
    assert_eq!(i.node(0).logical, 7_765_472_203_339);
    assert_eq!(i.node(0).allocated, 7_717_587_934_136);
    assert_eq!(i.node(0).unique, 7_717_066_123_512);
    assert_eq!(i.node(0).ads, 47_812_608);
    assert!(i.problems.is_empty() && !i.node(0).incomplete());
    let vol = i.volume.as_ref().unwrap();
    assert_eq!(vol.serial, SERIAL);
    assert!(i.node(0).unique < vol.total - vol.free);
    let lengths = i
        .nodes
        .iter()
        .enumerate()
        .skip(1)
        .map(|(id, _)| i.name(id as u32).len());
    let units = lengths.clone().sum::<usize>();
    let max = lengths.max().unwrap();
    println!(
        "# Einträge {} · Name Ø {:.3} UTF-16-Einheiten, max. {max} · Node {} B",
        i.nodes.len() - 1,
        units as f64 / (i.nodes.len() - 1) as f64,
        size_of_val(i.node(0))
    );
    println!(
        "# Logisch {} B · belegt {} B · eindeutig {} B · ADS {} B",
        i.node(0).logical,
        i.node(0).allocated,
        i.node(0).unique,
        i.node(0).ads
    );
}

mod bench {
    use std::{io, time::Instant};
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
            Threading::{GetCurrentProcess, GetProcessHandleCount, GetProcessTimes},
        },
    };

    struct Sample {
        private: usize,
        peak: usize,
        handles: u32,
        cpu: u64,
    }

    fn sample() -> io::Result<Sample> {
        let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
        mem.cb = size_of_val(&mem) as u32;
        let mut handles = 0;
        let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
        // SAFETY: Das Pseudohandle ist geborgt. Die SDK-Puffer leben bis
        // zur Rückgabe, die Größe des Speicherausgabepuffers ist explizit.
        unsafe {
            let process = GetCurrentProcess();
            if K32GetProcessMemoryInfo(process, (&raw mut mem).cast(), mem.cb) == 0
                || GetProcessHandleCount(process, &mut handles) == 0
                || GetProcessTimes(process, &mut start, &mut end, &mut kernel, &mut user) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        let ticks = |x: FILETIME| (u64::from(x.dwHighDateTime) << 32) + u64::from(x.dwLowDateTime);
        Ok(Sample {
            private: mem.PrivateUsage,
            peak: mem.PeakPagefileUsage,
            handles,
            cpu: ticks(kernel) + ticks(user),
        })
    }

    pub fn header() {
        println!("Vorgang;ms;CPU_ms;Private_vor;Private_nach;Peak_bisher;Handles_vor;Handles_nach");
    }

    pub fn measure<T>(op: &str, f: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let before = sample()?;
        let start = Instant::now();
        let value = f()?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let after = sample()?;
        let cpu = (after.cpu - before.cpu) as f64 / 10_000.0;
        println!(
            "{op};{ms:.3};{cpu:.3};{};{};{};{};{}",
            before.private, after.private, after.peak, before.handles, after.handles
        );
        Ok(value)
    }
}

fn make_large(dst: &Path) -> io::Result<()> {
    let path = dst.join("Million.tfg");
    bench::header();
    if path.try_exists()? {
        eprintln!("Prüfe vorhandene Million.tfg ohne Überschreiben.");
    } else {
        if rustytree::fs::volume(dst)?.available < 512 * MIB {
            return Err(io::Error::other(
                "Weniger als 512 MiB für die Laborprüfung verfügbar",
            ));
        }
        let i = bench::measure("Erzeugen", || Ok(large_index()))?;
        validate_large(&i);
        bench::measure("Speichern", || archive::save(&path, &i, &STOP))?;
    }
    let loaded = bench::measure("Laden", || archive::load(&path, &STOP))?;
    assert!(loaded.offline);
    validate_large(&loaded);
    println!("# {} Bytes TFG", path.metadata()?.len());
    Ok(())
}

fn dry_scroll(i: &Index, rows: &[query::Row]) {
    // Ausschließlich die Datenanforderungen der virtuellen Tabelle.
    // Kein Ersatz für die separate Messung am echten Windows-Fenster.
    let mut elapsed = Vec::with_capacity(2_000);
    for page in 0..2000 {
        let first = seed(page) as usize % (rows.len() - 40);
        let begin = std::time::Instant::now();
        for row in &rows[first..first + 40] {
            std::hint::black_box((i.title(row.key), i.path(row.key)));
        }
        elapsed.push(begin.elapsed().as_nanos());
    }
    elapsed.sort_unstable();
    println!(
        "# 2000 zufällige 40er-Seiten · Name und Pfad · p50 {} ns · p95 {} ns · Maximum {} ns",
        elapsed[999], elapsed[1899], elapsed[1999]
    );
}

fn measure(dst: &Path) -> io::Result<()> {
    let path = dst.join("Million.tfg");
    bench::header();
    let index = bench::measure("Laden", || archive::load(&path, &STOP))?;
    assert!(index.offline);
    validate_large(&index);
    for (name, mode, sort, desc, filter) in [
        ("Baum", Mode::Tree, Column::Value, true, ""),
        ("Größe", Mode::Largest, Column::Value, true, ""),
        ("Name", Mode::Largest, Column::Name, false, ""),
        ("Zeit", Mode::Largest, Column::Modified, true, ""),
        ("Suche", Mode::Search, Column::Value, true, "Rechnung"),
        (
            "Filter",
            Mode::Search,
            Column::Name,
            false,
            "Rechnung typ:pdf min:512KiB",
        ),
        ("Dateitypen", Mode::Types, Column::Value, true, ""),
        ("Alter", Mode::Age, Column::Value, true, ""),
    ] {
        let view = View {
            mode,
            sort,
            desc,
            filter: filter.into(),
            ..View::default()
        };
        let result = bench::measure(name, || {
            query::query(&index, &view, &STOP).map_err(io::Error::other)
        })?;
        let rows = &result.rows;
        assert!(!result.partial && !rows.is_empty());
        match view.mode {
            Mode::Tree => assert_eq!(rows.len(), 20),
            Mode::Largest => {
                assert_eq!(rows.len(), 1_000_000);
                assert_eq!(result.total, index.node(0).unique);
                match sort {
                    Column::Value => {
                        assert_eq!(index.node(rows[0].key).unique, 54 * GIB);
                        assert!(rows.windows(2).all(|p| index.node(p[0].key).unique>=index.node(p[1].key).unique));
                        dry_scroll(&index, rows);
                    }
                    Column::Name => assert!(
                        rows.windows(2)
                            .all(|p| index.name(p[0].key) <= index.name(p[1].key))
                    ),
                    Column::Modified => {
                        assert!(
                            rows.windows(2)
                                .all(|p| index.node(p[0].key).modified
                                    >= index.node(p[1].key).modified)
                        )
                    }
                    _ => unreachable!(),
                }
            }
            Mode::Search => {
                if name == "Suche" {
                    // „Abrechnung“ passt ebenfalls. Die dort liegenden
                    // 2.500 Rechnungen dürfen in der Summe nur einmal zählen.
                    assert_eq!(rows.len(), 50_001);
                    assert_eq!(
                        rows.iter().filter(|r| index.node(r.key).is_dir()).count(),
                        1
                    );
                    assert_eq!(index.title(1), "Abrechnung");
                    let outside = (50_002..1_000_000)
                        .step_by(20)
                        .map(|n| large_entry(n).allocated.unwrap())
                        .sum::<u64>();
                    assert_eq!(result.total, index.node(1).unique + outside);
                } else {
                    assert!(
                        rows.len() < 50_000
                            && rows.iter().all(|r| index.node(r.key).unique >= 512 * KIB)
                    );
                }
                println!("# {name} · {} Treffer", rows.len());
            }
            Mode::Age | Mode::Types => {
                assert_eq!(
                    result.groups.iter().map(|g| g.count as u64).sum::<u64>(),
                    1_000_000
                );
                assert_eq!(result.total, index.node(0).unique);
            }
            _ => unreachable!(),
        }
    }
    bench::measure("Nach Abfragen", || Ok(()))
}

fn extra_sort(dst: &Path) -> io::Result<()> {
    bench::header();
    let index = bench::measure("Laden", || archive::load(&dst.join("Million.tfg"), &STOP))?;
    assert!(index.offline);
    validate_large(&index);
    for (name, mode, sort, filter) in [
        ("Pfadsuche", Mode::Search, Column::Name, "pfad:Abrechnung"),
        ("Typ", Mode::Largest, Column::Type, ""),
        ("Pfad", Mode::Largest, Column::Path, ""),
    ] {
        let view = View {
            mode,
            sort,
            desc: false,
            filter: filter.into(),
            ..View::default()
        };
        let result = bench::measure(name, || {
            query::query(&index, &view, &STOP).map_err(io::Error::other)
        })?;
        if view.mode == Mode::Search {
            assert_eq!(result.rows.len(), 50_051);
            assert_eq!(result.total, index.node(1).unique);
            continue;
        }
        assert_eq!(result.rows.len(), 1_000_000);
        assert_eq!(result.total, index.node(0).unique);
        // Die Validierung erfolgt nach dem Zeitmesspunkt und unabhängig
        // von der Sortierimplementierung für alle benachbarten Paare.
        for pair in result.rows.windows(2) {
            let (a, b) = (pair[0].key, pair[1].key);
            if sort == Column::Path {
                assert!(index.path(a) <= index.path(b));
            } else {
                assert!(query::extension(&index, a) <= query::extension(&index, b));
            }
        }
    }
    bench::measure("Nach Abfragen", || Ok(()))
}

fn main() -> io::Result<()> {
    let target = directory()?;
    match std::env::args().nth(1).as_deref() {
        Some("demo") => make_demo(&target, Language::German),
        Some("demo-en") => make_demo(&target, Language::English),
        Some("million") => make_large(&target),
        Some("messen") => measure(&target),
        Some("sortieren") => extra_sort(&target),
        Some("alle") => {
            make_demo(&target, Language::German)?;
            make_demo(&target, Language::English)?;
            make_large(&target)?;
            measure(&target)
        }
        _ => Err(io::Error::other(
            "Aufruf mit demo, demo-en, million, messen, sortieren oder alle",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lens_fixture_and_growth() {
        for language in [Language::German, Language::English] {
            validate_demo(&demo(false, language), &demo(true, language)).unwrap();
        }
    }

    #[test]
    fn localized_demo_preserves_measurements() {
        for new in [false, true] {
            let de = demo(new, Language::German);
            let en = demo(new, Language::English);
            assert_eq!(en.root, Path::new(r"T:\Archive"));
            assert_eq!(en.ended, de.ended);
            assert_eq!(en.started, de.started);
            assert_eq!(en.nodes.len(), de.nodes.len());
            for (a, b) in en.nodes.iter().zip(&de.nodes) {
                assert_eq!(a.id(), b.id());
                assert_eq!(a.parent, b.parent);
                assert_eq!(a.modified, b.modified);
                assert_eq!(a.logical, b.logical);
                assert_eq!(a.allocated, b.allocated);
                assert_eq!(a.unique, b.unique);
                assert_eq!(a.attr, b.attr);
            }
        }
    }
}
