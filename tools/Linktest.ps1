#requires -Version 7.4
# Vergleicht LTO bei gleicher Messabdeckung. Benötigt eine Lastgruppe von Benchmark.ps1.
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try{
if(!(Test-Path -LiteralPath 'qa\ref\Bestand\Gruppe-00')){throw 'Zuerst eine Gruppe mit Benchmark.ps1 erzeugen.'}
foreach($mode in 'thin','fat','off'){
    $target=Join-Path $PWD.Path "qa\profil-$mode"
    & cargo build --locked --offline --release --config ('profile.release.lto="'+$mode+'"') --target-dir $target --bin rustytree --example reference
    if($LASTEXITCODE){throw "Build $mode failed"}
    [pscustomobject]@{Variante=$mode;Bytes=(Get-Item -LiteralPath (Join-Path $target 'release\rustytree.exe')).Length}
}
$results=foreach($i in 1..5){
    $order=if($i%2 -eq 1){'thin','fat','off'}else{'off','fat','thin'}
    foreach($mode in $order){
        $target=Join-Path $PWD.Path "qa\profil-$mode"
        $data=& (Join-Path $target 'release\examples\reference.exe') scanner gruppe
        if($LASTEXITCODE){throw "Messung $mode failed"}
        $data|ConvertFrom-Csv -Delimiter ';'|Select-Object @{n='LTO';e={$mode}},@{n='Lauf';e={$i}},@{n='Bytes';e={(Get-Item -LiteralPath (Join-Path $target 'release\rustytree.exe')).Length}},*
    }
}
$results|Export-Csv -Encoding utf8 -LiteralPath (Join-Path $PWD.Path ('qa\Linkzeit-'+[Guid]::NewGuid().ToString('N')+'.csv')) -NoClobber -Delimiter ';'
$results|Format-Table LTO,Lauf,Bytes,Zeit_ms,Eintraege_s,Dateien,Identitaeten,Eindeutig
} finally { Pop-Location }
