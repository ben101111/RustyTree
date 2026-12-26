//! Deutsche Bezeichnungen des Analysemodells. Fenstertexte und Formatvorlagen
//! liegen in ui/de.rs. Formatkennungen, Suchschlüssel und Felder der Exporte
//! bleiben unabhängig von der Beschriftung der Oberfläche.

// model
pub const LOGICAL: &str = "Größe";
pub const ALLOCATED: &str = "Belegt";
pub const UNIQUE: &str = "Eindeutig belegt";
pub const NO_INDEX_MEMORY: &str = "Zu wenig Arbeitsspeicher für den Index";
pub const INDEX_LIMIT: &str = "Indexgrenze erreicht";
pub const BAD_PARENT: &str = "Ungültiger Elternordner";
pub const BAD_ENTRY: &str = "Ungültiger Indexeintrag";
pub const EXHAUSTED: &str = "Arbeitsspeicher erschöpft";
pub const NO_GROUP_MEMORY: &str = "Zu wenig Speicher für die Bereinigung der Identitäten";
pub const CONFLICT: &str =
    "Abweichende Metadaten mehrerer Namen. Datei während der Erfassung möglicherweise geändert.";
pub const OVERFLOW: &str = "Summenüberlauf · Betroffene Werte nicht darstellbar";

// query
pub const NO_EXTENSION: &str = "Ohne Erweiterung";
pub const UNKNOWN: &str = "Unbekannt";
pub const FUTURE: &str = "Nach Scanende";
pub const DAY: &str = "Letzte 24 Stunden";
pub const WEEK: &str = "1 bis 6 Tage";
pub const MONTH: &str = "7 bis 29 Tage";
pub const QUARTER: &str = "30 bis 89 Tage";
pub const YEAR: &str = "90 bis 364 Tage";
pub const THREE_YEARS: &str = "1 bis unter 3 Jahre";
pub const OLDER: &str = "Mindestens 3 Jahre";
pub const CANCELLED: &str = "Abgebrochen";
pub const SORT_MEMORY: &str = "Zu wenig Speicher zum Sortieren";
pub const GROUP_OVERFLOW: &str = "Summenüberlauf in Dateigruppe";
pub const FILES_OVERFLOW: &str = "Summenüberlauf in der Dateisumme";
pub const NO_BASELINE: &str = "Kein älterer Bestand geladen";
pub const FOLDER_OVERFLOW: &str = "Summenüberlauf im gewählten Ordner";
pub const HITS_OVERFLOW: &str = "Summenüberlauf in der Treffermenge";

// archive/comparison
pub const NEW: &str = "Neu";
pub const REMOVED: &str = "Pfad entfernt";
pub const GREW: &str = "Gewachsen";
pub const SHRANK: &str = "Geschrumpft";
pub const REASSIGNED: &str = "Link neu zugeordnet";
pub const REPLACED: &str = "Ersetzt";
pub const UNCHANGED: &str = "Gleich groß";
pub const UNCLEAR: &str = "Unklar";
pub const DIFFERENT_ROOTS: &str = "Die Scanordner stimmen nicht überein";
pub const DIFFERENT_RIGHTS: &str = "Die Scans wurden mit unterschiedlichen Rechten erstellt";
pub const DIFFERENT_DEVICES: &str = "Unterschiedliche Volumes oder Dateisysteme";
pub const NEW_ROOT: &str = "Die Identität des Scanordners hat sich geändert";
pub const DUPLICATE_PATH: &str = "Ein aktueller Pfad kommt mehrfach vor";

// lens
pub const DIRECT: &str = "Dateien hier";
pub const STREAMS: &str = "Ordner-ADS";

// filter
pub const DATE: &str = "Datum als JJJJ-MM-TT oder TT.MM.JJJJ angeben";
pub const UNIT: &str = "Unbekannte Einheit · z. B. min:64MiB";
pub const AMOUNT: &str = "Ungültige Größe · z. B. max:1,5GiB";
pub const FULL_BYTE: &str = "Grenze muss ganze Bytes ergeben";
pub const EXTENSION: &str = "Leere Erweiterung. Für Dateien ohne Endung typ:ohne angeben.";
pub const END_DATE: &str = "Ungültiges Enddatum";
pub const CLOSING_QUOTE: &str = "Schließendes Anführungszeichen fehlt";
pub const RANGE: &str = "Die Untergrenze liegt nach der Obergrenze.";

// scan
pub const INVALID_PATH: &str = "Ungültiger Scanpfad";
pub const LOW_MEMORY: &str =
    "Wenig Arbeitsspeicher · Erfassung zum Schutz der bisherigen Werte angehalten";
pub const UNFINISHED: &str = "Abbruch · Verzeichnis nicht vollständig erfasst";
pub const STOPPED_EVALUATION: &str = "Abbruch während der Auswertung";
pub const STATIC_SNAPSHOT: &str = "Eine Bestandsdatei kann nicht aktualisiert werden.";
pub const FOLDER_UNKNOWN: &str = "Unbekannter Ordner";
pub const STOPPED_REFRESH: &str =
    "Aktualisierung abgebrochen. Der vorherige Stand bleibt erhalten.";
pub const REFRESH_MEMORY: &str =
    "Aktualisierung benötigt mehr Arbeitsspeicher. Der vorherige Stand bleibt erhalten.";
pub const ROOT_UNCERTAIN: &str =
    "Scanwurzel nicht verifizierbar. Bitte vollständig neu analysieren.";
pub const DEVICE_CHANGED: &str = "Datenträger gewechselt. Bitte vollständig neu analysieren.";

pub fn more(count: usize) -> String {
    format!("Weitere ({count})")
}
pub fn missing(key: &str) -> String {
    format!("Fehlender Wert für {key}")
}
pub fn unknown_filter(key: &str) -> String {
    format!("Unbekannter Filter {key} · Suchhilfe im Menü")
}
pub fn read_root(err: &std::io::Error) -> String {
    format!("Ordner kann nicht gelesen werden.\n{err}")
}
pub fn lost_root(err: &std::io::Error) -> String {
    format!("Scanwurzel nicht mehr zugänglich · {err}")
}
pub fn read_partial(err: &std::io::Error) -> String {
    format!("Verzeichnis nicht vollständig gelesen · {err}")
}
pub fn missed_folders(n: u32) -> String {
    format!("Abbruch · {n} weitere Ordner nicht vollständig erfasst")
}
