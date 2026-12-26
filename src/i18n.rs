//! English is the default even on German installations. Each background
//! operation inherits its initiating window's locale, so changing language
//! cannot change the comparator midway through a sort or split an export.
use crate::de;
pub use crate::diagnostics::diagnostic;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    German,
}

thread_local! {
    static CURRENT: Cell<Language> = const { Cell::new(Language::English) };
}

pub fn language() -> Language {
    CURRENT.get()
}

pub fn set_language(lang: Language) {
    CURRENT.set(lang);
}

pub fn with_language<T>(lang: Language, run: impl FnOnce() -> T) -> T {
    struct Restore(Language);
    impl Drop for Restore {
        fn drop(&mut self) {
            set_language(self.0);
        }
    }
    let _guard = Restore(CURRENT.replace(lang));
    run()
}

#[inline]
pub fn german() -> bool {
    language() == Language::German
}

#[inline]
pub fn text(en: &'static str, de: &'static str) -> &'static str {
    if german() { de } else { en }
}

/// Group keys are stable across language switches, including the back stack.
/// Actual extensions start with a period and are never translated.
pub fn group_label(key: &str) -> &str {
    if german() {
        return key;
    }
    match key {
        de::NO_EXTENSION => "No extension",
        de::UNKNOWN => "Unknown",
        de::FUTURE => "After scan ended",
        de::DAY => "Last 24 hours",
        de::WEEK => "1–6 days",
        de::MONTH => "7–29 days",
        de::QUARTER => "30–89 days",
        de::YEAR => "90–364 days",
        de::THREE_YEARS => "1 to under 3 years",
        de::OLDER => "3 years or more",
        _ => key,
    }
}

/// Terms are selected by key, never by searching names or user-supplied paths.
macro_rules! terms {
    ($($name:ident, $en:literal, $de:expr;)*) => {
        $(pub fn $name() -> &'static str {
            text($en, $de)
        })*

        fn status_label(message: &str) -> Option<&'static str> {
            $(if message == $en || message == $de {
                return Some($name());
            })*
            None
        }
    };
}

terms! {
    low_memory, "Not enough memory", "Zu wenig Speicher";
    snapshot_duplicate, "Duplicate path in snapshot", "Ein Pfad kommt mehrfach im Bestand vor";
    too_many_names, "Too many characters in file and folder names", "Zu viele Namenszeichen";
    regular_file, "Choose a regular file", "Bitte eine reguläre Datei wählen";
    invalid_snapshot, "Invalid or damaged snapshot", "Ungültige oder beschädigte Bestandsdatei";
    snapshot_memory, "Not enough available memory to open this snapshot", "Zu wenig freier Speicher für diese Bestandsdatei";
    snapshot_text, "Text exceeds the snapshot format limit", "Text zu lang für Bestandsdatei";
    completed_scan, "A completed scan is required", "Ein abgeschlossener Scan ist erforderlich";
    snapshot_version, "Unknown snapshot version, measurement method, or filter", "Unbekannte Bestandsversion, Messmethode oder Filter";
    checksum_mismatch, "Snapshot checksum mismatch", "Prüfsumme der Bestandsdatei stimmt nicht";
    local_snapshot, "Choose a regular snapshot file available locally", "Bitte eine lokal verfügbare, reguläre Bestandsdatei wählen";
    stopped, "Operation cancelled", "Vorgang abgebrochen";
    logical, "Size", de::LOGICAL;
    allocated, "Allocated", de::ALLOCATED;
    unique, "Unique size", de::UNIQUE;
    cancelled, "Cancelled", de::CANCELLED;
    sort_memory, "Not enough memory to sort", de::SORT_MEMORY;
    group_overflow, "File group total exceeds the supported range", de::GROUP_OVERFLOW;
    files_overflow, "File total exceeds the supported range", de::FILES_OVERFLOW;
    no_baseline, "No earlier snapshot loaded", de::NO_BASELINE;
    folder_overflow, "Folder total exceeds the supported range", de::FOLDER_OVERFLOW;
    hits_overflow, "Search total exceeds the supported range", de::HITS_OVERFLOW;
    new_path, "New", de::NEW;
    removed, "Path removed", de::REMOVED;
    grew, "Grew", de::GREW;
    shrank, "Shrank", de::SHRANK;
    reassigned, "Link reassigned", de::REASSIGNED;
    replaced, "Replaced", de::REPLACED;
    unchanged, "Same size", de::UNCHANGED;
    unclear, "Unknown", de::UNCLEAR;
    different_roots, "The scans cover different folders", de::DIFFERENT_ROOTS;
    different_rights, "The scans used different permissions", de::DIFFERENT_RIGHTS;
    different_devices, "The volumes or file systems differ", de::DIFFERENT_DEVICES;
    new_root, "The scan folder's identity has changed", de::NEW_ROOT;
    duplicate_path, "A current path appears more than once", de::DUPLICATE_PATH;
    direct, "Files here", de::DIRECT;
    streams, "Folder ADS", de::STREAMS;
    date_hint, "Enter a date as YYYY-MM-DD or DD.MM.YYYY", de::DATE;
    unit, "Unknown unit · try min:64MiB", de::UNIT;
    amount, "Invalid size · try max:1.5GiB", de::AMOUNT;
    full_byte, "The limit must be a whole number of bytes", de::FULL_BYTE;
    extension, "Empty extension. Use ext:none for files without an extension.", de::EXTENSION;
    end_date, "Invalid end date", de::END_DATE;
    closing_quote, "Missing closing quote", de::CLOSING_QUOTE;
    range, "The lower limit must not exceed the upper limit.", de::RANGE;
}

/// Errors may outlive their originating locale (a language switch while
/// editing an invalid filter or opening a damaged archive). Never translate
/// an OS error, a full path or a filter value by substring replacement.
pub fn status_error(message: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    if let Some(word) = status_label(message) {
        return Cow::Borrowed(word);
    }
    for prefix in ["Missing value for ", "Fehlender Wert für "] {
        if let Some(name) = message.strip_prefix(prefix) {
            return Cow::Owned(missing(name));
        }
    }
    for (prefix, suffix) in [
        ("Unknown filter ", " · see Search help"),
        ("Unbekannter Filter ", " · Suchhilfe im Menü"),
    ] {
        if let Some(key) = message
            .strip_prefix(prefix)
            .and_then(|s| s.strip_suffix(suffix))
        {
            return Cow::Owned(unknown_filter(key));
        }
    }
    diagnostic(message)
}

pub fn more(count: usize) -> String {
    if german() {
        de::more(count)
    } else {
        format!("More ({count})")
    }
}
pub fn missing(key: &str) -> String {
    if german() {
        de::missing(key)
    } else {
        format!("Missing value for {key}")
    }
}
pub fn unknown_filter(key: &str) -> String {
    if german() {
        de::unknown_filter(key)
    } else {
        format!("Unknown filter {key} · see Search help")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_error_can_be_relabelled_in_both_directions() {
        let english = [
            invalid_snapshot().to_owned(),
            missing("min"),
            unknown_filter("über"),
        ];
        let german = with_language(Language::German, || {
            let translated = english
                .each_ref()
                .map(|message| status_error(message).into_owned());
            assert_eq!(
                translated,
                [
                    invalid_snapshot().to_owned(),
                    missing("min"),
                    unknown_filter("über")
                ]
            );
            translated
        });
        assert_ne!(english, german);
        assert_eq!(
            german.map(|message| status_error(&message).into_owned()),
            english
        );
        assert_eq!(
            status_error("I/O error in C:\\Files\\Größe"),
            "I/O error in C:\\Files\\Größe"
        );
    }

    #[test]
    fn language_is_local_to_each_operation() {
        assert_eq!(language(), Language::English);
        with_language(Language::German, || {
            assert_eq!(logical(), "Größe");
            assert_eq!(with_language(Language::English, logical), "Size");
            assert_eq!(logical(), "Größe");
            assert_eq!(std::thread::spawn(logical).join().unwrap(), "Size");
        });
        assert_eq!(logical(), "Size");
    }
}
