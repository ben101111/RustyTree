//! Ende-zu-Ende-Prüfungen auf frisch erzeugten NTFS-Daten.
//! Der Sollwert kommt aus der unabhängigen Referenz oder aus dem Testmanifest.
#[path = "groundtruth/fixtures.rs"]
mod fixtures;
#[path = "groundtruth/oracle.rs"]
mod oracle;

use fixtures::{GIB, MIB, sparse, write_new};
use rustytree::archive::{ChangeKind, Format, Scope, compare, export, load, save};
use rustytree::lens::{Target, follow, levels};
use rustytree::model::{Index, Metric};
use rustytree::query::{Column, Mode, View, query};
use rustytree::scan::{Control, refresh, scan};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE, FILE_ATTRIBUTE_SYSTEM,
    FILE_FLAG_BACKUP_SEMANTICS,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let parent = fixtures::area().unwrap();
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!("acceptance-{}-{id}", std::process::id()));
        fs::create_dir(&path).expect("frisches Testverzeichnis");
        Self(path)
    }
}

fn remove_test_tree(path: &Path) -> io::Result<()> {
    let attrs = fs::symlink_metadata(path)?.file_attributes();
    if attrs & FILE_ATTRIBUTE_DIRECTORY == 0 {
        return fs::remove_file(path);
    }
    if attrs & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
        for item in fs::read_dir(path)? {
            remove_test_tree(&item?.path())?;
        }
    }
    // Bei einer Junction entfernt RemoveDirectoryW genau den Verweis.
    fs::remove_dir(path)
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Nur den in new() frisch angelegten Ordner anfassen, keine Suchmuster.
        if self.0.parent() == fixtures::area().ok().as_deref()
            && let Err(e) = remove_test_tree(&self.0)
        {
            eprintln!("Temporärer Testbestand konnte nicht entfernt werden: {e}");
        }
    }
}

fn actual(path: &Path) -> Index {
    scan(path, &Control::default(), |_| {}).expect("Standardscan")
}

fn id(index: &Index, path: impl AsRef<Path>) -> u32 {
    let path = path.as_ref();
    let mut node = 0;
    for component in path.iter() {
        let name: Vec<_> = component.encode_wide().collect();
        node = index
            .children(node)
            .find(|&n| index.name(n) == name)
            .unwrap_or_else(|| panic!("Testeintrag fehlt: {path:?}"));
    }
    node
}

/// Abgleich vollständiger Scans. Jeder Summand kommt von Windows, nicht aus
/// der Aggregation des Programms. Neu gemessene Zuordnungen sind absichtlich
/// nicht auf eine feste Clustergröße oder MFT-Residenz festgelegt.
fn assert_totals(index: &Index, expected: oracle::Totals) {
    let root = index.node(0);
    assert!(!index.cancelled);
    assert!(index.problems.is_empty(), "{:?}", index.problems);
    assert!(!root.incomplete());
    assert_eq!(u64::from(root.files), expected.files);
    assert_eq!(u64::from(root.dirs), expected.folders);
    assert_eq!(u64::from(index.identities), expected.identities);
    assert_eq!(index.unidentified, 0);
    assert_eq!(root.logical, expected.logical);
    assert_eq!(root.allocated, expected.allocated);
    assert_eq!(root.unique, expected.unique);
    assert_eq!(root.ads, expected.streams);
}

fn stable(path: &Path) -> Index {
    let expected = oracle::scan(path).expect("NTFS-Referenz");
    let index = actual(path);
    assert_totals(&index, expected);
    index
}

#[test]
fn ntfs_manifest_including_sparse_compression_streams_wide_deep_and_junctions() {
    let scratch = Scratch::new();
    let root = scratch.0.join("Referenz ÄÖÜ");
    fixtures::sample(&root).expect("NTFS-Daten einschließlich Hardlinks und Junctions");

    let mass = stable(&root.join(fixtures::MASS));
    assert_eq!(mass.node(0).logical, 1700 * MIB);
    assert_eq!(mass.node(0).files, 101);
    let biggest = mass
        .children(0)
        .max_by_key(|&n| mass.node(n).logical)
        .unwrap();
    assert_eq!(mass.title(biggest), "Bauteile");
    assert_eq!(mass.node(biggest).logical, 1000 * MIB);
    let biggest_file = mass
        .descendants(0)
        .filter(|&n| !mass.node(n).is_dir())
        .max_by_key(|&n| mass.node(n).logical)
        .unwrap();
    assert_eq!(mass.title(biggest_file), "Hauptentwurf.dwg");
    assert_eq!(mass.node(biggest_file).logical, 700 * MIB);
    let c = AtomicBool::new(false);
    let mut view = View {
        metric: Metric::Logical,
        ..View::default()
    };
    let tree = query(&mass, &view, &c).unwrap();
    assert_eq!(tree.rows[0].key, biggest);
    view.mode = Mode::Largest;
    let ranking = query(&mass, &view, &c).unwrap();
    assert_eq!(ranking.rows.len(), 101);
    assert_eq!(ranking.rows[0].key, biggest_file);
    assert!(
        mass.path(ranking.rows[0].key)
            .ends_with(r"Entwurf\Hauptentwurf.dwg")
    );

    let special = stable(&root.join(fixtures::SPECIAL));
    let cmp = special.node(id(&special, "Protokoll.log"));
    assert_ne!(cmp.attr & FILE_ATTRIBUTE_COMPRESSED, 0);
    assert!(cmp.allocated < cmp.logical);
    let sparse = special.node(id(&special, "Datenbank.vhdx"));
    assert_ne!(sparse.attr & FILE_ATTRIBUTE_SPARSE_FILE, 0);
    assert_eq!(sparse.logical, 16 * GIB + 31);
    assert!(sparse.allocated > 0 && sparse.allocated < MIB);
    let hidden = special.node(id(&special, "Systemdatei.sys"));
    assert_ne!(hidden.attr & FILE_ATTRIBUTE_HIDDEN, 0);
    assert_ne!(hidden.attr & FILE_ATTRIBUTE_SYSTEM, 0);
    assert_eq!(special.node(id(&special, "README")).logical, 4);
    assert_eq!(special.node(id(&special, "Null")).logical, 0);
    let named = special.node(id(&special, "Daten.bin"));
    assert_eq!(named.logical, 4097);
    assert!(named.ads >= 8193 + 2048);
    assert!(special.own_ads(0) >= 7201);
    assert!(special.own_ads(id(&special, "Tiefer Bestand")) >= 9104);
    let mut longest = 0;
    for i in special
        .descendants(0)
        .filter(|&n| !special.node(n).is_dir())
    {
        let path = fs::canonicalize(special.path(i)).unwrap();
        longest = longest.max(path.as_os_str().encode_wide().count());
        let exact = oracle::file(&path).unwrap();
        let n = special.node(i);
        assert_eq!(n.logical, exact.logical);
        assert_eq!(n.allocated, exact.allocated);
        assert_eq!(n.ads, exact.streams);
        assert_eq!(n.links, exact.links);
    }
    assert!(longest > 512);
    for metric in [Metric::Logical, Metric::Allocated, Metric::Unique] {
        let map = query(
            &special,
            &View {
                mode: Mode::Map,
                metric,
                ..View::default()
            },
            &c,
        )
        .unwrap();
        let all = special.node(0).value(metric);
        assert_eq!(map.total, all);
        assert_eq!(map.tiles.iter().map(|t| t.segment.value).sum::<u64>(), all);
        assert_eq!(
            map.tiles
                .iter()
                .any(|t| t.segment.target == Target::Streams),
            metric != Metric::Logical
        );
        for tile in &map.tiles {
            let expected = tile.segment.value as f64 / all as f64;
            assert!((tile.w * tile.h - expected).abs() < 1e-10);
        }
    }

    let lens = stable(&root.join(fixtures::LENS));
    for metric in [Metric::Logical, Metric::Allocated, Metric::Unique] {
        let all = lens.node(0).value(metric);
        let users = lens.node(id(&lens, "Benutzer")).value(metric);
        let ben = lens.node(id(&lens, r"Benutzer\Ben")).value(metric);
        assert_eq!(ben * 2, users);
        assert_eq!(ben * 10, all * 3);
        let focus = id(&lens, r"Benutzer\Ben");
        let rows = levels(&lens, focus, metric);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].total, ben);
        let selected = rows[1]
            .segments
            .iter()
            .find(|s| s.target == Target::Item(focus))
            .unwrap();
        assert_eq!(selected.value * 2, rows[1].total);
        assert_eq!(rows[2].total * 10, rows[0].total * 3);
        for row in &rows {
            assert_eq!(row.segments.iter().map(|s| s.value).sum::<u64>(), row.total);
        }
        let small = rows[0]
            .segments
            .iter()
            .find_map(|s| match &s.target {
                Target::More(ids) => Some((ids, s.value)),
                _ => None,
            })
            .expect("Sammelgruppe für kleine Zweige");
        let detail = query(
            &lens,
            &View {
                mode: Mode::More(small.0.clone()),
                metric,
                ..View::default()
            },
            &c,
        )
        .unwrap();
        assert_eq!(detail.total, small.1);
        assert!(
            detail
                .rows
                .iter()
                .any(|r| r.key == id(&lens, "Zwischenspeicher"))
        );
        let route = follow(&lens, 0, metric);
        assert_eq!(
            route.last(),
            Some(&id(&lens, r"Benutzer\Ben\Projekte\Nordkai"))
        );
    }
    assert_eq!(lens.node(0).logical, 400 * GIB);
    let project = id(&lens, r"Benutzer\Ben\Projekte");
    let nested = id(&lens, r"Benutzer\Ben\Projekte\Nordkai");
    let forward = lens.selection(&[project, nested]);
    let reverse = lens.selection(&[nested, project]);
    assert_eq!(forward, reverse);
    assert_eq!(forward.nested, 1);
    assert_eq!(forward.allocated, lens.node(project).allocated);
    assert_eq!(forward.releasable, lens.node(project).allocated);

    let empty = stable(&root.join(fixtures::EMPTY));
    assert_eq!(empty.nodes.len(), 1);
    let wide = stable(&root.join(fixtures::WIDE));
    assert_eq!(wide.node(0).files, 4096);
    assert_eq!(wide.node(0).logical, 4095 * 4096 / 2);
    assert_eq!(wide.children(0).count(), 4096);
    let links = actual(&root.join(fixtures::REPARSE));
    assert_eq!(links.node(0).files, 1);
    assert_eq!(links.node(0).logical, 8192);
    assert_eq!(links.nodes.len(), 5);
    for name in [r"Unterordner\Zurück", r"Unterordner\Defekt"] {
        let n = id(&links, name);
        assert!(links.node(n).skipped());
        assert!(links.children(n).next().is_none());
        assert!(
            links
                .problems
                .iter()
                .any(|p| p.node == n && !p.message.is_empty())
        );
    }
}

#[test]
fn offline_filters_grouping_and_drilldown_match_fixture() {
    let scratch = Scratch::new();
    let root = scratch.0.join("Archiv");
    let nested = root.join("Reihe A");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&nested).unwrap();
    let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_577_836_800);
    for (name, size, offset) in [
        ("Probe-01.csv", 4096, 0),
        ("Probe-02.CSV", 8192, 1),
        ("Probe-03.csv", 16_384, 2),
        ("Probe-04.csv", 8192, 86_400),
        ("Probe-05.csv", 8192, 86_399),
        ("Probe-06.Äü", 8192, 0),
        ("Probe-07.äÜ", 8192, 0),
        ("README", 32, 4),
    ] {
        let f = File::create_new(nested.join(name)).unwrap();
        f.set_len(size).unwrap();
        f.set_modified(date + std::time::Duration::from_secs(offset))
            .unwrap();
    }
    File::create_new(root.join("Probe-00.csv"))
        .unwrap()
        .set_len(8192)
        .unwrap();
    let original = stable(&root);
    let snapshot = scratch.0.join("Test.tg");
    let cancel = AtomicBool::new(false);
    save(&snapshot, &original, &cancel).unwrap();
    // Nach dem Speichern ist der ursprüngliche Ordner nicht mehr erreichbar.
    let moved = scratch.0.join("Offline");
    assert_eq!(root.parent(), Some(scratch.0.as_path()));
    assert_eq!(moved.parent(), Some(scratch.0.as_path()));
    fs::rename(&root, &moved).unwrap();
    let idx = load(&snapshot, &cancel).unwrap();
    let mut v = View {
        mode: Mode::Search,
        metric: Metric::Logical,
        ..View::default()
    };
    v.filter =
        r#"probe-0?.* pfad:"Reihe A" typ:csv min:8KiB max:8KiB von:01.01.2020 bis:2020-01-01"#
            .into();
    let filtered = query(&idx, &v, &cancel).unwrap();
    assert_eq!(filtered.total, 16384);
    let names: Vec<_> = filtered.rows.iter().map(|r| idx.title(r.key)).collect();
    assert_eq!(names, ["Probe-02.CSV", "Probe-05.csv"]);
    v.filter = "typ:ohne".into();
    let plain = query(&idx, &v, &cancel).unwrap();
    assert_eq!(plain.total, 32);
    assert_eq!(idx.title(plain.rows[0].key), "README");
    v.filter = r#"pfad:"Archiv\Reihe A""#.into();
    let union = query(&idx, &v, &cancel).unwrap();
    assert_eq!(union.rows.len(), 9);
    assert_eq!(union.total, idx.node(id(&idx, "Reihe A")).logical);
    v.filter.clear();
    v.mode = Mode::Largest;
    for desc in [false, true] {
        v.desc = desc;
        for column in [Column::Type, Column::Path] {
            v.sort = column;
            let result = query(&idx, &v, &cancel).unwrap();
            let mut expected = idx
                .descendants(0)
                .filter(|&key| !idx.node(key).is_dir())
                .collect::<Vec<_>>();
            let suffix = |key| {
                idx.path(key)
                    .extension()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default()
            };
            expected.sort_by(|&a, &b| {
                let primary = if column == Column::Path {
                    idx.path(a).cmp(&idx.path(b))
                } else {
                    suffix(a).cmp(&suffix(b))
                };
                (if desc { primary.reverse() } else { primary })
                    .then_with(|| idx.name(a).cmp(idx.name(b)))
            });
            assert_eq!(
                result.rows.iter().map(|r| r.key).collect::<Vec<_>>(),
                expected
            );
        }
    }
    v.sort = Column::Value;
    v.mode = Mode::Types;
    let groups = query(&idx, &v, &cancel).unwrap();
    assert_eq!(groups.groups.len(), 3);
    assert_eq!(groups.total, idx.node(0).logical);
    let csv = groups
        .groups
        .iter()
        .find(|row| row.title == ".csv")
        .unwrap();
    assert_eq!(csv.count, 6);
    assert_eq!(csv.bytes, 53_248);
    v.mode = Mode::Members(csv.title.clone(), false);
    let members = query(&idx, &v, &cancel).unwrap();
    assert_eq!(members.rows.len(), 6);
    assert_eq!(members.total, csv.bytes);
    v.mode = Mode::Age;
    let groups = query(&idx, &v, &cancel).unwrap();
    assert_eq!(groups.groups.iter().map(|g| g.count).sum::<u32>(), 9);
    assert_eq!(groups.total, idx.node(0).logical);
    for group in groups.groups {
        v.mode = Mode::Members(group.title, true);
        let members = query(&idx, &v, &cancel).unwrap();
        assert_eq!(members.rows.len(), group.count as usize);
        assert_eq!(members.total, group.bytes);
    }
}

#[test]
fn hardlinks_deterministic_with_partial_refresh_and_external_name() {
    let scratch = Scratch::new();
    let root = &scratch.0;
    let archive = root.join("Archiv");
    let project = root.join("Projekt");
    fs::create_dir(&archive).unwrap();
    fs::create_dir(&project).unwrap();
    let primary = project.join("Original.dat");
    let alias = archive.join("Kopie.dat");
    File::create_new(&primary)
        .unwrap()
        .set_len(64 * MIB)
        .unwrap();
    fs::hard_link(&primary, &alias).expect("Hardlinks im lokalen NTFS-Testverzeichnis");
    let one = oracle::file(&primary).unwrap();
    assert_eq!(one.links, 2);
    assert!(one.allocated > 0);
    let initial = stable(root);
    let first = id(&initial, r"Archiv\Kopie.dat");
    let second = id(&initial, r"Projekt\Original.dat");
    assert_eq!(initial.node(0).logical, 128 * MIB);
    assert_eq!(initial.node(0).unique, one.allocated);
    assert_eq!(initial.node(first).owner, first);
    assert_eq!(initial.node(second).owner, first);
    assert_eq!(initial.node(second).logical, one.logical);
    assert_eq!(initial.node(second).unique, 0);
    assert_eq!(initial.links(first).len(), 2);
    for sort in [
        Column::Name,
        Column::Logical,
        Column::Allocated,
        Column::Unique,
        Column::Path,
    ] {
        let view = View {
            mode: Mode::Largest,
            sort,
            ..View::default()
        };
        let rows = query(&initial, &view, &AtomicBool::new(false)).unwrap();
        assert_eq!(rows.rows.len(), 2);
        assert!(rows.rows.iter().all(|r| initial.node(r.key).owner == first));
    }
    assert_eq!(initial.selection(&[first]).retained, one.allocated);
    let both = initial.selection(&[first, second]);
    assert_eq!(both.allocated, one.allocated * 2);
    assert_eq!(both.duplicates, one.allocated);
    assert_eq!(both.releasable, one.allocated);
    let expected = oracle::scan(root).unwrap();
    for workers in [1, 2, 4, 8] {
        let idx = scan(root, &Control::with_workers(workers), |_| {}).unwrap();
        assert_totals(&idx, expected);
        let name = id(&idx, r"Projekt\Original.dat");
        assert_eq!(idx.node(name).owner, id(&idx, r"Archiv\Kopie.dat"));
    }
    let external = stable(&project);
    assert_eq!(external.node(0).files, 1);
    assert_eq!(external.selection(&[0]).retained, one.allocated);
    assert_eq!(external.selection(&[0]).releasable, 0);
    fs::remove_file(&alias).unwrap();
    let partial = refresh(
        &initial,
        id(&initial, "Archiv"),
        &Control::default(),
        |_| {},
    )
    .unwrap();
    let fresh = stable(root);
    assert_totals(&partial, oracle::scan(root).unwrap());
    assert_eq!(partial.selection(&[0]), fresh.selection(&[0]));
    assert_eq!(partial.selection(&[0]).releasable, one.allocated);
    let remaining = partial.node(id(&partial, r"Projekt\Original.dat"));
    assert_eq!(remaining.unique, one.allocated);
    assert_eq!(remaining.links, 1);
    // Umgekehrter Vorgang. Ein neu angelegter Alias gehört zur bisherigen
    // Gruppe, obwohl der bereits bekannte Name außerhalb der Aktualisierung lag.
    fs::hard_link(&primary, &alias).unwrap();
    let rebuilt = refresh(
        &partial,
        id(&partial, "Archiv"),
        &Control::default(),
        |_| {},
    )
    .unwrap();
    assert_totals(&rebuilt, expected);
    assert_eq!(rebuilt.selection(&[0]), initial.selection(&[0]));
    // Ein zusätzlicher Datenstrom verändert auch die Belegung des zweiten Namens.
    write_new(&archive.join("Kopie.dat:Metadaten"), &[3; 8111]).unwrap();
    let changed = refresh(
        &rebuilt,
        id(&rebuilt, "Archiv"),
        &Control::default(),
        |_| {},
    )
    .unwrap();
    assert_totals(&changed, oracle::scan(root).unwrap());
    assert_eq!(
        changed.node(id(&changed, r"Archiv\Kopie.dat")).ads,
        changed.node(id(&changed, r"Projekt\Original.dat")).ads
    );
    assert!(changed.node(0).ads > 0);
}

#[test]
fn move_into_refreshed_branch_does_not_duplicate_single_link_bytes() {
    let scratch = Scratch::new();
    let root = &scratch.0;
    let branch = root.join("Ziel");
    fs::create_dir(&branch).unwrap();
    let old_name = root.join("Vorher");
    let new_name = branch.join("Danach");
    File::create_new(&old_name).unwrap().set_len(16384).unwrap();
    let initial = stable(root);
    fs::rename(old_name, new_name).unwrap();
    let updated = refresh(&initial, id(&initial, "Ziel"), &Control::default(), |_| {}).unwrap();
    assert_totals(&updated, oracle::scan(root).unwrap());
    assert_eq!(updated.node(0).files, 1);
    assert_eq!(updated.node(0).logical, 16384);
    assert!(!updated.node(0).incomplete());
}

#[test]
fn newly_linked_outside_name_cannot_retain_an_obsolete_free_estimate() {
    let scratch = Scratch::new();
    let root = &scratch.0;
    for folder in ["A", "B"] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    let a = root.join(r"A\x");
    let b = root.join(r"B\y");
    File::create_new(&a).unwrap().set_len(4096).unwrap();
    File::create_new(&b).unwrap().set_len(100 * MIB).unwrap();
    let original = stable(root);
    let prior = original.selection(&[id(&original, "B")]);
    assert!(prior.releasable > 0);
    fs::remove_file(&b).unwrap();
    fs::hard_link(&a, &b).unwrap();
    let mut full = false;
    let updated = refresh(&original, id(&original, "A"), &Control::default(), |p| {
        full |= p.rechecking_root
    })
    .unwrap();
    assert!(full);
    assert_totals(&updated, oracle::scan(root).unwrap());
    assert_eq!(updated.node(0).logical, 8192);
    let new = updated.selection(&[id(&updated, "B")]);
    assert_eq!(new.releasable, 0);
    assert_eq!(new.retained, oracle::file(&a).unwrap().allocated);
    let control = Control::default();
    control.cancel();
    let stopped = scan(&root.join("KeinDateizugriff"), &control, |_| {}).unwrap_err();
    assert_eq!(stopped, rustytree::de::CANCELLED);
}

#[test]
fn refresh_rechecks_a_missing_or_replaced_name_outside_the_branch() {
    let scratch = Scratch::new();
    let root = &scratch.0;
    for folder in ["A", "B", "C"] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    let a = root.join(r"A\x");
    let b = root.join(r"B\y");
    let c = root.join(r"C\z");
    File::create_new(&a).unwrap().set_len(4096).unwrap();
    File::create_new(&c).unwrap().set_len(8192).unwrap();
    fs::hard_link(&a, &b).unwrap();
    let original = stable(root);
    let focus = id(&original, "A");
    let check = || {
        let mut fallback = false;
        let updated = refresh(&original, focus, &Control::default(), |p| {
            fallback |= p.rechecking_root;
        })
        .unwrap();
        assert!(fallback);
        assert_totals(&updated, oracle::scan(root).unwrap());
        let new = stable(root);
        assert_eq!(updated.selection(&[0]), new.selection(&[0]));
        assert!(!updated.node(0).incomplete());
        for folder in ["A", "B", "C"] {
            let x = updated.node(id(&updated, folder));
            let y = new.node(id(&new, folder));
            assert_eq!(
                (x.files, x.logical, x.allocated, x.unique),
                (y.files, y.logical, y.allocated, y.unique)
            );
        }
    };
    fs::remove_file(&b).unwrap();
    check();
    fs::hard_link(&c, &b).unwrap();
    check();
    let control = Control::default();
    assert!(
        refresh(&original, focus, &control, |p| if p.rechecking_root {
            control.cancel()
        })
        .is_err()
    );
    assert_eq!(original.node(0).logical, 16384);
    fs::remove_file(&b).unwrap();
    fs::create_dir(&b).unwrap();
    check();
}

#[test]
fn changed_lengths_survive_snapshot_roundtrip_and_report_signed_deltas() {
    let scratch = Scratch::new();
    let root = scratch.0.join("Daten");
    fs::create_dir(&root).unwrap();
    let growing = root.join("Archiv.zip");
    let shrinking = root.join("Cache.db");
    sparse(&growing, 100 * MIB, 8192).unwrap();
    sparse(&shrinking, 50 * MIB, 4096).unwrap();
    let cancel = AtomicBool::new(false);
    let baseline = stable(&root);
    let path = scratch.0.join("Vorher.tg");
    save(&path, &baseline, &cancel).unwrap();
    for (p, size) in [(&growing, 350), (&shrinking, 10)] {
        OpenOptions::new()
            .write(true)
            .open(p)
            .unwrap()
            .set_len(size * MIB)
            .unwrap();
    }
    let old = load(&path, &cancel).unwrap();
    let current = stable(&root);
    let changes = compare(&old, &current, Metric::Logical, &cancel).unwrap();
    assert_eq!(changes.len(), 3);
    for (node, delta, kind) in [
        (0, 210, ChangeKind::Grew),
        (id(&current, "Archiv.zip"), 250, ChangeKind::Grew),
        (id(&current, "Cache.db"), -40, ChangeKind::Shrank),
    ] {
        let change = changes.iter().find(|r| r.now == Some(node)).unwrap();
        assert_eq!(change.delta, Some(delta * i128::from(MIB)));
        assert_eq!(change.kind, kind);
    }
}

#[test]
fn inaccessible_second_scan_is_not_a_deletion_then_retry() {
    let scratch = Scratch::new();
    let root = &scratch.0;
    let branch = root.join("Gesperrt");
    fs::create_dir(&branch).unwrap();
    write_new(&branch.join("Bestand.dat"), &[16; 8193]).unwrap();
    let first = stable(root);
    // Konflikt mit FILE_LIST_DIRECTORY, ohne ACL- oder Richtlinienänderung.
    let lock = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(&branch)
        .unwrap();
    assert_eq!(fs::read_dir(&branch).unwrap_err().raw_os_error(), Some(32));
    let second = actual(root);
    drop(lock);
    assert!(second.node(0).incomplete());
    assert!(!second.problems.is_empty());
    let locked = id(&second, "Gesperrt");
    assert!(second.node(locked).incomplete());
    for metric in [Metric::Logical, Metric::Allocated, Metric::Unique] {
        let rows = compare(&first, &second, metric, &AtomicBool::new(false)).unwrap();
        assert!(!rows.is_empty());
        assert!(
            rows.iter()
                .all(|r| r.kind == ChangeKind::Unknown && r.delta.is_none())
        );
    }
    let retry = refresh(&second, locked, &Control::default(), |_| {}).unwrap();
    assert_totals(&retry, oracle::scan(root).unwrap());
    assert_eq!(retry.node(0).logical, first.node(0).logical);
}

#[test]
fn native_names_and_non_executing_reports() {
    let scratch = Scratch::new();
    let root = scratch.0.join("Interne-Projektkennung");
    fs::create_dir(&root).unwrap();
    let malformed = OsString::from_wide(&[0xd83e, b'A' as u16, 0xdc00, b'B' as u16]);
    write_new(&root.join(&malformed), b"X").unwrap();
    let formula = "=1+2;Geheim.csv";
    write_new(&root.join(formula), b"Y").unwrap();
    let idx = stable(&root);
    assert_eq!(
        idx.path(id(&idx, &malformed)).file_name(),
        Some(malformed.as_os_str())
    );
    let cancel = AtomicBool::new(false);
    let path = scratch.0.join("Bestand.tg");
    save(&path, &idx, &cancel).unwrap();
    let loaded = load(&path, &cancel).unwrap();
    assert_eq!(
        loaded.name(id(&loaded, &malformed)),
        idx.name(id(&idx, &malformed))
    );
    for format in [Format::Json, Format::Csv] {
        let target = scratch.0.join(format!("Anonym.{format:?}"));
        export(
            &target,
            &idx,
            Scope::All,
            format,
            true,
            Metric::Unique,
            &cancel,
        )
        .unwrap();
        let content = fs::read_to_string(target).unwrap();
        assert!(!content.contains("Geheim"));
        assert!(!content.contains("Interne-Projektkennung"));
    }
    let target = scratch.0.join("Voll.csv");
    export(
        &target,
        &idx,
        Scope::All,
        Format::Csv,
        false,
        Metric::Unique,
        &cancel,
    )
    .unwrap();
    let content = fs::read_to_string(target).unwrap();
    assert!(content.contains("Geheim"));
    assert!(!content.contains("\"=1+2;Geheim.csv\""));
}

#[test]
fn pause_resume_and_cancel_while_starting_a_different_root() {
    let scratch = Scratch::new();
    let base = &scratch.0;
    let a = base.join("Scan-A");
    let b = base.join("Scan-B");
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    fs::create_dir(a.join("Weiter")).unwrap();
    write_new(&a.join("A.dat"), &[1; 111]).unwrap();
    write_new(&a.join(r"Weiter\Innere.dat"), &[1; 333]).unwrap();
    write_new(&b.join("B.dat"), &[1; 222]).unwrap();
    for abort in [false, true] {
        let control = Control::default();
        std::thread::scope(|s| {
            let (send, receive) = std::sync::mpsc::channel();
            let paused_control = &control;
            let path = &a;
            let first = s.spawn(move || {
                let mut stopped = false;
                scan(path, paused_control, |p| {
                    if !p.finalizing && !stopped && p.files > 0 {
                        paused_control.pause(true);
                        stopped = true;
                        send.send(()).unwrap();
                    }
                })
                .unwrap()
            });
            let begun = receive.recv_timeout(std::time::Duration::from_secs(10));
            if abort || begun.is_err() {
                control.cancel();
            } else {
                control.pause(false);
            }
            begun.expect("Zwischenergebnis");
            let independent = actual(&b);
            assert!(!independent.cancelled && independent.problems.is_empty());
            assert_eq!(independent.node(0).logical, 222);
            assert_eq!(independent.node(0).files, 1);
            assert_eq!(independent.node(id(&independent, "B.dat")).logical, 222);
            let initial = first.join().unwrap();
            assert_eq!(initial.cancelled, abort);
            assert_eq!(initial.node(0).incomplete(), abort);
            if abort {
                assert!(initial.node(0).logical > 0);
                assert!(!initial.problems.is_empty());
            } else {
                assert_eq!(initial.node(0).logical, 444);
            }
        });
    }
}

#[test]
fn changed_directory_identity_before_descent_never_includes_replacement() {
    let scratch = Scratch::new();
    let root = scratch.0.join("Bereich");
    fs::create_dir(&root).unwrap();
    let branch = root.join("Zweig");
    fs::create_dir(&branch).unwrap();
    write_new(&branch.join("Alt.dat"), &[1; 32]).unwrap();
    let mut swapped = false;
    let during = scan(&root, &Control::with_workers(1), |p| {
        if !p.finalizing && p.dirs == 1 && !swapped {
            // Beide geprüften Ziele liegen im isolierten, neu erstellten Ordner.
            let dest = scratch.0.join("Verschoben");
            assert_eq!(branch.parent(), Some(root.as_path()));
            assert_eq!(dest.parent(), Some(scratch.0.as_path()));
            fs::rename(&branch, dest).unwrap();
            fs::create_dir(&branch).unwrap();
            write_new(&branch.join("Neu.dat"), &[1; 512]).unwrap();
            swapped = true;
        }
    })
    .unwrap();
    assert!(swapped && during.node(0).incomplete());
    assert!(!during.problems.is_empty());
    assert_eq!(during.node(0).logical, 0);
    assert_eq!(stable(&root).node(0).logical, 512);
}

#[test]
fn selected_nested_branches_agree_with_independent_hardlink_sets() {
    let scratch = Scratch::new();
    let root = scratch.0.join("Bereich");
    let outside = scratch.0.join("Extern");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&outside).unwrap();
    // Präfixe und Unterordner prüfen zugleich den Unterschied zwischen
    // komponentenweiser Sortierung und der Reihenfolge des ganzen UTF-16-Pfads.
    let branches = [
        "A",
        "A0",
        r"A\Archiv",
        r"A\Archiv\Tiefe",
        "Daten",
        "Öffentlich",
        "Δ",
        "Material",
    ];
    for name in branches {
        fs::create_dir_all(root.join(name)).unwrap();
    }
    let mut groups = Vec::new();
    for i in 0..96 {
        let visible = 1 + (i / 3) % 4;
        let external = i % 5 == 0;
        let name = format!("Projekt-{i}.dat");
        let paths: Vec<_> = (0..visible)
            .map(|j| Path::new(branches[(i + 3 * j) % branches.len()]).join(&name))
            .collect();
        let primary = root.join(&paths[0]);
        let length = [0, 24, 80, 900, 4096, 70_001, 40_215, 140][i % 8];
        File::create_new(&primary).unwrap().set_len(length).unwrap();
        if i % 3 == 0 {
            let mut stream = primary.as_os_str().to_owned();
            stream.push(":Vorschau");
            write_new(Path::new(&stream), &[2; 4099]).unwrap();
        }
        for alias in &paths[1..] {
            fs::hard_link(&primary, root.join(alias)).unwrap();
        }
        if external {
            fs::hard_link(&primary, outside.join(&name)).unwrap();
        }
        let expected = oracle::file(&primary).unwrap();
        assert_eq!(expected.links as usize, visible + usize::from(external));
        groups.push((paths, external, expected.allocated));
    }
    let index = stable(&root);
    for (paths, _, _) in &groups {
        let owner = paths
            .iter()
            .min_by_key(|p| p.as_os_str().encode_wide().collect::<Vec<_>>())
            .unwrap();
        let owner_id = id(&index, owner);
        for path in paths {
            assert_eq!(index.node(id(&index, path)).owner, owner_id);
        }
    }
    for mask in 0..256_u32 {
        let mut selected: Vec<_> = branches
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, p)| PathBuf::from(p))
            .collect();
        selected.push(groups[mask as usize % groups.len()].0[0].clone());
        let mut allocated = 0;
        let mut duplicates = 0;
        let mut retained = 0;
        let mut releasable = 0;
        for (paths, external, bytes) in &groups {
            // Direkte Prüfung der vorab erzeugten Namensliste, ohne Verwendung
            // der Eigentümer, Kindlisten oder Eltern-IDs des Produktindexes.
            let count = paths
                .iter()
                .filter(|name| selected.iter().any(|base| name.starts_with(base)))
                .count();
            if count > 0 {
                allocated += count as u64 * bytes;
                duplicates += (count as u64 - 1) * bytes;
                if *external || count < paths.len() {
                    retained += bytes;
                } else {
                    releasable += bytes;
                }
            }
        }
        let mut ids: Vec<_> = selected.iter().map(|p| id(&index, p)).collect();
        let result = index.selection(&ids);
        ids.reverse();
        assert_eq!(index.selection(&ids), result);
        assert_eq!(result.allocated, allocated);
        assert_eq!(result.duplicates, duplicates);
        assert_eq!(result.retained, retained);
        assert_eq!(result.releasable, releasable);
        assert_eq!(result.uncertain, 0);
        assert!(!result.partial && !result.overflow);
    }
}
