use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::FileTimeToSystemTime,
};

pub fn number(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + 6);
    for (i, c) in s.chars().enumerate() {
        if i != 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.')
        }
        out.push(c)
    }
    out
}
pub fn bytes(n: u64, exact: bool) -> String {
    const UNITS: [&str; 7] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    if exact || n < 1024 {
        return format!("{} B", number(n));
    }
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024. && u < 6 {
        v /= 1024.;
        u += 1;
    }
    let mut s = format!("{v:.2}");
    if s.ends_with(".00") {
        s.truncate(s.len() - 3);
    }
    format!("{} {}", s.replace('.', ","), UNITS[u])
}
pub fn share(n: u64, d: u64) -> String {
    if d == 0 {
        return "—".into();
    }
    let t = (u128::from(n) * 1000 + u128::from(d) / 2) / u128::from(d);
    if t == 0 && n != 0 {
        return "< 0,1 %".into();
    }
    if t % 10 == 0 {
        format!("{} %", t / 10)
    } else {
        format!("{},{} %", t / 10, t % 10)
    }
}
pub fn date(t: u64) -> String {
    if t == 0 {
        return "—".into();
    }
    let ft = FILETIME {
        dwLowDateTime: t as u32,
        dwHighDateTime: (t >> 32) as u32,
    };
    let mut d = SYSTEMTIME::default();
    // SAFETY: Fixed-size input and output structures, no borrowed data escapes.
    if unsafe { FileTimeToSystemTime(&ft, &mut d) } == 0 {
        return "—".into();
    }
    format!(
        "{:02}.{:02}.{:04}  {:02}:{:02}",
        d.wDay, d.wMonth, d.wYear, d.wHour, d.wMinute
    )
}
