//! Streaming exports. The anonymous path constructs titles from node numbers
//! only. In particular it never attempts to redact text by substring matching.
use super::{Change, check, invalid, write_new};
use crate::model::{Index, Metric, Node};
use std::fmt::Write as _;
use std::io::{self, BufWriter, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::FileTimeToSystemTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Csv,
    Json,
}

#[derive(Clone, Debug)]
pub struct GroupRow {
    pub title: String,
    pub bytes: u64,
    pub count: u32,
    pub incomplete: bool,
}

#[derive(Clone, Copy)]
pub enum Scope<'a> {
    All,
    View(&'a [u32]),
    Selection(&'a [u32]),
    /// Indizes in Index.problems, keine Knoten-IDs.
    Problems(&'a [u32]),
    SelectedProblems(&'a [u32]),
    Groups(&'a [GroupRow]),
    SelectedGroups(&'a [GroupRow]),
    /// Früherer Index und die angezeigte Reihenfolge der Änderungen.
    Compare(&'a Index, &'a [Change]),
    SelectedChanges(&'a Index, &'a [Change]),
}

impl Scope<'_> {
    fn describe(self, index: &Index) -> (&'static str, usize) {
        match self {
            Self::All => ("Gesamter Scan", index.nodes.len()),
            Self::View(ids) => ("Ansicht", ids.len()),
            Self::Selection(ids) => ("Auswahl", ids.len()),
            Self::Groups(rows) => ("Gruppen", rows.len()),
            Self::Compare(_, rows) => ("Vergleich", rows.len()),
            Self::Problems(ids) => ("Hinweise", ids.len()),
            Self::SelectedProblems(ids) => ("Auswahl · Hinweise", ids.len()),
            Self::SelectedGroups(rows) => ("Auswahl · Gruppen", rows.len()),
            Self::SelectedChanges(_, rows) => ("Auswahl · Vergleich", rows.len()),
        }
    }
}

fn utc(ticks: u64) -> String {
    if ticks == 0 {
        return String::new();
    }
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut st = SYSTEMTIME::default();
    // SAFETY: FileTimeToSystemTime reads a local FILETIME and initializes
    // only the supplied SYSTEMTIME during this synchronous call.
    if unsafe { FileTimeToSystemTime(&ft, &mut st) } == 0 {
        return format!("FILETIME {ticks}");
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:07}Z",
        st.wYear,
        st.wMonth,
        st.wDay,
        st.wHour,
        st.wMinute,
        st.wSecond,
        ticks % 10_000_000
    )
}

fn json_text(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0'..='\u{1f}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            _ => out.push(c),
        }
    }
    out.push('"');
}

fn csv_text(out: &mut String, s: &str) {
    out.push('"');
    // Only harmless first characters pass through unprefixed. This includes
    // protection against leading controls, whitespace, and full-width formulas.
    // The visible prefix survives spreadsheet programs that strip a quote.
    if s.starts_with(|c: char| !c.is_alphanumeric() && !matches!(c, '.' | '_' | '\\' | '/' | '#')) {
        out.push_str("Text · ");
    }
    for c in s.chars() {
        match c {
            '"' => out.push_str("\"\""),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            _ => out.push(c),
        }
    }
    out.push('"');
}

enum Cell<'a> {
    Text(&'a str),
    Bool(bool),
    Number(Option<i128>),
}

fn num<T: Into<i128>>(value: Option<T>) -> Cell<'static> {
    Cell::Number(value.map(Into::into))
}

/// A single schema feeds the JSON keys, the CSV header and the CSV values.
fn fields(out: &mut String, format: Format, header: bool, cells: &[(&str, Cell<'_>)]) {
    for (i, (key, value)) in cells.iter().enumerate() {
        if i > 0 {
            out.push(if format == Format::Csv { ';' } else { ',' });
        }
        if header {
            out.push_str(key);
            continue;
        }
        if format == Format::Json {
            out.push('"');
            out.push_str(key);
            out.push_str("\":");
        }
        match value {
            Cell::Text("") | Cell::Number(None) => {
                if format == Format::Json {
                    out.push_str("null");
                }
            }
            Cell::Text(s) if format == Format::Csv => csv_text(out, s),
            Cell::Text(s) => json_text(out, s),
            Cell::Bool(v) => out.push_str(if *v { "true" } else { "false" }),
            Cell::Number(Some(value)) => {
                let _ = write!(out, "{value}");
            }
        }
    }
}

#[derive(Default)]
struct Row<'a> {
    kind: &'a str,
    name: String,
    path: String,
    utf16: String,
    node: Option<&'a Node>,
    bytes: Option<u64>,
    files: Option<u32>,
    referral: bool,
    incomplete: bool,
    message: &'a str,
    change: &'a str,
    before: Option<u64>,
    now: Option<u64>,
    delta: Option<i128>,
}

fn read_node(index: &Index, id: u32) -> io::Result<&Node> {
    index
        .nodes
        .get(id as usize)
        .ok_or_else(|| invalid("Eintrag nicht mehr verfügbar"))
}

fn amount(n: &Node, metric: Metric) -> Option<u64> {
    n.known(metric).then(|| n.value(metric))
}

fn alias(n: &Node, id: u32) -> String {
    if id == 0 {
        "Bereich".into()
    } else {
        format!("{}{id}", if n.is_dir() { 'D' } else { 'F' })
    }
}

impl<'a> Row<'a> {
    fn item(index: &'a Index, id: u32, metric: Metric, anonymous: bool) -> io::Result<Self> {
        let n = read_node(index, id)?;
        let mut row = Self {
            kind: if n.is_dir() { "Ordner" } else { "Datei" },
            node: Some(n),
            bytes: amount(n, metric),
            files: Some(n.files),
            referral: n.owner != id,
            incomplete: n.incomplete(),
            ..Self::default()
        };
        if anonymous {
            row.name = alias(n, id);
            for part in index.ancestors(id) {
                if !row.path.is_empty() {
                    row.path.push('\\');
                }
                row.path.push_str(&alias(index.node(part), part));
            }
        } else {
            row.name = index.title(id);
            let path = index.path(id);
            if path.to_str().is_none() {
                // Preserve unpaired Windows surrogates without putting invalid
                // Unicode into an interoperable UTF-8/JSON document.
                for unit in path.as_os_str().encode_wide() {
                    let _ = write!(row.utf16, "{unit:04X}");
                }
            }
            row.path = path.to_string_lossy().into_owned();
        }
        Ok(row)
    }

    fn from_scope(
        index: &'a Index,
        scope: Scope<'a>,
        i: usize,
        metric: Metric,
        anonymous: bool,
    ) -> io::Result<Self> {
        match scope {
            Scope::All => Self::item(index, i as u32, metric, anonymous),
            Scope::Selection(ids) | Scope::View(ids) => {
                Self::item(index, ids[i], metric, anonymous)
            }
            Scope::Problems(ids) | Scope::SelectedProblems(ids) => {
                let p = index
                    .problems
                    .get(ids[i] as usize)
                    .ok_or_else(|| invalid("Hinweis nicht mehr verfügbar"))?;
                let mut row = Self::item(index, p.node, metric, anonymous)?;
                row.message = if anonymous {
                    "Hinweis ausgeblendet"
                } else {
                    &p.message
                };
                Ok(row)
            }
            Scope::Groups(rows) | Scope::SelectedGroups(rows) => {
                let g = &rows[i];
                Ok(Self {
                    kind: "Gruppe",
                    name: if anonymous {
                        format!("Gruppe {}", i + 1)
                    } else {
                        g.title.clone()
                    },
                    bytes: Some(g.bytes),
                    files: Some(g.count),
                    incomplete: g.incomplete,
                    ..Self::default()
                })
            }
            Scope::Compare(old, changes) | Scope::SelectedChanges(old, changes) => {
                let c = changes[i];
                let mut row = if let Some(id) = c.now {
                    Self::item(index, id, metric, anonymous)?
                } else if let Some(id) = c.before {
                    let mut row = Self::item(old, id, metric, anonymous)?;
                    if anonymous {
                        row.path.insert_str(0, "Alt\\");
                    }
                    row
                } else {
                    return Err(invalid("Ungültige Vergleichszeile"));
                };
                row.before = c
                    .before
                    .map(|id| read_node(old, id))
                    .transpose()?
                    .and_then(|n| amount(n, metric));
                row.now = c
                    .now
                    .map(|id| read_node(index, id))
                    .transpose()?
                    .and_then(|n| amount(n, metric));
                row.change = c.kind.label();
                row.delta = c.delta;
                row.incomplete |= c.delta.is_none();
                Ok(row)
            }
        }
    }

    fn render(&self, out: &mut String, format: Format, header: bool) {
        use Cell::{Bool, Text};
        let n = self.node;
        let modified = n.map_or_else(String::new, |n| utc(n.modified));
        fields(
            out,
            format,
            header,
            &[
                ("Art", Text(self.kind)),
                ("Name", Text(&self.name)),
                ("Pfad", Text(&self.path)),
                ("PfadUTF16Hex", Text(&self.utf16)),
                ("Bytes", num(self.bytes)),
                (
                    "LogischBytes",
                    num(n.and_then(|n| amount(n, Metric::Logical))),
                ),
                (
                    "BelegtBytes",
                    num(n.and_then(|n| amount(n, Metric::Allocated))),
                ),
                (
                    "EindeutigBytes",
                    num(n.and_then(|n| amount(n, Metric::Unique))),
                ),
                (
                    "DavonADSBytes",
                    num(n
                        .filter(|n| n.ads_known() && n.known(Metric::Allocated))
                        .map(|n| n.ads)),
                ),
                ("Dateien", num(self.files)),
                ("Ordner", num(n.map(|n| n.dirs))),
                ("Attribute", num(n.map(|n| n.attr))),
                ("GeaendertUTC", Text(&modified)),
                ("Links", num(n.map(|n| n.links).filter(|v| *v != 0))),
                ("Verweis", Bool(self.referral)),
                ("Uebersprungen", Bool(n.is_some_and(Node::skipped))),
                ("Unvollstaendig", Bool(self.incomplete)),
                ("Hinweis", Text(self.message)),
                ("Aenderung", Text(self.change)),
                ("VorherBytes", num(self.before)),
                ("JetztBytes", num(self.now)),
                ("DeltaBytes", num(self.delta)),
            ],
        );
    }
}

fn render(
    mut out: impl Write,
    index: &Index,
    scope: Scope<'_>,
    format: Format,
    anonymous: bool,
    metric: Metric,
    cancel: &AtomicBool,
) -> io::Result<()> {
    use Cell::{Bool, Text};
    let (label, count) = scope.describe(index);
    let source = if anonymous {
        "Bereich".into()
    } else {
        index.root.to_string_lossy()
    };
    let (start, end) = (utc(index.started), utc(index.ended));
    let (old_start, old_end) = match scope {
        Scope::Compare(old, _) | Scope::SelectedChanges(old, _) => {
            (utc(old.started), utc(old.ended))
        }
        _ => (String::new(), String::new()),
    };
    let meta = [
        ("Umfang", Text(label)),
        ("Zeilen", num(Some(count as u64))),
        (
            "Methode",
            Text(
                "Standard · Hauptstrom logisch, Zuordnung inkl. ADS, eindeutig je Datei-ID und Volume",
            ),
        ),
        ("Metrik", Text(metric.label())),
        ("Wurzel", Text(&source)),
        ("BeginnUTC", Text(&start)),
        ("EndeUTC", Text(&end)),
        ("ReferenzBeginnUTC", Text(&old_start)),
        ("ReferenzEndeUTC", Text(&old_end)),
        ("Erhoeht", Bool(index.elevated)),
        ("Abgebrochen", Bool(index.cancelled)),
        (
            "ScanUnvollstaendig",
            Bool(index.node(0).incomplete() || index.ended == 0),
        ),
        ("HinweiseGesamt", num(Some(index.problems.len() as u64))),
        ("PfadeAnonymisiert", Bool(anonymous)),
    ];
    let mut prefix = String::new();
    let mut line = String::with_capacity(1024);
    match format {
        Format::Csv => {
            line.push('\u{feff}');
            fields(&mut line, format, true, &meta);
            line.push(';');
            Row::default().render(&mut line, format, true);
            line.push_str("\r\n");
            fields(&mut prefix, format, false, &meta);
            prefix.push(';');
            if count == 0 {
                line.push_str(&prefix);
                Row {
                    kind: "Leere Ansicht",
                    ..Row::default()
                }
                .render(&mut line, format, false);
                line.push_str("\r\n");
            }
        }
        Format::Json => {
            line.push('{');
            fields(&mut line, format, false, &meta);
            line.push_str(",\"Eintraege\":[");
        }
    }
    out.write_all(line.as_bytes())?;
    for i in 0..count {
        check(cancel)?;
        let row = Row::from_scope(index, scope, i, metric, anonymous)?;
        line.clear();
        match format {
            Format::Csv => line.push_str(&prefix),
            Format::Json => line.push_str(if i == 0 { "\n{" } else { ",\n{" }),
        }
        row.render(&mut line, format, false);
        line.push_str(if format == Format::Csv { "\r\n" } else { "}" });
        out.write_all(line.as_bytes())?;
    }
    if format == Format::Json {
        out.write_all(b"\n]}\n")?;
    }
    Ok(())
}

/// Exportiert die übergebene Reihenfolge, ohne den Datenträger neu zu lesen.
/// Bei Anonymisierung bleiben Messwerte und Struktur für Support erhalten.
pub fn export(
    path: &Path,
    index: &Index,
    scope: Scope<'_>,
    format: Format,
    anonymous: bool,
    metric: Metric,
    cancel: &AtomicBool,
) -> io::Result<()> {
    write_new(path, cancel, |out| {
        let mut buf = BufWriter::with_capacity(super::BUFFER, out);
        render(&mut buf, index, scope, format, anonymous, metric, cancel)?;
        buf.flush()
    })
}
