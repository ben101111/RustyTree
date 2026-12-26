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
