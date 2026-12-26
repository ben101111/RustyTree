# NTFS-Referenz und reproduzierbare Messungen

## Ausführen

Vom Projektverzeichnis aus in einer Windows-PowerShell auf einem lokalen NTFS-Laufwerk ausführen. Die Tests brauchen Schreibrechte im Projektordner und die normalen NTFS-Funktionen für Hardlinks, Sparse-Dateien, Komprimierung, benannte Datenströme und Junctions. Auf der Test-VM reichte dafür ein gewöhnlicher Desktop-Benutzertoken. Ein eingeschränkter Sandbox-Token verweigerte das Erzeugen von Hardlinks mit Windows-Fehler 5 und veränderte die I/O-Laufzeiten deutlich.

```powershell
cargo test --locked --release --test acceptance
.\tools\Benchmark.ps1 -Beispieldaten
.\tools\Benchmark.ps1 -Erzeugen 20 -Ziel alles -Durchlaeufe 3 -Ausgabe .\qa\ref\Voll.csv
.\tools\Benchmark.ps1 -Ziel gruppe -Durchlaeufe 3 -Parallelitaet -Ausgabe .\qa\ref\Worker.csv
```

Die Integrationstests erstellen und entfernen ihren jeweils eigenen Bestand. Sie folgen bei der Bereinigung keinen Junctions. Die beiden Befehle mit `-Beispieldaten` und `-Erzeugen` erzeugen dagegen bleibende, strikt getrennte Daten für die Bedienung und für wiederholte Laufzeitmessungen. Die Zielverzeichnisse dürfen beim Erzeugen noch nicht existieren. Weitere Läufe brauchen nur `-Ziel` und ggf. `-Ausgabe` mit einem neuen Dateinamen. Das Skript überschreibt weder vorhandene Ausgabedateien noch Testbestände.

Der kleinere Lastbestand mit `-Erzeugen 1` umfasst 50.000 Pfade. `-Ziel los` misst nur die ersten 1.000 Pfade, `-Ziel gruppe` die erste Gruppe mit 50.000 Pfaden und `-Ziel alles` alle angelegten Gruppen. Für die Million werden vorab mindestens 4 GiB Reserve zuzüglich 300 MiB je Gruppe verlangt. Vor jedem weiteren Los prüft der Generator erneut die 4-GiB-Reserve. Diese Grenzen gelten nur für das Erzeugen der künstlichen Testdaten.

## Unabhängiger Messweg

`tests/groundtruth/oracle.rs` liest den statischen, selbst erzeugten lokalen NTFS-Bestand seriell mit `std::fs::read_dir`. Die Summen entstehen unmittelbar aus den Beobachtungen. Ein Satz aus 32-Bit-Volumeseriennummer und 64-Bit-Dateiindex aus [BY_HANDLE_FILE_INFORMATION](https://learn.microsoft.com/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information) genügt für den einzelnen lokalen NTFS-Testdatenträger. Ein weiterer Pfad derselben Datei erhöht nur die Pfadsummen. Dabei sind weder der Index, die Dateisystemroutinen, die Eigentümerauswahl noch die Summenlogik des Produkts beteiligt. Diese Referenz ist ausschließlich für die eigens erzeugten NTFS-Daten vorgesehen. Insbesondere dient das 64-Bit-Verfahren nicht zur Gegenprüfung von ReFS.

* Für die Länge verwendet die Referenz die Dateigröße am geöffneten Handle, für die Belegung regulärer Daten [FILE_STANDARD_INFO.AllocationSize](https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_standard_info). Das schließt kurze residente Daten ein.
* Für Sparse-Dateien und komprimierte Daten liefert [GetCompressedFileSizeW](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-getcompressedfilesizew) einen unabhängigen Belegungswert. Direkt nach der Erzeugung werden die Testdaten mit `sync_all` synchronisiert. Die Rohwerte sind vom Dateisystem und Erfassungszeitpunkt abhängig.
* [FindFirstStreamW und FindNextStreamW](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-findfirststreamw) listen benannte Ströme von Dateien und Ordnern einschließlich der Scanwurzel auf. Jeder benannte Strom wird separat geöffnet und gemessen. Der unbenannte Hauptstrom wird nicht erneut addiert.
* Die Referenz zählt Reparse-Points gesondert und betritt keine Ziele. Der Lastbestand enthält keine Verweise. Mögliche Inkonsistenzen, fehlende Einträge, unlesbare Teildaten und unbekannte Identitäten führen beim Leistungstest zum Abbruch. Die beiden Junctions aus dem Funktionsbestand werden zusätzlich durch die Integrationstests geprüft.

## Sollmanifest der Funktionsdaten

Alle Angaben in Bytes. Unter `qa/ref/Daten` prüft der Generator diese isolierten Teilbestände. Die logischen Werte sind vorgegeben. Die drei rechten Spalten stammen aus der unabhängigen Referenzmessung auf der Test-VM und können bei anderem NTFS-Layout abweichen. Die Integrationstests ermitteln diese drei Spalten jeweils erneut.

| Bereich | Dateipfade | Logisch | Belegt | Eindeutig | Davon ADS je Pfad |
|---|---:|---:|---:|---:|---:|
| 01-Mengen | 101 | 1.782.579.200 | 11.141.120 | 11.141.120 | 0 |
| 02-Hardlinks | 2 | 134.217.728 | 134.217.728 | 67.108.864 | 0 |
| 03-Sonderfälle | 13 | 17.182.012.238 | 364.680 | 364.680 | 36.864 |
| 04-Vergleich | 2 | 157.286.400 | 131.072 | 131.072 | 0 |
| 05-Pfadlupe | 17 | 429.496.729.600 | 26.214.400 | 26.214.400 | 0 |
| 06-Leer | 0 | 0 | 0 | 0 | 0 |
| 07-Verweise | 1 | 8.192 | 8.192 | 8.192 | 0 |
| 08-Breit | 4.096 | 8.386.560 | 14.553.920 | 14.553.920 | 0 |

Der gewöhnliche Test für 100 × 10 MiB gegenüber 1 × 700 MiB sowie das 400-GiB-Szenario nutzen echte Sparse-Dateien. Die langen Dateien belegen absichtlich nur wenige Bereiche. Für die Pfadlupe schreibt der Generator je logischem GiB 64 KiB in den Anfang der zugehörigen Datei. Auf der VM betragen die Anteile unter allen drei Metriken 60 % für „Benutzer“, darin 50 % für „Ben“ und 30 % für „Ben“ relativ zum gesamten Scan. Die Hierarchie enthält unterschiedliche Dateialter.

Weitere Tests unter `tests/acceptance.rs` erzeugen ihre Daten unabhängig. Sie entfernen und ergänzen einen Hardlink, ergänzen einen ADS über dessen zweiten Namen, tauschen einen Unterordner zwischen Auflistung und Betreten aus und verweigern die Verzeichnisauflistung durch einen konkurrierenden Handle ohne Freigabe. Letzteres ist ein echter Windows-Freigabefehler 32, kein ACL-Test. Die Vergleichsprobe lädt den älteren Stand aus einer Bestandsdatei. Eine Datei wächst von 100 auf 350 MiB, die andere schrumpft von 50 auf 10 MiB. Erwartet werden +262.144.000, −41.943.040 und netto +220.200.960 logische Bytes. Weitere Fälle decken Anonymisierung, Schutz vor CSV-Formeln, nicht gepaarte UTF-16-Surrogate, Pause, Fortsetzen und Abbruch bei unabhängigem Neustart ab.

Für die Auswahlprüfung legt der Test 96 Identitäten mit 240 sichtbaren und 20 weiteren Namen außerhalb der Scanwurzel an. Die vorab festgelegten Namenslisten und die am Handle ermittelten Belegungen liefern für 256 verschiedene Mengen verschachtelter Ordner und Einzeldateien die Erwartung. Bei jeder davon werden beide Auswahlreihenfolgen sowie Pfadbelegung, doppelte Belegung, verbleibende Links und mögliche Freigabe geprüft.

## Tatsächlich verweigertes Auflisten

Bei der Prüfung mit `tools/Rechteprobe.ps1 -Exe .\target\release\rustytree.exe` legt das Skript einen eigenen Testordner und eine Datei mit 1 MiB logischer Länge an. Die EXE speichert den ersten Stand über den Dateidialog. Nur für den erzeugten Unterordner wird dem Testkonto das Auflisten ohne Vererbung verweigert. Eine unabhängige Auflistung muss mit UnauthorizedAccessException scheitern. Die EXE vergleicht den neuen unvollständigen Scan mit dem gespeicherten Stand und schreibt einen anonymen JSON-Bericht. Für Datei, Unterordner und Scanwurzel erwartet die Prüfung „Unklar“ und keine numerische Differenz. Der ursprüngliche Zugriffsstatus wird im finally-Block wiederhergestellt. Eine erneute Auflistung und ein vollständiger Scan bilden die Gegenprobe.

## Native Windows UI Automation

```powershell
.\tools\UIA.ps1 -Exe .\target\release\rustytree.exe
```

Diese Prüfung braucht eine interaktive Windows-Sitzung, die MSVC-x64-Buildtools und das Windows SDK. Das Skript kompiliert `tools/UIA.cpp` mit Warnstufe 4 und Warnungen als Fehler. Der separate Prüfprozess startet eine Kopie der angegebenen EXE in einem frischen lokalen Testordner und beobachtet ausschließlich diese eigene Instanz. Im gezeigten Ordner liegen vier künstliche Dateien in zwei Unterordnern.

Der Client verwendet Microsofts [native UI Automation für Standardsteuerelemente](https://learn.microsoft.com/windows/win32/winauto/uiauto-controlsupport) über CUIAutomation8 in einem [COM-Multithreaded-Apartment](https://learn.microsoft.com/windows/win32/winauto/uiauto-threading). Die Prüfung liest die Schaltflächenrolle und beide Ordnernamen aus der virtuellen Liste. Ein asynchroner Klick öffnet das Metrikmenü. Der Client wählt den Eintrag „Größe“ und ruft „Größte Dateien“ über InvokePattern auf. Erwartet werden vier Dateien, an erster Position die 15 KiB große Hauptdatei mit Speicherort „Entwurf“. Der Client wechselt die Auswahl mit SelectionItemPattern von der zweiten auf die erste Zeile, kontrolliert den Auswahlstatus und prüft das normale Prozessende. Der Prüfaufbau benötigt Platz für die Spalte „Speicherort“.

Die drei aufeinanderfolgenden Prüfungen der ersten lauffähigen Ansicht erkannten jeweils den Button-Typ 50000, die Liste 50008, beide Ordner, vier Spaltenüberschriften, 16 Textzellen und ein 4 × 4-Raster einschließlich Größe und Speicherort. Bei einer Gegenprobe in PowerShell Core über UIAutomationClient meldete der verwaltete Client in dieser Umgebung lediglich generische Bereiche. Die native Prüfung bestätigt den Zugriff über die Windows-COM-Schnittstelle. Sie ersetzt keinen Hörtest mit einer konkreten Sprachausgabe.

## Lastbestand

Ein Los enthält 1.000 Dateipfade mit je 16 UTF-16-Codeeinheiten im Dateinamen. 997 Dateien haben zyklisch 0, 23, 127, 1.024 oder 4.648 Bytes. Dazu kommen eine 16-MiB-Sparse-Datei und zwei Namen für eine 8.193-Byte-Datei mit einem benannten Strom von 1.540 Bytes. Je Los werden 17.952.330 logische Bytes und 999 Identitäten erwartet. Die Vollmessung mit 20 Gruppen à 50 Losen ergibt einschließlich 1.020 Verzeichnissen und ohne Scanwurzel 1.001.020 echte Einträge. Die unabhängige Messung ermittelte 999.000 Identitäten, 17.952.330.000 logische, 2.574.016.000 pfadbezogen belegte und 2.557.632.000 eindeutig belegte Bytes. In der Pfadbelegung stecken 8.192.000 Bytes für die benannten Ströme.

## Verfahren und Aussagegrenzen

Jeder Messpunkt startet das Release-Beispiel `reference.exe` in einem neuen Prozess. Das Skript kehrt die Reihenfolge der Verfahren bei jedem zweiten Durchlauf um, prüft die Werte gegen das Sollmanifest und vergleicht alle Zähl- und Bytewerte. Der Dateisystemcache wird weder geleert noch erzwungen. Bereits die Datenerzeugung kann Metadaten im Cache hinterlassen. Die erste Messung ist deshalb kein zugesicherter Kaltstart.

* Die Zeit läuft ab Aufruf des Scanners bis zur Rückgabe des fertigen Index inklusive Hardlink-Auswertung und Aggregation. Bei der Referenz endet sie nach der Rückgabe der Summen. Der Prozessstart und das Schreiben der Ergebniszeile liegen außerhalb. Die erste Fortschrittsmeldung stammt aus dem Aufruf des Scanners, die sichtbare Fensterreaktion wird gesondert geprüft.
* [GetProcessTimes](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes) summiert Kernel- und Benutzerzeit aller Threads. [IO_COUNTERS](https://learn.microsoft.com/windows/win32/api/winnt/ns-winnt-io_counters) beschreibt prozessbezogene Aufrufe und übertragene Bytes. Metadatenzugriffe erscheinen hier vor allem unter sonstigen Operationen. Die Werte erlauben keine Aussage über physische Datenträgertransfers.
* [PROCESS_MEMORY_COUNTERS_EX](https://learn.microsoft.com/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex) liefert PrivateUsage vor und nach dem Aufruf sowie PeakPagefileUsage als absoluten Höchststand des Prozesses. Das Produkt hält am zweiten Messpunkt den gesamten Index, die Referenz hat dann nur die Summen. Beide Werte sind unabhängig vom separat getesteten Speicherbedarf der Oberfläche. Die Handle-Zahl wird vor und nach jedem Scan erfasst.
