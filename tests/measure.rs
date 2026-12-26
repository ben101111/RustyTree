use tiefgang::{
    fs::Entry,
    model::{Identity, Index, Metric, Node},
};
fn row(name: &str, id: u8, size: u64, count: u32) -> Entry {
    Entry {
        name: name.encode_utf16().collect(),
        logical: size,
        allocated: Some(size),
        ads: Some(0),
        identity: Some(Identity {
            volume: 10,
            id: [id; 16],
        }),
        links: Some(count),
        ..Entry::default()
    }
}
fn dir(name: &str) -> Entry {
    Entry {
        attr: 16,
        ..row(name, 0, 0, 1)
    }
}

#[test]
fn memory_layout() {
    assert_eq!(std::mem::size_of::<Node>(), 104)
}

#[test]
fn owner_selection_and_unknown() {
    for order in [["Äpfel", "Archiv"], ["Archiv", "Äpfel"]] {
        let mut i = Index::new(r"C:\Messung".into());
        for name in order {
            let d = i.push(0, dir(name)).unwrap();
            i.push(d, row("Bild", 1, 64, 2)).unwrap();
        }
        let other = i.push(0, row("Extern", 2, 123, 2)).unwrap();
        i.finish();
        let owner = i.node(2).owner;
        assert_eq!(i.title(i.node(owner).parent), "Archiv");
        assert_eq!(i.node(0).allocated, 251);
        assert_eq!(i.node(0).unique, 187);
        assert_eq!(i.selection(&[other]).releasable, 0);
        assert_eq!(i.selection(&[1, 2]), i.selection(&[2, 1]));
        assert_eq!(i.selection(&[2, 4]).duplicates, 64);
        assert_eq!(i.selection(&[0, 1, 2]).releasable, 64);
        let x = i
            .push(
                0,
                Entry {
                    identity: None,
                    ..row("Unklar", 0, 15, 0)
                },
            )
            .unwrap();
        i.finish();
        assert_eq!(i.preferred(), Metric::Allocated);
        assert!(!i.node(x).known(Metric::Unique));
        assert_eq!(i.selection(&[0]).uncertain, 15);
        assert_eq!(i.node(0).unique, 187);
        assert!(i.node(0).incomplete());
    }
}

#[test]
fn age_column_has_chronological_order_in_both_directions() {
    use std::sync::atomic::AtomicBool;
    use tiefgang::filter::DAY;
    use tiefgang::query::{Column, Mode, View, query};
    let mut i = Index::new(r"C:\Messung".into());
    i.ended = 5000 * DAY;
    for (j, days) in [35, 450, 1, 2000, 110, 0, 12].into_iter().enumerate() {
        let mut f = row(&format!("D{j}"), j as u8 + 1, 100, 1);
        f.modified = i.ended - days * DAY;
        i.push(0, f).unwrap();
    }
    i.finish();
    let mut v = View {
        mode: Mode::Age,
        sort: Column::Name,
        ..View::default()
    };
    for desc in [false, true] {
        v.desc = desc;
        let q = query(&i, &v, &AtomicBool::new(false)).unwrap();
        let labels = q
            .rows
            .iter()
            .map(|r| q.groups[r.key as usize].title.as_str())
            .collect::<Vec<_>>();
        let mut expected = [
            "Letzte 24 Stunden",
            "1 bis 6 Tage",
            "7 bis 29 Tage",
            "30 bis 89 Tage",
            "90 bis 364 Tage",
            "1 bis unter 3 Jahre",
            "Mindestens 3 Jahre",
        ];
        if !desc {
            expected.reverse()
        }
        assert_eq!(labels, expected);
    }
}

#[test]
fn overflow_and_distinct_volumes() {
    let mut i = Index::new(r"C:\Messung".into());
    let mut e = row("x", 1, u64::MAX - 1, 1);
    i.push(0, e.clone()).unwrap();
    e.identity.as_mut().unwrap().volume += 1;
    e.name = vec![121];
    i.push(0, e).unwrap();
    i.finish();
    assert_eq!(i.identities, 2);
    assert!(!i.node(0).known(Metric::Logical));
    assert!(i.selection(&[0]).overflow);
    assert!(!i.problems.is_empty());
}

#[test]
fn deep_tree_iterative() {
    let mut i = Index::new(r"C:\Messung".into());
    for id in 0..4000 {
        i.push(id, dir("a")).unwrap();
    }
    i.push(4000, row("Ende", 1, 50, 1)).unwrap();
    i.finish();
    assert_eq!(i.node(0).dirs, 4000);
    assert_eq!(i.node(0).unique, 50);
    assert_eq!(i.descendants(0).count(), 4001);
    assert_eq!(i.descendants(4000).next(), Some(4001));
    assert!(i.contains(2, 4001));
    assert_eq!(i.selection(&[0, 10, 20, 30, 40, 50, 60]).releasable, 50);
}
#[test]
fn simulated_pressure_preserves_real_observations() {
    use tiefgang::scan::{Control, scan};
    let root = std::env::temp_dir().join(format!(
        "Tiefgang-Memory-{}-{}",
        std::process::id(),
        tiefgang::model::now()
    ));
    std::fs::create_dir(&root).unwrap();
    for i in 0..400 {
        std::fs::File::create_new(root.join(format!("Messung-{i}.tmp")))
            .unwrap()
            .set_len(10)
            .unwrap();
    }
    let test = scan(&root, &Control::with_index_budget(1024), |_| {});
    for i in 0..400 {
        std::fs::remove_file(root.join(format!("Messung-{i}.tmp"))).unwrap();
    }
    std::fs::remove_dir(&root).unwrap();
    let result = test.unwrap();
    let n = result.node(0);
    assert!(result.cancelled && n.incomplete());
    assert!(n.files > 0 && n.files < 400);
    assert_eq!(n.logical, u64::from(n.files) * 10);
    assert!(
        result
            .problems
            .iter()
            .any(|e| e.message.contains("Arbeitsspeicher"))
    );
}
#[test]
fn conflicting_link_metadata_preserves_selection_equation() {
    for paths in [[("A", 4096), ("B", 8192)], [("B", 8192), ("A", 4096)]] {
        let mut i = Index::new(r"C:\Messung".into());
        for (name, size) in paths {
            i.push(0, row(name, 1, size, 2)).unwrap();
        }
        let stable = i.push(0, row("Stabil", 2, 1234, 1)).unwrap();
        i.finish();
        for ids in [
            vec![1],
            vec![2],
            vec![2, 1],
            vec![1, 2],
            vec![stable, 2, 1],
            vec![0],
        ] {
            let s = i.selection(&ids);
            assert!(s.partial);
            assert_eq!(
                s.releasable,
                if ids.contains(&stable) || ids.contains(&0) {
                    1234
                } else {
                    0
                }
            );
            assert_eq!(s.duplicates + s.retained, 0);
            assert_eq!(s.allocated, s.uncertain + s.releasable);
        }
    }
}
#[test]
fn refresh_is_transactional_under_cancellation_and_pressure() {
    use tiefgang::scan::{Control, refresh, scan};
    let root = std::env::temp_dir().join(format!(
        "Tiefgang-Zweig-{}-{}",
        std::process::id(),
        tiefgang::model::now()
    ));
    std::fs::create_dir(&root).unwrap();
    let sub = root.join("Zweig.tfg");
    std::fs::create_dir(&sub).unwrap();
    let path = sub.join("Inhalt");
    std::fs::File::create_new(&path)
        .unwrap()
        .set_len(10)
        .unwrap();
    for j in 0..50 {
        std::fs::File::create_new(root.join(format!("P-{j}"))).unwrap();
    }
    let mut old = scan(&sub.join(".."), &Control::default(), |_| {}).unwrap();
    assert_eq!(old.root, root);
    let id = old.children(0).find(|&n| old.node(n).is_dir()).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(20)
        .unwrap();
    let control = Control::default();
    let cancelled = refresh(&old, id, &control, |p| {
        if p.merging {
            control.cancel()
        }
    });
    assert!(cancelled.unwrap_err().contains("abgebrochen"));
    let exhausted = refresh(&old, id, &Control::with_index_budget(1024), |_| {});
    assert!(exhausted.unwrap_err().contains("Arbeitsspeicher"));
    assert_eq!(old.node(0).logical, 10);
    let updated = refresh(&old, id, &Control::default(), |_| {}).unwrap();
    assert_eq!(updated.node(0).logical, 20);
    old.nodes[0].identity.id[0] ^= 1;
    let changed = refresh(&old, id, &Control::default(), |_| {});
    assert!(changed.unwrap_err().contains("Scanwurzel"));
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(sub).unwrap();
    for j in 0..50 {
        std::fs::remove_file(root.join(format!("P-{j}"))).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn extension_keyword_and_query_overflow_are_unambiguous() {
    use std::sync::atomic::AtomicBool;
    use tiefgang::{
        filter::Filter,
        query::{Mode, View, query},
    };
    let mut i = Index::new(r"C:\Messung".into());
    let dir = i.push(0, dir("Groß")).unwrap();
    let empty = i.push(dir, row("ohne", 4, 1, 1)).unwrap();
    let ext = i.push(dir, row("Text.ohne", 3, 1, 1)).unwrap();
    i.push(dir, row("Kapazität.ohne", 5, u64::MAX, 1)).unwrap();
    i.finish();
    let none = Filter::parse("typ:ohne").unwrap();
    let literal = Filter::parse("typ:.ohne").unwrap();
    assert!(none.matches(&i, empty, Metric::Logical));
    assert!(!none.matches(&i, ext, Metric::Logical));
    assert!(!literal.matches(&i, empty, Metric::Logical));
    assert!(literal.matches(&i, ext, Metric::Logical));
    for term in [
        "typ:",
        "typ:.",
        "typ:jpg,",
        "min:2GiB max:4KiB",
        "von:2026-02-29",
        "bis:1900-13-01",
        "name:\"Test",
    ] {
        assert!(Filter::parse(term).is_err(), "{term}");
    }
    for mode in [Mode::Types, Mode::Age, Mode::Search, Mode::Largest] {
        let v = View {
            mode,
            filter: "Groß".to_string(),
            ..Default::default()
        };
        let v = if v.mode == Mode::Largest {
            View {
                filter: String::new(),
                ..v
            }
        } else {
            v
        };
        assert!(
            query(&i, &v, &AtomicBool::new(false))
                .unwrap_err()
                .contains("Summenüberlauf")
        );
    }
}
#[test]
fn metric_prefers_identified_coverage_by_names_and_bytes() {
    for size in [1, 1000] {
        let mut i = Index::new(r"C:\Messung".into());
        for k in 1..=99 {
            i.push(0, row(&format!("Nr{k}"), k, 100, 1)).unwrap();
        }
        let mut uncertain = row("Unklar", 0, size, 1);
        uncertain.identity = None;
        i.push(0, uncertain).unwrap();
        i.finish();
        assert_eq!(
            i.preferred(),
            if size == 1 {
                Metric::Unique
            } else {
                Metric::Allocated
            }
        );
        assert_eq!(i.node(0).unique, 9900);
        assert!(i.node(0).incomplete());
    }
}
