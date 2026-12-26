//! Getrennter Lastbestand ohne Reparse-Points. Keine Änderung vorhandener Bestände.
use crate::fixtures::{GIB, MIB, checked_space, sparse, write_new};
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

pub fn create(base: &Path, groups: usize) -> io::Result<()> {
    if !(1..=20).contains(&groups) {
        return Err(io::Error::other(
            "1 bis 20 Gruppen mit je 50.000 Dateien angeben",
        ));
    }
    checked_space(base, 4 * GIB + groups as u64 * 300 * MIB)?;
    let dest = base.join("Bestand");
    fs::create_dir(&dest)?;
    let next = AtomicUsize::new(0);
    let start = Instant::now();
    std::thread::scope(|s| -> io::Result<()> {
        let mut jobs = vec![];
        for _ in 0..4 {
            jobs.push(s.spawn(|| -> io::Result<()> {
                loop {
                    let group = next.fetch_add(1, Ordering::Relaxed);
                    if group >= groups {
                        return Ok(());
                    }
                    let folder = dest.join(format!("Gruppe-{group:02}"));
                    fs::create_dir(&folder)?;
                    for n in 0..50 {
                        checked_space(&folder, 4 * GIB)?;
                        let batch = folder.join(format!("Los-{n:02}"));
                        fs::create_dir(&batch)?;
                        let origin = batch.join("Messung-0000.bin");
                        File::create_new(&origin)?.set_len(8193)?;
                        write_new(&batch.join("Messung-0000.bin:Ergebnis"), &[99; 1540])?;
                        for k in 1..=997 {
                            let ext = ["csv", "dat", "txt", "xml", "pdf"][k % 5];
                            let len = [0, 23, 127, 1024, 4648][k % 5];
                            let out = batch.join(format!("Messung-{k:04}.{ext}"));
                            let file = File::create_new(out)?;
                            if len != 0 {
                                file.set_len(len)?;
                            }
                        }
                        sparse(&batch.join("Messung-0998.img"), 16 * MIB, 8192)?;
                        fs::hard_link(&origin, batch.join("Messung-0999.bin"))?;
                    }
                    eprintln!(
                        "Gruppe {group:02} fertig nach {:.2} s",
                        start.elapsed().as_secs_f64()
                    );
                }
            }));
        }
        for job in jobs {
            job.join().expect("Generator")?;
        }
        Ok(())
    })
}
