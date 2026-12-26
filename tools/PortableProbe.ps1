#requires -Version 7.4
# Reversible ACL on a newly created, isolated directory. No user or system changes.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$Archiv,
    [Parameter(Mandatory)][string]$Quelle
)
$ErrorActionPreference='Stop'
$identity=[Security.Principal.WindowsIdentity]::GetCurrent()
$principal=[Security.Principal.WindowsPrincipal]::new($identity)
if($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){
    throw 'Die portable Prüfung muss mit normalen Benutzerrechten laufen.'
}
$root=Split-Path -Parent $PSScriptRoot
$qa=Join-Path $root 'qa'
$null=[IO.Directory]::CreateDirectory($qa)
if([IO.File]::GetAttributes($qa) -band [IO.FileAttributes]::ReparsePoint){throw 'Kein indirekter Testbereich erlaubt.'}
$work=Join-Path $qa ('Portable-'+[Guid]::NewGuid().ToString('N'))
$dir=Join-Path $work 'Geräteprüfung ohne Schreibrechte ÄÖ'
$profilePath=Join-Path $work 'Leeres Profil'
$program=(Resolve-Path -LiteralPath $Exe).Path
$base=[IO.Path]::GetFileName($program)
$expected=(Get-FileHash -LiteralPath $program).Hash
$copy=Join-Path $dir $base
$null=New-Item -ItemType Directory -Path $work
$null=New-Item -ItemType Directory -Path $dir,$profilePath
if($Archiv){
    $archive=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Archiv).Path)
    try{
        $names=@($base,'Guide.md','Bedienung.md','Lizenzen.txt')
        if($archive.Entries.Count -ne $names.Count){throw 'Unerwartete Einträge im Portable-Archiv.'}
        foreach($item in $archive.Entries){
            if ($item.FullName -cnotin $names){throw "Unerwartete Datei im Portable-Archiv $($item.FullName)"}
            [IO.Compression.ZipFileExtensions]::ExtractToFile($item,(Join-Path $dir $item.FullName),$false)
        }
    }finally{$archive.Dispose()}
    foreach($name in 'Guide.md','Bedienung.md','Lizenzen.txt'){
        if ((Get-FileHash -LiteralPath (Join-Path $dir $name)).Hash -ne (Get-FileHash -LiteralPath (Join-Path $root "docs\$name")).Hash){
            throw "Abweichung in $name"
        }
    }
}else{
    [IO.File]::Copy($program,$copy,$false)
}
if ((Get-FileHash -LiteralPath $copy).Hash -ne $expected){throw 'Abweichende EXE nach dem Entpacken.'}
$original=Get-Acl -LiteralPath $dir
$rule=[Security.AccessControl.FileSystemAccessRule]::new($identity.User,[Security.AccessControl.FileSystemRights]::Write,
    [Security.AccessControl.InheritanceFlags]'ObjectInherit, ContainerInherit',[Security.AccessControl.PropagationFlags]::None,
    [Security.AccessControl.AccessControlType]::Deny)
$acl=Get-Acl -LiteralPath $dir
$acl.AddAccessRule($rule)
try {
    Set-Acl -LiteralPath $dir -AclObject $acl
    $denied=$false
    try {
        $f=[IO.File]::Open((Join-Path $dir 'Schreibprobe.tmp'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write)
        $f.Dispose()
    } catch [UnauthorizedAccessException] {$denied=$true}
    if(!$denied){throw 'Die Schreibsperre des Testverzeichnisses ist unwirksam.'}
    $denied=$false
    try {
        $f=[IO.File]::Open($copy,[IO.FileMode]::Open,[IO.FileAccess]::Write)
        $f.Dispose()
    } catch [UnauthorizedAccessException] {$denied=$true}
    if(!$denied){throw 'Die EXE ist noch zum Schreiben zu öffnen.'}
    $sourcePath=(Resolve-Path -LiteralPath $Quelle).Path
    & "$PSScriptRoot\Desktop.ps1" -Exe $copy -Language en -Source $sourcePath -FreshProfileDir $profilePath -OutDir $work -Steps 'ready=^Complete;expect=6,101 files;count=2;click=12;wait=350;count=101;selected=0;click=8;wait=300;count=2;shot=Portabel'
    if ((Get-FileHash -LiteralPath $copy).Hash -ne $expected){throw 'Datei nach dem Start geändert.'}
    [pscustomobject]@{
        NormalerToken=$true
        StartOrdner='Geräteprüfung ohne Schreibrechte ÄÖ'
        SchreibenVerweigert=$true
        Entwicklerpfade=$false
        ArchivEntpackt=[bool]$Archiv
        SHA256=$expected
        EintraegeInProfil=@(Get-ChildItem -LiteralPath $profilePath -Force).Count
    }
} finally {
    Set-Acl -LiteralPath $dir -AclObject $original
    $identity.Dispose()
}
