# Tiefgang · Arbeitsstand

## 26.12.2026 · Aufbau
Leeres Projekt, keine lokalen Zusatzanweisungen. Git initialisiert. Windows 11 Enterprise Evaluation Build 26300, Hyper-V, 16 logische Prozessoren, 48 GiB RAM, 151 GiB frei auf C:. Git 2.56.1, Rust 1.100.1 MSVC x64 mit Clippy und Rustfmt, VS 18 Build Tools und SDK 10.0.26100.0 sind vorhanden. Toolchain über rust-toolchain.toml festgelegt.

Aufteilung: Zugriffsmodul fs, unabhängige Referenz und archive parallel. Hauptentwicklung koordiniert Modell, Scansteuerung, Abfragen, Darstellung und Abnahme. Keine externen Veröffentlichungen. Messungen mit lokalen, eigens erzeugten Daten unter qa.

Nächster Schritt: Messregeln und unabhängige Proben, zwei kompakte Entwürfe. Offen sind Integration, komplette Windows-Bedienung, Optimierung und alle Freigabeschritte. Noch keine Freigabe.
## Modell und Vorentwurf
Messmodell in docs/Messmodell.md, zwei Vorentwürfe mit tools/Entwurf.ps1 erzeugt. Variante A (10 vollständige Zeilen, 810 px Pfadlupe, lange Namen lesbar) gewählt. Rust-Index mit 104 Byte pro Knoten zuzüglich UTF-16-Namen, nur zwei Fremdpakete. Vier Release-Tests in tests/measure.rs bestanden, inklusive Summenüberlauf, Linkbesitz und 4.000 Ebenen. Reale Referenzdaten unter qa/ref/Daten, separater Großbestand im Aufbau. Befehle in pwsh nach Ergänzung von $HOME\.cargo\bin am PATH. cargo test --offline --release --test measure.

Als Nächstes Scansteuerung mit Live-Vorschau, native Tabelle und Tastaturablauf. Status bleibt vorläufig.
## Nativer Durchstich und Standardscan · lokaler Stand

Der Build mit cargo build --offline --release --bin tiefgang läuft unter Windows mit dem asInvoker-Manifest. tools/Desktop.ps1 hat eine echte Instanz über Pfadfeld und Schaltfläche gestartet. 01-Mengen zeigte 2 Ordner, Größte Dateien 101 Zeilen, zurück 2, Enter 100. Laufender Millionenscan zeigte Zeilen, Pause und Abbruch lieferten ein Teilergebnis, neuer Scan 05-Pfadlupe zeigte 17 Dateien und 16 Ordner. Eigene Aufnahmen unter qa/ui. Beobachtet: Standarddarstellung kürzt den Speicherort am Ende, die erste Ansicht hat viel Leerraum. Gestaltung, weitere Ansichten und Fokusarbeit folgen. Native UIA-Prüfung mit eigenem Client folgt, da PowerShell Core zunächst nur Pane meldete.

8 echte Integrationstests eingenommen einschließlich wiederholter Auswahlprüfungen, 9 fs-Unit-Tests und 13 Archivtests laut unabhängigen Teilprüfungen grün. Laufender Benchmarkstand (nicht das finale Paket) mit 1.001.020 echten Einträgen in 7,960 / 8,392 / 8,931 s, Median 119.281 Einträge/s. 4 parallele lokale Verzeichnisse besser als 1/2/8/16. Median 136,56 MiB zusätzlicher privater Speicher. Die unabhängige Referenz meldet identische Summen, Median 28.104 Einträge/s. USN-Auflistung war nicht verfügbar. Filter, Lupe, Treemap, Offline- und Exportdialoge, Tastatur, Design, DPI, große UI-Prüfung und Auslieferung bleiben offen.
