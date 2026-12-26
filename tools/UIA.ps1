#requires -Version 5.1
param([string]$Exe = 'target\release\rustytree.exe')
$ErrorActionPreference = 'Stop'
$program = (Resolve-Path -LiteralPath $Exe).Path
$project = Split-Path -Parent $PSScriptRoot
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
$install = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $install) { throw 'MSVC x64 fehlt' }
$vc = (Get-ChildItem -LiteralPath (Join-Path $install 'VC\Tools\MSVC') -Directory |
    Sort-Object { [Version]$_.Name } -Descending | Select-Object -First 1).FullName
$sdk = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots').KitsRoot10
$version = (Get-ChildItem -LiteralPath (Join-Path $sdk 'Include') -Directory |
    Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'um\UIAutomation.h') } |
    Sort-Object { [Version]$_.Name } -Descending | Select-Object -First 1).Name
if (-not $version) { throw 'Windows SDK fehlt' }
$include = Join-Path $sdk "Include\$version"
$libraries = Join-Path $sdk "Lib\$version"
$area = Join-Path $project 'qa\ref'
$work = Join-Path $area ('UIA-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $work
$data = Join-Path $work 'Testdaten'
$copy = Join-Path $work 'Test RustyTree.exe'
$client = Join-Path $work 'UIA.exe'
$object = Join-Path $work 'UIA.obj'
$files = 'Bauteile\A.stp','Bauteile\B.stp','Bauteile\C.stp','Entwurf\Hauptentwurf.dwg'
try {
    $null = New-Item -ItemType Directory -Path "$data\Bauteile","$data\Entwurf"
    foreach ($file in $files) {
        $length = if ($file.StartsWith('Entwurf')) { 15360 } elseif ($file.EndsWith('A.stp')) { 13312 } else { 4096 }
        [IO.File]::WriteAllBytes((Join-Path $data $file), [byte[]]::new($length))
    }
    Copy-Item -LiteralPath $program -Destination $copy
    $options = @(
        '/nologo','/W4','/WX','/utf-8','/std:c++17','/EHsc','/permissive-','/DUNICODE','/D_UNICODE','/MT'
        '/external:W0',"/external:I$vc\include","/external:I$include\um","/external:I$include\ucrt","/external:I$include\shared","/external:I$include\winrt"
        "/Fo$object","/Fe$client","$PSScriptRoot\UIA.cpp",'/link',"/LIBPATH:$vc\lib\x64"
        "/LIBPATH:$libraries\um\x64","/LIBPATH:$libraries\ucrt\x64",'ole32.lib','user32.lib','oleaut32.lib','uiautomationcore.lib','uuid.lib'
    )
    & "$vc\bin\Hostx64\x64\cl.exe" @options
    if ($LASTEXITCODE) { throw "UIA-Client konnte nicht gebaut werden ($LASTEXITCODE)" }
    & $client $copy $data
    if ($LASTEXITCODE) { throw "Native UI-Automatisierung fehlgeschlagen ($LASTEXITCODE)" }
} finally {
    # Only remove files from this isolated run, never follow links or recurse.
    foreach ($p in @($copy,$client,$object) + @($files | ForEach-Object { Join-Path $data $_ })) {
        if ([IO.File]::Exists($p)) { [IO.File]::Delete($p) }
    }
    foreach ($p in "$data\Bauteile","$data\Entwurf",$data,$work) {
        if ([IO.Directory]::Exists($p)) { [IO.Directory]::Delete($p) }
    }
}
