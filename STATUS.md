# Tiefgang · Arbeitsstand

## 26.12.2026 · Aufbau
Leeres Projekt, keine lokalen Zusatzanweisungen. Git initialisiert. Windows 11 Enterprise Evaluation Build 26300, Hyper-V, 16 logische Prozessoren, 48 GiB RAM, 151 GiB frei auf C:. Git 2.56.1, Rust 1.100.1 MSVC x64 mit Clippy und Rustfmt, VS 18 Build Tools und SDK 10.0.26100.0 sind vorhanden. Toolchain über rust-toolchain.toml festgelegt.

Aufteilung: Zugriffsmodul fs, unabhängige Referenz und archive parallel. Hauptentwicklung koordiniert Modell, Scansteuerung, Abfragen, Darstellung und Abnahme. Keine externen Veröffentlichungen. Messungen mit lokalen, eigens erzeugten Daten unter qa.

Nächster Schritt: Messregeln und unabhängige Proben, zwei kompakte Entwürfe. Offen sind Integration, komplette Windows-Bedienung, Optimierung und alle Freigabeschritte. Noch keine Freigabe.
## Modell und Vorentwurf
Messmodell in docs/Messmodell.md, zwei Vorentwürfe mit tools/Entwurf.ps1 erzeugt. Variante A (10 vollständige Zeilen, 810 px Pfadlupe, lange Namen lesbar) gewählt. Rust-Index mit 104 Byte pro Knoten zuzüglich UTF-16-Namen, nur zwei Fremdpakete. Vier Release-Tests in tests/measure.rs bestanden, inklusive Summenüberlauf, Linkbesitz und 4.000 Ebenen. Reale Referenzdaten unter qa/ref/Daten, separater Großbestand im Aufbau. Befehle in pwsh nach Ergänzung von $HOME\.cargo\bin am PATH. cargo test --offline --release --test measure.

Als Nächstes Scansteuerung mit Live-Vorschau, native Tabelle und Tastaturablauf. Status bleibt vorläufig.
