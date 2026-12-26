# Tiefgang 1.0.0 · Prüfbericht für Windows 11 x64

26. Dezember 2026 · Lokale Prüfung auf einer Microsoft-VM

**Ergebnis.** Die zehn geforderten Abnahmefälle sind bestanden. Die gemessenen Bytewerte stimmen auf den stabilen NTFS-Testbeständen mit der unabhängigen Referenz überein. Die portable Anwendung lief mit normalen Benutzerrechten aus dem entpackten Archiv. Der zweite Build aus dem Quellarchiv lieferte dieselbe EXE. Die Freigabe gilt für den hier beschriebenen Stand und Prüfumfang. Die Grenzen der Messung und die Prüfungen mit simulierten Quellen stehen in Abschnitt 7.

| Merkmal | Ergebnis |
|---|---|
| Programm | `Tiefgang-1.0.0-x64.exe` · PE32+ AMD64 · Windows-GUI · Dateiversion 1.0.0.0 |
| Dateigröße | 1.313.792 Bytes, rund 1,253 MiB |
| SHA-256 der EXE | `5019c68c8942937788a7a599ce480accd648161103ca7eca9a828108370eeadf` |
| Signatur | Nicht signiert. Es lag kein zur Verwendung freigegebenes Zertifikat vor. |
| Prüfungen | 57 Rust-Tests, 0 Fehler, 0 übersprungen. Zusätzliche Windows-, UI-Automation-, Paket- und Leistungstests. |
| Prüfmittel | [Programm und DLLs](Messwerte/Programm.json) · [Rust-Tests](Messwerte/Rusttests.txt) · [Benutzerrechte](Messwerte/Portabel.json) · [Bedienhilfen](Messwerte/UIA.txt) |

![Die Pfadlupe zeigt 400 GiB im gesamten Bestand, 240 GiB in Benutzer und 120 GiB in Ben.](Bilder/BenHell.png)

## 1. Umgebung und Messverfahren

- Windows 11 Enterprise Evaluation, Build 26300, Microsoft Virtual Machine unter Hyper-V. 16 logische Prozessoren, gemeldetes CPU-Modell Intel Core i5-14600KF, 48 GiB RAM. Virtueller SAS-Datenträger mit 256 GiB, NTFS-Systemvolume mit rund 254,84 GiB. Zu Beginn rund 151 GiB frei. Kein belastbarer Hinweis auf den physischen Medientyp des Hosts.
- Nicht erhöhter Windows-Desktop. [Rust 1.100.1](Messwerte/Rust.txt) für `x86_64-pc-windows-msvc`, Visual Studio Build Tools 18, MSVC 14.52.37025, Windows SDK 10.0.26100.0 und PowerShell 7.7.0. Optimierte Builds mit statischer C-Laufzeit, LTO, einem Codegen-Modul und Überlaufprüfungen. Kein EXE-Packer.
- Separat erzeugte NTFS-Objekte inklusive Hardlinks, Sparse- und komprimierter Dateien, benannter Ströme und Junctions. Für die Bedienprüfung zusätzlich frei erfundene Offline-Bestände. Die Aufnahmen zeigen das echte Programm mit Testdaten. Die Bilddateien beruhen auf dem sichtbaren Windows-Fensterrahmen ohne Desktopumgebung. Die Zeitwerte in den Offline-Beständen sind Teil der Testdaten.
- Für den Vergleich läuft jedes Verfahren in einem neuen Prozess. Die Reihenfolge wechselt pro Paar. Es gab keinen Eingriff in den Windows-Dateicache. Erzeugung und frühere Prüfungen können ihn bereits befüllt haben. Der erste Lauf ist deshalb nur der erste Wert der jeweiligen Reihe. Als Warmstarts zählen die sieben Folgeprozesse der Startmessung.
- Die unabhängige NTFS-Referenz zählt je Pfad direkt aus einem eigenen seriellen Verzeichnisdurchlauf. Sie ermittelt die logische Größe am Handle, bei gewöhnlichen Dateien die gemeldete Zuordnung, bei komprimierten und dünn belegten Dateien die Größe über GetCompressedFileSizeW. Sie liest benannte Ströme separat und führt eine eigene Menge aus NTFS-Volume und Dateiindex. Sie verwendet weder Produktindex noch Summen- oder Linklogik von Tiefgang. Einzelheiten und Sollmanifest stehen in `docs/Referenz.md` des Quellarchivs.

## 2. Die zehn Abnahmefälle

| Nr. | Soll | Beobachtung |
|---|---|---|
| 1 | 100 × 10 MiB vor 1 × 700 MiB im Baum, umgekehrt bei Einzeldateien | Unter „Größe“ führt Bauteile mit 1.000 MiB. Hauptentwurf.dwg führt die Rangliste mit 700 MiB an. Gesamt 1.782.579.200 B, exakt 1.700 MiB. |
| 2 | Zwei Namen, nur eine Zuordnung für 64 MiB | Logisch und belegt je Pfad insgesamt 134.217.728 B, eindeutig 67.108.864 B. Die erste native UTF-16-Pfadfolge erhält den Beitrag. Umgekehrte Erfassung, Sortieren und erneutes Einlesen ändern den Besitzer nicht. |
| 3 | Hardlink außerhalb des Scans | Bei zwei gemeldeten Namen und einem gewählten Namen ergibt die Schätzung 0 B. [Rechnung mit einem verbleibenden Link](Bilder/Linkrechnung.png). |
| 4 | Ordner und Unterordner gemeinsam markieren | Korrekte Vereinigung in beiden Reihenfolgen. 256 Auswahlmengen über 96 Identitäten, 240 interne und 20 externe Namen mit unabhängiger Sollrechnung geprüft. |
| 5 | Dünn belegte Datei | [Auswahl aus der Rangliste](Messwerte/Sparse.json) und echter Detaildialog zeigen 17.179.869.215 B logisch, 131.072 B zugeordnet und eindeutig. Unabhängige Messung stimmt überein. |
| 6 | Rückverweis und defekter Verweis | Scan beendet, 8.192 B einmal erfasst. Zwei verschiedene Hinweise auf Rückverbindung und fehlendes Ziel. Filter und gezielter erneuter Versuch funktionieren. |
| 7 | Zuvor bekannter Ordner unzugänglich | Geprüft mit exklusivem Verzeichnishandle und [tatsächlich verweigertem Auflisten](Messwerte/Lesetest.json). Die EXE kennzeichnet den Scan als unvollständig. Datei, Ordner und Wurzel erhalten „Unklar“ und keine Byte-Differenz. Nach Wiederherstellung ist die Datei wieder sichtbar. |
| 8 | Wachstum +250 MiB und Schrumpfung −40 MiB | Tatsächlich +262.144.000 B und −41.943.040 B, zusammen +220.200.960 B oder +210 MiB im gemeinsamen Ordner. [Vergleich](Bilder/VergleichHell.png) und [exportierte Auswahl](Messwerte/Aenderung.json). |
| 9 | Scan A abbrechen und B starten | In 20 Folgen lieferte B jeweils 101 Dateien und zwei Ordner. Die Oberfläche behielt keine Meldungen aus A. Bei jeder zweiten Folge begann B direkt nach der Abbruchrückmeldung. |
| 10 | Hardlink entfernen und Teilbaum erneuern | Nach der Teilaktualisierung stimmen auch die anderen Namen, Linkzahlen, Eigentümer und übergeordneten Summen mit dem vollständigen Kontrollscan überein. Entfernte und ersetzte externe Namen, neu verknüpfte oder hineingeschobene Dateien wurden gesondert geprüft. |

Die [unabhängigen Sollwerte](Messwerte/Soll.txt) umfassen acht Teilbestände. Die Kombination aus großer logischer Länge und wenig tatsächlicher Belegung ist beabsichtigt. Im Sonderbestand entfallen von 364.680 B insgesamt 36.864 B auf Zusatzströme. Davon gehören 20.480 B den Ordnern selbst. Die auf Dateien beschränkte Rangliste hat folgerichtig 344.200 B.

Auch geprüft wurden leere Ordner, Null-Byte-Dateien, ein Verzeichnis mit 4.096 Dateien, ein realer Pfad über 260 Zeichen, 4.000 synthetische Ebenen, Dateien ohne Endung, führende Leerzeichen, Umlaute, japanische Zeichen, nicht gepaarte UTF-16-Codeeinheiten, Groß-/Kleinschreibung im Index, versteckte Systemdateien, Komprimierung, residente Daten, Stromlisten mit Puffererweiterung, Änderungen während der Auflistung und der Austausch eines Verzeichnisses vor dem Abstieg. Die Überlaufprüfungen müssen Unklarheit oder einen Fehler liefern. Sie dürfen keine umgebrochene Summe anzeigen.

## 3. Windows-Bedienung und Darstellung

Bei 1366 × 768 und 150 % ergaben die beiden frühen Layoutproben zehn lesbare Zeilen und 810 px Lupenbreite für den horizontalen Aufbau. Die Seitenvariante hatte 14 Zeilen, aber nur 282 px für die Lupe und zu kurze Namen. Der horizontale Aufbau wurde umgesetzt. Die vollständige, kompakte und eingeklappte Lupe nutzen dieselbe Tabelle.

Die Fensterprüfung startete die entpackte EXE als eigenen Prozess. Sie bediente reale Windows-Steuerelemente, Dialoge und Menüs und las den Zustand zurück. Die Bildschirmfotos wurden zusätzlich visuell kontrolliert. Zu den korrigierten Befunden gehören eine abgeschnittene Laufwerksbezeichnung, zu schwache Beschriftungen in dunklen Flächen, fehlende Sortierinformationen nach dem Metrikwechsel und die Darstellung schmaler Hinweis- und Vergleichsansichten.

| Bedienweg | Beobachtung und Bildbeleg |
|---|---|
| Start und Quelle | Vorwahl des Systemlaufwerks, Pfadeingabe, realer Ordnerdialog und Ablage per WM_DROPFILES funktionieren. Die Liste zeigt Kapazität und freien Platz. Während der Erfassung bleiben die ersten bis zu 512 Wurzeleinträge in Erfassungsreihenfolge. |
| Pfadlupe | [Tastaturfokus auf Ben](Bilder/Tastatur.png) zeigt 128.849.018.880 B, 50 % von Benutzer und 30 % des Scans. Der Ordner belegt 120 von 240 GiB bei insgesamt 400 GiB. |
| Ursachen finden | [Größtem Zweig folgen](Bilder/Zweig.png) erreicht die 8.192 Orthofotos mit 14 GiB und zeigt den Weg an. Die Rangliste liefert in einer Aktion die größte Datei und ihren Speicherort. Ein weiterer Klick markiert sie im Explorer. Die Shell-Auswahl wurde am erwarteten Testpfad kontrolliert. Zurück stellt die vorherige Auswahl wieder her. |
| Suche und Gruppierung | [MP4 mit mindestens 700 MiB](Bilder/SucheHell.png) liefert im gewählten Bereich 17 Treffer mit 14,67 GiB. Im kompletten Demobestand ergeben sich [28 Typgruppen](Bilder/KleineGruppen.png) und [sieben Altersgruppen](Bilder/Alter.png) bezogen auf die letzte Änderung in UTC. Der [anonymisierte CSV-Export](Messwerte/Gruppen.csv) umfasst zusammen 17.955 Dateien. |
| Speicherkarte | [Kartenfokus „Bilder“](Bilder/Kartenfokus.png) markiert dieselbe Tabellenzeile, zeigt 17,5 % im Ordner und 5,3 % im Scan. Enter öffnet die 1.400 Dateien. Für alle drei Metriken prüft ein Geometrietest jeden Flächenanteil, die Überschneidungsfreiheit, die Gruppe „Weitere“, leere Ordner, direkte Dateien und Ordnerströme. |
| Vergleich | Die Demobestände liefern zwölf geänderte Pfade einschließlich der Eltern. [Heute am größten](Bilder/HeuteKlein.png) listet alle 17.955 aktuellen Dateien, auch die unveränderte 54-GiB-Datei an der Spitze. Die Summe einer Elternzeile enthält die Änderungen ihrer Kinder bereits. |
| Dichte und Kontrast | [1.000.000 Tabellenzeilen](Bilder/MillionDunkel.png) mit Sprung zur letzten Zeile und zurück, [schmales Kartenfenster](Bilder/FernwartungDunkel.png), [exakte Bytes bei 200 %](Bilder/KleineBytes.png) und [Kontrastansicht](Bilder/Kontrast.png). |
| Fehlersituationen | Leerer Ordner, nicht auflösbare Verweise, gefilterte Hinweise mit Ursache und Auswirkung, ungültige Bestandsdatei, Fortsetzen nach Pause und gekennzeichnete Teilstände nach Abbruch geprüft. |

Helle und dunkle Aufnahmen decken Start, laufenden Scan, Pause, Abbruch, lange Namen, leere Liste, Verweise, Suche, Treemap, Vergleich und Millionenansicht ab. Die Prüfung umfasst kleine Fenster ab 790 × 500, 1366 × 768 und 1920 × 1080. Das sind angeforderte äußere Fenstermaße. Windows kann beim Abbild des sichtbaren Rahmens einige Randpixel weglassen. Systemskalierung 125 %, zusätzlich programmseitige Layout- und Schriftstufen 100, 125, 150 und 200 %.

Die Tastaturproben umfassten Enter, Pfeile, Bild ab, Pos1, Ende, Tab, F6, F5, Esc, Kontextmenü, Strg+O, Strg+F, Alt+Links, Alt+Rechts und Alt+Oben. In der Entwicklungsprüfung waren auch Tastenkombinationen über den aktiven Desktop möglich. Als die VM später kein Vordergrundfenster meldete, gingen Tasten- und Menünachrichten gezielt an die Testinstanz. Die separat kompilierte C++-Prüfung über CUIAutomation8 erreichte Schaltfläche, Namenszellen, Pfad, Pfadlupe, Metrik und sortierte Überschrift, 4 × 4-Raster, Invoke und SelectionItem. Ein erster verwalteter PowerShell-Client hatte in dieser Sitzung nur generische Bereiche gesehen.

## 4. Leistung des gestarteten Programms

Die folgende Hauptmessung verwendet die aus dem portablen Archiv gestartete EXE. Ein MiB entspricht 1.048.576 Bytes. Private Bytes sind der private zugesicherte Speicher. Die Spitzenwerte sind absolute Höchststände des Prozesses, separat vom Zuwachs gegenüber dem Leerlauf. Arbeitssatz und kumulierte CPU-Zeiten stehen in den Rohdaten.

| Ziel auf der Test-VM | Beobachtung |
|---|---|
| EXE möglichst unter 5 MiB | 1,253 MiB |
| Warmstart unter 500 ms | Erster Prozess 165,948 ms. Folgeprozesse im Median **81,096 ms** bei 62,281 bis 170,666 ms. [Alle acht Starts](Messwerte/Start.csv). |
| Leerlauf unter 40 MiB, kaum CPU | Median **2,31 MiB** Private Bytes vor dem ersten Scan, 174 Handles. Jeweils 0 ms gemessener CPU-Zuwachs im 1,5-s-Fenster nach 250 ms Beruhigung. |
| Erste sichtbare Zeilen unter 1 s | **124,096 ms** ab Übergabe des realen Lastordners. Das fertige Ergebnis erschien nach 8,232 s einschließlich der absichtlichen Pause und Eingabetests. |
| Eine Million Einträge unter 200 MiB zusätzlich | Nach dem Scan **136,38 MiB zusätzlich**, absolut 138,67 MiB, Arbeitssatz 148,13 MiB. Rangliste 147,55 MiB absolut. Spitze des Prozesses **176,05 MiB**. [Ressourcen](Messwerte/Speicher-NTFS.csv). |
| Eingabe und Scrollen p95 möglichst unter 100 ms | 82 Tastenwechsel unter Scanlast **94,921 ms**, 40 Seitenwechsel in der Millionentabelle **95,811 ms**. Bis zum Neuzeichnen vor der DWM-Synchronisation 15,315 und 22,222 ms. [Einzelwerte](Messwerte/Desktop-NTFS.json). |
| Abbruchanzeige unter 200 ms | 20 Rückmeldungen, p95 **110,653 ms**, Maximum 144,236 ms. Zehn separate Beobachtungen bis zum ermittelten Teilstand, p95 111,034 ms. [Zyklen](Messwerte/Zyklen.csv). |

**Wie gemessen wurde.** Die Startuhr läuft vor dem Prozessaufruf. Der Test wartet auf Hauptfenster, erste auswählbare Laufwerkszeile, Aktualisierung von Liste und Status sowie DwmFlush. Die erste Vorschau verlangt mindestens zwei Zeilen. Tastenproben laufen ab dem Senden der Taste bis zum bestätigten Fokuswechsel und Neuzeichnen, anschließend bis zur Synchronisation mit dem Desktopfenster-Manager. Die Werte enthalten Abfrageintervalle und Fenstersynchronisation. Sie messen keine Übertragungszeit zum Bildschirm eines Fernwartungsclients. p95 ist der aufgerundete 95-%-Rang in der sortierten Reihe.

**Abbruch und Neustart.** Gemessen wird zunächst die Rückmeldung „Abbruch“ oder der schon fertige Teilstand. In den ungeraden Folgen wartet die Prüfung außerdem auf „Teilergebnis“ nach Rückkehr des Scanners mit beendeten Worker-Threads und ausgewerteten Daten. Dieser zweite Messwert ist eine Obergrenze für die interne Beendigung einschließlich der vorhergehenden Bildsynchronisation. In den geraden Folgen startet sofort die kleine Quelle. Über alle 20 neuen Endstände blieben 174 Handles, vier Threads, 44 GDI- und 54 USER-Objekte konstant. Private Bytes schwankten zwischen 2,39 und 3,48 MiB und lagen zuletzt bei 3,42 MiB. Kein anhaltender Anstieg in dieser Reihe.

**Gegenprobe mit identischer EXE.** Der [vorherige Starttest](Messwerte/Vorprobe-Start.csv) ergab im Median 79,493 ms für die Folgeprozesse. Im [vorherigen Fensterlauf](Messwerte/Vorprobe-NTFS.json) lag die erste Anzeige bei 103,075 ms, die Tastenreaktion bei 94,866 ms und die Rückmeldung zum Abbruch bei 79,325 ms im 95. Perzentil. [Weitere 20 Zyklen](Messwerte/Vorprobe-Zyklen.csv) blieben ebenfalls bei 174 Handles und vier Threads. [Vorheriger Speicherbedarf](Messwerte/Vorprobe-Speicher.csv) nach dem Scan zusätzlich 136,49 MiB.

**Synthetische Million.** Die separate Datei mit 1.000.000 Dateipfaden und 1.020 Ordnern umfasst 108.199.646 B. Die Namen haben im Mittel 18,545 und maximal 82 UTF-16-Codeeinheiten. [Erzeugung und Indexprüfung](Messwerte/Labor.txt) ergeben die dokumentierten Belegungswerte. Der Generator prüft 999.500 eindeutige Dateien. Die [Oberfläche](Messwerte/Desktop-Labor.json) zeigte erste Zeilen nach 487,769 ms beim Laden. Rangliste 456,129 ms, Suche „Rechnung“ mit 50.001 Treffern 184,903 ms, Scrollen p95 95,797 ms. [Privater Speicher](Messwerte/Speicher-Labor.csv) nach dem Laden zusätzlich 135,01 MiB, Spitze beim Laden 141,15 MiB und bis zum Ende der Ansichten 154,79 MiB absolut. Die acht Sekunden Scanzeit in der Offline-Anzeige gehören zu den erfundenen Testdaten.

## 5. Echter NTFS-Scan und unabhängige Referenz

Der Lastbestand liegt auf demselben lokalen NTFS-Datenträger. 20 Gruppen mit je 50 Losen enthalten je Los 1.000 Dateipfade. Die Dateinamen haben je 16 UTF-16-Codeeinheiten. Je Los gibt es eine Sparse-Datei mit 16 MiB logischer Länge sowie eine Datei mit zwei Namen und benanntem Strom. Die Messung endet nach Auswertung der Identitäten und Baumaggregation. Die Referenz endet mit den ermittelten Gesamtsummen. Prozessstart und Schreiben der Messzeile liegen außerhalb des Zeitfensters.

**In jedem der sechs Prozesse bestätigt** wurden 1.000.000 Dateipfade, 1.020 Ordner ohne Scanwurzel, 999.000 Dateiidentitäten und kein ausgelassener Eintrag. Alle Summen stimmen bytegenau überein.

| Logisch | Belegt je Pfad | Eindeutig belegt | ADS in der Pfadbelegung |
|---:|---:|---:|---:|
| 17.952.330.000 B | 2.574.016.000 B | 2.557.632.000 B | 8.192.000 B |

| [Verfahren](Messwerte/Referenz.csv) | Erster Lauf | Zweiter Lauf | Dritter Lauf | Median | Einträge/s im Median |
|---|---:|---:|---:|---:|---:|
| Tiefgang, vier Worker | 7,926 s | 7,782 s | 7,920 s | **7,920 s** | **126.399** |
| Serielle Referenz | 35,412 s | 35,579 s | 35,510 s | 35,510 s | 28.190 |

Der unabhängige Vergleich gilt ausschließlich für diesen Bestand, diese VM und die angegebene Messabdeckung. Die [vorherige Reihe mit identischem Programm](Messwerte/Vorprobe-Referenz.csv) ergab im Median 7,936 s und 35,081 s. Die erste interne Fortschrittsmeldung kam in der Hauptreihe im Median nach 0,788 ms. Die sichtbare Reaktion des Fensters wurde separat gemessen.

| Prozessmessung | Tiefgang | Referenz |
|---|---:|---:|
| CPU-Zeit aller Threads, Median | 29,172 s | 35,375 s |
| Zusätzliche Private Bytes beim Rücksprung, Median | 136,43 MiB | 0,13 MiB |
| Höchste absolute Spitze | 173,94 MiB | 52,41 MiB |
| Handles jeweils vor und nach dem Aufruf | 73 / 73 | 73 / 73 |
| Sonstige I/O-Operationen pro Lauf | 4.011.230 | 8.048.201 |
| Übertragene Bytes dieser Operationen | 182.483.822 | 264.563.150 |

Tiefgang hält bei der Rückgabe den ganzen Index vor. Die Referenz hält nur die Summen. Die Prozesszähler meldeten jeweils 0 normale Lese- und Schreiboperationen im Messfenster. Der Verkehr für die Metadaten erscheint unter sonstigen Operationen. Die Zähler erlauben keine Aussage über physische Datenträgertransfers.

**Abfragen aus dem Index.** Bei [drei Durchgängen mit je neun Abfragen](Messwerte/Abfragen.csv) wurden Treffer und Summen geprüft, bei sortierten Listen zusätzlich alle benachbarten Paare außerhalb der Zeitmessung. Median der Sortierung über eine Million Dateipfade in ms für Name 451,534, Größe 438,540, Anteil 470,963, Dateityp 706,113 und Pfad 48,993. Die Teilstringsuche mit 1.000 Treffern brauchte 96,514 ms, der kombinierte Pfad-, Typ- und Größenfilter mit 50 Treffern 9,476 ms, die Platzhaltersuche 111,465 ms, die Typgruppierung 68,895 ms. In der GUI einschließlich Bildsynchronisation erschien die Rangliste nach 540,834 ms und die Suche nach 171,967 ms. Der Rücksprung stellte in beiden Millionentests den oberen Zeilenindex 468 wieder her.

## 6. Entscheidungen aus den Messungen

- Der [Parallelitätstest](Messwerte/Parallelitaet.csv) mit 50.050 Einträgen ergab für 1, 2, 4, 8 und 16 Worker Mediane von 1.175,189 / 687,529 / 457,811 / 1.124,304 / 1.249,248 ms. Tiefgang nutzt vier für das lokale VM-Laufwerk und einen für entfernte oder unklare Quellen sowie bei gemeldetem mechanischen Suchaufwand. Es gab keinen vergleichbaren Hardwaretest mit realen HDDs und SSDs.
- [Fünf rotierende Durchgänge](Messwerte/Puffer.csv) je Variante mit 50.050 Einträgen. Bei 64 KiB Puffer ergaben Übergaben zu 32 / 128 / 512 Einträgen im Median 404,522 / 399,022 / 402,600 ms. Mit 128 Einträgen und 16 / 128 KiB Puffer wurden 396,976 / 403,241 ms gemessen. 16 KiB benötigten 300 zusätzliche Windows-Operationen bei weitgehend überlappenden Laufzeiten. Gewählt wurden 64 KiB und 128 Einträge. Nach spätestens 60 ms seit der letzten Sendung löst auch der nächste Eintrag eine Übergabe aus.
- Die [LTO-Probe](Messwerte/Linkzeit.csv) am damaligen Entwicklungsstand mit derselben Messabdeckung ergab für Thin / Fat / Aus im Median 409,268 / 408,136 / 406,359 ms bei 1.303.552 / 1.287.680 / 1.288.704 Bytes. Die kleinste Variante gab den Ausschlag für Fat LTO. Der Release enthält später hinzugekommene Funktionen.
- Der Index hält 104 B pro Knoten nebst gemeinsamem UTF-16-Namensspeicher, eine Elternnummer und Verweise auf Kinder und Geschwister. Vollständige Pfade entstehen bei Bedarf. Der Scan arbeitet mit begrenzten Stapeln, relativen Metadatenhandles und wiederverwendeten Strompuffern. Die virtuelle Tabelle erzeugt keine eigenen Windows-Objekte pro Datei. Für dichte Pfadsortierungen ersetzt ein geordneter Baumdurchlauf den wiederholten Aufbau der Pfade. Erster Entwicklungsversuch mit dem gemischten synthetischen Bestand rund 16,7 s. [Aktueller Kontrolllauf](Messwerte/Sortierung.txt) unter einer Sekunde.
- Die [USN-Auflistung](https://learn.microsoft.com/windows/win32/fileio/walking-a-buffer-of-change-journal-records) war im geprüften Benutzerkontext nicht verfügbar. Die Öffnung des Volumes mit Lesezugriff ergab Fehler 5, bei den eingeschränkten Journalproben Fehler 1. Ein [USN-Datensatz](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-usn_record_v2) allein liefert auch keine gleichwertige Abdeckung aller Namen und Strombelegungen. Die gesonderte FileAllInformation-Variante erreichte auf der Million im Median der Paarunterschiede nur etwa 14 ms Unterschied und erforderte einen weiteren ID-Sonderfall. Das Programm liefert den verifizierten Standardscan aus. Einzelheiten und API-Quellen stehen in `docs/Dateisystem.md`.

## 7. Aussagegrenzen und offene Prüflücken

**Vollständigkeit.** Ein echter Lauf über das laufende Systemvolume unter dem normalen Token endete nach 23,03 s mit 1.893.789 Dateipfaden, 98.950 Ordnern und 680 Hinweisen. Dieser Lauf enthält auch die Prüfdaten. Die Oberfläche kennzeichnete die Erfassung als unvollständig. Windows meldete 273.628.000.256 B Kapazität, 153.288.814.592 B frei und 120.339.185.664 B belegt. Der freie Platz für das Konto war gleich dem gesamten freien Platz. Eindeutig gemessen wurden 93.993.203.672 B. Die angezeigte Differenz von **+26.345.981.992 B** ergibt sich durch Subtraktion. Sie bleibt getrennt von den Ordnersummen. Metadaten, Schattenkopien, Rechte und Änderungen sind mögliche Beiträge. Ihre Verteilung wurde nicht ermittelt. Es gibt keinen stabilen Sollwert für dieses laufende Volume.

**Messdefinition.** Als Zuordnung gilt der gemeldete Wert der Datenströme. Hardlinks werden nach Volume und vollständiger Datei-ID zusammengefasst. Das betrifft keine gemeinsam genutzten physischen Blöcke verschiedener IDs. Residente Daten, Deduplizierung, Klone, offene Handles und Blockfreigaben können die mögliche Ersparnis verändern. Die Auswahl ist nur eine Schätzung. Die Startmetrik bevorzugt eindeutige Belegung ab 99 % verwertbaren Dateipfaden und 99 % Abdeckung der bekannten Pfadbelegung. Lücken bleiben sichtbar. Ein Scan über einen Zeitraum kann nicht jede Änderung erkennen. Eine Teilaktualisierung prüft betroffene bekannte Hardlinks nach und wechselt bei Konflikten zum neuen Wurzelscan. Für unabhängige Änderungen in anderen Zweigen ist F5 vorgesehen.

**Vergleich und Austausch.** Andere Wurzeln, unterschiedliche Erhöhung, widersprechende Volume- und Wurzelidentitäten, unbekannte Verfahren und fremde Filter werden abgefangen. Ein gleiches Erhöhungsmerkmal belegt keine identischen Berechtigungen. Eine Serverfreigabe kann Inhalte ohne Meldung verbergen. Aus einer ID allein wird kein Umzug abgeleitet. Die Tests verwarfen defekte, abgeschnittene, strukturell ungültige und inkonsistente Bestände, auch mit neu berechneter Prüfsumme. Die lokale Bestandsdatei ist unverschlüsselt. CRC-32 erkennt Übertragungsfehler und bestätigt keinen Urheber. Schutz vor Formeln sowie die Unterdrückung von ursprünglichen Namen, Erweiterungen, Pfadfeldern und Freitexten wurden für CSV und JSON geprüft. Anonymisierte Berichte enthalten weiterhin Größen, Zeitpunkte und Struktur.

**Simuliert.** Abrufattribute und Cloud-Tags, Treiberstillstand, unterbrochene Verbindung und fehlendes Medium (Windows-Fehler 64, 1167 und 21), Speichergrenze sowie Fehler beim Schreiben auf einen vollen Datenträger. Ein blockierter Testworker konnte den nachfolgenden lokalen Scan nicht festhalten. Die Anwendung fordert [Abbruch synchroner I/O](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelsynchronousio) auf einem eigenen Thread an. Bei echten Treibern kann ein Zugriff ausstehen. Das Systemvolume wurde nicht absichtlich gefüllt. Das Lesen bei fehlenden NTFS-Rechten und die Schreibsperre des Programmordners wurden real geprüft.

**Nicht am Gerät geprüft.** Kein exFAT-, FAT32- oder ReFS-Volume, keine reale SMB-Unterbrechung, kein Cloud-Anbieter, kein Herausziehen eines Wechseldatenträgers, kein separates Kontingent, kein physischer Monitorwechsel mit anderer DPI, kein Hörtest mit einer konkreten Sprachausgabe. Es wurde kein neues Windows-Konto erzeugt. Die Portabilitätsprobe verwendete ein leeres Profilverzeichnis für die Prozessumgebung, einen reinen System-PATH und den bestehenden nicht erhöhten Benutzertoken. Windows-Dialoge und Shell-Aktionen hängen vom jeweiligen System und dessen Pfadunterstützung ab. Die Prüfung deckt keine anderen Windows-Builds ab.

## 8. Paket und Wiederholung

1. `Tiefgang-1.0.0-source.zip` auf ein lokales NTFS-Volume entpacken. Die Entwicklungswerkzeuge und den benötigten freien Platz gemäß `README.md` bereitstellen. Für den Einsatz der fertigen EXE genügt das Programm selbst.
2. Im entpackten Verzeichnis in PowerShell 7 x64 als normaler Benutzer ausführen. Für `-Offline` müssen die angegebene Toolchain und die zwei Paketarchive bereits vorhanden sein.

```powershell
pwsh -NoLogo -NoProfile -File .\Build.ps1 -Offline -MitLastmessung
```

3. Bei erfolgreichem Abschluss ist der Exitcode 0. Die Ergebnisdateien liegen unter `dist` und die neuen Messungen unter `qa\Bau-…`. Die mitgelieferten Messwerte dieses Berichts bleiben historische Belege. Ein geänderter Quellstand oder andere Werkzeuge können eine andere EXE erzeugen. `-Pruefstand` führt dann eine eigene Prüfung ohne Übernahme der Freigabebezeichnung in `dist` durch.

Die Freigabeprüfung umfasst Rustfmt, Clippy mit Warnungen als Fehler, optimierte Tests aller Ziele, Dokumentationstests, die gesperrte Paketliste und einen frischen Release-Build. `windows-sys 0.61.2` und `windows-link 0.2.1` wurden anhand der Paketmetadaten, Lizenzhinweise und lokalen Archivprüfsummen überprüft. Die PE-Prüfung fand Windows-Systemimporte, keine separat benötigte MSVC-Laufzeit. Manifest mit `asInvoker`, `uiAccess=false`, Common Controls 6, PerMonitorV2 und langen Pfaden. Zehn Icongrößen von 16 bis 256 px.

Das Skript vergleicht jeden entpackten Eintrag mit dem Original. Die portable ZIP enthält genau die EXE, `Bedienung.md` und `Lizenzen.txt`. Der Start gelang aus „Geräteprüfung ohne Schreibrechte ÄÖ“ bei nachweislich verweigertem Schreiben in Ordner und EXE. Das separate Prozessprofil blieb leer. Für den Kontrollbuild werden Quellen in ein eigenes temporäres Verzeichnis außerhalb des Projekts entpackt und in einem neuen Buildverzeichnis kompiliert. Vor der Übergabe prüft das Skript die EXE gegen den Bericht und den Nachbau, beide Archive gegen ihre ursprünglichen Prüfsummen sowie die Dateien in `dist` gegen `SHA256SUMS.txt`. Die Prüfsummenliste umfasst auch die Bild- und Messbelege.
