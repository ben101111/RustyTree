//! Messpunkte im selben Prozess. Der Algorithmus läuft jeweils genau einmal.
use crate::oracle::Totals;
use std::io;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetProcessHandleCount, GetProcessIoCounters, GetProcessTimes, IO_COUNTERS,
};

struct Counters {
    io: IO_COUNTERS,
    handles: u32,
    mem: PROCESS_MEMORY_COUNTERS_EX,
    cpu_ticks: u64,
}

fn counters() -> io::Result<Counters> {
    let mut io = IO_COUNTERS::default();
    let mut handles = 0;
    let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
    mem.cb = size_of_val(&mem) as u32;
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut user = FILETIME::default();
    let mut kernel = FILETIME::default();
    // SAFETY: Das Prozess-Pseudohandle ist immer gültig und darf nicht geschlossen
    // werden. Die Ausgabepuffer leben bis nach den synchronen Windows-Aufrufen.
    unsafe {
        let process = GetCurrentProcess();
        if GetProcessIoCounters(process, &mut io) == 0
            || GetProcessHandleCount(process, &mut handles) == 0
            || K32GetProcessMemoryInfo(process, (&raw mut mem).cast(), mem.cb) == 0
            || GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) + u64::from(f.dwLowDateTime);
    Ok(Counters {
        io,
        handles,
        mem,
        cpu_ticks: ticks(user) + ticks(kernel),
    })
}

pub fn report<T>(
    label: &str,
    run: impl FnOnce(&mut dyn FnMut()) -> io::Result<T>,
    totals: impl FnOnce(&T) -> io::Result<Totals>,
) -> io::Result<()> {
    let before = counters()?;
    let start = Instant::now();
    let mut first: Option<Duration> = None;
    let result = run(&mut || {
        first.get_or_insert_with(|| start.elapsed());
    })?;
    let wall = start.elapsed();
    let after = counters()?;
    // Das Produkt hält seinen Index beim Speichermesspunkt noch vollständig.
    let t = totals(&result)?;
    let rate = (t.files + t.folders) as f64 / wall.as_secs_f64();
    let cpu = (after.cpu_ticks - before.cpu_ticks) as f64 / 10_000.0;
    let first = first.map_or_else(String::new, |d| format!("{:.3}", d.as_secs_f64() * 1000.0));
    println!(
        "Methode;Dateien;Ordner;Identitaeten;Logisch;Belegt;Eindeutig;ADS;Ausgelassen;Zeit_ms;Eintraege_s;CPU_ms;Erste_Meldung_ms;Private_vor;Private_nach;Private_Max;Handles_vor;Handles_nach;Lesen_Anzahl;Schreiben_Anzahl;Sonstige_Anzahl;Lesen_Bytes;Schreiben_Bytes;Sonstige_Bytes"
    );
    println!(
        "{label};{};{};{};{};{};{};{};{};{:.3};{rate:.0};{cpu:.3};{first};{};{};{};{};{};{};{};{};{};{};{}",
        t.files,
        t.folders,
        t.identities,
        t.logical,
        t.allocated,
        t.unique,
        t.streams,
        t.skipped,
        wall.as_secs_f64() * 1000.0,
        before.mem.PrivateUsage,
        after.mem.PrivateUsage,
        after.mem.PeakPagefileUsage,
        before.handles,
        after.handles,
        after.io.ReadOperationCount - before.io.ReadOperationCount,
        after.io.WriteOperationCount - before.io.WriteOperationCount,
        after.io.OtherOperationCount - before.io.OtherOperationCount,
        after.io.ReadTransferCount - before.io.ReadTransferCount,
        after.io.WriteTransferCount - before.io.WriteTransferCount,
        after.io.OtherTransferCount - before.io.OtherTransferCount,
    );
    Ok(())
}
