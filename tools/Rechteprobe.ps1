#requires -Version 7.4
# Die Änderung betrifft genau das Auflistungsrecht auf einem neu angelegten
# Testordner ohne Vererbung. Der Originalzustand wird auch bei Fehlern gesetzt.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference='Stop'
$program=(Resolve-Path -LiteralPath $Exe).Path
$desktop=Join-Path $PSScriptRoot 'Desktop.ps1'
$qa=Join-Path (Split-Path -Parent $PSScriptRoot) 'qa'
$null=[IO.Directory]::CreateDirectory($qa)
if([IO.File]::GetAttributes($qa) -band [IO.FileAttributes]::ReparsePoint -or $qa.Contains(';')){
    throw 'Kein indirekter Testbereich oder Semikolon im Prüfpfad erlaubt.'
}
$work=Join-Path $qa ('Lesetest-'+[Guid]::NewGuid().ToString('N'))
$source=Join-Path $work 'Quelle'
$folder=Join-Path $source 'Geschützt'
$file=Join-Path $folder 'Plan.dat'
$before=Join-Path $work 'Vorher.tfg'
$out=Join-Path $work 'Vergleich.json'
foreach($dir in $work,$source,$folder){
    $null=New-Item -ItemType Directory -Path $dir
}
$stream=[IO.File]::Open($file,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write)
try{$stream.SetLength(1048576)}finally{$stream.Dispose()}
$identity=[Security.Principal.WindowsIdentity]::GetCurrent()
$rule=[Security.AccessControl.FileSystemAccessRule]::new($identity.User,[Security.AccessControl.FileSystemRights]::ListDirectory,
    [Security.AccessControl.InheritanceFlags]::None,[Security.AccessControl.PropagationFlags]::None,
    [Security.AccessControl.AccessControlType]::Deny)
$original=Get-Acl -LiteralPath $folder
$limited=Get-Acl -LiteralPath $folder
$limited.AddAccessRule($rule)
$null=& $desktop -Exe $program -Language de -Source $source -OutDir $work -Steps "ready=Fertig;expect=6,1 Datei.*1 Ordner;cmd=32;wait=500;filename=$before;ok;wait=230"
if(![IO.File]::Exists($before)){throw 'Stand vor der Rechteänderung fehlt.'}
try{
    Set-Acl -LiteralPath $folder -AclObject $limited
    $denied=$false
    try{$null=[IO.Directory]::GetFileSystemEntries($folder)}
    catch [UnauthorizedAccessException] {$denied=$true}
    if(!$denied){throw 'Auflisten im Testverzeichnis weiterhin möglich.'}
    $null=& $desktop -Exe $program -Language de -Source $source -OutDir $work -Steps "ready=Unvollständig;expect=30,1 Hinweis;cmd=33;wait=460;filename=$before;rows=3;shot=Rechte;cmd=41;choose=1;choose=4;wait=460;filename=$out;ok;wait=230"
    $report=Get-Content -Raw -Encoding utf8 -LiteralPath $out | ConvertFrom-Json
    if(!$report.ScanUnvollstaendig -or !$report.PfadeAnonymisiert -or $report.Eintraege.Count -ne 3 -or
       @($report.Eintraege | Where-Object {$_.Aenderung -ne 'Unklar' -or $null -ne $_.DeltaBytes}).Count -or
       @($report.Eintraege | Where-Object {$_.Art -eq 'Datei' -and $_.LogischBytes -eq 1048576}).Count -ne 1){
        throw 'Bei fehlenden Rechten müssen die Differenzen für Datei, Ordner und Wurzel offen bleiben.'
    }
}finally{
    Set-Acl -LiteralPath $folder -AclObject $original
    $identity.Dispose()
}
if([IO.Directory]::GetFileSystemEntries($folder).Count -ne 1){throw 'Auflistung nach der Wiederherstellung fehlgeschlagen.'}
$null=& $desktop -Exe $program -Language de -Source $source -OutDir $work -Steps 'ready=Fertig;expect=6,1 Datei.*1 Ordner;expect=30,0 Hinweise;key=13;rows=1'
[pscustomobject]@{
    SHA256=(Get-FileHash -LiteralPath $program).Hash
    AuflistenVerweigert=$denied
    VorherLogisch=1048576
    ScanUnvollstaendig=$report.ScanUnvollstaendig
    UnklareDifferenzen=$report.Eintraege.Count
    Wiederherstellung=$true
}
