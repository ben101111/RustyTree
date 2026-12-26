# Windows 11 / PowerShell 7. Nur im Quellverzeichnis verwenden.
# Vorher .\tools\Benchmark.ps1 -Beispieldaten und optional -Erzeugen 1 ausführen.
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $cargo = 'cargo'
    $compiler = 'rustc'
    if (-not (Get-Command $cargo -ErrorAction SilentlyContinue)) {
        $cargo = Join-Path $HOME '.cargo\bin\cargo.exe'
        $compiler = Join-Path $HOME '.cargo\bin\rustc.exe'
    }
    $json = & $cargo build --offline --locked --release --lib --message-format json
    if ($LASTEXITCODE -ne 0) { throw 'Release-Build der Bibliothek fehlgeschlagen' }
    $deps = $json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.reason -eq 'compiler-artifact' }
    $windows = ($deps | Where-Object { $_.target.name -eq 'windows_sys' }).filenames | Where-Object { $_ -like '*.rlib' } | Select-Object -First 1
    $link = ($deps | Where-Object { $_.target.name -eq 'windows_link' }).filenames | Where-Object { $_ -like '*.rlib' } | Select-Object -First 1
    if (-not $windows -or -not $link) { throw 'Bibliothekspfad fehlt' }
    $libs = Split-Path -Parent $link
    $exe = Join-Path ([IO.Path]::GetTempPath()) ("fsProfile-" + [Guid]::NewGuid().ToString("N") + ".exe")
    try {
        & $compiler --edition 2024 -Dwarnings -Cpanic=abort -Copt-level=3 -Ctarget-feature=+crt-static --extern "windows_sys=$windows" -L "dependency=$libs" -o $exe tools/fsProfile.rs
        if ($LASTEXITCODE -ne 0) { throw 'Profiling-Build fehlgeschlagen' }
        & $exe
        if ($LASTEXITCODE -ne 0) { throw 'Profiling-Aufruf fehlgeschlagen' }
    } finally {
        if (Test-Path -LiteralPath $exe) { Remove-Item -LiteralPath $exe }
    }
} finally {
    Pop-Location
}
