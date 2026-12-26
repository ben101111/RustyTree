# Bestandsdateien, Vergleiche und Berichte

## Einen Stand sichern

Eine Bestandsdatei mit der Endung `.tfg` hält alle Beobachtungen eines beendeten Scans fest, selbst wenn gerade ein Filter aktiv ist. Hinweise und Lücken bleiben erhalten. Nach dem Abbruch lässt sich ein erfasster Teilstand als Bericht weitergeben. Während der Erfassung bleibt der Export gesperrt. Für einen späteren Vergleich ist ein abgeschlossener Scan erforderlich.

Zum Lesen genügt die Bestandsdatei. Deutsch und Englisch verwenden dasselbe TFG-v1-Format. Die Sprache der Oberfläche verändert keine gespeicherten Pfade und Messwerte. RustyTree erzeugt beim Laden einen Offline-Index und berechnet Linkbesitz und Summen aus den Beobachtungen neu. Die Einträge müssen dazu auf keinem angeschlossenen Laufwerk existieren. Die Bestandsdatei ist unverschlüsselt und enthält Namen, Datei-IDs, Volumeangaben und Hinweise. Für einen Supportfall empfiehlt sich ein Bericht mit anonymisierten Pfaden.

Für alle Ausgabeformate wird eine neue Datei mit exklusivem Handle angelegt. Bei vorhandenen Zielen ist ein anderer Dateiname nötig. Gerätepunkte, reservierte Namen und alternative Datenströme sind als Ausgabeziel gesperrt. Bei einem Schreibfehler oder Abbruch versucht RustyTree, nur die eigene angefangene Datei über dieses Handle zu entfernen. Falls das fehlschlägt, weist die Fehlermeldung darauf hin. Ein Stromausfall kann eine unvollständige Datei hinterlassen. Die technische Grundlage beschreiben [CreateFileW](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-createfilew) und [SetFileInformationByHandle](https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle).

## Was ein Vergleich aussagt

Die Differenz ist der aktuelle Wert minus dem früheren Wert in derselben Größenmetrik. Die Rechnung verwendet vorzeichenbehaftete 128-Bit-Ganzzahlen. Die Differenz des gemeinsamen Ordners ist das Nettoergebnis. Wer die Elternzeile zu den Kindzeilen addiert, zählt Änderungen mehrfach.

RustyTree ordnet die Namen innerhalb jedes Ordnerpaares anhand der exakten UTF-16-Codeeinheiten zu. Dazu genügen Verweise auf den Namensspeicher des Index. Bei gleichem Pfad und anderer bekannter Identität erscheint „Ersetzt“. Für einen Umzug reicht eine einzelne wiederverwendbare Datei-ID als Beleg nicht aus. Deshalb werden keine Umzüge behauptet.

* „Neu“ und „Pfad entfernt“ beschreiben die sichtbaren Pfade der beiden Scans. Ein fehlender Pfad belegt für sich keinen freigewordenen Speicher.
* „Link neu zugeordnet“ weist auf einen Wechsel des Namens hin, dem die eindeutige Belegung zugerechnet wird. Die Ordnerdifferenzen können sich dadurch verschieben, obwohl sich die Gesamtbelegung nicht verändert.
* „Unklar“ hat keine Byte-Differenz. Ein lokaler Erfassungsfehler betrifft die Summe des Zweigs bis zur Wurzel. Fehlten beim Lesen eines Ordners die Rechte, werden seine zuvor sichtbaren Nachfahren als unklar behandelt. Unabhängige, lesbare Zweige bleiben vergleichbar. Eine fehlende Identität allein beeinträchtigt die logische Größe nicht.

Der Vergleich lehnt abweichende Wurzeln, unterschiedliche Erhöhung des Prozesstokens sowie widersprüchliche bekannte Volume- und Wurzelidentitäten ab. Die Formatversion legt die Messmethode fest. Unbekannte Methoden oder gespeicherte Filter werden abgelehnt. Sichtfilter wirken erst auf die Ergebnisse. Der Erhöhungsstatus beweist keine identischen Berechtigungen. Insbesondere können Server Einträge ohne Fehlermeldung vor einem anderen Benutzer verbergen. Zwei Scans sind zeitlich ausgedehnte Beobachtungen. Die Rolle des früheren und aktuellen Stands bestimmt die Richtung des Vergleichs.

## Berichte

CSV und JSON enthalten Scanzeitraum, Umfang, Messmethode, Metrik, Anzahl der Zeilen und den Status der Erfassung. Pro Datenzeile werden die anwendbaren Größen in Bytes, Zählwerte und Fehlerkennzeichen ausgegeben. Ein unbekannter Wert bleibt in CSV leer und erhält in JSON `null`. Eine als unvollständig markierte Ordnersumme umfasst nur die erfassten Beiträge. Die Auswahl gibt jede markierte Zeile mit ihren Werten aus. Die gesonderte Auswahlprüfung behandelt Überschneidungen und verbleibende Hardlinks.

* **CSV** verwendet UTF-8 mit BOM und CRLF. Das Trennzeichen ist im Deutschen das Semikolon und im Englischen das Komma. Textfelder stehen in doppelten Anführungszeichen. Innere Anführungszeichen werden verdoppelt, Zeilenumbrüche und Tabulatoren als sichtbare Escape-Folgen dargestellt. Potenziell als Formel deutbare Anfänge einschließlich Leerzeichen, Steuerzeichen und vollbreiter Varianten erhalten den sichtbaren Vorsatz „Text · “. Für exakte Zahlen mit mehr als 15 Stellen die Spalten als Text importieren. Siehe auch [OWASP zu CSV-Formeln](https://owasp.org/www-community/attacks/CSV_Injection).
* **JSON** verwendet UTF-8 und das Array `Eintraege` bzw. `Entries`. Die Feldnamen und Texte folgen der beim Start des Exports gewählten Sprache. Bytewerte sind dezimale Ganzzahlen. Bei sehr großen Zahlen muss der Leser Ganzzahlen ohne Umweg über Gleitkommazahlen verarbeiten. Einen Pfad mit ungepaarten UTF-16-Surrogaten ergänzt das Feld `PfadUTF16Hex` bzw. `PathUTF16Hex` um alle nativen Codeeinheiten, jeweils vier Hexadezimalstellen. Siehe [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259).
* **Pfade anonymisieren** erzeugt neutrale Namen wie `Bereich\D1\F2` direkt aus den Knotennummern. Dateiendungen, ursprüngliche Pfade, Gruppenbezeichnungen, Freitexte, Volumeangaben und die native Hex-Darstellung werden nicht übernommen. Die Option erhält Größen, Zeitpunkte, Attribute und Baumstruktur. Diese Merkmale können Rückschlüsse zulassen. Einen Bericht vor Weitergabe prüfen.

## Aufbau des Formats TFG 1

Das Format ist unkomprimiert. Zahlen sind vorzeichenlos und in Little Endian abgelegt. Vor UTF-8-Text steht eine 16-Bit-Bytelänge, vor nativen Namen eine 16-Bit-Anzahl von UTF-16-Codeeinheiten. Zeitstempel sind UTC-FILETIME-Werte. Die Blöcke folgen ohne Füllbytes aufeinander.

| Block | Inhalt in Reihenfolge |
| --- | --- |
| Kopf | Acht Bytes `TFGIDX\r\n`, Version und Messmethode (je 16 Bit, jeweils 1), Filterwert 0, Knotenzahl, Hinweiszahl und Gesamtzahl der Namenseinheiten ohne Wurzel (je 32 Bit), Beginn und Ende (je 64 Bit), Erhöhung und Volume vorhanden (je 1 Byte), nativer Wurzelpfad |
| Optionales Volume | Wurzel, Bezeichnung und Dateisystem als Text, Kapazität, freier Platz, dem Benutzer verfügbare Bytes und Seriennummer (je 64 Bit), Fernzugriff (1 Byte) |
| Knoten | Elternnummer und Attribute (je 32 Bit), Änderung und logische Länge (je 64 Bit), Linkzahl (32 Bit, 0 bei unbekannt), Merkmale (1 Byte), nativer Name. Für Knoten 0 sind Elternnummer und Namenslänge 0. |
| Optionale Knotenfelder | Merkmalsbit 0 enthält die Belegung, Bit 1 die zugeordnete ADS-Größe (je 64 Bit), Bit 2 die Volume-ID (64 Bit) und Datei-ID (16 Bytes). Bit 3 kennzeichnet einen ausgelassenen Eintrag. Bit 4 enthält die Typbeschreibung als Text. Bei Ordnern sind nur eigene Datenströme gespeichert. |
| Hinweise | Knotennummer (32 Bit) und Text |
| Abschluss | CRC-32/ISO-HDLC über alle vorherigen Bytes |

Vor dem Aufbau prüft der Lader die Kennung, Dateigröße und Prüfsumme über dasselbe zum Lesen geöffnete Handle. Die Prüfsumme dient der Fehlererkennung. Sie bestätigt keinen Absender. Zusätzlich prüft der Lader unter anderem die Methode, Flagwerte, Längen, Zeichenkodierung, die Topologie und doppelte Namen unter demselben Elternknoten. Jeder Elternknoten muss bereits vorhanden und ein lesbarer Ordner sein. Zusätzlich begrenzt die nutzbare Speichermenge das Laden. Die konservative Schätzung muss in die Hälfte des kleineren Werts aus verfügbarem physischem Speicher und verfügbarem Commit-Budget passen.

## Tests und Messung

`cargo test --locked --release --test archive` prüft unter anderem die exakten Änderungen von +250 MiB und −40 MiB, den Vergleich nach Entfernen einer isolierten NTFS-Quelle, die Linkzuordnung, ungültige Bestände mit neu berechneter Prüfsumme, Abbrüche sowie Formelschutz und Pfadanonymisierung. Der echte Test benötigt ein lokales NTFS-Arbeitsverzeichnis, in dem das Anlegen von Hardlinks erlaubt ist.

Die optionale Messung legt jeweils eine Bestandsdatei für eine Million synthetische Dateien unter `qa/archive` an. Sie verlangt mehr als 512 MiB freien Testplatz. Die Dateinamen haben 16 UTF-16-Codeeinheiten, jeder erzeugte Unterordner 12. Der Vergleich eines unveränderten Index mit seinem geladenen Stand muss leer sein.

```powershell
$env:TFG_ARCHIVE_BENCH = 'normal'
cargo test --locked --release --test archive -- buffered_snapshot_round_trip --test-threads=1 --nocapture
$env:TFG_ARCHIVE_BENCH = 'wide'
cargo test --locked --release --test archive -- buffered_snapshot_round_trip --test-threads=1 --nocapture
Remove-Item Env:TFG_ARCHIVE_BENCH
```

Entwicklungsmessung auf der Windows-11-Test-VM mit optimierter Rust-Bibliothek. Alle Zeiten in Millisekunden. Das Laden folgt direkt auf das Schreiben. Der Betriebssystemcache blieb unangetastet.

| Struktur | Lauf | Speichern | Laden und Aggregieren | Vergleichen |
| --- | --- | ---: | ---: | ---: |
| 10.000 Ordner × 100 Dateien | 1 | 201,47 | 341,00 | 70,38 |
| | 2 | 208,10 | 340,74 | 67,18 |
| | 3 | 197,31 | 340,65 | 64,41 |
| 1 Ordner × 1.000.000 Dateien | 1 | 232,82 | 388,02 | 188,24 |
| | 2 | 232,41 | 389,24 | 190,79 |
| | 3 | 238,81 | 392,50 | 204,70 |

Die Bestände umfassten einschließlich der Wurzel 1.010.001 Knoten bei 103.950.129 Bytes und 1.000.002 Knoten bei 103.000.224 Bytes. Der Vergleich hält ein Verzeichnis von Namen je verarbeitetem Ordner vor. Breite Einzelordner benötigen entsprechend größere temporäre Tabellen. Dieses Verfahren ersetzte eine gemeinsame Tabelle für alle Namen. Im Lauf mit 10.000 Ordnern sank die gemessene Vergleichsdauer gegenüber den ersten 202 bis 203 ms. Große Änderungslisten benötigen zusätzlichen Speicher für die Ergebniszeilen.
