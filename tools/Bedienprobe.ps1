#requires -Version 7.4
# Desktop-Prüfungen richten alle Nachrichten an die jeweilige Testinstanz.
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
if($out.Contains(';') -or $samples.Contains(';') -or $lab.Contains(';')){throw 'Für das Testskript einen Pfad ohne Semikolon verwenden.'}
$null=New-Item -ItemType Directory -Path $out
$captures=Join-Path $out 'Bilder'
$null=New-Item -ItemType Directory -Path $captures
$mass=Join-Path $samples '01-Mengen'
$demo=Join-Path $lab 'Demo.tfg'
$second=Join-Path $lab 'Demo-neu.tfg'
$million=Join-Path $lab 'Million.tfg'
$known=Join-Path $mass 'Entwurf\Hauptentwurf.dwg'
$test="$PSScriptRoot\Desktop.ps1"
function Invoke-DesktopCase([string]$CaseName,[string]$TestSource,[string]$TestSteps,[int]$W=1366,[int]$H=768) {
    Write-Host "Prüfe $CaseName"
    try {
        & $test -Exe $program -Language de -Source $TestSource -OutDir $captures -Width $W -Height $H -Steps $TestSteps
    } catch {throw "$CaseName fehlgeschlagen. $($_.Exception.Message)"}
}
function Read-Report([string]$Path,[int]$Rows,[string]$Scope){
    $raw=Get-Content -Raw -Encoding utf8 -LiteralPath $Path
    if($raw -match 'Entwurf|Messung|Bauteile|Benutzer|Nordkai|Freigaben|\.pdf|\.dwg|\.stp|[a-zA-Z]:\\'){
        throw "Ein Pfadbestandteil im anonymisierten Export $Scope"
    }
    $data=$raw|ConvertFrom-Json
    if(!$data.PfadeAnonymisiert -or $data.Zeilen -ne $Rows -or $data.Eintraege.Count -ne $Rows -or $data.Umfang -ne $Scope) {
        throw "Umfang oder Anonymisierung fehlerhaft für $Scope"
    }
    $data
}
Invoke-DesktopCase 'Start und Dateiablage' '' "wait=480;shot=Start;drop=$mass;rows=2;wait=200;expect=6,Fertig.*101 Dateien;click=12;rows=101;selected=0;cmd=38;dlg=Eigenschaften;cancel;wait=200;click=8;rows=2" 0 0
Invoke-DesktopCase 'Rangliste, Explorer und Rücksprung' $mass ("ready=Fertig;rows=2;selected=0;click=7;choose=1;expect=7,^Größe$;shot=Mengen;key=40;wait=150;selected=1;click=12;rows=101;selected=0;shot=Rangliste;explorer="+$known+";click=8;rows=2;selected=1;click=9;rows=101;key=13;rows=1;click=10;rows=2;key=116;wait=350;rows=2;expect=7,^Größe$")
$stand=Join-Path $out 'Beispiel mit Umlauten ÄÖ.tfg'
$json=Join-Path $out 'Gesamt.json'
Invoke-DesktopCase 'Ordnerdialog, Bestandsdatei und anonymer Gesamtexport' '' ("wait=450;click=4;wait=440;filename=$mass;rows=2;wait=210;cmd=32;wait=410;filename=$stand;ok;wait=330;cmd=16;wait=350;click=31;wait=330;filename=$stand;ready=Bestand;count=2;cmd=41;choose=3;choose=4;wait=330;filename=$json;ok;wait=300;shot=Bestand")
$all=Read-Report $json 104 'Gesamter Scan'
if($all.Eintraege[0].LogischBytes -ne 1782579200L){throw 'Gesamtsumme des JSON-Exports ist falsch.'}
$heute=Join-Path $out 'Aenderung.json'
Invoke-DesktopCase 'Vergleichen und Auswahl exportieren' $second ("ready=Bestand;cmd=33;wait=430;filename=$demo;rows=12;shot=Vergleich;cmd=41;choose=2;choose=4;wait=330;filename=$heute;ok;wait=330;click=53;rows=17955;shot=Heute;click=52;rows=12;cmd=44;choose=9;size=1050x650;shot=VergleichKlein;click=53;rows=17955;shot=HeuteKlein")
$change=Read-Report $heute 1 'Auswahl · Vergleich'
if($change.Eintraege[0].DeltaBytes -ne 262144000L){throw 'Falsche Änderung im ausgewählten Vergleich.'}
$csv=Join-Path $out 'Gruppen.csv'
Invoke-DesktopCase 'Dateitypen, CSV, Alter und Gruppen' $demo ("ready=Bestand;click=18;wait=380;shot=Dateitypen;cmd=41;choose=1;choose=3;wait=350;filename=$csv;ok;wait=320;key=13;wait=300;shot=Gruppe;click=8;wait=250;click=19;wait=350;shot=Alter;key=13;wait=270;shot=Altersgruppe")
$groups=@(Import-Csv -LiteralPath $csv -Delimiter ';' -Encoding utf8)
if($groups.Count -le 3 -or $groups[0].Umfang -ne 'Gruppen' -or ($groups|Measure-Object -Property Dateien -Sum).Sum -ne 17955){throw 'CSV-Gruppen unvollständig.'}
Invoke-DesktopCase 'Tastatur, Pfadlupe, Fokus und Kontextmenü' $demo ('ready=Bestand;key=13;wait=220;key=13;rows=15;wait=300;activekey=117;focus=23;activekey=39,39,39,39,39,39,39,39,39,39,39;expect=23,50 % von .*Benutzer.*30 % des Scans;shot=Tastatur;activekey=9;focus=6;activekey=27;focus=2;context;popup=Kontext;menu=27;click=25;wait=190;focus=26;activekey=9;focus=27;activekey=27;wait=310;focus=2;click=45;shot=Kompakt;click=45;shot=OhneLupe;click=45;shot=Pfadlupe')
Invoke-DesktopCase 'Aufklappen und größtem Zweig folgen' $demo 'ready=Bestand;count=13;key=39;wait=350;shot=Aufgeklappt;key=37;rows=13;click=21;rows=8192;expect=24,Orthofotos;shot=Zweig;click=8;rows=13;cmd=17;shot=Bytewerte'
Invoke-DesktopCase 'Hardlinks, Auswahl und Teilaktualisierung' "$samples\02-Hardlinks" 'ready=Fertig;key=40;wait=200;key=13;rows=1;shot=Hardlink;cmd=36;dlg=Linkrechnung;ok;wait=350;cmd=35;rows=2;shot=AlleNamen;cmd=34;wait=420;ready=Fertig;shot=Teilscan'
Invoke-DesktopCase 'Lange Pfade und Sonderzeichen' "$samples\03-Sonderfälle" 'ready=Fertig;click=25;wait=180;filter=Schluss;activekey=13;rows=1;shot=Lang;cmd=40;dlg=Pfaddetails;ok;wait=300;key=13;wait=300;shot=Tief'
$sparseReport=Join-Path $out 'Sparse.json'
Invoke-DesktopCase 'Sparse-Datei in der Rangliste und in der Auswahl' "$samples\03-Sonderfälle" ("ready=Fertig;click=7;choose=1;expect=7,^Größe$;click=12;rows=13;selected=0;cmd=40;dlg=SparseDetails;ok;wait=250;cmd=17;shot=Sparse;cmd=41;choose=2;choose=4;wait=440;filename=$sparseReport;ok;wait=290;click=7;choose=2;expect=7,^Belegt$;shot=SparseBelegt")
$sparse=Read-Report $sparseReport 1 'Auswahl'
if($sparse.Eintraege[0].LogischBytes -ne 17179869215L -or $sparse.Eintraege[0].BelegtBytes -le 0 -or
   $sparse.Eintraege[0].BelegtBytes -ge $sparse.Eintraege[0].LogischBytes -or
   $sparse.Eintraege[0].EindeutigBytes -ne $sparse.Eintraege[0].BelegtBytes){throw 'Pfad und Belegung der Sparse-Datei prüfen.'}
Invoke-DesktopCase 'Verweise und gezielte Wiederholung' "$samples\07-Verweise" 'ready=Unvollständig;click=30;rows=2;shot=Hinweise;key=13;dlg=Fehlerdetail;ok;wait=290;click=25;wait=180;filter=Defekt;activekey=13;rows=1;shot=Hinweisfilter;cmd=34;wait=450;ready=Unvollständig'
Invoke-DesktopCase '4.096 Einträge in einem Ordner' "$samples\08-Breit" 'ready=Fertig;count=4096;key=35;wait=180;selected=4095;shot=Breit;key=36;wait=180;selected=0' 920 540
if ($Lastbestand) {
    Invoke-DesktopCase 'Ordnerdialog während des Scanabschlusses' '' "wait=400;path=$Lastbestand;click=3;rows=20;expect=6,Analysiere;cmd=4;dialog;ready=Fertig;expect=6,1\.000\.000 Dateien;filename=$mass;rows=2;wait=220;expect=6,Fertig.*101 Dateien"
}
foreach($theme in 'Hell','Dunkel'){
    $choice=if($theme -eq 'Hell'){2}else{3}
    $style="cmd=44;choose=$choice"
    Invoke-DesktopCase "Start und leeres Verzeichnis $theme" '' "wait=400;$style;shot=Start$theme;path=$samples\06-Leer;click=3;wait=420;ready=Fertig;count=0;shot=Leer$theme" 930 526
    Invoke-DesktopCase "Filter, Speicherkarte und DPI $theme" $demo ("ready=Bestand;$style;cmd=44;choose=8;wait=135;key=13;wait=260;key=13;rows=15;shot=Ben$theme;click=25;wait=180;filter=*.mp4 min:700MiB;activekey=13;rows=17;shot=Suche$theme;click=28;rows=15;click=20;wait=300;shot=Karte$theme;key=13;wait=300;shot=KarteZoom$theme;click=10;rows=15;cmd=44;choose=9;size=1050x650;shot=Fernwartung$theme;size=1920x1080;cmd=44;choose=6;shot=FullHD$theme;click=12;wait=280;shot=Dateien$theme")
    Invoke-DesktopCase "Vergleich $theme" $second "ready=Bestand;$style;cmd=33;wait=410;filename=$demo;rows=12;shot=Vergleich$theme"
    Invoke-DesktopCase "Fehler und lange Namen $theme" "$samples\07-Verweise" "ready=Unvollständig;$style;click=30;rows=2;shot=Hinweise$theme;drop=$samples\03-Sonderfälle;wait=390;ready=Fertig;click=25;wait=170;filter=Schluss;activekey=13;rows=1;shot=Lang$theme"
    Invoke-DesktopCase "Millionenansicht $theme" $million "ready=Bestand;$style;cmd=44;choose=7;click=12;rows=1000000;shot=Million$theme;key=35;wait=200;selected=999999;shot=Ende$theme" 1366 768
    if($Lastbestand){
        Invoke-DesktopCase "Laufender Scan $theme" '' "wait=420;$style;path=$Lastbestand;click=3;wait=600;expect=6,Analysiere;shot=Scan$theme;click=14;wait=260;expect=6,Pausiert;shot=Pause$theme;click=14;wait=280;click=15;ready=Teilergebnis;shot=Abbruch$theme" 1366 768
    }
}
Invoke-DesktopCase 'Kartenfokus und synchronisierte Auswahl' $demo 'ready=Bestand;key=13;wait=280;key=13;rows=15;click=20;wait=300;activekey=117;focus=23;activekey=9;focus=29;activekey=39;expect=29,Bilder.*17,5 %.*5,3 %;selected=1;shot=Kartenfokus;activekey=13;rows=1400;expect=24,Bilder'
Invoke-DesktopCase 'Hinweisfilter bei 200 Prozent' "$samples\07-Verweise" 'ready=Unvollständig;cmd=44;choose=9;size=1050x650;click=30;rows=2;shot=KleineHinweise;click=25;wait=160;filter=Defekt;activekey=13;rows=1;click=28;rows=2;expect=6,2 Hinweise;key=27;rows=1;shot=KleinerBaum'
Invoke-DesktopCase 'Schmale Gruppen und exakte Bytes' $demo 'ready=Bestand;cmd=44;choose=9;size=1050x650;click=55;choose=3;rows=28;shot=KleineGruppen;click=55;choose=4;rows=7;shot=KleinesAlter;click=12;rows=17955;cmd=17;size=925x610;shot=KleineBytes'
Invoke-DesktopCase 'Kontrast und kleine Fenster' $demo 'ready=Bestand;cmd=44;choose=4;shot=Kontrast;size=790x500;shot=Klein;cmd=44;choose=10;shot=Standard'
$damaged=Join-Path $out 'Fehler.tfg'
[IO.File]::WriteAllText($damaged,'Ungültige eigene Prüfdatei')
Invoke-DesktopCase 'Beschädigte Bestandsdatei' $damaged 'wait=460;shot=Ungueltig;expect=6,(ungültig|beschädigt|reguläre|Ungültig|Bestandsdatei)'
Write-Host 'Desktopprüfungen erfolgreich.'
