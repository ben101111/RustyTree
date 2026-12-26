# RustyTree · Kurzanleitung

**Windows 11 x64** · Die EXE läuft direkt. Sie arbeitet mit den Rechten des gestarteten Prozesses. Das Programm benötigt keinen Dienst, keine separate Laufzeitinstallation und keinen Internetzugang.

## Sprache wählen

Beim ersten Start ist Englisch aktiv. Auf der Laufwerksseite **English → Deutsch** wählen. Während einer Analyse führt **… → Language / Sprache → Deutsch** zum selben Ziel. Zurück zu Englisch geht es über **Deutsch → English** oder **… → Sprache / Language → English**. Die Ansicht wechselt sofort. Dateinamen und Windows-Systemmeldungen behalten ihre eigene Sprache.

Bei der Auswahl von Deutsch speichert RustyTree nur den Wert `Language` unter `HKEY_CURRENT_USER\Software\RustyTree`. Die Wahl von Englisch entfernt diesen Wert. Mit `--lang=de` oder `--lang=en` vor dem optionalen Pfad gilt die Sprachwahl ausschließlich für die laufende Sitzung. [English guide](Guide.md)

## Die ersten drei Schritte

1. **Enter** untersucht das vorgewählte Systemlaufwerk. Alternativ einen Ordner ablegen, mit **Strg+O** wählen oder über **Strg+L** einen absoluten Pfad wie `C:\Projekte` oder `\\Server\Freigabe` eingeben.
2. **Größte Dateien** zeigt die Rangliste für den aktuellen Bereich. Die erste Zeile ist markiert. **Im Explorer markieren** oder **Strg+E** öffnet den Speicherort. **Enter** springt aus der Rangliste zum Treffer im Baum.
3. **Größtem Zweig folgen** erklärt dagegen, wo sich viele Dateien summieren. **Alt+Links** stellt die vorige Ansicht mit Auswahl und Scrollposition wieder her.

Die **Pfadlupe** vergrößert den ausgewählten Zweig zeilenweise. Der Balken füllt jeweils die Breite seines Ordners. Rechts steht der Anteil am gesamten Scan. Zeigen, **F6** und Pfeiltasten erklären beide Bezüge samt Bytezahl. **Weitere** bündelt kleine Segmente. **Dateien hier** öffnet die direkten Dateien. Das Symbol am rechten Rand schaltet die Lupe kompakt, aus und wieder ein.

Ein Klick markiert, ein Doppelklick oder **Enter** öffnet einen Ordner. Der Pfeil links in der Tabelle oder **Pfeil rechts** klappt nur den Zweig auf. Für eine Datei im Baum zeigt Enter Messdetails. RustyTree führt keine Datei aus und löscht nichts.

## Welche Zahl zählt?

| Anzeige | Bedeutung |
|---|---|
| Größe | Logische Länge des Hauptdatenstroms je Dateiname. |
| Belegt | Vom Dateisystem gemeldete Zuordnung einschließlich ermittelter benannter Datenströme (ADS), je Pfad. |
| Eindeutig belegt | Pro Volume und Datei-ID zählt nur der erste native Pfad. Die Zuordnung ist unabhängig von der Sortierung. Ein weiterer Name kann 0 B beitragen. |
| Im Ordner | Anteil an der Summe des unmittelbaren Elternordners. In Dateigruppen gilt die Summe der erfassten Dateien. |

Das Menü **… → Exakte Bytes** wechselt zwischen IEC-Einheiten und ganzen Bytes. Während der Erfassung stehen Auslassungspunkte bei noch offenen Zweigen. **Ein Stern** kennzeichnet unvollständige Summen. **Ein Strich** bedeutet unbekannt oder ohne definierten Bezug. Für Cloud-Platzhalter und Verweise gelten Einschränkungen. RustyTree folgt Verzeichnisverweisen beim Scan nicht und fordert keine Nutzdaten an.

**Hinweise** zeigt Pfad und Ursache. Mit einem Suchwort filtern, mit Enter die Auswirkung lesen und mit **Umschalt+F5** den betroffenen Ordner erneut untersuchen. Die Statuszeile öffnet nach dem Scan die **Scandetails**. Bei einem Volumescan stehen dort Kapazität, freier Platz und die vorzeichenbehaftete Differenz zur eindeutigen Dateisumme. Metadaten, Schattenkopien, Messlücken oder Änderungen während des Scans können dazu beitragen.

## Analysieren und weitergeben

- **Strg+F** sucht im aktuellen Bereich. Mit Enter starten. Beispiel `*.log pfad:"Alte Projekte" min:1MiB max:2GiB von:2026-01-01 bis:2026-12-31`. `typ:pdf,jpg` erfasst Erweiterungen, `typ:ohne` Dateien ohne Erweiterung. `*` und `?` sind Platzhalter. Datumsgrenzen gelten einschließlich und in UTC. **Zurücksetzen** entfernt den Filter. Auch die englischen Schlüssel `path`, `ext`, `from` und `to` funktionieren in beiden Sprachen.
- **Dateitypen** und **Alter** öffnen per Klick die zugehörigen Dateien. Ein Klick auf eine Überschrift sortiert. Spaltengrenzen lassen sich ziehen. Weitere Messwerte stehen unter **… → Spalten**. Alter verwendet die letzte Änderung zum Scanende. In der **Speicherkarte** markieren ein Klick oder die Pfeiltasten bei Kartenfokus die zugehörige Zeile. Erneut klicken oder Enter öffnet den Zweig. **Alt+Oben** führt zurück zur Elternebene. Auf kleinen Fenstern liegen weitere Ansichten unter dem Pfeil neben der Rangliste.
- **Strg+P** prüft die Mehrfachauswahl. Verschachtelte Zweige zählen einmal. Verbleibende Hardlinks und unsichere Beiträge vermindern die Schätzung. Auch bei vollständigen Daten ist die tatsächlich freigebbare Menge wegen geteilter Blöcke, Deduplizierung oder offener Handles nicht garantiert.
- **Strg+S** speichert einen beendeten Scan einschließlich erfasster Lücken als `.tfg`. Für einen Vergleich zuerst den aktuellen Stand öffnen oder scannen, dann **… → Mit früherem Bestand vergleichen** wählen. „Größtes Wachstum“ sortiert Änderungen nach Differenz. „Heute am größten“ ordnet alle aktuellen Dateien nach Größe. Elterndifferenzen enthalten die Kinder bereits. Eine unklare Änderung ist kein belegter Platzgewinn.
- **… → Exportieren** schreibt die Ansicht, Auswahl oder den Scan als CSV oder JSON in eine neue Datei. Deutsche CSV-Dateien verwenden Semikolon, englische Komma als Trennzeichen. Feldnamen folgen der gewählten Sprache. **Anonymisiert** ersetzt Quellnamen und Hinweistexte. Größen, Zeitstempel und Struktur bleiben erkennbar. Ein Bestand und ein normaler Export enthalten vertrauliche Pfade. Vor der Weitergabe prüfen. Dateien werden nicht überschrieben.

## Tastatur und Grenzen

**F10** öffnet das Menü, **Umschalt+F10** das Kontextmenü, **Strg+C** kopiert Pfade und **Alt+Enter** zeigt die Windows-Eigenschaften. **F5** startet den Scan neu. **Alt+Rechts** führt vorwärts. **Esc** fordert einen Abbruch an oder verlässt Eingabe und Suche. **Pause** hält die Erfassung an. Beim Abbruch bleibt ein gekennzeichneter Teilstand. Bei einer abgebrochenen Zweigaktualisierung bleibt der bisherige Stand bestehen. Lässt sich eine Hardlink-Gruppe außerhalb des Zweigs nicht zuverlässig abgleichen, prüft RustyTree die ganze Scanwurzel. Änderungen in anderen, unabhängigen Zweigen erfasst F5. Eine Netzquelle kann im Treiber noch ausstehen. Über **Strg+L** lässt sich bereits eine neue lokale Quelle starten.

Offline-Bestände erlauben Analyse und Export ohne Zugriff auf gespeicherte Pfade. Für Explorer, Eigenschaften und erneute Messungen ist ein Live-Scan erforderlich. Windows-Dialoge folgen der Sprache und dem Design des Systems. Darstellung und Spalten lassen sich im Menü zurücksetzen. Beim Beenden verwirft RustyTree Darstellung und Navigation. Die gewählte Sprache bleibt erhalten, sofern keine Sitzungssprache vorgegeben wurde.
