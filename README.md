# Tiefgang 1.0.0 für Windows 11 x64

Tiefgang analysiert lokale oder ausdrücklich gewählte Netzwerkpfade mit den Rechten des aufrufenden Prozesses. Die eigenständige EXE verwendet native Win32-Steuerelemente, eine virtuelle Liste, GDI und die statisch gebundene MSVC-Laufzeit. Ein Aufruf mit einem absoluten Ordnerpfad oder einer `.tfg`-Bestandsdatei öffnet die Quelle direkt.

[Kurzanleitung](docs/Bedienung.md) · [Prüfbericht](docs/Pruefbericht.md) · [Messregeln](docs/Messmodell.md) · [Dateisystem](docs/Dateisystem.md) · [Bestände und Berichte](docs/Bestand.md) · [Lizenztexte](docs/Lizenzen.txt)

## Programm bauen

Den Quellenordner auf eine lokale NTFS-Partition entpacken. Erforderlich sind die in `rust-toolchain.toml` festgelegte Rust-Version mit Rustfmt und Clippy, die MSVC-x64-Build-Tools und ein Windows-11-SDK einschließlich Ressourcencompiler. Für die automatisierte Prüfung sind außerdem PowerShell 7.4 oder neuer in der x64-Fassung, ein interaktiver Desktop mit Windows Explorer sowie `vswhere.exe` aus dem Visual-Studio-Installer erforderlich. Keine Administratorrechte verwenden.

Die Referenzumgebung hat Rust 1.100.1 für `x86_64-pc-windows-msvc`, Visual Studio Build Tools 18 mit MSVC 14.52.37025, Windows SDK 10.0.26100.0 und PowerShell 7.7.0. Andere Linker und SDK-Versionen können eine andere Binärdatei erzeugen. Das Lockfile legt die beiden Pakete fest. Die fertige EXE benötigt keine dieser Entwicklungswerkzeuge.

Der Ressourcencompiler wird standardmäßig im SDK 10.0.26100.0 gesucht. Bei einem abweichenden Windows-11-SDK den absoluten Programmpfad vor dem Aufruf setzen. Zum Beispiel für die Referenzversion

```powershell
$env:RC = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'
```

Neben `rc.exe` wird `mt.exe` für die Manifestkontrolle verwendet. Die isolierte Quellprüfung benötigt ein temporäres Verzeichnis außerhalb des Projekts, damit Cargo keine Einstellungen des Ursprungsprojekts übernimmt.

Im Stammordner genügt für den normalen Anwendungsbuild

```powershell
cargo build --release --locked --bin tiefgang
```

Das Ergebnis liegt als `target\release\tiefgang.exe` vor. Die lokalen Compileroptionen stehen in `.cargo/config.toml`. Bei erstmaligem Einsatz mit Rustup müssen Toolchain und Pakete verfügbar sein. Für bereits gefüllte Caches kann `--offline` ergänzt werden.

## Abnahme mit einem Aufruf

```powershell
pwsh -NoLogo -NoProfile -File .\Build.ps1 -MitLastmessung
```

Für eine Wiederholung ohne Abruf durch Cargo den Schalter `-Offline` ergänzen. Die Freigabe wurde mit `-Offline -MitLastmessung` geprüft. Während der Oberflächenprüfung die gestarteten Fenster und den kurz geöffneten Explorer in Ruhe lassen. Der Projektpfad darf für das Testprotokoll kein Semikolon enthalten. Die Testdaten enthalten bewusst sehr lange Dateinamen.

- Der Lauf verwendet einen neuen Ordner unter `qa\Bau-…`, prüft Formatierung, Clippy mit Warnungen als Fehler, alle optimierten Rust-Tests, Paketversionen, Lizenztexte, PE-Format, Manifest, Icon, Version und importierte DLLs.
- Er erstellt beide ZIPs aus ausdrücklich aufgelisteten Dateien, entpackt sie getrennt und prüft jeden Inhalt per SHA-256. Ein zweiter, frischer Release-Build aus dem entpackten Quellarchiv muss bytegleich sein. Anschließend wird die entpackte EXE unter anderem in einem schreibgeschützten Umlaute-Ordner, über Windows UI Automation und mit den echten Fenstern und Dialogen geprüft.
- `-MitLastmessung` ergänzt 1.000.000 reale Dateipfade unter `qa\ref\Bestand`, drei Messpaare mit unabhängiger Referenz, Abfragemessungen und 20 Scan-/Abbruch-/Neustartzyklen. Der Generator prüft vorab rund 10 GiB freien Platz und kontrolliert während der Erzeugung die Reserve. Zeit und Speicher für die beiden Builds und die weiteren Daten kommen hinzu. Einen vollständigen vorhandenen Lastbestand verwendet die Messung erneut. Andere vorhandene Ordner dieses Namens werden nicht überschrieben. Ohne den Schalter entfallen diese großen NTFS-Messungen. Die kleine echte Testsammlung und die synthetische Million bleiben Bestandteil des Ablaufs.
- `-Pruefstand` führt die Prüfung für eigene Änderungen oder bei abweichender Toolchain ohne Zuordnung zum historischen Bericht aus. Die Ergebnisse verbleiben im neu angelegten Prüfordner. Die normale Paketierung kontrolliert die EXE-Prüfsumme gegen den beigefügten Bericht und legt die geprüften Dateien in `dist` ab. Bei abweichenden vorhandenen Lieferdateien stoppt der Kopiervorgang.
- Exitcode 0 bezeichnet Erfolg. 1 steht für Voraussetzungen oder Quellen, 2 für Werkzeuge und statische Prüfung, 3 für Rust-Tests, 4 für Build und Programmprüfung, 5 für Archive, 6 für den Wiederaufbau, 7 für Testdaten, 8 für den Portabilitätstest, 9 für Bedienung, 10 für Messungen der gestarteten Anwendung, 11 für den echten Großtest, 12 für Übergabe und Hashkontrolle.
- Zur Nachprüfung bleiben lokale Daten und Protokolle unter `qa`. Sie gehören nicht ins Release. Der Fall `07-Verweise` enthält auch eine Rückverbindung zum eigenen Testordner. Bei der Bereinigung nur selbst erzeugte Prüfobjekte entfernen und keine Verzeichnisverweise verfolgen.

## Aufbau und gezielte Wiederholung

| Bereich | Einstieg |
|---|---|
| Markenname und Symbole | `assets/product.txt`, `assets/icon.rs`, `build.rs` |
| Laufwerke und Metadaten | `src/fs.rs` und `src/fs/` |
| Paralleler Scan und Zweigaktualisierung | `src/scan.rs` |
| Index, Zuordnung und Auswahlrechnung | `src/model.rs` |
| Tabellen, Filter, Segmente und Flächen | `src/query.rs`, `src/filter.rs`, `src/lens.rs` |
| Offline-Daten, Vergleich und Export | `src/archive.rs` und `src/archive/` |
| Oberfläche und Texte | `src/ui/`, `src/ui/de.rs`, `src/de.rs` |
| Sollwerte und unabhängige Messungen | [Referenz](docs/Referenz.md), `tests/groundtruth/`, `tools/Benchmark.ps1` |
| Zusätzliche Entwicklungsversuche nach Erzeugung einer Lastgruppe | `tools/Pufferprobe.ps1`, `tools/Linktest.ps1` |
| Generierte große Indizes | [Labor](docs/Labor.md), `examples/labor.rs` |
| Varianten und Geometrie | [Entwurf](docs/Entwurf.md), `tools/Entwurf.ps1` |

`tools/Quellen.txt` bestimmt den Inhalt des Quellarchivs. `tools/Nachweise.txt` listet veröffentlichte Messdaten und Bildschirmfotos auf. Neue erforderliche Dateien bei Änderungen dort ergänzen. Die Testwerkzeuge, Konsolenprogramme und erzeugten Prüfobjekte sind für den Einsatz der portablen Anwendung entbehrlich.
