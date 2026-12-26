//! Erzeugt Testdaten und misst die Verfahren im getrennten Konsolenprozess.

#[path = "../tests/groundtruth/fixtures.rs"]
mod fixtures;
#[path = "reference/large.rs"]
mod large;
#[path = "reference/measure.rs"]
mod measure;
#[path = "../tests/groundtruth/oracle.rs"]
mod oracle;
#[path = "reference/queries.rs"]
mod queries;
use rustytree::scan::{Control, scan};
use std::io;

fn main() -> io::Result<()> {
    let root = fixtures::area()?;
    let data = root.join("Daten");
    let target = || -> io::Result<_> {
        let base = root.join("Bestand");
        match std::env::args().nth(2).as_deref() {
            Some("los") => Ok(base.join(r"Gruppe-00\Los-00")),
            Some("gruppe") => Ok(base.join("Gruppe-00")),
            Some("alles") => Ok(base),
            _ => Err(io::Error::other("Ziel los, gruppe oder alles angeben")),
        }
    };
    match std::env::args().nth(1).as_deref() {
        Some("daten") => fixtures::sample(&data),
        Some("bestand") => {
            let groups = std::env::args().nth(2).unwrap_or_else(|| "1".into());
            large::create(&root, groups.parse().map_err(io::Error::other)?)
        }
        Some("referenz") => {
            let path = target()?;
            measure::report("Referenz", |_| oracle::scan(&path), |v| Ok(*v))
        }
        Some("abfragen") => {
            let count = std::env::args().nth(3).unwrap_or_else(|| "3".into());
            queries::run(&target()?, count.parse().map_err(io::Error::other)?)
        }
        Some(
            method @ ("scanner" | "scanner-1" | "scanner-2" | "scanner-4" | "scanner-8"
            | "scanner-16"),
        ) => {
            let path = target()?;
            let control = method
                .strip_prefix("scanner-")
                .map_or_else(Control::default, |n| {
                    Control::with_workers(n.parse().unwrap())
                });
            measure::report(
                method,
                |first| {
                    scan(&path, &control, |p| {
                        if p.files > 0 || p.dirs > 0 {
                            first();
                        }
                    })
                    .map_err(io::Error::other)
                },
                |idx| {
                    let n = idx.node(0);
                    if idx.cancelled
                        || n.incomplete()
                        || !idx.problems.is_empty()
                        || idx.unidentified > 0
                    {
                        return Err(io::Error::other("Unvollständiger Scan im Lastbestand"));
                    }
                    Ok(oracle::Totals {
                        files: u64::from(n.files),
                        folders: u64::from(n.dirs),
                        identities: u64::from(idx.identities),
                        logical: n.logical,
                        allocated: n.allocated,
                        unique: n.unique,
                        streams: n.ads,
                        skipped: 0,
                    })
                },
            )
        }
        Some("soll") => {
            for entry in std::fs::read_dir(data)? {
                let path = entry?.path();
                println!(
                    "{} {:?}",
                    path.file_name().unwrap().to_string_lossy(),
                    oracle::scan(&path)?
                );
            }
            Ok(())
        }
        _ => Err(io::Error::other(
            "Aufruf mit daten, soll, bestand, scanner, referenz oder abfragen",
        )),
    }
}
