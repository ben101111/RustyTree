//! Ansichten aus einem bereits vollständig ausgewerteten, realen Testbestand.
use crate::fixtures::MIB;
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use tiefgang::model::Metric;
use tiefgang::query::{Column, Mode, View, query};
use tiefgang::scan::{Control, scan};

pub fn run(root: &Path, runs: usize) -> io::Result<()> {
    if !(1..=100).contains(&runs) {
        return Err(io::Error::other("1 bis 100 Durchgänge angeben"));
    }
    let cancel = AtomicBool::new(false);
    let idx = scan(root, &Control::default(), |_| {}).map_err(io::Error::other)?;
    let total = idx.node(0);
    let files = total.files as usize;
    let batches = files / 1000;
    let bytes = 17_952_330 * batches as u64;
    if total.incomplete()
        || !idx.problems.is_empty()
        || idx.cancelled
        || batches == 0
        || !files.is_multiple_of(1000)
        || total.logical != bytes
        || idx.identities as usize != 999 * batches
    {
        return Err(io::Error::other("Lastbestand ist unvollständig"));
    }
    let group = batches.min(50);
    println!("Abfrage;Lauf;Zeit_ms;Treffer;Logisch;Dateien");
    for pass in 1..=runs {
        let cases = [
            ("Name", Mode::Largest, Column::Name, "", files, bytes),
            ("Groesse", Mode::Largest, Column::Value, "", files, bytes),
            ("Anteil", Mode::Largest, Column::Share, "", files, bytes),
            ("Typ", Mode::Largest, Column::Type, "", files, bytes),
            ("Pfad", Mode::Largest, Column::Path, "", files, bytes),
            (
                "Teilstring",
                Mode::Search,
                Column::Value,
                "messung-0998.img",
                batches,
                16 * MIB * batches as u64,
            ),
            (
                "Filter",
                Mode::Search,
                Column::Name,
                r"pfad:Bestand\Gruppe-00\ typ:img min:16MiB max:16MiB",
                group,
                16 * MIB * group as u64,
            ),
            (
                "Platzhalter",
                Mode::Search,
                Column::Value,
                "Messung-09??.bin",
                batches,
                8193 * batches as u64,
            ),
            ("Typgruppen", Mode::Types, Column::Value, "", 7, bytes),
        ];
        for (name, mode, sort, filter, hits, expected) in cases {
            let view = View {
                mode,
                metric: Metric::Logical,
                sort,
                filter: filter.to_owned(),
                ..View::default()
            };
            let start = Instant::now();
            let result = query(&idx, &view, &cancel).map_err(io::Error::other)?;
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            if result.rows.len() != hits || result.total != expected || result.partial {
                return Err(io::Error::other(format!(
                    "Falsche Ergebnismenge bei {name}"
                )));
            }
            println!("{name};{pass};{ms:.3};{hits};{expected};{files}");
        }
    }
    Ok(())
}
