//! Zentrale Befehlsnamen, Tastenkürzel und Beschriftungen.
pub const PATH: usize = 1;
pub const LIST: usize = 2;
pub const GO: usize = 3;
pub const BROWSE: usize = 4;
pub const MENU: usize = 5;
pub const STATUS: usize = 6;
pub const METRIC: usize = 7;
pub const BACK: usize = 8;
pub const FORWARD: usize = 9;
pub const UP: usize = 10;
pub const TREE: usize = 11;
pub const LARGEST: usize = 12;
pub const REFRESH: usize = 13;
pub const PAUSE: usize = 14;
pub const STOP: usize = 15;
pub const HOME: usize = 16;
pub const EXACT: usize = 17;
pub const TYPES: usize = 18;
pub const AGE: usize = 19;
pub const MAP: usize = 20;
pub const FOLLOW: usize = 21;
pub const EXPLORE: usize = 22;
pub const LENS: usize = 23;
pub const CRUMB: usize = 24;
pub const FIND: usize = 25;
pub const FILTER: usize = 26;
pub const SEARCH: usize = 27;
pub const RESET: usize = 28;
pub const MAP_AREA: usize = 29;
pub const ISSUES: usize = 30;
pub const LOAD: usize = 31;
pub const SAVE: usize = 32;
pub const COMPARE: usize = 33;
pub const RECHECK: usize = 34;
pub const LINKS: usize = 35;
pub const SELECT: usize = 36;
pub const COPY: usize = 37;
pub const PROPS: usize = 38;
pub const DETAILS: usize = 39;
pub const FILE_INFO: usize = 40;
pub const EXPORT: usize = 41;
pub const SHOW_TREE: usize = 42;
pub const COLUMNS: usize = 43;
pub const STYLE: usize = 44;
pub const LENS_MODE: usize = 45;
pub const HELP: usize = 46;
pub const PATH_EDIT: usize = 47;
pub const SUBSCAN: usize = 48;
pub const PATH_LIST: usize = 49;
pub const FILTER_HELP: usize = 50;
pub const UPDATES: usize = 52;
pub const TODAY: usize = 53;
pub const TAB_EXTRA: usize = 55;
pub const CAPTION: usize = 56;
pub const MAX_CONTROL: usize = 64;
pub const BUTTONS: &[(usize, &str)] = &[
    (BACK, "Zurück"),
    (FORWARD, "Vorwärts"),
    (UP, "Eine Ebene höher"),
    (CRUMB, "Pfad"),
    (REFRESH, "Aktualisieren"),
    (BROWSE, "Ordner …"),
    (GO, "Analysieren"),
    (FIND, "Suchen"),
    (METRIC, word::LOGICAL),
    (MENU, "Menü"),
    (TREE, word::FOLDERS),
    (LARGEST, word::LARGEST),
    (TYPES, word::TYPES),
    (AGE, word::AGE),
    (MAP, word::MAP),
    (TAB_EXTRA, "Weitere Ansichten"),
    (FOLLOW, word::FOLLOW),
    (EXPLORE, "Im Explorer markieren"),
    (SEARCH, "Suchen"),
    (RESET, "Zurücksetzen"),
    (FILTER_HELP, "Suchhilfe"),
    (LENS, "Pfadlupe"),
    (MAP_AREA, word::MAP),
    (LENS_MODE, word::LENS_MODE),
    (PAUSE, word::PAUSE),
    (STOP, "Abbrechen"),
    (LOAD, word::LOAD),
    (ISSUES, "Hinweise"),
    (STATUS, "Bereit"),
    (UPDATES, word::GROWTH),
    (TODAY, word::TODAY),
    (CAPTION, "Bereich"),
];
pub fn glyph(id: usize) -> &'static str {
    match id {
        BACK => "\u{e72b}",
        FORWARD => "\u{e72a}",
        UP => "\u{e74a}",
        REFRESH => "\u{e72c}",
        MENU => "\u{e712}",
        BROWSE => "\u{e8da}",
        FIND => "\u{e721}",
        TAB_EXTRA => "\u{e70d}",
        FOLLOW => "\u{e8ab}",
        EXPLORE => "\u{e8b6}",
        LENS_MODE => "\u{e8a4}",
        FILTER_HELP => "\u{e897}",
        GO => "\u{e768}",
        TREE => "\u{e8b7}",
        LARGEST => "\u{e8cb}",
        TYPES => "\u{e8fd}",
        AGE => "\u{e823}",
        MAP => "\u{e80a}",
        METRIC => "\u{e70d}",
        LOAD => "\u{e8e5}",
        ISSUES => "\u{e946}",
        _ => "",
    }
}
pub const HELP_TEXT: &str = "Strg+O   Ordner wählen\nStrg+L   Pfad eingeben\nStrg+F   Suchen oder filtern\nAlt+Links / Rechts   Zurück / Vorwärts\nAlt+Oben   Elternordner\nF5   Scan neu starten\nUmschalt+F5   Zweig aktualisieren\nStrg+C   Pfad kopieren\nStrg+E   Im Explorer markieren\nAlt+Enter   Eigenschaften\nF6   Pfadlupe · Pfeiltasten wechseln, Enter öffnet\nEntf hat keine Funktion. Die Analyse ist rein lesend.\n\nEin Stern kennzeichnet unvollständige Summen. Ein Strich steht für einen unbekannten Wert oder einen nicht definierten Anteil. Alle Zeitangaben sind UTC.";
pub const FILTER_TEXT: &str = "Wörter suchen im Namen. * ersetzt beliebig viele Zeichen, ? genau eines. Mehrere Bedingungen gelten zusammen. Mit Anführungszeichen sind Leerzeichen möglich.\n\nBeispiel\n*.log pfad:Archiv min:10MiB max:2GiB von:2026-01-01 bis:2026-12-31\n\nWeitere Beispiele\ntyp:jpg,png   ·   typ:ohne   ·   pfad:\"Neue Projekte\"\nDie Grenzen beziehen sich auf die aktive Größe und den letzten Änderungszeitpunkt (UTC, beide Tage eingeschlossen). Bei Hinweisen genügt ein Suchwort für Pfad oder Ursache.";

// Eine Übersetzung kann diese Konstanten und Vorlagen austauschen.
// format! prüft alle Platzhalter und Argumente bereits beim Kompilieren.
pub mod word {
    pub const MAP_SHORT: &str = "Fläche nach Größe  ·  Enter öffnet  ·  Alt+Oben zurück";
    pub const ISSUE_HINT: &str = "Hinweise nach Pfad oder Ursache filtern …";
    pub const NO_LARGER_FOLDER: &str = "Kein Unterordner ist größer als die direkt enthaltenen Dateien. Mit „Größte Dateien“ sehen Sie die einzelnen Verursacher.";
    pub use tiefgang::de::{ALLOCATED, LOGICAL, UNIQUE};

    // Eingabe und Status
    pub const PATH_HINT: &str = "Scanordner oder Laufwerk";
    pub const FILTER_HINT: &str = "Name, *.log, typ:pdf, min:1MiB, von:2026-01-01 …";
    pub const RESULTS: &str = "Ergebnisse";
    pub const PAUSE: &str = "Pause";
    pub const PROJECTING: &str = "Ansicht wird berechnet …";
    pub const HOME_PROMPT: &str =
        "Enter   Analysieren      ·      Strg+O   Ordner wählen      ·      Ordner hier ablegen";
    pub const CANCEL_REQUEST: &str = "Abbruch angefordert";
    pub const PAUSED: &str = "Pausiert";
    pub const MERGING: &str = "Teilbaum wird eingebunden";
    pub const FINALIZING: &str = "Auswertung";
    pub const SCANNING: &str = "Analysiere …";
    pub const RECHECK_ROOT: &str = "Prüfe gesamten Scanbereich …";
    pub const CANCELLED: &str = "Teilergebnis · Abbruch";
    pub const FILE_INCOMPLETE: &str = "Bestand · unvollständig";
    pub const OFFLINE: &str = "Bestand · offline";
    pub const OFFLINE_SHORT: &str = "Offline";
    pub const INCOMPLETE: &str = "Unvollständig *";
    pub const COMPLETE: &str = "Fertig";
    pub const EVALUATING: &str = "Auswertung …";
    pub const CANCEL_WRITE: &str = "Speichern wird abgebrochen …";

    // Navigation und Ansichten
    pub const UNKNOWN: &str = "unbekannt";
    pub const STOPPED: &str = "Vorgang abgebrochen";
    pub const CONTINUE: &str = "Fortsetzen";
    pub const FOLDERS: &str = "Ordner";
    pub const LARGEST: &str = "Größte Dateien";
    pub const TYPES: &str = "Dateitypen";
    pub const AGE: &str = "Alter";
    pub const MAP: &str = "Speicherkarte";
    pub const FOLLOW: &str = "Größtem Zweig folgen";
    pub const TODAY_SHORT: &str = "Heute";
    pub const GROWTH_SHORT: &str = "Wachstum";
    pub const FIND_DRIVES: &str = "Laufwerke werden ermittelt …";
    pub const READ_METADATA: &str = "Metadaten werden gelesen …";
    pub const NO_RESULTS: &str = "Keine Treffer · Suchbedingungen prüfen";
    pub const NO_ISSUES: &str = "Keine passenden Hinweise";
    pub const UNCHANGED: &str = "Keine Änderungen in dieser Größenansicht";
    pub const PARTIAL_FOLDER: &str = "Inhalt nicht vollständig erfasst · Hinweise öffnen";
    pub const EMPTY_VIEW: &str = "Keine Einträge in dieser Ansicht";

    // Tabellen und Live-Vorschau
    pub const DRIVE: &str = "Laufwerk";
    pub const EXTENSION: &str = "Erweiterung";
    pub const LAST_CHANGE: &str = "Letzte Änderung";
    pub const NAME: &str = "Name";
    pub const LIVE_SIZE: &str = "Größe bisher";
    pub const LIVE_SHARE: &str = "Bisher erfasst";
    pub const FILE_SHARE: &str = "Anteil an Dateien";
    pub const IN_FOLDER: &str = "Im Ordner";
    pub const FILES: &str = "Dateien";
    pub const MODIFIED: &str = "Geändert (UTC)";
    pub const FULL_PATH: &str = "Vollständiger Pfad";
    pub const LOCATION: &str = "Speicherort";
    pub const UNIQUE_SHORT: &str = "Eindeutig";
    pub const ADS: &str = "ADS";
    pub const TYPE: &str = "Dateityp";
    pub const ATTRIBUTES: &str = "Attribute";
    pub const FILE_SYSTEM: &str = "Dateisystem";
    pub const CAPACITY: &str = "Kapazität";
    pub const FREE: &str = "Frei";
    pub const USED: &str = "Belegung";
    pub const ISSUE: &str = "Ursache und Auswirkung";
    pub const DELTA: &str = "Differenz";
    pub const PREVIOUS_VALUE: &str = "Vorher";
    pub const CHANGE: &str = "Änderung";
    pub const READING: &str = "Prüfe …";
    pub const ON_DEMAND: &str = "Auf Anfrage";
    pub const NOT_READY: &str = "Nicht bereit";
    pub const LOCAL_DISK: &str = "Lokaler Datenträger";
    pub const LINK_SUFFIX: &str = "  ·  Hardlink";

    // Menüs
    pub const ENTRY_DETAILS: &str = "Eintragsdetails";
    pub const IN_TREE: &str = "Im Baum zeigen";
    pub const OPEN_EXPLORER: &str = "Im Explorer markieren\tStrg+E";
    pub const PROPERTIES: &str = "Eigenschaften\tAlt+Enter";
    pub const COPY_PATH: &str = "Pfad kopieren\tStrg+C";
    pub const ALIASES: &str = "Weitere Namen dieser Datei";
    pub const REVIEW: &str = "Auswahl prüfen\tStrg+P";
    pub const RECHECK: &str = "Erneut einlesen\tUmschalt+F5";
    pub const EXPORT: &str = "Exportieren …";
    pub const COLUMNS: &str = "Spalten …";
    pub const DETAILS: &str = "Scandetails";
    pub const PICK_FOLDER: &str = "Ordner wählen …\tStrg+O";
    pub const EDIT_PATH: &str = "Pfad eingeben\tStrg+L";
    pub const DRIVES: &str = "Laufwerke";
    pub const LOAD: &str = "Bestand öffnen …";
    pub const SAVE: &str = "Bestand speichern …\tStrg+S";
    pub const COMPARE: &str = "Mit früherem Bestand vergleichen …";
    pub const CHOOSE_VIEW: &str = "Ansicht wählen …";
    pub const SEARCH: &str = "Suchen und filtern\tStrg+F";
    pub const ISSUES: &str = "Hinweise und Zugriffslücken";
    pub const RELOAD_FOLDER: &str = "Aktuellen Ordner neu einlesen";
    pub const GROWTH: &str = "Größtes Wachstum";
    pub const TODAY: &str = "Heute am größten";
    pub const LENS_MODE: &str = "Pfadlupe umschalten";
    pub const IEC: &str = "IEC-Einheiten";
    pub const EXACT: &str = "Exakte Bytes";
    pub const STYLE: &str = "Darstellung …";
    pub const HELP: &str = "Bedienung und Messwerte";
    pub const RESTORE_COLUMNS: &str = "Standardbreiten und -spalten";
    pub const SYSTEM_THEME: &str = "Systemdesign";
    pub const LIGHT: &str = "Hell";
    pub const DARK: &str = "Dunkel";
    pub const HIGH_CONTRAST: &str = "Hoher Kontrast · Systemfarben";
    pub const SYSTEM_DPI: &str = "Systemskalierung";
    pub const RESET: &str = "Ansicht zurücksetzen";
    pub const OLDER: &str = "Weiter nach oben …";
    pub const CHANGE_PATH: &str = "Pfad bearbeiten\tStrg+L";

    // Eigenschaften und Hinweise
    pub const OVERFLOW: &str = "unbekannt (Summenüberlauf)";
    pub const ADMIN: &str = "erhöhte Rechte";
    pub const USER: &str = "Benutzerrechte";
    pub const STOPPED_SCAN: &str = "Abgebrochen · Teilergebnis";
    pub const INCOMPLETE_SCAN: &str = "* Unvollständig · Hinweise und Zugriffslücken prüfen";
    pub const FINISHED_SCAN: &str = "Abgeschlossen · Kein atomarer Zeitpunkt";
    pub const NOT_VOLUME: &str = "Teilbaum · keine Differenz zur gesamten Volumebelegung.";
    pub const UNCLEAR_DIFF: &str = "Differenz wegen unklarer Summen nicht berechenbar.";
    pub const NO_VOLUME: &str = "\nKeine verlässlichen Volumewerte verfügbar. Kapazität, freier Platz und Differenz sind unbekannt.";
    pub const LIMITS: &str = "\n\nZuordnungen laut Dateisystem. Residente Daten, Deduplizierung und gemeinsame Blöcke können von physisch frei werdenden Bytes abweichen. Hardlinks werden pro Identität dem ersten nativen UTF-16-Pfad zugerechnet.";
    pub const LINK_IMPACT: &str = "Verweis oder Platzhalter. Zielinhalte wurden nicht untersucht.";
    pub const DIR_IMPACT: &str =
        "Der Ordner und seine übergeordneten Summen können unvollständig sein.";
    pub const FILE_IMPACT: &str =
        "Größe oder Belegung können unvollständig sein. Keine gesicherte Freigabe berechnen.";
    pub const OFFLINE_RETRY: &str = "Offline-Bestand. Ein neuer Scan der Quelle ist erforderlich.";
    pub const RETRY: &str = "Mit Umschalt+F5 den betroffenen Ordner erneut einlesen.";
    pub const FILE: &str = "Datei";
    pub const PARTIAL_VALUES: &str = "\n\n* Werte sind unvollständig. Hinweise prüfen.";
    pub const SELECT_FIRST: &str = "Zuerst Dateien oder Ordner markieren.";
    pub const ESTIMATING: &str = "Auswahl wird geprüft …";
    pub const ESTIMATE_OVERFLOW: &str = "Summenüberlauf · Freigabe nicht berechenbar";
    pub const INCOMPLETE_DATA: &str = "Messung unvollständig.";
    pub const ESTIMATE_ONLY: &str = "Keine garantierte Ersparnis.";

    // Pfadlupe, Karten und Legenden
    pub const BACK_TIP: &str = "Zurück · Alt+Links";
    pub const NEXT_TIP: &str = "Vorwärts · Alt+Rechts";
    pub const UP_TIP: &str = "Eine Ebene höher · Alt+Oben";
    pub const REFRESH_TIP: &str = "Aktualisieren · F5";
    pub const FIND_TIP: &str = "Suchen · Strg+F";
    pub const MENU_TIP: &str = "Menü · F10";
    pub const LENS_TIP: &str = "Pfadlupe · kompakt, ausgeblendet oder vollständig";
    pub const INFO_TIP: &str = "Weitere Informationen";
    pub const AGE_CAPTION: &str = "Letzte Änderung (UTC) · Alter bei Scanende";
    pub const TYPE_CAPTION: &str = "Dateien nach Erweiterung · Anteile an der Dateisumme";
    pub const DIRECT_CAPTION: &str = "Direkt enthaltene Dateien";
    pub const MORE_CAPTION: &str = "Weitere · zusammengefasste Einträge";
    pub const LINKS_CAPTION: &str = "Bekannte Namen derselben Datei";
    pub const MAP_CAPTION: &str = "Fläche nach aktiver Größe    ·    Klick markiert    ·    Erneut klicken oder Enter öffnet    ·    Alt+Oben zoomt heraus";
    pub const UNCLEAR: &str = "Unbekannt oder unvollständig";
    pub const EMPTY_FOLDER: &str = "Leerer Ordner";
    pub const ZERO_FOLDER: &str = "Keine Belegung in dieser Metrik";
    pub const EMPTY_MAP: &str = "Keine darstellbaren Flächen";
    pub const ROOT: &str = "Scanpfad";
    pub const PARENTS: &str = "Übergeordnete Ordner anzeigen";
    pub const PATH_TIP: &str = "Pfad eingeben · Strg+L";

    // Dateidialoge und Berichte
    pub const SNAPSHOT: &str = concat!(env!("PRODUCT"), "-Bestand");
    pub const CSV: &str = "CSV-Tabelle";
    pub const JSON: &str = "JSON-Daten";
    pub const LONG_FILENAME: &str = "Dateiname zu lang";
    pub const LOW_MEMORY: &str = "Zu wenig Speicher";
    pub const CLIP_BUSY: &str = "Zwischenablage ist belegt";
    pub const SHELL_ERROR: &str = "Windows konnte den Pfad nicht anzeigen. Er ist möglicherweise zu lang oder nicht mehr vorhanden.";
    pub const NO_LIVE_PATHS: &str = "Offline-Bestand · Kein Zugriff auf gespeicherte Pfade.";
    pub const PREPARE_COPY: &str = "Pfade werden vorbereitet …";
    pub const COPY_STOPPED: &str = "Kopieren abgebrochen";
    pub const NO_PREVIOUS: &str = "Kein älterer Bestand";
    pub const NO_PATH: &str = "Pfad fehlt";
    pub const COPY_LIMIT: &str =
        "Mehr als 16 MiB Pfadtext. Bitte die Auswahl als Bericht exportieren.";
    pub const WRITE_ACTIVE: &str = "Es wird bereits gespeichert. Esc bricht den Schreibvorgang ab.";
    pub const SAVE_TITLE: &str = "Bestand in neuer Datei speichern";
    pub const COMPARE_TITLE: &str = "Früheren Bestand zum Vergleich wählen";
    pub const OPEN_TITLE: &str = "Bestand öffnen";
    pub const COMPARING: &str = "Bestände werden verglichen …";
    pub const CURRENT_VIEW: &str = "Aktuelle Ansicht";
    pub const SELECTION: &str = "Nur Auswahl";
    pub const EVERYTHING: &str = "Gesamter Scan";
    pub const CSV_CLEAR: &str = "CSV · mit Pfaden";
    pub const JSON_CLEAR: &str = "JSON · mit Pfaden";
    pub const CSV_ANON: &str = "CSV · anonymisiert";
    pub const JSON_ANON: &str = "JSON · anonymisiert";
    pub const EXPORT_TITLE: &str = "Bericht in neue Datei exportieren";
    pub const NO_COMPARE: &str = "Kein Vergleich geladen";
    pub const FOLDER_TITLE: &str = "Ordner für die Analyse wählen";
}

fn counted(n: u64, one: &str, many: &str) -> String {
    format!(
        "{} {}",
        tiefgang::format::number(n),
        if n == 1 { one } else { many }
    )
}
pub fn marks(n: usize) -> String {
    counted(n as u64, "Markierung", "Markierungen")
}
pub fn paths(n: u32) -> String {
    counted(n as u64, "Pfad", "Pfade")
}
pub fn file_count(n: u64) -> String {
    counted(n, "Datei", "Dateien")
}
pub fn current_count(n: usize) -> String {
    counted(n as u64, "aktuelle Datei", "aktuelle Dateien")
}
pub fn change_count(n: usize) -> String {
    counted(n as u64, "Änderung", "Änderungen")
}
pub fn issue_count(n: usize) -> String {
    counted(n as u64, "Hinweis", "Hinweise")
}

macro_rules! template {
    (REFRESHED) => { "Aktualisierung {:.2}" };
    (PROGRESS) => { "{}    {}    {} Ordner    {} s    {}    {}" };
    (MATCH_COUNT) => { "{} Treffer    {}{}" };
    (TOTALS) => { "{}    {}    {} Ordner" };
    (TIME_SUMMARY) => { "{}    {}    {} s" };
    (WRITING) => { "Speichern …   Esc zum Abbrechen     ·     {}" };
    (PREVIOUS) => { "{}\n{}\nFrüher   {}" };
    (SIZE_SUFFIX) => { "  ·  {} Größe" };
    (SCAN_DETAILS) => { "{}\n{} bis {} UTC  ·  {}\nStandardscan · Verzeichnis- und Handle-Metadaten, keine Inhalte\n{}\n\n{} Dateipfade   ·   {} Identitäten   ·   {} Ordner\nUnbekannte Identitäten    {}\nGröße    {}\nBelegt    {}  (davon ADS {})\nEindeutig belegt    {}\n" };
    (VOLUME) => { "\nVolume {}   {}   {}\nKapazität    {}    Belegt    {}\nFrei    {}    Für das Konto    {}\n" };
    (VOLUME_DIFF) => { "Volume minus erfasst (eindeutig)    {}{}\nMögliche Ursachen sind Metadaten, Schattenkopien, Zugriffslücken oder Änderungen." };
    (ENTRY_INFO) => { "{}\n{}   ·   Attribute 0x{:04X}\n\nGröße    {}\nBelegt    {}\nEindeutig belegt    {}\nDavon benannte Datenströme (Belegt)    {}\nEigene benannte Datenströme    {}\nGeändert    {} UTC" };
    (LINK_INFO) => { "\nAnzahl der Namen    {}\nIdentität    {}" };
    (CHARGED_TO) => { "\nZugeordnet an   {}" };
    (ESTIMATE) => { "{} · {} darin bereits enthalten\n\nErfasste Belegung    {}\n− Mehrfach belegte Pfade    {}\n− Verbleibende Hardlinks    {}\n− Unsichere Beiträge    {}\n\nSchätzungsweise freigebbar    {}\n\n{} ohne bekannte Belegung. {}\n\nJede Identität zählt höchstens einmal. Gemeinsame Blöcke, weitere Referenzen oder offene Handles können die tatsächliche Freigabe beeinflussen. Es wird nichts gelöscht." };
    (MEMBERS_CAPTION) => { "Dateien  /  {}" };
    (SEARCH_CAPTION) => { "Suche in {}    ·    {} Treffer    ·    {}{}" };
    (PROBLEMS_CAPTION) => { "Hinweise für {}    ·    Doppelklick zeigt die Auswirkung" };
    (TODAY_CAPTION) => { "Alle aktuellen Dateien    ·    auch bei unveränderter Größe    ·    {} Treffer" };
    (CHANGE_CAPTION) => { "{}   →   {}   UTC     ·     Aktuell minus vorher    ·    {}" };
    (FOLLOW_CAPTION) => { "Größter Zweig   ·   {}" };
    (LENS_LABEL) => { "Pfadlupe · {} · {} am Scan · F6 und Pfeiltasten" };
    (SCAN_SHARE) => { "{} · {} des Scans" };
    (SEGMENT_TIP) => { "{} · {}{} · {} von „{}“ · {} des Scans" };
    (DIALOG_ERROR) => { "Dateiauswahl fehlgeschlagen ({})" };
    (EXT_REQUIRED) => { "Bitte einen Namen mit der Endung .{} angeben." };
    (SAVED) => { "Bestand gespeichert\n{}" };
    (EXPORTED) => { "Bericht gespeichert\n{}" };
}
pub(super) use template;
