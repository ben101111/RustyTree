use crate::i18n::{german, text};
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::FileTimeToSystemTime,
};

pub fn number(n: u64) -> String {
    let separator = if german() { '.' } else { ',' };
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + 6);
    for (i, c) in s.chars().enumerate() {
        if i != 0 && (s.len() - i).is_multiple_of(3) {
            out.push(separator)
        }
        out.push(c)
    }
    out
}
/// Use only on formatted numbers, never on a path or a user label.
pub fn decimal(mut formatted: String) -> String {
    if german()
        && let Some(at) = formatted.rfind('.')
    {
        formatted.replace_range(at..at + 1, ",");
    }
    formatted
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
    format!("{} {}", decimal(s), UNITS[u])
}
pub fn share(n: u64, d: u64) -> String {
    if d == 0 {
        return "—".into();
    }
    let t = (u128::from(n) * 1000 + u128::from(d) / 2) / u128::from(d);
    if t == 0 && n != 0 {
        return text("< 0.1%", "< 0,1 %").into();
    }
    if t % 10 == 0 {
        format!("{}{}", t / 10, text("%", " %"))
    } else if german() {
        format!("{},{} %", t / 10, t % 10)
    } else {
        format!("{}.{}%", t / 10, t % 10)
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
    if german() {
        format!(
            "{:02}.{:02}.{:04}  {:02}:{:02}",
            d.wDay, d.wMonth, d.wYear, d.wHour, d.wMinute
        )
    } else {
        format!(
            "{:04}-{:02}-{:02}  {:02}:{:02}",
            d.wYear, d.wMonth, d.wDay, d.wHour, d.wMinute
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Language, with_language};
    #[test]
    fn numbers_dates_and_shares_follow_language() {
        const EPOCH: u64 = 116_444_736_000_000_000;
        assert_eq!(number(1_234_567), "1,234,567");
        assert_eq!(bytes(1536, false), "1.50 KiB");
        assert_eq!(bytes(1536, true), "1,536 B");
        assert_eq!(share(1, 2001), "< 0.1%");
        assert_eq!(share(1, 3), "33.3%");
        assert_eq!(share(1, 2), "50%");
        assert_eq!(date(EPOCH), "1970-01-01  00:00");
        with_language(Language::German, || {
            assert_eq!(share(1, 0), "—");
            assert_eq!(number(1_234_567), "1.234.567");
            assert_eq!(bytes(1536, false), "1,50 KiB");
            assert_eq!(bytes(1536, true), "1.536 B");
            assert_eq!(share(1, 2001), "< 0,1 %");
            assert_eq!(share(1, 2), "50 %");
            assert_eq!(share(1, 3), "33,3 %");
            assert_eq!(date(EPOCH), "01.01.1970  00:00");
        });
        assert_eq!(date(0), "—");
        assert_eq!(share(0, 1), "0%");
        assert_eq!(share(u64::MAX, u64::MAX), "100%");
    }
}
