# RustyTree

**A portable disk space analyzer for Windows 11 x64.** Find large files, follow the folders that take up the most space, and compare scans to see what grew. The native Rust application runs with your current Windows permissions. No installation, separate runtime, account or telemetry.

[**Download RustyTree.exe**](./RustyTree.exe?raw=true) · [SHA-256](SHA256SUMS.txt) · [Quick guide](docs/Guide.md) · [Deutsche Anleitung](docs/Bedienung.md) · [Test report](docs/Pruefbericht.md)

![RustyTree showing the path lens and a sortable folder tree for a 400 GiB sample archive](docs/screenshots/Folders.png)

## Start in a folder

Open **RustyTree.exe** and press **Enter** to scan the selected drive. To scan only one folder, drag it onto the window, press **Ctrl+O** or paste a path with **Ctrl+L**. The first results appear while the rest of the scan continues.

**English is the default.** Choose **English → Deutsch** on the drive screen or **… → Language / Sprache → Deutsch** in a scan. The language changes immediately. Selecting English again clears the per-user preference.

| If you want to … | Use |
|---|---|
| Find a single large file at any depth | **Largest files**, then **Show in Explorer** |
| Find many small files that add up | **Follow largest branch** and the path lens |
| Find large logs modified in a date range | **Ctrl+F** and `*.log min:100MiB from:2026-01-01 to:2026-12-31` |
| Check whether hard links would keep space allocated | Select files or folders and press **Ctrl+P** |
| See what changed | Save a snapshot with **Ctrl+S** and compare it with a later scan |
| Explain a difference from Windows | Review **Issues** and open the status line for **Scan details** |

### How to read the path lens

In the screenshot, **Users** accounts for 240 GiB of the 400 GiB scan. **Ben** accounts for 120 GiB, so its segment takes up half of the Users bar. The figure on the right shows 30% of the entire scan. Hover over a segment or use **F6** and the arrow keys to see both shares and the exact byte count.

| [Zoomable treemap](docs/screenshots/Treemap.png) | [Snapshot comparison](docs/screenshots/Changes.png) |
|:---:|:---:|
| ![Treemap synchronized with the file table](docs/screenshots/Treemap.png) | ![Current and previous sizes with signed changes](docs/screenshots/Changes.png) |

[Search example](docs/screenshots/Search.png) · [Largest files](docs/screenshots/Largest.png) · [Deutsche Oberfläche](docs/screenshots/Deutsch.png)

## Measurements and privacy

- **Size** is the logical length of the main file stream. **Allocated** includes measured alternate streams. **Unique size** counts an allocation once per volume and file ID across hard links.
- An asterisk marks incomplete totals. Physical space that could become free is an estimate. Shared blocks, inaccessible folders and open files can affect it.
- Scanning is read-only. RustyTree skips directory links and avoids recalling online-only files. It does not delete files or run selected programs.
- Scans stay in memory until you save or export them. A `.tfg` snapshot is unencrypted and contains original paths. Anonymized exports retain sizes, timestamps and structure. Review them before sharing.

### Verify the executable

The repository includes a prebuilt **unsigned** Windows x64 executable. From the repository directory, compare its SHA-256 with the supplied checksum in PowerShell.

```powershell
$expected = (Get-Content -LiteralPath .\SHA256SUMS.txt -First 1).Split(' ')[0]
if ((Get-FileHash -LiteralPath .\RustyTree.exe -Algorithm SHA256).Hash -ne $expected) {
    throw 'RustyTree.exe checksum mismatch'
}
```

The checksum checks file integrity. For an independent check, build from the sources below. A source-only ZIP intentionally omits the prebuilt executable.

### Command line

```powershell
.\RustyTree.exe "C:\Projects"
.\RustyTree.exe --lang=de "C:\Projects"
.\RustyTree.exe --lang=en "D:\Scans\December.tfg"
```

A command-line language applies to that session only. Windows dialogs and system error messages may follow the operating system language.

## Build from source

Use the Rust MSVC toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml), MSVC x64 Build Tools and a Windows 11 SDK. Keep the hidden `.cargo` directory with the checkout. The default resource compiler path uses SDK 10.0.26100.0. Set the `RC` environment variable to the full path of `rc.exe` for another SDK.

```powershell
cargo build --release --locked --bin rustytree
.\target\release\rustytree.exe
```

### Tests and packaging

Run in **PowerShell 7.4+ x64** on a local NTFS volume with a normal, non-elevated interactive Windows account. The test tools use Rustfmt, Clippy, MSVC, `vswhere.exe`, Windows Explorer, and Windows UI Automation. Keep `TEMP` outside the project. Avoid semicolons in the test path.

```powershell
pwsh -NoLogo -NoProfile -File .\Build.ps1 -VerifyOnly
```

This creates isolated test data under `qa`, opens real program windows, tests both languages and the portable EXE in a read-only folder, validates package contents and rebuilds from the source ZIP. The verification build stays under `qa`. It is suitable for modified sources and for toolchains that produce different binaries.

For the exact release toolchain, omit `-VerifyOnly`. The script then requires a binary matching the test report and writes versioned artifacts under `dist`. Optional flags can be combined.

| Option | Effect |
|---|---|
| `-Offline` | Use an installed toolchain and cached Cargo dependencies. |
| `-WithLoadTest` | Generate or reuse 1,000,000 real NTFS file paths and 1,020 folders, compare against the reference scanner and run 20 cancellation cycles. Reserve at least 12 GiB free. |
| `-GitHub` | Create a local upload folder and a matching ZIP in `GitHub` after release verification. Nothing is uploaded. |

The source list is maintained in [tools/Quellen.txt](tools/Quellen.txt). The release evidence is listed in [tools/Nachweise.txt](tools/Nachweise.txt). The [test report](docs/Pruefbericht.md) documents the measured environment and limitations. Technical notes on the [measurement model](docs/Messmodell.md), [file system](docs/Dateisystem.md), [snapshot format](docs/Bestand.md) and [reference scanner](docs/Referenz.md) are in German.

## License

[MIT](LICENSE) · [Third-party notices](docs/Lizenzen.txt)
