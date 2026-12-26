#requires -Version 7.4
# Exercise real controls in both languages. The session override keeps these
# tests independent of the person's Windows language and saved preference.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Daten,
    [Parameter(Mandatory)][string]$Labor,
    [Parameter(Mandatory)][string]$Protokoll,
    [string]$Lastbestand
)
$ErrorActionPreference='Stop'
$program=(Resolve-Path -LiteralPath $Exe).Path
$samples=(Resolve-Path -LiteralPath $Daten).Path
$lab=(Resolve-Path -LiteralPath $Labor).Path
$out=[IO.Path]::GetFullPath($Protokoll)
if($out.Contains(';') -or $samples.Contains(';') -or $lab.Contains(';')){throw 'The desktop test project path cannot contain a semicolon.'}
$null=New-Item -ItemType Directory -Path $out
$demo=Join-Path $lab 'Demo-en.tfg'
$second=Join-Path $lab 'Demo-en-new.tfg'
$de=Join-Path $lab 'Demo.tfg'
$figures=Join-Path $out 'Screenshots'
$null=New-Item -ItemType Directory -Path $figures
function Invoke-LanguageCase([string]$CaseName,[string]$InputPath,[string]$Steps,[int]$Width=1366,[int]$Height=768) {
    Write-Host "Testing $CaseName"
    try {
        & "$PSScriptRoot\Desktop.ps1" -Exe $program -Language en -Source $InputPath -OutDir $figures -Width $Width -Height $Height -Steps $Steps
    } catch {throw "$CaseName failed. $($_.Exception.Message)"}
}
Invoke-LanguageCase 'Home and language menus' '' 'wait=410;expect=3,^Scan$;expect=57,^English$;expect=6,Drop a folder here;shot=Home;click=57;popup=Languages;choose=2;expect=3,^Analysieren$;expect=57,^Deutsch$;expect=6,Ordner hier ablegen;shot=StartDE;click=5;choose=5;choose=1;expect=3,^Scan$;expect=57,^English$;click=5;popup=HomeMenu;menu=27' 0 0
Invoke-LanguageCase 'Path lens, back navigation and live language switch' $demo 'ready=^Snapshot;rows=13;expect=6,17,955 files.*40 folders;cmd=44;choose=3;key=13;wait=220;key=13;rows=15;expect=7,^Unique size$;expect=24,Archive.*Users.*Ben;shot=Folders;key=40;wait=140;selected=1;cmd=57;choose=2;expect=6,17\.955 Dateien.*40 Ordner;expect=7,^Eindeutig belegt$;expect=12,^Größte Dateien$;expect=24,Archive.*Users.*Ben;selected=1;click=12;rows=12045;cmd=57;choose=1;expect=7,^Unique size$;expect=12,^Largest files$;expect=6,12,045 matches;click=8;rows=15;selected=1;activekey=117;focus=23;activekey=39,39,39,39,39,39,39,39,39,39,39;expect=23,50% of .*Users.*30% of scan;shot=Lens'
Invoke-LanguageCase 'Treemap, keyboard focus, light theme and narrow layouts' $demo 'ready=^Snapshot;cmd=44;choose=2;key=13;wait=260;key=13;rows=15;click=20;wait=300;activekey=117;focus=23;activekey=9;focus=29;activekey=39;expect=29,Pictures.*17\.5%.*5\.3%;selected=1;shot=Treemap;activekey=13;rows=1400;expect=24,Pictures;cmd=44;choose=9;size=1050x650;shot=Narrow;cmd=44;choose=6;size=1920x1080;shot=FullHD'
Invoke-LanguageCase 'Language-independent search syntax and active filters' $demo 'ready=^Snapshot;cmd=44;choose=2;key=13;wait=225;key=13;rows=15;click=25;wait=140;filter=*.mp4 path:Videos ext:mp4 min:700MiB from:2020-01-01 to:2026-12-31;activekey=13;rows=17;expect=56,Search in .*17 matches;shot=Search;cmd=57;choose=2;expect=56,Suche in .*17 Treffer;expect=26,ext:mp4;expect=28,^Zurücksetzen$;click=28;rows=15;cmd=57;choose=1;click=25;wait=120;filter=*.mp4 pfad:Videos typ:mp4 min:700MiB;activekey=13;rows=17;expect=56,17 matches;click=28;rows=15'
Invoke-LanguageCase 'File types, age, retained group and back stack' $demo 'ready=^Snapshot;click=18;rows=28;expect=56,Files by extension;shot=Types;click=19;rows=7;expect=56,Last modified;shot=Age;key=13;wait=320;expect=56,^Files;shot=AgeGroup;cmd=57;choose=2;expect=56,^Dateien;cmd=17;wait=150;expect=6,Treffer;click=8;rows=7;expect=56,Letzte Änderung;click=9;wait=300;expect=56,^Dateien;cmd=57;choose=1;expect=56,^Files'
Invoke-LanguageCase 'Largest branch and largest single file' $demo 'ready=^Snapshot;click=21;rows=8192;expect=24,Orthophotos;expect=56,Largest branch;shot=Branch;click=8;rows=13;click=12;rows=17955;expect=6,17,955 matches;selected=0;cmd=40;dlg=FileDetails;ok;wait=230;shot=Largest'
$report=Join-Path $out 'Change.json'
Invoke-LanguageCase 'Comparison and anonymous JSON export' $second ("ready=^Snapshot;cmd=44;choose=2;cmd=33;wait=400;filename=$demo;rows=12;expect=56,Current minus previous.*12 changes;shot=Changes;cmd=41;choose=2;choose=4;wait=330;filename=$report;ok;wait=330;click=53;rows=17955;expect=6,17,955 current files;shot=Current;click=52;rows=12")
$raw=Get-Content -LiteralPath $report -Encoding UTF8 -Raw
$data=$raw|ConvertFrom-Json
if($raw -match 'Archive|Users|Approvals|North Quay|\.pdf|\.pptx|[a-zA-Z]:\\' -or
   !$data.PathsAnonymized -or $data.Scope -ne 'Selection · Comparison' -or $data.Rows -ne 1 -or
   $data.Entries[0].DeltaBytes -ne 262144000L){throw 'English JSON field, value or anonymization mismatch.'}
$csv=Join-Path $out 'Types.csv'
Invoke-LanguageCase 'English CSV export from a German snapshot' $de ("ready=^Snapshot;click=18;rows=28;cmd=41;choose=1;choose=3;wait=330;filename=$csv;ok;wait=330;expect=56,Files by extension")
$groups=@(Import-Csv -LiteralPath $csv -Encoding UTF8 -Delimiter ',')
if($groups.Count -ne 28 -or $groups[0].Scope -ne 'Groups' -or ($groups|Measure-Object -Property Files -Sum).Sum -ne 17955){throw 'English CSV group mismatch.'}
Invoke-LanguageCase 'Junctions, diagnostic translation and filtering' "$samples\07-Verweise" 'ready=^Incomplete;expect=30,^2 issues$;click=30;rows=2;expect=56,Issues for;shot=Issues;click=25;wait=160;filter=ancestor;activekey=13;rows=1;expect=6,1 issue;cmd=57;choose=2;rows=0;expect=6,0 Hinweise;cmd=57;choose=1;rows=1;click=28;rows=2;expect=6,2 issues'
Invoke-LanguageCase 'Hard links and review dialog' "$samples\02-Hardlinks" 'ready=^Complete;key=40;wait=200;key=13;rows=1;cmd=36;dlg=Review;ok;wait=300;cmd=35;rows=2;expect=56,Known names;shot=Aliases'
$damaged=Join-Path $out 'Damaged.tfg'
[IO.File]::WriteAllText($damaged,'Invalid test snapshot')
Invoke-LanguageCase 'Errors change language without reopening the file' $damaged 'wait=600;expect=6,Invalid or damaged snapshot;click=57;choose=2;expect=6,Ungültige oder beschädigte Bestandsdatei;click=57;choose=1;expect=6,Invalid or damaged snapshot'
Invoke-LanguageCase 'Invalid filter remains editable' $demo 'ready=^Snapshot;click=25;wait=150;filter=min:12.3.4MiB;activekey=13;wait=280;expect=6,Invalid size;cmd=57;choose=2;expect=6,Ungültige Größe;expect=26,^min:12\.3\.4MiB$;cmd=57;choose=1;expect=6,Invalid size;filter=*.mp4;cmd=27;rows=66;expect=56,66 matches'
if($Lastbestand){
    Invoke-LanguageCase 'Switch languages while paused and cancel' '' "wait=400;path=$Lastbestand;click=3;rows=20;expect=6,Scanning;click=14;wait=320;expect=6,Paused;cmd=57;choose=2;expect=14,Fortsetzen;expect=6,Pausiert;cmd=57;choose=1;expect=14,Resume;expect=6,Paused;click=14;wait=230;click=15;ready=^Partial result;expect=6,Cancelled"
}
Write-Host 'English and German desktop tests passed.'
