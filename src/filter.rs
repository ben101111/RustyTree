//! Search in memory, dates refer to LastWriteTime in UTC. All size parsing
//! is integer-only, including decimal fractions of binary units.
use crate::{
    model::{Index, Metric},
    query::extension,
};
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::SystemTimeToFileTime,
};

pub const DAY: u64 = 864_000_000_000;

fn day(s: &str) -> Result<u64, String> {
    let error = "Datum als JJJJ-MM-TT oder TT.MM.JJJJ angeben";
    let parts = s
        .split(['-', '.'])
        .map(|p| p.parse::<u16>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| error)?;
    let &[a, b, c] = parts.as_slice() else {
        return Err(error.into());
    };
    let (year, day) = if s.contains('-') { (a, c) } else { (c, a) };
    let d = SYSTEMTIME {
        wYear: year,
        wMonth: b,
        wDay: day,
        ..Default::default()
    };
    let mut t = FILETIME::default();
    // SAFETY: Fixed input and output structures, validation delegated to Windows.
    if unsafe { SystemTimeToFileTime(&d, &mut t) } == 0 {
        return Err(error.into());
    }
    Ok((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64)
}

fn amount(s: &str) -> Result<u64, String> {
    let stop = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let mul: u128 = match &s[stop..] {
        "" | "b" => 1,
        "kib" | "k" => 1 << 10,
        "mib" | "m" => 1 << 20,
        "gib" | "g" => 1 << 30,
        "tib" | "t" => 1 << 40,
        "pib" => 1 << 50,
        "kb" => 1000,
        "mb" => 1_000_000,
        "gb" => 1_000_000_000,
        "tb" => 1_000_000_000_000,
        _ => return Err("Unbekannte Einheit · z. B. min:64MiB".into()),
    };
    let err = "Ungültige Größe · z. B. max:1,5GiB";
    let (whole, frac) = s[..stop].split_once([',', '.']).unwrap_or((&s[..stop], ""));
    if frac.len() > 12
        || whole.is_empty()
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(err.into());
    }
    let divisor = 10u128.pow(frac.len() as u32);
    let scaled = format!("{whole}{frac}")
        .parse::<u128>()
        .map_err(|_| err)?
        .checked_mul(mul)
        .ok_or(err)?;
    if !scaled.is_multiple_of(divisor) {
        return Err("Grenze muss ganze Bytes ergeben".into());
    }
    u64::try_from(scaled / divisor).map_err(|_| err.into())
}

#[derive(Debug)]
struct Pattern {
    raw: String,
    glob: Option<Vec<char>>,
}
impl Pattern {
    fn new(raw: &str) -> Self {
        Self {
            raw: raw.to_owned(),
            glob: raw.contains(['*', '?']).then(|| raw.chars().collect()),
        }
    }
    fn matches(&self, text: &str) -> bool {
        let Some(pat) = &self.glob else {
            return text.contains(&self.raw);
        };
        let mut p = 0;
        let mut t = 0;
        let mut star = None;
        let mut retry = 0;
        while t < text.len() {
            let Some(ch) = text[t..].chars().next() else {
                return false;
            };
            if pat.get(p) == Some(&'*') {
                star = Some(p);
                p += 1;
                retry = t;
            } else if pat.get(p).is_some_and(|&a| a == '?' || a == ch) {
                p += 1;
                t += ch.len_utf8();
            } else if let Some(pos) = star {
                p = pos + 1;
                let Some(next) = text[retry..].chars().next() else {
                    return false;
                };
                retry += next.len_utf8();
                t = retry;
            } else {
                return false;
            }
        }
        pat[p..].iter().all(|&a| a == '*')
    }
}

#[derive(Debug, Default)]
pub struct Filter {
    words: Vec<Pattern>,
    path: Vec<Pattern>,
    ext: Vec<String>,
    lo: Option<u64>,
    hi: Option<u64>,
    from: Option<u64>,
    until: Option<u64>,
}
impl Filter {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut f = Self::default();
        let lower = text.to_lowercase();
        let mut in_quotes = false;
        let mut token = String::new();
        for c in lower.chars().chain([' ']) {
            if c == '"' {
                in_quotes = !in_quotes;
                continue;
            }
            if c.is_whitespace() && !in_quotes {
                if token.is_empty() {
                    continue;
                }
                let (key, value) = token.split_once(':').unwrap_or(("", &token));
                if value.is_empty() {
                    return Err(format!("Fehlender Wert für {key}"));
                }
                match key {
                    "typ" | "ext" => {
                        for s in value.split(',') {
                            let ext = s.trim_start_matches('.');
                            if ext.is_empty() {
                                return Err(
                                    "Leere Erweiterung. Für Dateien ohne Endung typ:ohne angeben."
                                        .into(),
                                );
                            }
                            f.ext.push(if s == "ohne" {
                                String::new()
                            } else {
                                ext.into()
                            });
                        }
                    }
                    "pfad" | "path" => f.path.push(Pattern::new(&value.replace('/', r"\"))),
                    "min" => f.lo = Some(amount(value)?),
                    "max" => f.hi = Some(amount(value)?),
                    "von" => f.from = Some(day(value)?),
                    "bis" => {
                        f.until = Some(day(value)?.checked_add(DAY).ok_or("Ungültiges Enddatum")?)
                    }
                    "" | "name" => f.words.push(Pattern::new(value)),
                    _ if token.contains(['\\', '/']) => {
                        f.path.push(Pattern::new(&token.replace('/', r"\")))
                    }
                    _ => return Err(format!("Unbekannter Filter {key} · Suchhilfe im Menü")),
                }
                token.clear();
            } else {
                token.push(c)
            }
        }
        if in_quotes {
            return Err("Schließendes Anführungszeichen fehlt".into());
        }
        if f.lo.zip(f.hi).is_some_and(|(lo, hi)| lo > hi)
            || f.from.zip(f.until).is_some_and(|(lo, hi)| lo >= hi)
        {
            return Err("Die Untergrenze liegt nach der Obergrenze.".into());
        }
        Ok(f)
    }
    pub fn matches(&self, index: &Index, id: u32, metric: Metric) -> bool {
        let node = index.node(id);
        if (self.lo.is_some() || self.hi.is_some()) && !node.known(metric) {
            return false;
        }
        if (self.from.is_some() || self.until.is_some()) && node.modified == 0 {
            return false;
        }
        if self.lo.is_some_and(|lo| node.value(metric) < lo)
            || self.hi.is_some_and(|hi| node.value(metric) > hi)
            || self.from.is_some_and(|t| node.modified < t)
            || self.until.is_some_and(|t| node.modified >= t)
        {
            return false;
        }
        if !self.ext.is_empty() {
            if node.is_dir() {
                return false;
            }
            let ext = extension(index, id);
            let e = ext.trim_start_matches('.');
            if !self.ext.iter().any(|x| x == e) {
                return false;
            }
        }
        if !self.words.is_empty() {
            let name = index.title(id).to_lowercase();
            if !self.words.iter().all(|p| p.matches(&name)) {
                return false;
            }
        }
        if !self.path.is_empty() {
            let path = index.path(id).to_string_lossy().to_lowercase();
            if !self.path.iter().all(|p| p.matches(&path)) {
                return false;
            }
        }
        true
    }
}
