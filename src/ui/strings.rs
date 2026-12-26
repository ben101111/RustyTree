//! Stable window command IDs and the bilingual UI catalog.
use rustytree::i18n::text;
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
pub const LANGUAGE: usize = 57;
pub const MAX_CONTROL: usize = 64;

pub fn buttons() -> [(usize, &'static str); 33] {
    [
        (BACK, text("Back", "Zurück")),
        (FORWARD, text("Forward", "Vorwärts")),
        (UP, text("Up one level", "Eine Ebene höher")),
        (CRUMB, text("Path", "Pfad")),
        (REFRESH, text("Refresh", "Aktualisieren")),
        (BROWSE, text("Folder …", "Ordner …")),
        (GO, text("Scan", "Analysieren")),
        (FIND, text("Search", "Suchen")),
        (METRIC, word::logical()),
        (MENU, text("Menu", "Menü")),
        (TREE, word::folders()),
        (LARGEST, word::largest()),
        (TYPES, word::types()),
        (AGE, word::age()),
        (MAP, word::map()),
        (TAB_EXTRA, text("More views", "Weitere Ansichten")),
        (FOLLOW, word::follow()),
        (EXPLORE, text("Show in Explorer", "Im Explorer markieren")),
        (SEARCH, text("Search", "Suchen")),
        (RESET, text("Reset", "Zurücksetzen")),
        (FILTER_HELP, text("Search help", "Suchhilfe")),
        (LENS, text("Path lens", "Pfadlupe")),
        (MAP_AREA, word::map()),
        (LENS_MODE, word::lens_mode()),
        (PAUSE, word::pause()),
        (STOP, text("Cancel", "Abbrechen")),
        (LOAD, word::load()),
        (ISSUES, text("Issues", "Hinweise")),
        (STATUS, text("Ready", "Bereit")),
        (UPDATES, word::growth()),
        (TODAY, word::today()),
        (CAPTION, text("Scope", "Bereich")),
        (LANGUAGE, text("English", "Deutsch")),
    ]
}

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
        LANGUAGE => "\u{e774}",
        _ => "",
    }
}

pub mod word {
    use rustytree::i18n::text;
    pub use rustytree::i18n::{allocated, logical, unique};

    macro_rules! labels {
        ($($name:ident, $en:expr, $de:expr;)*) => {
            $(pub fn $name() -> &'static str {
                text($en, $de)
            })*
        };
    }

    labels! {
        help_text, "Ctrl+O   Choose a folder\nCtrl+L   Enter a path\nCtrl+F   Search or filter\nAlt+Left / Right   Back / Forward\nAlt+Up   Parent folder\nF5   Rescan\nShift+F5   Refresh a branch\nCtrl+C   Copy path\nCtrl+E   Show in Explorer\nAlt+Enter   Properties\nF6   Path lens · use arrows to move and Enter to open\nDelete has no action. Scans are read-only.\n\nAn asterisk marks incomplete totals. A dash means the value or share is unknown. All times are UTC.", "Strg+O   Ordner wählen\nStrg+L   Pfad eingeben\nStrg+F   Suchen oder filtern\nAlt+Links / Rechts   Zurück / Vorwärts\nAlt+Oben   Elternordner\nF5   Scan neu starten\nUmschalt+F5   Zweig aktualisieren\nStrg+C   Pfad kopieren\nStrg+E   Im Explorer markieren\nAlt+Enter   Eigenschaften\nF6   Pfadlupe · Pfeiltasten wechseln, Enter öffnet\nEntf hat keine Funktion. Die Analyse ist rein lesend.\n\nEin Stern kennzeichnet unvollständige Summen. Ein Strich steht für einen unbekannten Wert oder einen nicht definierten Anteil. Alle Zeitangaben sind UTC.";
        filter_text, "Type part of a name. Use * for any number of characters and ? for one. All conditions must match. Put terms with spaces in quotes.\n\nExample\n*.log path:Archive min:10MiB max:2GiB from:2026-01-01 to:2026-12-31\n\nMore examples\next:jpg,png   ·   ext:none   ·   path:\"New Projects\"\nSize limits use the active metric. Dates use last modification time in UTC and include both days. In Issues, type part of a path or a reason.", "Wörter suchen im Namen. * ersetzt beliebig viele Zeichen, ? genau eines. Mehrere Bedingungen gelten zusammen. Mit Anführungszeichen sind Leerzeichen möglich.\n\nBeispiel\n*.log pfad:Archiv min:10MiB max:2GiB von:2026-01-01 bis:2026-12-31\n\nWeitere Beispiele\ntyp:jpg,png   ·   typ:ohne   ·   pfad:\"Neue Projekte\"\nDie Grenzen beziehen sich auf die aktive Größe und den letzten Änderungszeitpunkt (UTC, beide Tage eingeschlossen). Bei Hinweisen genügt ein Suchwort für Pfad oder Ursache.";
        map_short, "Area by size  ·  Enter opens  ·  Alt+Up zooms out", "Fläche nach Größe  ·  Enter öffnet  ·  Alt+Oben zurück";
        issue_hint, "Filter issues by path or reason …", "Hinweise nach Pfad oder Ursache filtern …";
        no_larger_folder, "No subfolder is larger than the files stored here. Choose Largest files to see individual sizes.", "Kein Unterordner ist größer als die direkt enthaltenen Dateien. Mit „Größte Dateien“ sehen Sie die einzelnen Verursacher.";
        path_hint, "Folder or drive to scan", "Scanordner oder Laufwerk";
        filter_hint, "Name, *.log, ext:pdf, min:1MiB, from:2026-01-01 …", "Name, *.log, typ:pdf, min:1MiB, von:2026-01-01 …";
        results, "Results", "Ergebnisse";
        pause, "Pause", "Pause";
        projecting, "Preparing view …", "Ansicht wird berechnet …";
        home_prompt, "Enter   Scan      ·      Ctrl+O   Choose folder      ·      Drop a folder here", "Enter   Analysieren      ·      Strg+O   Ordner wählen      ·      Ordner hier ablegen";
        cancel_request, "Cancellation requested", "Abbruch angefordert";
        paused, "Paused", "Pausiert";
        merging, "Updating branch", "Teilbaum wird eingebunden";
        finalizing, "Calculating totals", "Auswertung";
        scanning, "Scanning …", "Analysiere …";
        recheck_root, "Checking the entire scan …", "Prüfe gesamten Scanbereich …";
        cancelled, "Partial result · Cancelled", "Teilergebnis · Abbruch";
        file_incomplete, "Snapshot · incomplete", "Bestand · unvollständig";
        offline, "Snapshot · offline", "Bestand · offline";
        offline_short, "Offline", "Offline";
        incomplete, "Incomplete *", "Unvollständig *";
        complete, "Complete", "Fertig";
        evaluating, "Calculating totals …", "Auswertung …";
        cancel_write, "Cancelling save …", "Speichern wird abgebrochen …";
        unknown, "unknown", "unbekannt";
        resume, "Resume", "Fortsetzen";
        folders, "Folders", "Ordner";
        folder, "Folder", "Ordner";
        largest, "Largest files", "Größte Dateien";
        types, "File types", "Dateitypen";
        age, "Age", "Alter";
        map, "Treemap", "Speicherkarte";
        follow, "Follow largest branch", "Größtem Zweig folgen";
        today_short, "Current", "Heute";
        growth_short, "Growth", "Wachstum";
        find_drives, "Finding drives …", "Laufwerke werden ermittelt …";
        read_metadata, "Reading metadata …", "Metadaten werden gelesen …";
        no_results, "No matches · Check the search terms", "Keine Treffer · Suchbedingungen prüfen";
        no_issues, "No matching issues", "Keine passenden Hinweise";
        unchanged, "No changes for this metric", "Keine Änderungen in dieser Größenansicht";
        partial_folder, "Some contents are missing · See Issues", "Inhalt nicht vollständig erfasst · Hinweise öffnen";
        empty_view, "No entries in this view", "Keine Einträge in dieser Ansicht";
        drive, "Drive", "Laufwerk";
        extension, "Extension", "Erweiterung";
        last_change, "Last modified", "Letzte Änderung";
        name, "Name", "Name";
        live_size, "Size so far", "Größe bisher";
        live_share, "Share so far", "Bisher erfasst";
        file_share, "Share of files", "Anteil an Dateien";
        in_folder, "In folder", "Im Ordner";
        files, "Files", "Dateien";
        modified, "Modified (UTC)", "Geändert (UTC)";
        full_path, "Full path", "Vollständiger Pfad";
        location, "Location", "Speicherort";
        unique_short, "Unique", "Eindeutig";
        ads, "ADS", "ADS";
        file_type, "File type", "Dateityp";
        attributes, "Attributes", "Attribute";
        file_system, "File system", "Dateisystem";
        capacity, "Capacity", "Kapazität";
        free, "Free", "Frei";
        used, "Used", "Belegung";
        issue, "Reason and impact", "Ursache und Auswirkung";
        delta, "Difference", "Differenz";
        previous_value, "Previous", "Vorher";
        change, "Change", "Änderung";
        reading, "Checking …", "Prüfe …";
        on_demand, "On demand", "Auf Anfrage";
        not_ready, "Not ready", "Nicht bereit";
        local_disk, "Local disk", "Lokaler Datenträger";
        link_suffix, "  ·  Hard link", "  ·  Hardlink";
        entry_details, "Entry details", "Eintragsdetails";
        in_tree, "Show in tree", "Im Baum zeigen";
        open_explorer, "Show in Explorer\tCtrl+E", "Im Explorer markieren\tStrg+E";
        properties, "Properties\tAlt+Enter", "Eigenschaften\tAlt+Enter";
        copy_path, "Copy path\tCtrl+C", "Pfad kopieren\tStrg+C";
        aliases, "Other names for this file", "Weitere Namen dieser Datei";
        review, "Review selection\tCtrl+P", "Auswahl prüfen\tStrg+P";
        recheck, "Refresh branch\tShift+F5", "Erneut einlesen\tUmschalt+F5";
        export, "Export …", "Exportieren …";
        columns, "Columns …", "Spalten …";
        details, "Scan details", "Scandetails";
        pick_folder, "Choose folder …\tCtrl+O", "Ordner wählen …\tStrg+O";
        edit_path, "Enter path\tCtrl+L", "Pfad eingeben\tStrg+L";
        drives, "Drives", "Laufwerke";
        load, "Open snapshot …", "Bestand öffnen …";
        save, "Save snapshot …\tCtrl+S", "Bestand speichern …\tStrg+S";
        compare, "Compare with earlier snapshot …", "Mit früherem Bestand vergleichen …";
        choose_view, "Choose view …", "Ansicht wählen …";
        search, "Search and filter\tCtrl+F", "Suchen und filtern\tStrg+F";
        issues, "Issues and access gaps", "Hinweise und Zugriffslücken";
        reload_folder, "Refresh current folder", "Aktuellen Ordner neu einlesen";
        growth, "Largest growth", "Größtes Wachstum";
        today, "Largest now", "Heute am größten";
        lens_mode, "Toggle path lens", "Pfadlupe umschalten";
        iec, "IEC units", "IEC-Einheiten";
        exact, "Exact bytes", "Exakte Bytes";
        style, "Appearance …", "Darstellung …";
        help, "Shortcuts and measurements", "Bedienung und Messwerte";
        restore_columns, "Reset columns and widths", "Standardbreiten und -spalten";
        system_theme, "System theme", "Systemdesign";
        light, "Light", "Hell";
        dark, "Dark", "Dunkel";
        high_contrast, "High contrast · system colors", "Hoher Kontrast · Systemfarben";
        system_dpi, "System scaling", "Systemskalierung";
        reset, "Reset view", "Ansicht zurücksetzen";
        older, "More parent folders …", "Weiter nach oben …";
        change_path, "Edit path\tCtrl+L", "Pfad bearbeiten\tStrg+L";
        overflow, "unknown (total out of range)", "unbekannt (Summenüberlauf)";
        admin, "elevated privileges", "erhöhte Rechte";
        user, "standard permissions", "Benutzerrechte";
        stopped_scan, "Cancelled · Partial result", "Abgebrochen · Teilergebnis";
        incomplete_scan, "* Incomplete · Check issues and access gaps", "* Unvollständig · Hinweise und Zugriffslücken prüfen";
        finished_scan, "Complete · Files may have changed during the scan", "Abgeschlossen · Kein atomarer Zeitpunkt";
        not_volume, "Folder scan · No comparison to total volume usage.", "Teilbaum · keine Differenz zur gesamten Volumebelegung.";
        unclear_diff, "Unknown totals prevent calculation of the difference.", "Differenz wegen unklarer Summen nicht berechenbar.";
        no_volume, "\nReliable volume statistics are unavailable. Capacity, free space and difference are unknown.", "\nKeine verlässlichen Volumewerte verfügbar. Kapazität, freier Platz und Differenz sind unbekannt.";
        limits, "\n\nAllocation is reported by the file system. Resident data, deduplication and shared blocks can affect the space actually freed. Each hard-linked file counts once at its first path in native UTF-16 order.", "\n\nZuordnungen laut Dateisystem. Residente Daten, Deduplizierung und gemeinsame Blöcke können von physisch frei werdenden Bytes abweichen. Hardlinks werden pro Identität dem ersten nativen UTF-16-Pfad zugerechnet.";
        link_impact, "Link or placeholder. The target contents were not scanned.", "Verweis oder Platzhalter. Zielinhalte wurden nicht untersucht.";
        dir_impact, "Totals for this folder and its parents may be incomplete.", "Der Ordner und seine übergeordneten Summen können unvollständig sein.";
        file_impact, "Size or allocation may be incomplete. The amount of space that could be freed is uncertain.", "Größe oder Belegung können unvollständig sein. Keine gesicherte Freigabe berechnen.";
        offline_retry, "Offline snapshot. Scan the source again to retry.", "Offline-Bestand. Ein neuer Scan der Quelle ist erforderlich.";
        retry, "Press Shift+F5 to rescan the affected folder.", "Mit Umschalt+F5 den betroffenen Ordner erneut einlesen.";
        file, "File", "Datei";
        partial_values, "\n\n* Incomplete values. Check Issues.", "\n\n* Werte sind unvollständig. Hinweise prüfen.";
        select_first, "Select files or folders first.", "Zuerst Dateien oder Ordner markieren.";
        estimating, "Checking selection …", "Auswahl wird geprüft …";
        estimate_overflow, "Total out of range · Cannot estimate reclaimable space", "Summenüberlauf · Freigabe nicht berechenbar";
        incomplete_data, "Measurement incomplete.", "Messung unvollständig.";
        estimate_only, "Actual savings may vary.", "Keine garantierte Ersparnis.";
        back_tip, "Back · Alt+Left", "Zurück · Alt+Links";
        next_tip, "Forward · Alt+Right", "Vorwärts · Alt+Rechts";
        up_tip, "Up one level · Alt+Up", "Eine Ebene höher · Alt+Oben";
        refresh_tip, "Refresh · F5", "Aktualisieren · F5";
        find_tip, "Search · Ctrl+F", "Suchen · Strg+F";
        menu_tip, "Menu · F10", "Menü · F10";
        lens_tip, "Path lens · compact, hidden or full", "Pfadlupe · kompakt, ausgeblendet oder vollständig";
        info_tip, "More information", "Weitere Informationen";
        age_caption, "Last modified (UTC) · Age at end of scan", "Letzte Änderung (UTC) · Alter bei Scanende";
        type_caption, "Files by extension · Share of all file bytes", "Dateien nach Erweiterung · Anteile an der Dateisumme";
        direct_caption, "Files directly in this folder", "Direkt enthaltene Dateien";
        more_caption, "More · grouped small entries", "Weitere · zusammengefasste Einträge";
        links_caption, "Known names for the same file", "Bekannte Namen derselben Datei";
        map_caption, "Area by active metric    ·    Click to select    ·    Click again or press Enter to open    ·    Alt+Up to zoom out", "Fläche nach aktiver Größe    ·    Klick markiert    ·    Erneut klicken oder Enter öffnet    ·    Alt+Oben zoomt heraus";
        unclear, "Unknown or incomplete", "Unbekannt oder unvollständig";
        empty_folder, "Empty folder", "Leerer Ordner";
        zero_folder, "Zero size for this metric", "Keine Belegung in dieser Metrik";
        empty_map, "No areas to display", "Keine darstellbaren Flächen";
        root, "Scan path", "Scanpfad";
        parents, "Show parent folders", "Übergeordnete Ordner anzeigen";
        path_tip, "Enter path · Ctrl+L", "Pfad eingeben · Strg+L";
        snapshot, concat!(env!("PRODUCT"), " snapshot"), concat!(env!("PRODUCT"), "-Bestand");
        csv, "CSV table", "CSV-Tabelle";
        json, "JSON data", "JSON-Daten";
        long_filename, "File name too long", "Dateiname zu lang";
        low_memory, "Not enough memory", "Zu wenig Speicher";
        clip_busy, "Clipboard is busy", "Zwischenablage ist belegt";
        shell_error, "Windows could not show this path. It may be too long or no longer exist.", "Windows konnte den Pfad nicht anzeigen. Er ist möglicherweise zu lang oder nicht mehr vorhanden.";
        no_live_paths, "Offline snapshot · Saved paths are unavailable.", "Offline-Bestand · Kein Zugriff auf gespeicherte Pfade.";
        prepare_copy, "Preparing paths …", "Pfade werden vorbereitet …";
        copy_stopped, "Copy cancelled", "Kopieren abgebrochen";
        no_previous, "No earlier snapshot", "Kein älterer Bestand";
        no_path, "Missing path", "Pfad fehlt";
        copy_limit, "The paths exceed 16 MiB of text. Export the selection as a report instead.", "Mehr als 16 MiB Pfadtext. Bitte die Auswahl als Bericht exportieren.";
        write_active, "A save is in progress. Press Esc to cancel it.", "Es wird bereits gespeichert. Esc bricht den Schreibvorgang ab.";
        save_title, "Save snapshot to a new file", "Bestand in neuer Datei speichern";
        compare_title, "Choose an earlier snapshot to compare", "Früheren Bestand zum Vergleich wählen";
        open_title, "Open snapshot", "Bestand öffnen";
        comparing, "Comparing snapshots …", "Bestände werden verglichen …";
        current_view, "Current view", "Aktuelle Ansicht";
        selection, "Selection only", "Nur Auswahl";
        everything, "Entire scan", "Gesamter Scan";
        csv_clear, "CSV · with paths", "CSV · mit Pfaden";
        json_clear, "JSON · with paths", "JSON · mit Pfaden";
        csv_anon, "CSV · anonymized", "CSV · anonymisiert";
        json_anon, "JSON · anonymized", "JSON · anonymisiert";
        export_title, "Export report to a new file", "Bericht in neue Datei exportieren";
        no_compare, "No comparison loaded", "Kein Vergleich geladen";
        folder_title, "Choose a folder to scan", "Ordner für die Analyse wählen";
        language, "Language / Sprache …", "Sprache / Language …";
        language_tip, "Language / Sprache", "Sprache / Language";
        session_only, "Windows could not save the language preference. The change applies to this session.", "Windows konnte die Sprachwahl nicht speichern. Sie gilt für diese Sitzung.";
    }
}

fn counted(n: u64, one: &str, many: &str) -> String {
    format!(
        "{} {}",
        rustytree::format::number(n),
        if n == 1 { one } else { many }
    )
}

pub fn marks(n: usize) -> String {
    counted(
        n as u64,
        text("selected item", "Markierung"),
        text("selected items", "Markierungen"),
    )
}
pub fn paths(n: u32) -> String {
    counted(n as u64, text("path", "Pfad"), text("paths", "Pfade"))
}
pub fn file_count(n: u64) -> String {
    counted(n, text("file", "Datei"), text("files", "Dateien"))
}
pub fn folder_count(n: u64) -> String {
    counted(n, text("folder", "Ordner"), text("folders", "Ordner"))
}
pub fn match_count(n: usize) -> String {
    counted(
        n as u64,
        text("match", "Treffer"),
        text("matches", "Treffer"),
    )
}
pub fn current_count(n: usize) -> String {
    counted(
        n as u64,
        text("current file", "aktuelle Datei"),
        text("current files", "aktuelle Dateien"),
    )
}
pub fn change_count(n: usize) -> String {
    counted(
        n as u64,
        text("change", "Änderung"),
        text("changes", "Änderungen"),
    )
}
pub fn issue_count(n: usize) -> String {
    counted(
        n as u64,
        text("issue", "Hinweis"),
        text("issues", "Hinweise"),
    )
}

// Both format strings must compile with the same arguments. No runtime
// substitution engine and no interpretation of path text as a template.
macro_rules! pattern {
    (en, REFRESHED) => { "Refresh {:.2}" };
    (de, REFRESHED) => { "Aktualisierung {:.2}" };
    (en, PROGRESS) => { "{}    {}    {}    {} s    {}    {}" };
    (de, PROGRESS) => { "{}    {}    {}    {} s    {}    {}" };
    (en, MATCH_COUNT) => { "{}    {}{}" };
    (de, MATCH_COUNT) => { "{}    {}{}" };
    (en, TOTALS) => { "{}    {}    {}" };
    (de, TOTALS) => { "{}    {}    {}" };
    (en, TIME_SUMMARY) => { "{}    {}    {} s" };
    (de, TIME_SUMMARY) => { "{}    {}    {} s" };
    (en, WRITING) => { "Saving …   Esc to cancel     ·     {}" };
    (de, WRITING) => { "Speichern …   Esc zum Abbrechen     ·     {}" };
    (en, PREVIOUS) => { "{}\n{}\nPrevious   {}" };
    (de, PREVIOUS) => { "{}\n{}\nFrüher   {}" };
    (en, SIZE_SUFFIX) => { "  ·  {} logical size" };
    (de, SIZE_SUFFIX) => { "  ·  {} Größe" };
    (en, SCAN_DETAILS) => { "{}\n{} to {} UTC  ·  {}\nStandard scan · Directory and handle metadata only\n{}\n\n{} file paths   ·   {} identities   ·   {} folders\nUnknown identities    {}\nSize    {}\nAllocated    {}  (includes {} ADS)\nUnique size    {}\n" };
    (de, SCAN_DETAILS) => { "{}\n{} bis {} UTC  ·  {}\nStandardscan · Verzeichnis- und Handle-Metadaten, keine Inhalte\n{}\n\n{} Dateipfade   ·   {} Identitäten   ·   {} Ordner\nUnbekannte Identitäten    {}\nGröße    {}\nBelegt    {}  (davon ADS {})\nEindeutig belegt    {}\n" };
    (en, VOLUME) => { "\nVolume {}   {}   {}\nCapacity    {}    Used    {}\nFree    {}    Available to this account    {}\n" };
    (de, VOLUME) => { "\nVolume {}   {}   {}\nKapazität    {}    Belegt    {}\nFrei    {}    Für das Konto    {}\n" };
    (en, VOLUME_DIFF) => { "Volume usage minus unique size    {}{}\nPossible causes include metadata, shadow copies, access gaps or changes during the scan." };
    (de, VOLUME_DIFF) => { "Volume minus erfasst (eindeutig)    {}{}\nMögliche Ursachen sind Metadaten, Schattenkopien, Zugriffslücken oder Änderungen." };
    (en, ENTRY_INFO) => { "{}\n{}   ·   Attributes 0x{:04X}\n\nSize    {}\nAllocated    {}\nUnique size    {}\nAllocated to alternate streams    {}\nOwn alternate streams    {}\nModified    {} UTC" };
    (de, ENTRY_INFO) => { "{}\n{}   ·   Attribute 0x{:04X}\n\nGröße    {}\nBelegt    {}\nEindeutig belegt    {}\nDavon benannte Datenströme (Belegt)    {}\nEigene benannte Datenströme    {}\nGeändert    {} UTC" };
    (en, LINK_INFO) => { "\nNumber of names    {}\nIdentity    {}" };
    (de, LINK_INFO) => { "\nAnzahl der Namen    {}\nIdentität    {}" };
    (en, CHARGED_TO) => { "\nCounted at   {}" };
    (de, CHARGED_TO) => { "\nZugeordnet an   {}" };
    (en, ESTIMATE) => { "{} · {} already included\n\nMeasured allocation    {}\n− Duplicate paths    {}\n− Remaining hard links    {}\n− Uncertain amounts    {}\n\nEstimated reclaimable space    {}\n\n{} with unknown allocation. {}\n\nEach identity counts at most once. Shared blocks, additional references or open handles can affect the actual space freed. No files will be deleted." };
    (de, ESTIMATE) => { "{} · {} darin bereits enthalten\n\nErfasste Belegung    {}\n− Mehrfach belegte Pfade    {}\n− Verbleibende Hardlinks    {}\n− Unsichere Beiträge    {}\n\nSchätzungsweise freigebbar    {}\n\n{} ohne bekannte Belegung. {}\n\nJede Identität zählt höchstens einmal. Gemeinsame Blöcke, weitere Referenzen oder offene Handles können die tatsächliche Freigabe beeinflussen. Es wird nichts gelöscht." };
    (en, MEMBERS_CAPTION) => { "Files  /  {}" };
    (de, MEMBERS_CAPTION) => { "Dateien  /  {}" };
    (en, SEARCH_CAPTION) => { "Search in {}    ·    {}    ·    {}{}" };
    (de, SEARCH_CAPTION) => { "Suche in {}    ·    {}    ·    {}{}" };
    (en, PROBLEMS_CAPTION) => { "Issues for {}    ·    Double-click to see the impact" };
    (de, PROBLEMS_CAPTION) => { "Hinweise für {}    ·    Doppelklick zeigt die Auswirkung" };
    (en, TODAY_CAPTION) => { "All current files    ·    Includes unchanged sizes    ·    {}" };
    (de, TODAY_CAPTION) => { "Alle aktuellen Dateien    ·    auch bei unveränderter Größe    ·    {}" };
    (en, CHANGE_CAPTION) => { "{}   →   {}   UTC     ·     Current minus previous    ·    {}" };
    (de, CHANGE_CAPTION) => { "{}   →   {}   UTC     ·     Aktuell minus vorher    ·    {}" };
    (en, FOLLOW_CAPTION) => { "Largest branch   ·   {}" };
    (de, FOLLOW_CAPTION) => { "Größter Zweig   ·   {}" };
    (en, LENS_LABEL) => { "Path lens · {} · {} of scan · F6 and arrow keys" };
    (de, LENS_LABEL) => { "Pfadlupe · {} · {} am Scan · F6 und Pfeiltasten" };
    (en, SCAN_SHARE) => { "{} · {} of scan" };
    (de, SCAN_SHARE) => { "{} · {} des Scans" };
    (en, SEGMENT_TIP) => { "{} · {}{} · {} of “{}” · {} of scan" };
    (de, SEGMENT_TIP) => { "{} · {}{} · {} von „{}“ · {} des Scans" };
    (en, DIALOG_ERROR) => { "File dialog failed ({})" };
    (de, DIALOG_ERROR) => { "Dateiauswahl fehlgeschlagen ({})" };
    (en, EXT_REQUIRED) => { "Enter a name ending in .{}." };
    (de, EXT_REQUIRED) => { "Bitte einen Namen mit der Endung .{} angeben." };
    (en, SAVED) => { "Snapshot saved\n{}" };
    (de, SAVED) => { "Bestand gespeichert\n{}" };
    (en, EXPORTED) => { "Report saved\n{}" };
    (de, EXPORTED) => { "Bericht gespeichert\n{}" };
}
macro_rules! phrase {
    ($key:ident, $($arg:expr),+ $(,)?) => {
        if rustytree::i18n::german() {
            format!(pattern!(de, $key), $($arg),+)
        } else {
            format!(pattern!(en, $key), $($arg),+)
        }
    };
}
pub(super) use {pattern, phrase};
