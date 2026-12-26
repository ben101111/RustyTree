# RustyTree · Quick guide

RustyTree is a portable disk space analyzer for Windows 11 x64. Start the EXE with your normal Windows account. Scanning is read-only and requires no installation, service, separate runtime or internet connection.

## Change language

English is the default. Choose **English → Deutsch** on the drive screen, or open **… → Language / Sprache → Deutsch** in any view. To switch back, choose **Deutsch → English** or **… → Sprache / Language → English**. RustyTree keeps the current scan, path and selection. Windows dialogs, system errors and actual file names keep their own language.

Choosing German saves one value under `HKEY_CURRENT_USER\Software\RustyTree`. Choosing English clears the `Language` value. No preference is written on an ordinary first launch. To override the language for one session, put `--lang=en` or `--lang=de` before the optional path. A session override also keeps menu changes temporary.

## Find what is taking space

1. Press **Enter** to scan the selected drive. To limit the scan, drop a folder on the window, press **Ctrl+O** to browse, or use **Ctrl+L** to enter a path such as `C:\Projects` or `\\server\share`.
2. Choose **Largest files** to see individual files across all levels of the current folder. The largest result is selected. Use **Show in Explorer** or **Ctrl+E** to reveal it. Press **Enter** to locate it in the tree.
3. Choose **Follow largest branch** to find where many files add up. **Alt+Left** returns to the previous selection and scroll position.

In the **path lens**, each bar represents one folder. The next bar expands the chosen segment to the full width. For example, a 120 GiB folder inside a 240 GiB parent fills half of its parent's bar. In a 400 GiB scan its share on the right is 30%. Hover or press **F6** and use the arrow keys to see both percentages and the exact bytes. **More** collects small segments. **Files here** opens the files directly in the folder. The button at the right of the tabs cycles through compact, hidden and full views.

Single-click to select. Double-click or press **Enter** to enter a folder. The arrow at the left of the row expands it in place. Enter on a file in the tree shows measurement details. RustyTree does not run or delete selected files.

## Read the numbers

| Column | Meaning |
|---|---|
| Size | Logical length of the main data stream per visible file path. |
| Allocated | Space assigned by the file system, including measured alternate streams. Multiple hard links can count the same allocation more than once. |
| Unique size | Allocation counted once per volume and file ID. The first path in native UTF-16 order receives the contribution, independent of sorting. A second link can show 0 B. |
| In folder | Share of the immediate parent. File type and age groups use their file total. |

The initial metric favors unique size when identity coverage is sufficient. Choose **… → Exact bytes** for integers. A star marks an incomplete total, a dash marks an unknown value or undefined share, and an ellipsis indicates a branch still being scanned. RustyTree skips directory links and avoids actions that would download cloud files.

**Issues** lists affected paths and causes. Filter by text, press **Enter** to inspect the impact and use **Shift+F5** to retry the affected folder. Click the status line after a scan for **Scan details**. On a volume scan the signed difference is volume usage minus measured unique allocation. Metadata, snapshots, access gaps and concurrent changes can contribute to it.

## Search, compare and export

- Press **Ctrl+F**, enter a query and press **Enter**. Try `*.log path:"Old Projects" min:1MiB max:2GiB from:2026-01-01 to:2026-12-31`. Use `ext:pdf,jpg` for a set of extensions, `ext:none` for files without one and `ext:.none` for a literal extension named `none`. Asterisk matches any number of characters. Question mark matches one. Dates use last modification times in UTC and include both days. English and German filter keys work in both languages.
- **File types** and **Age** open the associated files. Click a heading to sort. Drag the divider to resize. Add fields via **… → Columns**. In the **Treemap**, click or use the arrow keys to select the matching row. Press **Enter** to zoom in and **Alt+Up** to zoom out. On narrow screens, use the arrow next to **Largest files** for more views.
- **Ctrl+P** checks a selection without changing any files. Nested folders count once. Remaining hard links and unknown values reduce the estimate. Shared blocks, deduplication and open handles can affect how much space actually becomes available.
- **Ctrl+S** saves a finished scan, including any gaps, as a local `.tfg` snapshot. Open the current scan first, then choose **… → Compare with earlier snapshot**. **Largest growth** ranks changes by their signed difference. **Largest now** ranks current files. Parent deltas already include child deltas. A missing measurement is marked unknown.
- **… → Export** writes a new CSV or JSON file for the view, selection or scan. English CSV uses a comma, German CSV uses a semicolon. JSON field names also follow the language selected at export. Anonymization removes original paths and free-text issues. Sizes, timestamps and structure remain visible. Review any report before sharing. Snapshot files include full paths and are unencrypted.

## Keyboard and limits

**F10** opens the menu. **Shift+F10** opens the context menu. **Ctrl+C** copies paths. **Alt+Enter** opens Windows properties. **F5** starts a fresh scan. **Alt+Right** moves forward. **Esc** requests cancellation or exits an editor. Pausing and resuming keeps the scan in memory.

A cancelled scan leaves a marked partial result. Cancelling a branch refresh keeps the previous result. If hard links outside the branch cannot be reconciled, RustyTree checks the full scan root. Use F5 to capture unrelated changes. Network I/O can remain pending in a driver while a new local scan starts. An offline snapshot can be analyzed and exported without contacting the saved paths. Shell operations and rescanning need a live source.

For the German instructions see [Bedienung.md](Bedienung.md). License notices are in [Lizenzen.txt](Lizenzen.txt).
