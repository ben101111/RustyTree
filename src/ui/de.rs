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
    (METRIC, "Größe"),
    (MENU, "Menü"),
    (TREE, "Ordner"),
    (LARGEST, "Größte Dateien"),
    (TYPES, "Dateitypen"),
    (AGE, "Alter"),
    (MAP, "Speicherkarte"),
    (TAB_EXTRA, "Weitere Ansichten"),
    (FOLLOW, "Größtem Zweig folgen"),
    (EXPLORE, "Im Explorer markieren"),
    (SEARCH, "Suchen"),
    (RESET, "Zurücksetzen"),
    (FILTER_HELP, "Suchhilfe"),
    (LENS, "Pfadlupe"),
    (MAP_AREA, "Speicherkarte"),
    (LENS_MODE, "Pfadlupe umschalten"),
    (PAUSE, "Pause"),
    (STOP, "Abbrechen"),
    (LOAD, "Bestand öffnen …"),
    (ISSUES, "Hinweise"),
    (STATUS, "Bereit"),
    (UPDATES, "Größtes Wachstum"),
    (TODAY, "Heute am größten"),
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
