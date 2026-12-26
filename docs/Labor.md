# GUI-Labor und synthetischer Millionenindex

Das Beispielprogramm in `examples/labor.rs` erzeugt lokale Testbestände ausschließlich aus dem Messmodell. Es benutzt dieselben Routinen für Index, Pfadlupe, Abfragen und Bestandsdateien wie die Anwendung. Es gibt keine Dateizugriffe auf die simulierte Wurzel `T:\Archiv`. Die in den Beständen hinterlegten Zeiträume, Größen und Volumedaten sind synthetisch. Die gemessenen Laufzeiten folgen weiter unten.

## Reproduktion

Im Stammverzeichnis des Quellpakets mit Rust 1.100.1, x64-MSVC und Windows SDK ausführen. Die Befehle setzen den Standard-Ausgabeordner von Cargo voraus.

```powershell
cargo build --locked --release --example labor
.\target\release\examples\labor.exe demo
.\target\release\examples\labor.exe demo-en
.\target\release\examples\labor.exe million
.\target\release\examples\labor.exe messen
.\target\release\examples\labor.exe sortieren
cargo test --locked --release --example labor
```

Der Modus `alle` führt `demo`, `demo-en`, `million` und `messen` nacheinander aus. Für getrennte Messungen sollte `messen` in einem frischen Prozess laufen. Der Zusatzlauf `sortieren` prüft Pfadsuche sowie Typ- und Pfadsortierung nach jeder Abfrage unabhängig an den benachbarten Zeilen. Die Ausgabe liegt in `qa\labor`. Es werden ausschließlich neue Dateien angelegt oder vorhandene Bestände zur Kontrolle geladen. Die Prüfung bestehender Dateien führt keine automatische Ersetzung aus. Bei der Erzeugung des Millionenbestandes müssen mindestens 512 MiB verfügbar sein.

| Datei | Inhalt | Größe bei Erzeugung im getesteten TFG-v1-Format |
| --- | --- | ---: |
| `Demo.tfg` | Älterer Stand, 19.12.2026 bis 09:16:42 UTC | 2.078.909 B |
| `Demo-neu.tfg` | Neuerer Stand, 26.12.2026 bis 09:17:04 UTC | 2.078.909 B |
| `Demo-en.tfg` | Älterer Stand mit englischen Beispieldateien unter `T:\Archive` | 2.046.973 B |
| `Demo-en-new.tfg` | Neuerer englischer Stand, ebenfalls netto +210 MiB | 2.046.973 B |
| `Million.tfg` | Eine Million Dateien plus 1.020 Ordner | 108.199.646 B |

Der Generator prüft nach dem Laden das Offline-Kennzeichen. Der Zugriff auf Shell-Funktionen gehört zur Oberfläche und muss dort separat geprüft werden.

## Prüfpunkte für die Oberfläche

Beide Demostände besitzen 17.955 Dateipfade und 40 Ordner zusätzlich zur Wurzel. Die drei Größenmetriken sind im ersten Stand bewusst deckungsgleich. Sämtliche Dateien verwenden hier simulierte Zuordnungen in vollständigen 4-KiB-Einheiten.

* In `Demo.tfg` belegt Archiv genau 400 GiB, Benutzer 240 GiB und Ben 120 GiB. Damit beansprucht Ben die Hälfte der zweiten Zeile und 30 % des gesamten Bestands. Unter Ben stehen 15 Ordner, einschließlich eines leeren Eingangs.
* „Größtem Zweig folgen“ führt über Benutzer, Ben, Projekte, Nordkai und Vermessung zu Orthofotos. Dort verteilen sich 14 GiB auf 8.192 Kacheln.
* „Größte Dateien“ ab der Wurzel führt zu `Sicherungen\Büro Nord – Systemabbild Dezember.vhdx` mit 54 GiB.
* Im zweiten Stand wachsen die Prüfvermerke unter `Benutzer\Ben\Projekte\Nordkai\Freigaben` um 250 MiB. Die Präsentation im selben Ordner schrumpft um 40 MiB. Unter Import kommen zwei neue Dateien hinzu und zwei andere Namen entfallen, hier mit Nettoänderung 0 B. Der gesamte Bestand wächst von 429.496.729.600 B auf 429.716.930.560 B. Der Vergleich prüft alle drei Metriken und den Nettowert +220.200.960 B.

## Lastdaten und Sollwerte

20 Bereiche mit je 50 Monaten und 1.000 Dateien pro Monat ergeben 1.001.020 Einträge ohne Wurzel. Die 20 Namensmuster liefern unterschiedliche Erweiterungen, Dateien ohne Erweiterung, lange Namen, Umlaute, verschiedene Änderungszeiten und Zuordnungsgrößen. Je zwei benachbarte Monate teilen sich eine Datei unter verschiedenen Namen. Zusätzlich gibt es pro Monat einen Link mit einem weiteren Namen außerhalb der Auswahl. Die Zuordnungen für Kompression, Sparse-Dateien, residente Daten und alternative Datenströme sind frei gewählte Testwerte. Der echte Scanner verwendet die in [Dateisystem.md](Dateisystem.md) beschriebenen Windows-Messwerte.

| Prüfung | Soll und beobachteter Istwert |
| --- | ---: |
| Dateipfade | 1.000.000 |
| Eindeutige Dateien | 999.500 |
| Logische Länge | 7.765.472.203.339 B |
| Belegt je Pfad | 7.717.587.934.136 B |
| Eindeutig belegt | 7.717.066.123.512 B |
| Zuordnung benannter Zusatzströme | 47.812.608 B |
| Native Namenslänge in UTF-16-Codeeinheiten | Ø 18,545, maximal 82 |
| Größe der Indexstruktur je Eintrag ohne Namenspool | 104 B |

Die einfache Suche `Rechnung` trifft 50.000 Dateien und den Ordner Abrechnung. Die Prüfung berücksichtigt, dass 2.500 Treffer bereits im passenden Ordner enthalten sind. Der kombinierte Ausdruck `Rechnung typ:pdf min:512KiB` liefert 25.228 Treffer bei eindeutig belegter Größe.

## Reale Entwicklungsmessung

Gemessen am 26.12.2026 unter Windows 11 Enterprise Evaluation Build 26300 in der Microsoft-VM mit 16 logischen Prozessoren, 48 GiB RAM und virtuellem SAS-Datenträger. Ein normaler Benutzer startete den optimierten Release-Helfer fünfmal. Jeder Prozess lud die Bestandsdatei, validierte den Index und bildete anschließend die Tabellenansichten. Die Daten waren bereits erzeugt und gelesen worden. Der Dateicache wurde nicht geleert. Der erste angegebene Lauf ist der erste der Messreihe, kein belegter Kaltstart.

Zeit in Millisekunden. „Größe“ und „Name“ bezeichnen die vollständige Millionentabelle ab der Wurzel, sortiert nach eindeutig belegten Bytes bzw. nach dem nativen Dateinamen. Die Überprüfung der erzeugten Reihenfolge erfolgte jeweils nach dem Zeitmesspunkt.

| Vorgang | Lauf 1 | Lauf 2 | Lauf 3 | Lauf 4 | Lauf 5 | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Laden und Validierung des TFG-Formats | 328,336 | 341,117 | 337,188 | 343,935 | 337,634 | 337,634 |
| Baum, 20 obere Ordner | 0,024 | 0,025 | 0,027 | 0,073 | 0,026 | 0,026 |
| Größe | 392,708 | 392,641 | 404,266 | 409,945 | 408,706 | 404,266 |
| Name | 326,609 | 320,558 | 334,640 | 315,877 | 310,882 | 320,558 |
| Letzte Änderung | 292,505 | 299,245 | 304,537 | 300,320 | 294,274 | 299,245 |
| Einfache Suche | 142,407 | 141,132 | 146,039 | 143,177 | 141,988 | 142,407 |
| Kombinierter Filter | 46,810 | 47,666 | 47,491 | 47,634 | 48,586 | 47,634 |
| Dateitypen | 70,389 | 70,106 | 68,913 | 73,368 | 70,201 | 70,201 |
| Altersgruppen | 44,293 | 45,558 | 44,518 | 47,694 | 45,833 | 45,558 |

[PROCESS_MEMORY_COUNTERS_EX](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex) lieferte PrivateUsage und PeakPagefileUsage. Der Spitzenwert umfasst den gesamten Prozess bis zum Messzeitpunkt. Für die Zunahme wurden die paarweisen Differenzen zum Prozess vor dem Laden gebildet.

| Messpunkt | Private Bytes, Median in MiB |
| --- | ---: |
| Vor Laden | 0,535 |
| Direkt nach Laden | 135,672 |
| Zunahme durch Index | 135,141 |
| Mit Rangliste, eine Million Zeilen | 144,457 |
| Nach Freigabe der letzten Ansicht | 135,648 |

Der höchste Prozessspitzenwert lag bei 152,191 MiB, nach dem Laden allein bei höchstens 139,586 MiB. GetProcessHandleCount ergab bei sämtlichen Messpunkten jeweils 57 Handles.

Pro Durchgang forderte der Test für 2.000 zufällige Seiten mit je 40 Zeilen Namen und rekonstruierte vollständige Pfade an. Die einzelnen 95. Perzentile betrugen 28,6 / 28,6 / 29,8 / 30,2 / 30,1 Mikrosekunden je Seite. Diese Messung prüft die Datenbereitstellung für eine virtuelle Tabelle. Sie umfasst weder das Malen noch den Weg einer Eingabe durch das Fenster. Zeiten der Desktopanwendung und Messungen gegen reale Dateisysteme sind im Prüfbericht getrennt ausgewiesen.

