//! A snapshot keeps the original diagnostic text, including Windows errors.
//! The scanner uses the same canonical strings as existing .tfg files. Resolve
//! them at display time so changing languages never rewrites an index or
//! requires work for every ordinary file. Only call this on diagnostic fields,
//! never on a path or a user-supplied label.
use std::borrow::Cow;

// Each canonical string is also used directly by the filesystem code. Keep
// the kind, reason and error vocabularies separate when parsing a compound
// diagnostic, so an arbitrary string containing a known word stays untouched.
macro_rules! terms {
    ($lookup:ident { $($id:ident: $de:literal => $en:literal,)* }) => {
        $(pub(crate) const $id: &str = $de;)*
        fn $lookup(s: &str) -> Option<&'static str> {
            match s {
                $($id => Some($en),)*
                _ => None,
            }
        }
    };
}

terms! { fs_error {
    ABSOLUTE: "Absoluten Ordnerpfad oder UNC-Freigabe angeben" => "Enter an absolute folder path or UNC share",
    VOLUME_OVERFLOW: "Volumewert zu groß" => "Volume size is too large to display",
    QUOTA: "Benutzerkontingent – tatsächliche Volumekapazität unbekannt" => "User quota in effect – actual volume capacity unknown",
    PATH_LONG: "Pfad überschreitet das Windows-Limit" => "Path exceeds the Windows length limit",
    PATH_LINK: "Verweis im Pfad – nicht verfolgt" => "Link in path – skipped",
    INVALID_HANDLE: "Kein gültiges Dateihandle erhalten" => "Windows did not return a valid file handle",
    LARGE_BUFFER: "Puffer zu groß" => "Buffer too large",
    SMALL_BUFFER: "Puffer zu klein" => "Buffer too small",
    MALFORMED: "Ungültige Metadaten vom Dateisystem" => "Invalid metadata from the file system",
    STREAM_CHANGED: "Hauptstrom während der Erfassung geändert" => "Main data stream changed during the scan",
    STREAM_LIMIT: "Stromliste größer als 16 MiB" => "Data stream list exceeds 16 MiB",
    STREAM_MEMORY: "Zu wenig Speicher für Stromliste" => "Insufficient memory for the data stream list",
    TYPE_CHANGED: "Dateityp während der Erfassung geändert" => "File type changed during the scan",
    PENDING_DELETE: "Während der Erfassung zum Entfernen vorgemerkt" => "Marked for deletion during the scan",
    FILE_REPLACED: "Datei oder Volume während der Erfassung ersetzt" => "File or volume replaced during the scan",
    NO_ID: "Datei-ID unbekannt – eindeutige Belegung eingeschränkt" => "Unknown file ID – unique size may be incomplete",
    NO_LINK_COUNT: "Linkanzahl unbekannt – Freigabe nicht berechenbar" => "Unknown link count – cannot estimate reclaimable space",
    HANDLE_DATA: "Abweichende Verzeichnisdaten – Werte vom aktuellen Handle" => "Folder metadata differs – using values from the open handle",
    NOT_FOLDER: "Die Quelle ist kein Ordner" => "The source is not a folder",
    UNSAFE_LIST: "Keine lokale Ordnerauflistung möglich – Verweis oder Abrufrisiko" => "Skipped folder listing because of a link or possible download",
    FOLDER_REPLACED: "Ordner oder Volume zwischenzeitlich ausgetauscht – Inhalt ausgelassen" => "Folder or volume replaced – contents skipped",
    FOLDER_CHANGED: "Ordner während der Erfassung geändert – Inhalt erneut prüfen" => "Folder changed during the scan – check its contents again",
}}

terms! { link_kind {
    LINK: "Verweis" => "Link",
    CLOUD: "Cloud-Platzhalter" => "Cloud placeholder",
    OFFLINE: "Offline / Abruf möglich" => "Offline / possible download",
    MOUNT: "Volume-Mountpoint" => "Volume mount point",
    JUNCTION: "Junction" => "Junction",
    SYMLINK: "Symbolischer Link" => "Symbolic link",
    JUNCTION_OR_MOUNT: "Junction / Mountpoint" => "Junction / mount point",
    WOF: "Windows-Komprimierung" => "Windows compression",
    DEDUP: "Deduplizierung" => "Deduplication",
    APP_LINK: "App-Verweis" => "App link",
}}

terms! { link_reason {
    SKIP_DOWNLOAD: "zum Schutz vor einem Abruf ausgelassen" => "skipped to avoid a download",
    DIRECTORY_ONLY: "nur Verzeichnisdaten, lokale Belegung und Zusatzströme nicht am Handle geprüft" => "folder listing only, local allocation and alternate streams unverified",
    OTHER_VOLUME: "anderes Volume nicht betreten" => "other volume skipped",
    UNCHECKED: "Ziel nicht geprüft, Verweis nicht verfolgt" => "target not checked, link skipped",
    ANCESTOR: "zeigt auf übergeordneten Ordner, nicht verfolgt" => "points to an ancestor folder, link skipped",
    EXISTS: "Ziel vorhanden, nicht verfolgt" => "target exists, link skipped",
    BROKEN: "defekt – Ziel fehlt, nicht verfolgt" => "broken link – target missing, link skipped",
    UNVERIFIABLE: "Ziel nicht prüfbar, nicht verfolgt" => "could not check target, link skipped",
    OWN_METADATA: "nur eigene Metadaten, Ziel und geteilte Bereiche nicht erfasst" => "own metadata only, target and shared blocks excluded",
}}

pub(crate) const REPARSE: &str = "Reparse-Punkt 0x";
pub(crate) const ADS_INCOMPLETE: &str = "Zusatzströme nicht vollständig erfasst";
pub(crate) const METADATA_INCOMPLETE: &str = "Metadaten unvollständig";
pub(crate) const UNREADABLE: &str = "Verweis nicht lesbar";
pub(crate) const NOT_FOLLOWED: &str = ", nicht verfolgt";

fn kind(s: &str) -> Option<Cow<'_, str>> {
    if let Some(name) = link_kind(s) {
        return Some(Cow::Borrowed(name));
    }
    let tag = s.strip_prefix(REPARSE)?;
    (tag.len() == 8 && tag.bytes().all(|c| c.is_ascii_hexdigit()))
        .then(|| Cow::Owned(format!("Reparse point 0x{tag}")))
}

// Do not parse the contents of a Windows message or remove its error code.
// Only an exact match for a known internal file-system error is translatable.
fn cause<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let inner = s
        .strip_prefix(prefix)?
        .strip_prefix(" (")?
        .strip_suffix(')')?;
    Some(fs_error(inner).unwrap_or(inner))
}

fn component(s: &str) -> Option<Cow<'_, str>> {
    if let Some(msg) = fs_error(s) {
        return Some(Cow::Borrowed(msg));
    }
    if let Some(err) = cause(s, METADATA_INCOMPLETE) {
        return Some(Cow::Owned(format!("Incomplete metadata ({err})")));
    }
    if let Some(err) = cause(s, ADS_INCOMPLETE) {
        return Some(Cow::Owned(format!(
            "Incomplete alternate stream data ({err})"
        )));
    }
    if let Some((name, reason)) = s.split_once(" – ") {
        let name = kind(name)?;
        if let Some(reason) = link_reason(reason) {
            return Some(Cow::Owned(format!("{name} – {reason}")));
        }
        let err = cause(reason.strip_suffix(NOT_FOLLOWED)?, UNREADABLE)?;
        return Some(Cow::Owned(format!(
            "{name} – unreadable link ({err}), link skipped"
        )));
    }
    kind(s)
}

fn file_issue(s: &str) -> Cow<'_, str> {
    // The scanner appends notes separated by a middle dot. If the sequence
    // does not match that grammar, preserve the original text as a whole.
    let Some((first, rest)) = s.split_once(" · ") else {
        return component(s).unwrap_or(Cow::Borrowed(s));
    };
    let Some(first) = component(first) else {
        return component(s).unwrap_or(Cow::Borrowed(s));
    };
    let mut result = first.into_owned();
    for part in rest.split(" · ") {
        let Some(text) = component(part) else {
            return Cow::Borrowed(s);
        };
        result.push_str(" · ");
        result.push_str(&text);
    }
    Cow::Owned(result)
}

/// Render a stored diagnostic or reparse kind for the active interface.
/// The grammar is intentionally non-recursive, even for malformed snapshots.
pub fn diagnostic(message: &str) -> Cow<'_, str> {
    use crate::de;

    if message.is_empty() || crate::i18n::german() {
        return Cow::Borrowed(message);
    }

    let text = match message {
        de::NO_INDEX_MEMORY => "Insufficient memory for the index",
        de::INDEX_LIMIT => "Index limit reached",
        de::BAD_PARENT => "Invalid parent folder",
        de::BAD_ENTRY => "Invalid index entry",
        de::EXHAUSTED => "Out of memory",
        de::NO_GROUP_MEMORY => "Insufficient memory to deduplicate file identities",
        de::CONFLICT => {
            "Metadata differs between names for the same file. The file may have changed during the scan."
        }
        de::OVERFLOW => "Total exceeds the supported range · Some values cannot be displayed",
        de::CANCELLED => crate::i18n::cancelled(),
        de::INVALID_PATH => "Invalid scan path",
        de::LOW_MEMORY => "Low memory · Scan stopped to preserve existing results",
        de::UNFINISHED => "Cancelled · Folder partially scanned",
        de::STOPPED_EVALUATION => "Cancelled while calculating totals",
        de::STATIC_SNAPSHOT => "Saved snapshots cannot be refreshed.",
        de::FOLDER_UNKNOWN => "Unknown folder",
        de::STOPPED_REFRESH => "Refresh cancelled. Previous results kept.",
        de::REFRESH_MEMORY => "Refresh requires more memory. Previous results kept.",
        de::ROOT_UNCERTAIN => "Could not verify the scan root. Run a full scan again.",
        de::DEVICE_CHANGED => "The drive has changed. Run a full scan again.",
        _ => return scan_detail(message),
    };
    Cow::Borrowed(text)
}

fn scan_detail(s: &str) -> Cow<'_, str> {
    for (prefix, translated) in [
        (
            "Ordner kann nicht gelesen werden.\n",
            "Cannot read folder.\n",
        ),
        (
            "Scanwurzel nicht mehr zugänglich · ",
            "Scan root is no longer accessible · ",
        ),
        (
            "Verzeichnis nicht vollständig gelesen · ",
            "Folder only partially read · ",
        ),
    ] {
        if let Some(detail) = s.strip_prefix(prefix) {
            return Cow::Owned(format!("{translated}{}", file_issue(detail)));
        }
    }
    if let Some(count) = s
        .strip_prefix("Abbruch · ")
        .and_then(|tail| tail.strip_suffix(" weitere Ordner nicht vollständig erfasst"))
        .filter(|v| !v.starts_with(['+', '0']))
        .and_then(|v| v.parse::<u32>().ok())
    {
        let noun = if count == 1 { "folder" } else { "folders" };
        return Cow::Owned(format!("Cancelled · {count} more {noun} partially scanned"));
    }
    file_issue(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        de,
        i18n::{Language, with_language},
    };
    use std::io;

    fn check(message: &str, english: &str) {
        assert_eq!(diagnostic(message), english);
        with_language(Language::German, || {
            let original = diagnostic(message);
            assert!(matches!(original, Cow::Borrowed(_)));
            assert_eq!(original, message);
        });
        assert_eq!(diagnostic(message), english);
    }

    #[test]
    fn diagnostics_recognise_saved_link_types_and_reasons() {
        check("Symbolischer Link", "Symbolic link");
        check(
            "Junction – defekt – Ziel fehlt, nicht verfolgt",
            "Junction – broken link – target missing, link skipped",
        );
        check(
            "Junction – zeigt auf übergeordneten Ordner, nicht verfolgt",
            "Junction – points to an ancestor folder, link skipped",
        );
        check(
            "Reparse-Punkt 0xA1234BCD – nur eigene Metadaten, Ziel und geteilte Bereiche nicht erfasst",
            "Reparse point 0xA1234BCD – own metadata only, target and shared blocks excluded",
        );
        check(
            "Symbolischer Link – Verweis nicht lesbar (Ungültige Metadaten vom Dateisystem), nicht verfolgt",
            "Symbolic link – unreadable link (Invalid metadata from the file system), link skipped",
        );
        check(
            "Cloud-Platzhalter – zum Schutz vor einem Abruf ausgelassen",
            "Cloud placeholder – skipped to avoid a download",
        );
    }

    #[test]
    fn diagnostics_cover_scan_and_model_errors() {
        let err = crate::fs::root_entry(std::path::Path::new("relative")).unwrap_err();
        check(
            &de::read_root(&err),
            "Cannot read folder.\nEnter an absolute folder path or UNC share",
        );
        check(
            &de::lost_root(&io::Error::other(NOT_FOLDER)),
            "Scan root is no longer accessible · The source is not a folder",
        );
        check(
            &de::read_partial(&io::Error::other(FOLDER_CHANGED)),
            "Folder only partially read · Folder changed during the scan – check its contents again",
        );
        check(
            &de::missed_folders(1),
            "Cancelled · 1 more folder partially scanned",
        );
        check(
            &de::missed_folders(340),
            "Cancelled · 340 more folders partially scanned",
        );
        check(
            de::OVERFLOW,
            "Total exceeds the supported range · Some values cannot be displayed",
        );
        check(
            de::LOW_MEMORY,
            "Low memory · Scan stopped to preserve existing results",
        );
        assert!(matches!(diagnostic(de::LOW_MEMORY), Cow::Borrowed(_)));
    }

    #[test]
    fn diagnostics_preserve_windows_errors_and_combined_messages() {
        let windows = io::Error::from_raw_os_error(5);
        check(
            &de::read_partial(&windows),
            &format!("Folder only partially read · {windows}"),
        );
        check(
            &format!("{NO_ID} · {NO_LINK_COUNT} · {ADS_INCOMPLETE} ({STREAM_LIMIT})"),
            "Unknown file ID – unique size may be incomplete · Unknown link count – cannot estimate reclaimable space · Incomplete alternate stream data (Data stream list exceeds 16 MiB)",
        );
        check(
            &format!("{METADATA_INCOMPLETE} ({windows})"),
            &format!("Incomplete metadata ({windows})"),
        );
        check(
            "Metadaten unvollständig (Betriebssystem · Quelle 例)",
            "Incomplete metadata (Betriebssystem · Quelle 例)",
        );
    }

    #[test]
    fn diagnostics_never_guess_at_unknown_text_or_paths() {
        for value in [
            "",
            r"C:\Abbruch\Dateityp während der Erfassung geändert",
            r"\\Archiv\Ordner\Symbolischer Link",
            "Junction – anderes Ziel",
            "Unbekannt · Verweis",
            "Reparse-Punkt 0xDEADBEEG",
            "Reparse-Punkt 0xDEADBEEF.gz",
            "Abbruch · abc weitere Ordner nicht vollständig erfasst",
            "Abbruch · +12 weitere Ordner nicht vollständig erfasst",
            "Notiz – Ziel vorhanden, nicht verfolgt",
        ] {
            assert_eq!(diagnostic(value), value);
            assert!(matches!(diagnostic(value), Cow::Borrowed(_)));
        }
        let prefix = "Ordner kann nicht gelesen werden.\n";
        let nested = prefix.repeat(1500);
        let translated = diagnostic(&nested);
        assert_eq!(translated.matches(prefix).count(), 1499);
    }

    #[test]
    fn diagnostics_search_and_sort_use_displayed_text_without_changing_the_index() {
        use crate::model::Index;
        use crate::query::{Column, Mode, View, query};
        use std::sync::atomic::AtomicBool;

        let mut index = Index::new(r"C:\Verweis".into());
        index.problem(0, de::NO_INDEX_MEMORY.into());
        index.problem(0, de::CONFLICT.into());
        let rows = |filter: &str| {
            let view = View {
                mode: Mode::Problems,
                sort: Column::Cause,
                desc: false,
                filter: filter.to_owned(),
                ..View::default()
            };
            query(&index, &view, &AtomicBool::new(false))
                .unwrap()
                .rows
                .iter()
                .map(|r| r.key)
                .collect::<Vec<_>>()
        };
        assert_eq!(rows(""), [0, 1]);
        assert_eq!(rows("INSUFFICIENT"), [0]);
        assert_eq!(rows("Verweis"), [0, 1]);
        with_language(Language::German, || {
            assert_eq!(rows(""), [1, 0]);
            assert_eq!(rows("arbeITSSpeicher"), [0]);
            assert_eq!(rows("Verweis"), [1, 0]);
        });
        assert_eq!(index.problems[0].message, de::NO_INDEX_MEMORY);
        assert_eq!(index.problems[1].message, de::CONFLICT);
    }
}
