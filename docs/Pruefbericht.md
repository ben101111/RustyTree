# RustyTree 1.1.0 · Windows 11 x64 release tests

26 December 2026 · Local Windows 11 virtual machine

**Result** — All ten acceptance cases passed. The release executable started as a standard user from the extracted portable archive. A clean rebuild from the source ZIP produced an identical executable. Across three pairs of runs on the same NTFS fixture, the scanner and the independent reference agreed on every measured total, including alternate streams and hard links.

**Kurzfassung** — RustyTree startet auf Englisch. Deutsch lässt sich im laufenden Programm wählen und bleibt beim nächsten Start aktiv. Alle zehn Abnahmefälle und 72 Rust-Tests bestanden. Die gemessenen Bytewerte stimmten mit der unabhängigen NTFS-Referenz überein. Die EXE ist nicht digital signiert. Die Messwerte gelten für die unten beschriebene VM.

| Release property | Verified value |
|---|---|
| Program | `RustyTree.exe` in the GitHub folder, identical to `RustyTree-1.1.0-x64.exe` in the distribution |
| Version and format | 1.1.0.0 · PE32+ AMD64 · Windows GUI · asInvoker · PerMonitorV2 · longPathAware |
| File size | 1,372,672 bytes (1.309 MiB) |
| SHA-256 | `3b3b11b3d0a8300b0f76ab0cd0fe1ff6dc943fcb2a546df571e8aebee326311f` |
| Authenticode | Unsigned. No approved signing certificate was provided. |
| Test inventory | 72 Rust tests passed, zero failed or ignored. Windows desktop, UI Automation, package, permission and performance tests ran separately. |

[Automated tests, toolchain and fixture records](metrics/Tests.txt) · [Executable, permissions, desktop timings, memory, queries and cancellation cycles](metrics/Desktop.json) · [Startup measurements](metrics/Startup.csv) · [NTFS measurements](metrics/Scan.csv)

## English and German on the same build

The first launch with no language preference showed **English**. Choosing **Deutsch** changed the current window. A separate process started in German. Choosing English removed the per-user language value and the next launch returned to English. A command-line override applies only for the current process. The automated test suite uses overrides to avoid changing the account's choice.

Thirteen language scenarios exercised the drive list, both language menus, keyboard focus, a running scan paused for the switch, folder and row selection, navigation history, treemap, group filters, file rankings, saved scans, comparisons, long names, diagnostics and error handling. A German snapshot was opened in English. English comma-separated CSV and JSON and German semicolon-separated CSV and JSON were checked, including anonymous reports. File names and Windows messages keep their original language. Existing version 1 snapshot files were opened without conversion.

The native UI Automation probe invoked the ranking command in each language, selected a row, read the path and lens, and verified the four headers and sixteen cells of a four-by-four fixture. The desktop tests opened the Windows folder picker, selected the largest file in Explorer, followed the largest branch, navigated back and checked keyboard access. The suite also exercised high contrast, dark and light themes, compact windows, 1366 × 768 and Full HD sizes, and the application's 100%, 125%, 150% and 200% layout settings. These are application-level scale tests on one VM.

The images below are actual window captures from invented snapshots. The times displayed within the offline snapshots belong to those fixtures.

| English folder view | German folder view |
|---|---|
| ![A 120 GiB folder accounts for 30 percent of the 400 GiB scan](screenshots/Folders.png) | ![Die gleiche Aufteilung auf Deutsch](screenshots/Deutsch.png) |

[Treemap](screenshots/Treemap.png) · [Largest files](screenshots/Largest.png) · [Filtered search](screenshots/Search.png) · [Changes](screenshots/Changes.png)

## Ten acceptance cases

| Case | Expected behavior | Observed result |
|---|---|---|
| 1. Folder versus file ranking | 100 × 10 MiB outweighs 700 MiB, and the 700 MiB file leads the file list. | The folder led at 1,000 MiB. The drawing led at 700 MiB. The total was exactly 1,782,579,200 bytes (1,700 MiB). |
| 2. Two hard links | Count both path lengths and allocate the physical contribution once. | 134,217,728 bytes logical and allocated by path, 67,108,864 unique. Ownership was stable across reordering and rescanning. |
| 3. Link outside the scan | A remaining outside link prevents a free-space credit. | Selecting the only visible name with a reported link count of two yielded an estimate of 0 bytes. |
| 4. Overlapping selections | Include a selected descendant once regardless of order. | The results matched the independent set calculation, including 256 selection sets over 96 identities. |
| 5. Sparse file | Report logical length and actual allocation independently. | The selected file had 17,179,869,215 logical bytes and 131,072 allocated and unique bytes. The GUI export matched the reference. |
| 6. Junction loop and broken target | Finish without multiplying the subtree and distinguish both links. | One 8,192-byte file counted once. Two issues were shown. Filtering and retrying the affected branch worked. |
| 7. Directory becomes inaccessible | Incomplete coverage must leave the size change unknown. | Denying NTFS listing rights made the scan incomplete. Three comparisons had unknown changes. Access was restored and rechecked. |
| 8. Opposing changes | Combine +250 MiB and −40 MiB. | +262,144,000 and −41,943,040 bytes produced +220,200,960 bytes (+210 MiB) at the common parent. |
| 9. Cancel and restart | Prevent stale data or status from a previous scan. | All 20 restarts ended with 101 files and two folders. Every second run started the new scan immediately after cancellation feedback. |
| 10. Remove a hard link and refresh | A branch refresh and a fresh full scan must agree. | The remaining name, link count, ownership and ancestor totals agreed, including changes to known links outside the refreshed branch. |

Additional tests covered compressed, hidden, changing, empty and extensionless files, Unicode, deep paths, 4,096 siblings, named streams, locks, ambiguous comparisons, corrupt and truncated snapshots, CSV formula handling, and anonymization. An early automation run failed to close an inactive information dialog. The test driver now sends the checked OK button's notification to its own dialog. The affected flow and the complete suite were rerun successfully.

## Measurement environment

- Windows 11 Enterprise Evaluation, build 26300, Hyper-V Microsoft Virtual Machine. The guest reported an Intel Core i5-14600KF, 16 logical processors, 48 GiB RAM and a 256 GiB virtual SAS disk. The system volume used NTFS. The host's physical media type was unknown.
- Standard, non-elevated interactive desktop. Rust 1.100.1, `x86_64-pc-windows-msvc`, MSVC 14.52.37025, Windows SDK 10.0.26100.0 and PowerShell 7.7.0. Locked offline release builds used a static C runtime, full LTO, a single codegen unit and overflow checks. No executable packer was used.
- Rustfmt and Clippy with warnings denied passed. The locked dependency graph contains `windows-sys` 0.61.2 and `windows-link` 0.2.1. Package hashes and license notices were checked. The PE import list contains Windows libraries and is included in the desktop record.
- Each timed scanner or reference run used a new process. Run order alternated within pairs. Windows file caches were left intact and could already contain metadata from fixture generation or earlier tests. The first run of a series is identified separately. These measurements do not establish cold-cache performance.

## Desktop performance

| Measurement | Goal | Observed |
|---|---|---|
| Standalone executable | Below 5 MiB preferred | 1.309 MiB |
| Usable main window | Warm start below 500 ms | First process 128.705 ms. Seven subsequent processes had a median of **111.081 ms**, range 64.210–172.442 ms. |
| Idle before first scan | Below 40 MiB private memory | **2.46 MiB** median across eight starts. Each 1.5-second idle sample measured 0 ms of added process CPU. |
| First local results | Within 1 s | At least two visible rows after **59.104 ms**. The GUI reached the final state after 8.457 s including deliberate pause and input tests. |
| One million indexed entries | Below 200 MiB additional private memory | **136.75 MiB** added, 139.29 MiB total private memory after scan and 150.27 MiB working set. Ranked list 148.36 MiB private. Peak process commit 175.57 MiB. |
| Input under load | p95 below 100 ms | 100 key movements during scanning at **31.673 ms** p95. Forty page movements at **31.557 ms** p95. Before compositor synchronization the values were 16.793 and 18.163 ms. |
| Cancellation feedback | Within 200 ms | Twenty samples, **60.280 ms** p95, 62.896 ms maximum. The final partial result in ten separately observed stops took at most 63.098 ms. |

The start timer includes launch, an available window with a selectable drive row, control updates and DWM synchronization. Input timing includes the focus or scroll change, redraw and desktop synchronization. The figures include polling overhead. Remote display transport is outside this measurement. Percentiles use the nearest rank rounded up.

Each of the 20 restarted small scans settled at 198 handles, four threads, 44 GDI and 58 USER objects. Private memory ranged from 2.66 to 4.08 MiB and ended at 3.57 MiB. The series showed no sustained increase in those counts. The ten stop measurements include processing of the partial result after the scanner workers returned.

**Separate index test.** A synthetic 108,199,646-byte snapshot contained 1,000,000 file names and 1,020 folders. Names averaged 18.545 UTF-16 code units with a maximum of 82. First rows appeared after 386.406 ms. The ranking took 432.908 ms, a search returning 50,001 matches took 181.670 ms and scrolling reached 31.493 ms p95. Loading added 134.85 MiB of private memory, with 155.13 MiB peak process commit across the views. In both million-entry tests, Back restored the top row index of 468.

## Real NTFS scan and independent reference

The isolated fixture contained 20 groups of 50 batches with 1,000 paths each. Each batch included a 16 MiB sparse file and a file with two hard-linked names and an alternate stream. File names were 16 UTF-16 code units long. The scan clock included identity reconciliation and aggregation. The serial reference traversed the same tree, queried file handles and stream metadata independently and deduplicated by volume and file index. It retained only totals. Process launch and writing the result row were outside the timed interval.

In all six processes the measured counts were exactly **1,000,000 file paths, 1,020 folders excluding the root, 999,000 distinct file identities and zero skipped entries**.

| Logical bytes | Allocated bytes by path | Unique allocated bytes | Named stream bytes in path allocation |
|---:|---:|---:|---:|
| 17,952,330,000 | 2,574,016,000 | 2,557,632,000 | 8,192,000 |

| Timing or process counter | RustyTree scanner | Independent serial reference |
|---|---:|---:|
| Run 1 (ms) | 7,942.155 | 35,714.660 |
| Run 2 (ms) | 7,950.916 | 35,692.384 |
| Run 3 (ms) | 8,018.222 | 35,883.020 |
| Median elapsed (s) | **7.951** | **35.715** |
| Median entries per second | 125,900 | 28,028 |
| Median CPU time (ms) | 29,359.375 | 35,531.250 |
| Median peak process commit (MiB) | 174.07 | 51.98 |
| Handles before and after each run | 73 → 73 | 73 → 73 |
| Other I/O operations | 4,011,230 | 8,048,201 |
| Other I/O bytes | 182,490,686 | 264,576,942 |

On this fixture the median elapsed time ratio was 4.49 to 1. The scanner used four local workers and returned a navigable index. Windows counted the metadata operations under other I/O, with zero regular read and write operations reported in the measurement window. Those counters do not measure physical disk traffic.

**Indexed queries.** Three runs per operation produced the following median times. Whole-list sorts of one million paths took 415.525 ms by name, 423.126 ms by size, 449.720 ms by share, 618.015 ms by type and 45.915 ms by path. Substring search (1,000 matches) took 104.457 ms, a combined filter (50 matches) 9.189 ms, wildcard search 115.990 ms and type grouping 77.267 ms. With drawing and synchronization included, the desktop ranking appeared after 474.702 ms and the 1,000-match search after 120.435 ms.

The index uses 104-byte nodes, a shared UTF-16 name store, compact tree links and on-demand paths. The scanner uses bounded batches and reusable buffers. The Windows list is virtualized. File count therefore does not require one window object per file. Measurements on other machines, storage devices or file distributions can differ substantially.

## Limits and test coverage

- A scan is an observation over time. Changes elsewhere in a tree may require a new full scan. Inaccessible areas are marked incomplete. Volume metadata, shadow copies, rights, server-side filtering and shared blocks can cause a difference between the OS volume total and the visible file totals. Estimated reclaimable bytes are conditional on all known links and other filesystem constraints.
- Both a real NTFS access denial and a real read-only program directory were exercised. Low-memory and disk-full paths, unavailable media, interrupted connections, cloud attributes and a blocked worker were simulated. No live system drive was filled. An unresponsive driver may take time to honor cancellation.
- No physical drive removal, live cloud provider, SMB interruption, separate storage quota, FAT32, exFAT, ReFS, physical mixed-DPI monitor switch or audio screen-reader test was available. UI Automation was tested programmatically. Only the listed Windows build and architecture were tested. The clean launch used an empty process profile and a system-only PATH under the existing standard user account. No new Windows account was created.
- The snapshot format stores paths in clear text. A checksum can detect accidental changes. It provides no publisher authentication. An anonymized export retains sizes, structure and timestamps. Review the content before sharing.
- Windows dialogs and operating-system error text can follow the system language. Existing file names, including names stored in older snapshots, are preserved verbatim.

## Packaging and reproduction

The release script compared the portable ZIP with the four originals, launched the extracted EXE in a directory with spaces and non-ASCII characters, and verified that writing to the program and folder was denied. The isolated profile directory stayed empty. It rebuilt the source archive in a fresh directory outside the working tree and compared the executable bytes. The release manifest covers the EXE, both ZIPs, this report and the ten linked evidence files. The GitHub folder contains the full source package plus `RustyTree.exe` and its independent `SHA256SUMS.txt`.

For an exact local reproduction with cached dependencies, an interactive Windows desktop, PowerShell 7.4 or newer and the pinned tools, run the following command at the project root.

```powershell
pwsh -NoLogo -NoProfile -File .\Build.ps1 -Offline -WithLoadTest -GitHub
```

The load test needs space for the separate real NTFS fixture. Reserve at least 12 GiB free. For a changed executable use `-VerifyOnly` in place of `-GitHub` to collect fresh results before updating the report. The regular release build checks the executable against the SHA-256 printed above. Rebuilding the upload folder refuses to overwrite a previous local copy. No files are sent to GitHub by the script.
