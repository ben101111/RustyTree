//! Streaming exports. The anonymous path constructs titles from node numbers
//! only. In particular it never attempts to redact text by substring matching.
use super::{Change, check, invalid, write_new};
use crate::i18n::{diagnostic, german, group_label, text};
use crate::model::{Index, Metric, Node};
use std::borrow::Cow;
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

impl Format {
    fn separator(self) -> char {
        if self == Self::Csv && german() {
            ';'
        } else {
            ','
        }
    }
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
    /// Positions in Index.problems, not node IDs.
    Problems(&'a [u32]),
    SelectedProblems(&'a [u32]),
    Groups(&'a [GroupRow]),
    SelectedGroups(&'a [GroupRow]),
    /// The earlier index and changes in display order.
    Compare(&'a Index, &'a [Change]),
    SelectedChanges(&'a Index, &'a [Change]),
}

impl Scope<'_> {
    fn describe(self, index: &Index) -> (&'static str, usize) {
        match self {
            Self::All => (text("Entire scan", "Gesamter Scan"), index.nodes.len()),
            Self::View(ids) => (text("View", "Ansicht"), ids.len()),
            Self::Selection(ids) => (text("Selection", "Auswahl"), ids.len()),
            Self::Groups(rows) => (text("Groups", "Gruppen"), rows.len()),
            Self::Compare(_, rows) => (text("Comparison", "Vergleich"), rows.len()),
            Self::Problems(ids) => (text("Issues", "Hinweise"), ids.len()),
            Self::SelectedProblems(ids) => {
                (text("Selection · Issues", "Auswahl · Hinweise"), ids.len())
            }
            Self::SelectedGroups(rows) => {
                (text("Selection · Groups", "Auswahl · Gruppen"), rows.len())
            }
            Self::SelectedChanges(_, rows) => (
                text("Selection · Comparison", "Auswahl · Vergleich"),
                rows.len(),
            ),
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
    let separator = format.separator();
    for (i, (key, value)) in cells.iter().enumerate() {
        if i > 0 {
            out.push(separator);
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
    message: Cow<'a, str>,
    change: &'a str,
    before: Option<u64>,
    now: Option<u64>,
    delta: Option<i128>,
}

fn read_node(index: &Index, id: u32) -> io::Result<&Node> {
    index.nodes.get(id as usize).ok_or_else(|| {
        invalid(text(
            "Entry no longer available",
            "Eintrag nicht mehr verfügbar",
        ))
    })
}

fn amount(n: &Node, metric: Metric) -> Option<u64> {
    n.known(metric).then(|| n.value(metric))
}

fn alias(n: &Node, id: u32) -> String {
    if id == 0 {
        text("Root", "Bereich").into()
    } else {
        format!("{}{id}", if n.is_dir() { 'D' } else { 'F' })
    }
}

impl<'a> Row<'a> {
    fn item(index: &'a Index, id: u32, metric: Metric, anonymous: bool) -> io::Result<Self> {
        let n = read_node(index, id)?;
        let mut row = Self {
            kind: if n.is_dir() {
                text("Folder", "Ordner")
            } else {
                text("File", "Datei")
            },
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
                let p = index.problems.get(ids[i] as usize).ok_or_else(|| {
                    invalid(text(
                        "Issue no longer available",
                        "Hinweis nicht mehr verfügbar",
                    ))
                })?;
                let mut row = Self::item(index, p.node, metric, anonymous)?;
                row.message = if anonymous {
                    text("Issue hidden", "Hinweis ausgeblendet").into()
                } else {
                    diagnostic(&p.message)
                };
                Ok(row)
            }
            Scope::Groups(rows) | Scope::SelectedGroups(rows) => {
                let g = &rows[i];
                Ok(Self {
                    kind: text("Group", "Gruppe"),
                    name: if anonymous {
                        format!("{} {}", text("Group", "Gruppe"), i + 1)
                    } else {
                        group_label(&g.title).to_owned()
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
                        row.path.insert_str(0, text("Previous\\", "Alt\\"));
                    }
                    row
                } else {
                    return Err(invalid(text(
                        "Invalid comparison row",
                        "Ungültige Vergleichszeile",
                    )));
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
                (text("Kind", "Art"), Text(self.kind)),
                ("Name", Text(&self.name)),
                (text("Path", "Pfad"), Text(&self.path)),
                (text("PathUTF16Hex", "PfadUTF16Hex"), Text(&self.utf16)),
                ("Bytes", num(self.bytes)),
                (
                    text("LogicalBytes", "LogischBytes"),
                    num(n.and_then(|n| amount(n, Metric::Logical))),
                ),
                (
                    text("AllocatedBytes", "BelegtBytes"),
                    num(n.and_then(|n| amount(n, Metric::Allocated))),
                ),
                (
                    text("UniqueBytes", "EindeutigBytes"),
                    num(n.and_then(|n| amount(n, Metric::Unique))),
                ),
                (
                    text("ADSBytes", "DavonADSBytes"),
                    num(n
                        .filter(|n| n.ads_known() && n.known(Metric::Allocated))
                        .map(|n| n.ads)),
                ),
                (text("Files", "Dateien"), num(self.files)),
                (text("Folders", "Ordner"), num(n.map(|n| n.dirs))),
                (text("Attributes", "Attribute"), num(n.map(|n| n.attr))),
                (text("ModifiedUTC", "GeaendertUTC"), Text(&modified)),
                ("Links", num(n.map(|n| n.links).filter(|v| *v != 0))),
                (text("Reference", "Verweis"), Bool(self.referral)),
                (
                    text("Skipped", "Uebersprungen"),
                    Bool(n.is_some_and(Node::skipped)),
                ),
                (text("Incomplete", "Unvollstaendig"), Bool(self.incomplete)),
                (text("Issue", "Hinweis"), Text(&self.message)),
                (text("Change", "Aenderung"), Text(self.change)),
                (text("BeforeBytes", "VorherBytes"), num(self.before)),
                (text("NowBytes", "JetztBytes"), num(self.now)),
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
        text("Root", "Bereich").into()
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
        (text("Scope", "Umfang"), Text(label)),
        (text("Rows", "Zeilen"), num(Some(count as u64))),
        (
            text("Method", "Methode"),
            Text(text(
                "Standard · logical size of the main stream, allocation including ADS, unique by file ID and volume",
                "Standard · Hauptstrom logisch, Zuordnung inkl. ADS, eindeutig je Datei-ID und Volume",
            )),
        ),
        (text("Metric", "Metrik"), Text(metric.label())),
        (text("Root", "Wurzel"), Text(&source)),
        (text("StartUTC", "BeginnUTC"), Text(&start)),
        (text("EndUTC", "EndeUTC"), Text(&end)),
        (
            text("BaselineStartUTC", "ReferenzBeginnUTC"),
            Text(&old_start),
        ),
        (text("BaselineEndUTC", "ReferenzEndeUTC"), Text(&old_end)),
        (text("Elevated", "Erhoeht"), Bool(index.elevated)),
        (text("Cancelled", "Abgebrochen"), Bool(index.cancelled)),
        (
            text("ScanIncomplete", "ScanUnvollstaendig"),
            Bool(index.node(0).incomplete() || index.ended == 0),
        ),
        (
            text("TotalIssues", "HinweiseGesamt"),
            num(Some(index.problems.len() as u64)),
        ),
        (
            text("PathsAnonymized", "PfadeAnonymisiert"),
            Bool(anonymous),
        ),
    ];
    let mut prefix = String::new();
    let mut line = String::with_capacity(1024);
    match format {
        Format::Csv => {
            line.push('\u{feff}');
            fields(&mut line, format, true, &meta);
            line.push(format.separator());
            Row::default().render(&mut line, format, true);
            line.push_str("\r\n");
            fields(&mut prefix, format, false, &meta);
            prefix.push(format.separator());
            if count == 0 {
                line.push_str(&prefix);
                Row {
                    kind: text("Empty view", "Leere Ansicht"),
                    ..Row::default()
                }
                .render(&mut line, format, false);
                line.push_str("\r\n");
            }
        }
        Format::Json => {
            line.push('{');
            fields(&mut line, format, false, &meta);
            line.push_str(text(",\"Entries\":[", ",\"Eintraege\":["));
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

/// Export rows in the supplied order without rereading the data source.
/// Anonymous output retains measurements and structure. CSV uses a comma in
/// English and a semicolon in German. Both formats localize their field names.
pub fn export(
    path: &Path,
    index: &Index,
    scope: Scope<'_>,
    format: Format,
    anonymous: bool,
    metric: Metric,
    cancel: &AtomicBool,
) -> io::Result<()> {
    // The writer's locale is thread-local and stable for this whole stream.
    write_new(path, cancel, |out| {
        let mut buf = BufWriter::with_capacity(super::BUFFER, out);
        render(&mut buf, index, scope, format, anonymous, metric, cancel)?;
        buf.flush()
    })
}
