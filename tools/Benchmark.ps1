#requires -Version 5.1
<#
.SYNOPSIS
  Erzeugt isolierte NTFS-Testdaten oder misst Scanner und unabhängige Referenz.
.EXAMPLE
  .\tools\Benchmark.ps1 -Beispieldaten
.EXAMPLE
  .\tools\Benchmark.ps1 -Erzeugen 1 -Ziel gruppe -Durchlaeufe 3
.EXAMPLE
  .\tools\Benchmark.ps1 -Ziel alles -Durchlaeufe 3 -Ausgabe .\qa\ref\Messung.csv
.EXAMPLE
  .\tools\Benchmark.ps1 -Ziel alles -Durchlaeufe 3 -Abfragen
#>
[CmdletBinding()]
param(
    [switch]$Beispieldaten,
    [ValidateRange(0,20)][int]$Erzeugen = 0,
    [ValidateSet('los','gruppe','alles')][string]$Ziel = 'gruppe',
    [ValidateRange(1,100)][int]$Durchlaeufe = 3,
    [string]$Ausgabe,
    [switch]$Parallelitaet,
    [switch]$Abfragen,
    [switch]$OhneBuild
)

$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    if (-not $OhneBuild) {
        $cargo = 'cargo'
        if (-not (Get-Command $cargo -ErrorAction SilentlyContinue)) {
            $cargo = Join-Path $HOME '.cargo\bin\cargo.exe'
        }
        & $cargo build --locked --release --example reference
        if ($LASTEXITCODE -ne 0) { throw 'Release-Build der Messung fehlgeschlagen' }
    }

    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $exe = (Resolve-Path -LiteralPath (Join-Path $target 'release\examples\reference.exe')).Path
    if ($Beispieldaten) {
        & $exe daten
        if ($LASTEXITCODE -ne 0) { throw 'Beispieldaten konnten nicht angelegt werden' }
        & $exe soll
        if ($LASTEXITCODE -ne 0) { throw 'Referenzmessung der Beispieldaten fehlgeschlagen' }
        if (-not $Erzeugen) { return }
    }
    if ($Erzeugen) {
        & $exe bestand $Erzeugen
        if ($LASTEXITCODE -ne 0) { throw 'Neuer Lastbestand konnte nicht angelegt werden' }
    }

    $options = @{}
    if ($PSVersionTable.PSVersion.Major -lt 6) { $options.NoTypeInformation = $true }
    if ($Abfragen) {
        $raw = & $exe abfragen $Ziel $Durchlaeufe
        if ($LASTEXITCODE -ne 0) { throw 'Abfragemessung fehlgeschlagen' }
        $results = $raw | ConvertFrom-Csv -Delimiter ';'
        if ($results.Count -ne 9 * $Durchlaeufe) { throw 'Unvollstaendige Abfragemessung' }
        if ($Ausgabe) {
            $results | Export-Csv -LiteralPath $Ausgabe -Delimiter ';' -Encoding UTF8 -NoClobber @options
        }
        $results
        return
    }

    $rows = [Collections.Generic.List[object]]::new()
    $first = $null
    $fields = 'Dateien', 'Ordner', 'Identitaeten', 'Logisch', 'Belegt', 'Eindeutig', 'ADS', 'Ausgelassen'
    for ($i = 1; $i -le $Durchlaeufe; $i++) {
        # Eigener Prozess für jeden Lauf, Umkehr der Startreihenfolge pro Paar.
        $methods = if ($Parallelitaet) {
            'scanner-1','scanner-2','scanner-4','scanner-8','scanner-16','referenz'
        } else {
            'scanner','referenz'
        }
        if ($i % 2 -eq 0) { [Array]::Reverse($methods) }
        foreach ($method in $methods) {
            $raw = & $exe $method $Ziel
            if ($LASTEXITCODE -ne 0) { throw "Messung $method fehlgeschlagen" }
            $row = $raw | ConvertFrom-Csv -Delimiter ';'
            if (-not $row.Methode -or [long]$row.Dateien -lt 1000 -or [long]$row.Ausgelassen -ne 0) {
                throw 'Unvollstaendige Messung'
            }
            $batches = switch ($Ziel) {
                'los'    { 1 }
                'gruppe' { 50 }
                'alles'  {
                    if ([long]$row.Ordner % 51 -ne 0) { throw 'Unvollstaendige Gruppen' }
                    50 * ([long]$row.Ordner / 51)
                }
            }
            if ([long]$row.Dateien -ne 1000 * $batches -or
                [long]$row.Identitaeten -ne 999 * $batches -or
                [long]$row.Logisch -ne 17952330L * $batches) {
                throw 'Lastbestand stimmt nicht mit dem Sollmanifest ueberein'
            }
            if (-not $first) { $first = $row }
            foreach ($key in $fields) {
                if ($row.$key -ne $first.$key) { throw "Abweichung bei $key in $method, Lauf $i" }
            }
            $row | Add-Member -NotePropertyName Lauf -NotePropertyValue $i
            $row | Add-Member -NotePropertyName Ziel -NotePropertyValue $Ziel
            $rows.Add($row)
            Write-Host ("{0} {1} {2} ms, {3} Eintraege/s" -f $row.Methode,$i,$row.Zeit_ms,$row.Eintraege_s)
        }
    }
    if ($Ausgabe) {
        $rows | Export-Csv -LiteralPath $Ausgabe -Delimiter ';' -Encoding UTF8 -NoClobber @options
    }
    $rows
} finally {
    Pop-Location
}
