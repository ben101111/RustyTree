# Windows-Dateisystemzugriff

Der Scan benutzt den Benutzerkontext des laufenden Prozesses. Die Zugriffe benötigen weder Treiber noch Hintergrunddienst. Es werden nur Metadaten gelesen. Bei Volumes fragt die Anwendung zusätzlich Kapazität und freie Zuordnungseinheiten ab. Es gibt keine automatische Rechteerhöhung und keine Netzwerk-Erkundung.

## Was pro Eintrag zählt

* **Größe** ist die Länge des unbenannten Datenstroms laut [FILE_STANDARD_INFO.EndOfFile](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_standard_info). Ein Ordner erhält keine eigene logische Dateigröße.
* **Belegt** umfasst die gemeldete Zuordnung des Hauptstroms und aller erfolgreich ermittelten benannten Datenströme. Die Verzeichnisdaten dienen als erste Beobachtung. Bei normalen Dateien liefert das geöffnete Handle die Werte. Die Anwendung addiert zum Hauptstrom genau die benannten $DATA-Ströme aus [FILE_STREAM_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_stream_info). Die Stromliste muss zum Hauptstrom passen. Unbekannte oder abweichende Werte erzeugen einen Hinweis. Ordner können ebenfalls benannte Datenströme besitzen. Ihre Indexstrukturen zählen nicht als Dateiinhalt.
* **Eindeutig belegt** benutzt die [Volume-Seriennummer und die ganze 128-Bit-Datei-ID](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_id_info) des Handles. Die Zuordnung innerhalb des Baums erfolgt im Messmodell. Dateisysteme ohne verwertbare ID liefern keine stillschweigend erfundene Identität. Eine ID beweist über zwei Zeitpunkte hinweg keine unveränderte Identität. Dateisysteme können IDs wiederverwenden.
* Die gemeldete Zuordnung ist kein Versprechen über physisch frei werdende Bytes. Kleine residente NTFS-Inhalte teilen sich bestehende Metadatenstrukturen. Bei deduplizierten, geklonten oder komprimierten Blöcken ist die physische Einsparung abhängig vom Dateisystem und den verbleibenden Nutzern dieser Blöcke.

## Ablauf und Grenzen

1. Die Laufwerksübersicht nutzt die vorhandenen Buchstaben und prüft zunächst nur die [lokale DOS-Gerätezuordnung](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-querydosdevicew). Der Aufrufer fragt Details von Netzlaufwerken und nicht eindeutig lokalen Umleitungen erst nach Auswahl an. Ein expliziter UNC-Pfad muss Server und Freigabe enthalten. Gerätepfade, benannte Pipes, Datenstrompfade und relative Quellen sind keine Scanwurzeln. Native UTF-16-Codeeinheiten bleiben bis zur Ausgabe erhalten.
2. [NtOpenFile](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntopenfile) öffnet nur vorhandene Objekte. Lesen, Schreiben und Löschen durch andere Anwendungen bleiben freigegeben. Der Scan fordert Attributzugriff und für die Auflistung das Verzeichnisrecht an. Einzelne Namen werden relativ zum geöffneten Verzeichnis angefragt. [OBJ_DONT_REPARSE](https://learn.microsoft.com/en-us/windows/win32/api/ntdef/ns-ntdef-_object_attributes), FILE_OPEN_REPARSE_POINT und FILE_OPEN_NO_RECALL begrenzen die Namensauflösung. Ein umbenannter oder ersetzter Ordner mit abweichender ID wird beim Abstieg verworfen.
3. [GetFileInformationByHandleEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex) liest Verzeichnisse in 64-KiB-Blöcken. Das bevorzugte Format [FileIdExtdDirectoryInfo](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_id_extd_dir_info) enthält die ID und den Typ eines Verweises. Bei fehlender Unterstützung wechselt die Auflistung zu FileFullDirectoryInfo und bei Bedarf zu FileIdBothDirectoryInfo. Die Prüfung aller drei Formate auf der lokalen NTFS-VM ergab dieselben Namen, Längen, Zuordnungen und IDs. Es wurde kein externes Dateisystem simuliert. Die Prüfung von Metadaten und Datenströmen geschieht weiterhin am Handle. Die Stromliste startet bei 512 Bytes, wächst bei Bedarf und ist bei 16 MiB pro Worker begrenzt. Ein größerer Bedarf ergibt einen sichtbaren Hinweis.
4. Normale Dateien werden nicht geöffnet, um deren Nutzdaten zu lesen. Für [Offline- und Abrufattribute](https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants) und bekannte Cloud-Tags unterbleibt bereits das reguläre Öffnen des aufgelisteten Eintrags. Bei Dateien zeigt die Verzeichnisauflistung gegebenenfalls die lokale Hauptstromzuordnung. Zusatzströme, Linkanzahl und eindeutige Belegung bleiben ungeprüft. Betroffene Ordner werden ausgelassen. Cloud-Anbieter und unterbrochene SMB-Verbindungen sind auf der Test-VM nicht mit realer Hardware geprüft.
5. [FSCTL_GET_REPARSE_POINT](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-fsctl_get_reparse_point) liest bei Verknüpfungen den Verweistyp. Ein [Mountpoint-Datensatz](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_reparse_data_buffer) mit Volume-GUID-Wurzel wird getrennt von einer Junction ausgewiesen. Für ein eindeutiges Ziel auf demselben lokalen Festlaufwerk kann die Anwendung einmal die Erreichbarkeit mit einem Attributhandle prüfen. Sie listet dabei kein Ziel auf und verfolgt keine weiteren Verweise. Auf andere Volumes oder Netzwerkziele gerichtete Verweise werden ohne Zielprüfung vermerkt.
6. Das Ergebnis ist eine Beobachtung über einen Zeitraum. Der Scan vergleicht unter anderem Ordnerversionen über ChangeTime vor und nach der Auflistung, IDs beim Öffnen, Länge und Zuordnung zwischen Hauptstrom und Stromliste. Das NTFS-Namensverzeichnis kann nach Änderungen über einen anderen Hardlink noch alte Metadaten zeigen. Der Wert am Handle hat Vorrang. Gleichzeitige Änderungen innerhalb desselben Zeitstempeltakts oder außerhalb des Beobachtungsfensters bleiben unter Umständen unentdeckt. Nach Schreibaktivität empfiehlt sich ein erneuter Scan.
7. [DISK_SPACE_INFORMATION](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/ns-fileapi-disk_space_information) unterscheidet tatsächliche Gesamtkapazität, tatsächlichen freien Platz und den für das aufrufende Konto verfügbaren Anteil. Die Multiplikationen mit der Größe einer Zuordnungseinheit sind auf Überlauf geprüft. Beim Rückfall auf [GetDiskFreeSpaceExW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdiskfreespaceexw) führt ein erkennbarer Kontingentkonflikt zu fehlenden Volumedaten. Die Dateianalyse bleibt möglich.

## API-Proben auf der Test-VM

Die PowerShell-7-Probe `tools/fsProbe.ps1` erzeugt einen neuen leeren Testordner und entfernt ausschließlich die dort selbst angelegten Objekte. Sie vergleicht die Größen mehrerer Informationsklassen. Sparse- und komprimierte Testströme werden vor dem Messen mit FlushFileBuffers aus dem Schreibcache übertragen. Dies betrifft ausschließlich die Testdatenerzeugung.

| NTFS-Probe | Logische Bytes | FileStandardInfo und FileStreamInfo, belegte Bytes |
| --- | ---: | ---: |
| Kleine residente Datei | 100 | 104 |
| Reguläre Datei | 9.000 | 12.288 |
| Sparse-Datei mit einem geschriebenen Byte | 1.048.576 | 65.536 |
| Komprimierter Nullblock | 524.288 | 0 |
| Hauptstrom mit benanntem Zusatzstrom | 10 | 16 + 12.288 |
| Zusatzstrom an einem Ordner | 9.333 im Zusatzstrom | 12.288 |

Die isolierten Messungen zeigen, weshalb das Runden auf ganze Cluster und die Verwendung von GetCompressedFileSizeW für alle Dateitypen die gesetzte Messdefinition verletzen würden. Die komprimierten und dünn belegten Testdateien stimmen zusätzlich mit der unabhängigen Messung überein.

### Schnellere Varianten

`tools/fsProfile.ps1` benötigt die lokalen Testdaten aus `tools/Benchmark.ps1 -Beispieldaten`, optional ergänzt durch `-Erzeugen 1`. Das Skript misst ausschließlich die eigens erzeugten Dateien und prüft lesend, welche Volumeabfragen das normale Benutzerkonto erlaubt. Für den Gerätehinweis StorageDeviceSeekPenaltyProperty lieferte das virtuelle Laufwerk den Win32-Fehler 31. Daraus folgt keine gesicherte Einordnung als SSD oder HDD.

Das Volume ließ sich im normalen Benutzerkontext mit GENERIC_READ nicht öffnen (Fehler 5). Ohne angeforderte Zugriffsrechte lieferten FSCTL_QUERY_USN_JOURNAL und eine auf acht Ausgabebytes beschränkte Fähigkeitsprobe von FSCTL_ENUM_USN_DATA auf dieser VM jeweils Fehler 1. Ein Auslesen fremder Namen war bei der Probe ausgeschlossen. Insbesondere belegt das Ergebnis keinen allgemein gültigen Berechtigungsfehler der einzelnen Steuercodes. [USN-Datensätze](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-usn_record_v2) enthalten zudem keine vollständige Zuordnung aller Datenströme je Name und keine vollständige Linkanzahl. Eine [Journal-Auflistung](https://learn.microsoft.com/en-us/windows/win32/fileio/walking-a-buffer-of-change-journal-records) kann die nötige Prüfung von Namen, Benutzerrechten und Größen am Handle nicht ersetzen. Eine solche Beschleunigung wird daher nicht angeboten.

Bei 50.000 NTFS-Dateien wurden drei Durchgänge je Variante auf demselben Handle mit rotierender Abfragereihenfolge gemessen. Der Median der Rundenmittel betrug 2.536 ns für FileBasicInfo + FileStandardInfo + FileIdInfo, 1.551 ns für [FileStatInformation](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/nf-ntifs-ntqueryinformationfile) und 2.371 ns für [FileAllInformation](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_all_information). Alle verglichenen Felder stimmten überein. Das Öffnen per Win32 im separaten Mikrotest kostete allein 14.096 ns. Die benannten Datenströme erfordern in jeder Variante eine eigene Abfrage. FileStatInformation bietet keine gleichwertige Prüfung auf das vorgemerkte Entfernen. Die untersuchten kombinierten Strukturen liefern für NTFS eine 64-Bit-Kennung. Andere Dateisysteme benötigen gegebenenfalls alle 128 Bit.

Ein getrennter A/B-Versuch mit vier Workern prüfte die Kombi-Abfragen jeweils anstelle der drei einzelnen Handle-Aufrufe auf lokalen NTFS-Dateien. Die übrigen Messregeln blieben gleich. Bei neun rotierenden Durchläufen mit 50.050 Einträgen betrugen die Mediane 425,07 ms (einzeln), 414,61 ms (Stat) und 415,32 ms (All). Die Variante „All“ und die Einzelabfrage wurden daraufhin auf 1.001.020 echten Einträgen in der Reihenfolge AB, BA, AB, BA gemessen.

| Lauf | Einzeln in ms | FileAllInformation in ms |
| --- | ---: | ---: |
| 1 | 8.098,72 | 8.103,99 |
| 2 | 8.126,01 | 7.897,07 |
| 3 | 7.903,99 | 7.899,53 |
| 4 | 7.868,83 | 7.845,28 |

Alle Summen und Anzahlen waren gleich. Die paarweise Differenz lag im Median bei etwa 14 ms, bei stark überlappenden Laufzeiten. Für diese geringe und schwankende Differenz lohnen sich ein separater 64-Bit-Sonderfall, zusätzlicher Puffer und aufwendigere Rückfallregeln nicht. Im Produkt bleiben die einzelnen Handle-Abfragen. Die Angaben sind Entwicklungsversuche zur Auswahl des Verfahrens. Die Messwerte des finalen Builds stehen im Prüfbericht.

