# Die Prüfung liest die fertige Datei. Sie führt die untersuchte EXE nicht aus.
[CmdletBinding()]
param(
    [Parameter(Mandatory, Position = 0)] [string]$Exe,
    [string]$Version
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$path = (Get-Item -LiteralPath $Exe -ErrorAction Stop).FullName
$product = (Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'assets\product.txt')).Trim()
if (-not $Version) {
    $cargo = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'Cargo.toml')
    $Version = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
}
if ($Version -notmatch '^\d+\.\d+\.\d+$' -or -not $product) {
    throw 'Produktname oder Versionsnummer fehlt.'
}
$version4 = "$Version.0"
$expectedName = "$product-$Version-x64.exe"

# Das geprüfte Paketset umfasst normale, transitive, Build- und Testabhängigkeiten.
# Bei Änderungen müssen Versionen, Lizenztexte und Prüfsummen erneut bewertet werden.
$cargoCommand = Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
$cargoPath = if ($cargoCommand) { $cargoCommand.Source } else { Join-Path $HOME '.cargo\bin\cargo.exe' }
$pins = @{
    'windows-sys'  = @('0.61.2', 'ae137229bcbd6cdf0f7b80a31df61766145077ddf49416a728b02cb3921ff3fc')
    'windows-link' = @('0.2.1',  'f0805222e57f7521d6a62e36fa9163bc891acd422f971defe97d64e70d0a4fe5')
}
$lock = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'Cargo.lock')
$entries = [regex]::Split($lock, '(?m)^\[\[package\]\]\s*$')
$license = (Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'docs\Lizenzen.txt')).Replace([string][char]13, '')
Push-Location -LiteralPath $root
try {
    $raw = & $cargoPath metadata --format-version 1 --all-features --locked --offline
    if ($LASTEXITCODE -ne 0) { throw "cargo metadata fehlgeschlagen ($LASTEXITCODE)." }
    $meta = $raw | ConvertFrom-Json
} finally {
    Pop-Location
}
$app = @($meta.packages | Where-Object { $_.id -eq $meta.resolve.root })
if ($app.Count -ne 1 -or $app[0].version -ne $Version -or $app[0].license -ne 'MIT' -or
    $meta.packages.Count -ne 3 -or $entries.Count -ne 4 -or
    -not $license.Contains('RustyTree Project') -or -not $license.Contains('UNICODE LICENSE V3') -or
    -not $license.Contains('LLVM Exceptions to the Apache 2.0 License')) {
    throw 'Cargo.lock, Produktversion oder Lizenzangaben prüfen.'
}
$archivesChecked = 0
foreach ($key in $pins.Keys) {
    $pkg = @($meta.packages | Where-Object { $_.name -ceq $key })
    $entry = @($entries | Where-Object { $_.Contains('name = "' + $key + '"') })
    $release, $checksum = $pins[$key]
    if ($pkg.Count -ne 1 -or $pkg[0].version -ne $release -or
        $pkg[0].source -ne 'registry+https://github.com/rust-lang/crates.io-index' -or
        $pkg[0].license -cne 'MIT OR Apache-2.0' -or $entry.Count -ne 1 -or
        -not $entry[0].Contains('checksum = "' + $checksum + '"') -or
        -not $license.Contains("$key $release")) {
        throw "Ungeprüfte Paketversion oder Lizenz für $key."
    }
    $crateDir = Split-Path -Parent $pkg[0].manifest_path
    $mit = (Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $crateDir 'license-mit')).Replace([string][char]13, '')
    if (-not $mit.Trim() -or -not $license.Contains($mit.Trim())) {
        throw "Die MIT-Lizenz von $key fehlt oder weicht von der lokalen Quelle ab."
    }
    # Cargo kann auch aus einem lokalen Vendor-Verzeichnis bauen. Nur bei
    # vorhandenen Registry-Archiven zusätzlich die .crate-Datei selbst prüfen.
    $origin = Split-Path -Parent $crateDir
    $src = Split-Path -Parent $origin
    if ((Split-Path -Leaf $src) -eq 'src') {
        $cache = Join-Path (Split-Path -Parent $src) ('cache\' + (Split-Path -Leaf $origin))
        $archive = Join-Path $cache "$key-$release.crate"
        if (Test-Path -LiteralPath $archive -PathType Leaf) {
            if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $checksum) {
                throw "Paketarchiv und Cargo.lock weichen für $key voneinander ab."
            }
            $archivesChecked++
        }
    }
}

# Eindeutige SDK- und MSVC-Pfade. Auch außerhalb einer Developer Shell nutzbar.
$programs = [Environment]::GetFolderPath('ProgramFilesX86')
$vswhere = Join-Path $programs 'Microsoft Visual Studio\Installer\vswhere.exe'
$dumpbin = $null
if (Test-Path -LiteralPath $vswhere -PathType Leaf) {
    $dumpbin = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' |
        Sort-Object -Descending | Select-Object -First 1
}
if (-not $dumpbin) { $dumpbin = (Get-Command dumpbin.exe -CommandType Application).Source }
$mt = Join-Path $programs 'Windows Kits\10\bin\10.0.26100.0\x64\mt.exe'
if ($env:RC -and (Test-Path -LiteralPath $env:RC -PathType Leaf)) {
    $sibling = Join-Path (Split-Path -Parent $env:RC) 'mt.exe'
    if (Test-Path -LiteralPath $sibling -PathType Leaf) { $mt = $sibling }
}
if (-not (Test-Path -LiteralPath $mt -PathType Leaf)) {
    $mt = (Get-Command mt.exe -CommandType Application).Source
}

# Den PE-Header binär prüfen. Die Sprache der installierten Build Tools ist egal.
# Siehe https://learn.microsoft.com/windows/win32/debug/pe-format
$image = [IO.File]::ReadAllBytes($path)
function Read-PeWord([int]$Offset) { [BitConverter]::ToUInt16($image, $Offset) }
function Read-PeDword([int]$Offset) { [BitConverter]::ToUInt32($image, $Offset) }
if ((Read-PeWord 0) -ne 0x5A4D) { throw 'DOS-Kennung fehlt.' }
$pe = Read-PeDword 0x3c
if ($pe -lt 64 -or $pe + 264 -gt $image.Length -or (Read-PeDword $pe) -ne 0x4550) {
    throw 'Ungültiger PE-Header.'
}
$flags = Read-PeWord ($pe + 22)
$opt = $pe + 24
if ((Read-PeDword ($opt + 108)) -lt 15 -or (Read-PeWord ($pe + 20)) -lt 232 -or
    (Read-PeWord ($pe + 4)) -ne 0x8664 -or (Read-PeWord $opt) -ne 0x20b -or
    (Read-PeWord ($opt + 68)) -ne 2 -or ($flags -band 0x2002) -ne 2 -or
    (Read-PeDword ($opt + 224)) -ne 0) {
    throw 'Eine native PE32+-Windows-GUI-EXE für AMD64 wird erwartet.'
}
$auth = Get-AuthenticodeSignature -LiteralPath $path
if ($auth.Status -ne 'NotSigned' -or (Read-PeDword ($opt + 144)) -ne 0) {
    throw "Unerwarteter Signaturstatus $($auth.Status). Für diesen Build ist kein Zertifikat freigegeben."
}
$info = [Diagnostics.FileVersionInfo]::GetVersionInfo($path)
if ($info.ProductName -cne $product -or $info.InternalName -cne $product -or
    $info.OriginalFilename -cne $expectedName -or $info.FileVersion -cne $version4 -or
    $info.ProductVersion -cne $Version -or $info.IsDebug -or
    -not $info.FileDescription.StartsWith($product, [StringComparison]::Ordinal)) {
    throw "Versionsressource stimmt nicht mit $expectedName überein."
}

# Die Icon-Gruppe in .rsrc auslesen, ohne Shell- oder Symbolcache zu verwenden.
$rva = Read-PeDword ($opt + 128)
$limit = Read-PeDword ($opt + 132)
$base = $null
$section = $opt + (Read-PeWord ($pe + 20))
for ($i = 0; $i -lt (Read-PeWord ($pe + 6)); $i++) {
    $start = Read-PeDword ($section + 12)
    $length = Read-PeDword ($section + 16)
    if ($rva -ge $start -and $rva + $limit -le $start + $length) {
        $base = (Read-PeDword ($section + 20)) + $rva - $start
        break
    }
    $section += 40
}
if ($null -eq $base -or $base + $limit -gt $image.Length) { throw 'Ressourcensektion fehlt.' }
function Read-ResourceOffset([int]$Directory, [int]$Id, [bool]$Subdirectory) {
    if ($Directory -lt 0 -or $Directory + 16 -gt $limit) { throw 'Ungültiges Ressourcenverzeichnis.' }
    $pos = $base + $Directory
    $named = Read-PeWord ($pos + 12)
    $numbered = Read-PeWord ($pos + 14)
    for ($j = 0; $j -lt $numbered; $j++) {
        $entry = $pos + 16 + 8 * ($named + $j)
        if ($entry + 8 -gt $base + $limit) { throw 'Ungültiger Ressourceneintrag.' }
        if ($Id -eq -1 -or (Read-PeDword $entry) -eq $Id) {
            $value = Read-PeDword ($entry + 4)
            if (($value -ge 2147483648) -ne $Subdirectory) { throw 'Ungültiger Ressourcentyp.' }
            return $value -band 0x7fffffff
        }
    }
    throw "Ressource $Id fehlt."
}
$groups = Read-ResourceOffset 0 14 $true
$language = Read-ResourceOffset $groups 1 $true
$data = $base + (Read-ResourceOffset $language -1 $false)
$group = $base + (Read-PeDword $data) - $rva
$size = Read-PeDword ($data + 4)
if ($group -lt $base -or $group + $size -gt $base + $limit -or $size -lt 6 -or
    (Read-PeWord ($group + 2)) -ne 1) { throw 'Ungültige Symbolgruppe.' }
$count = Read-PeWord ($group + 4)
if (6 + 14 * $count -gt $size) { throw 'Die Symbolgruppe ist unvollständig.' }
$icons = Read-ResourceOffset 0 3 $true
$sizes = for ($i = 0; $i -lt $count; $i++) {
    $item = $group + 6 + 14 * $i
    if ($image[$item] -ne $image[$item + 1]) { throw 'Ein Symbol ist nicht quadratisch.' }
    $icon = Read-ResourceOffset $icons (Read-PeWord ($item + 12)) $true
    $bitmap = $base + (Read-ResourceOffset $icon -1 $false)
    if ((Read-PeDword ($bitmap + 4)) -ne (Read-PeDword ($item + 8))) {
        throw 'Symbol und Gruppenangabe haben unterschiedliche Größen.'
    }
    if ($image[$item] -eq 0) { 256 } else { [int]$image[$item] }
}
if (16 -notin $sizes -or 256 -notin $sizes) { throw 'Symbole für 16 und 256 Pixel fehlen.' }

# /IMPORTS zeigt auch verzögert geladene Bibliotheken. Dynamische Aufrufe
# über LoadLibrary bleiben Gegenstand der Quelltext- und Laufzeitprüfung.
$listing = & $dumpbin /nologo /nopdb /errorreport:none /imports $path
if ($LASTEXITCODE -ne 0) { throw "dumpbin fehlgeschlagen ($LASTEXITCODE)." }
$imports = @($listing | ForEach-Object {
    if ($_ -match '^\s*([a-z0-9_.-]+\.dll)\s*$') { $Matches[1].ToLowerInvariant() }
} | Sort-Object -Unique)
if ('kernel32.dll' -notin $imports -or 'user32.dll' -notin $imports) {
    throw 'Die Importtabelle konnte nicht vollständig gelesen werden.'
}
$system = @(
    'advapi32','bcrypt','bcryptprimitives','combase','comctl32','comdlg32',
    'd2d1','dwmapi','dwrite','gdi32','kernel32','kernelbase','ntdll','ole32',
    'oleacc','oleaut32','propsys','psapi','rpcrt4','shcore','shell32','shlwapi',
    'uiautomationcore','user32','uxtheme','version','windowscodecs'
)
foreach ($dll in $imports) {
    if ($dll -match '^(msvcr|msvcp|vcruntime|concrt|ucrtbase|api-ms-win-crt-|std-)') {
        throw "Separate Laufzeitbibliothek importiert ($dll)."
    }
    if ($dll -notmatch '^api-ms-win-core-[a-z0-9-]+\.dll$' -and
        [IO.Path]::GetFileNameWithoutExtension($dll) -notin $system) {
        throw "Unerwarteter Import ($dll). Vor Freigabe prüfen."
    }
}

# mt.exe liest die eingebettete Manifestressource 1. Eigene Temp-Datei auch
# im Fehlerfall entfernen. XML ohne DTD oder externe Referenzen laden.
$temp = [IO.Path]::GetTempFileName()
try {
    $details = & $mt -nologo "-inputresource:$path;#1" "-out:$temp"
    if ($LASTEXITCODE -ne 0) { throw "Manifest konnte nicht gelesen werden. $details" }
    $settings = [Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $reader = [Xml.XmlReader]::Create($temp, $settings)
    $xml = [Xml.XmlDocument]::new()
    $xml.XmlResolver = $null
    try { $xml.Load($reader) } finally { $reader.Dispose() }
} finally {
    Remove-Item -LiteralPath $temp -Force -ErrorAction Stop
}
$ns = [Xml.XmlNamespaceManager]::new($xml.NameTable)
$ns.AddNamespace('asm', 'urn:schemas-microsoft-com:asm.v1')
$ns.AddNamespace('v3', 'urn:schemas-microsoft-com:asm.v3')
$ns.AddNamespace('ws', 'http://schemas.microsoft.com/SMI/2016/WindowsSettings')
function Get-ManifestNode([string]$Xpath) {
    $nodes = $xml.SelectNodes("/asm:assembly/$Xpath", $ns)
    if ($nodes.Count -ne 1) { throw "Manifestangabe fehlt oder ist mehrdeutig ($Xpath)." }
    return $nodes.Item(0)
}
$id = Get-ManifestNode 'asm:assemblyIdentity'
$common = Get-ManifestNode "asm:dependency/asm:dependentAssembly/asm:assemblyIdentity[@name='Microsoft.Windows.Common-Controls']"
$token = Get-ManifestNode 'v3:trustInfo/v3:security/v3:requestedPrivileges/v3:requestedExecutionLevel'
$dpi = Get-ManifestNode 'v3:application/v3:windowsSettings/ws:dpiAwareness'
$long = Get-ManifestNode 'v3:application/v3:windowsSettings/ws:longPathAware'
if ($id.GetAttribute('name') -cne $product -or $id.GetAttribute('version') -cne $version4 -or
    $id.GetAttribute('processorArchitecture') -ne 'amd64' -or
    $common.GetAttribute('version') -ne '6.0.0.0' -or
    $common.GetAttribute('publicKeyToken') -ne '6595b64144ccf1df' -or
    $token.GetAttribute('level') -cne 'asInvoker' -or $token.GetAttribute('uiAccess') -ne 'false' -or
    $dpi.InnerText.Trim() -ne 'PerMonitorV2' -or $long.InnerText.Trim() -ne 'true') {
    throw 'Manifestangaben weichen vom erwarteten Windows-11-Build ab.'
}
[pscustomobject]@{
    Datei = [IO.Path]::GetFileName($path)
    Bytes = $image.Length
    SHA256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
    Format = 'PE32+ AMD64, Windows GUI'
    Produkt = $info.ProductName
    Version = $info.FileVersion
    Signatur = [string]$auth.Status
    Symbole = $sizes -join ', '
    Manifest = 'asInvoker, uiAccess=false, Common-Controls 6, PerMonitorV2, longPathAware'
    Importe = $imports -join ', '
    Pakete = "windows-sys 0.61.2, windows-link 0.2.1, MIT, $archivesChecked lokale Paketarchive geprüft"
}
