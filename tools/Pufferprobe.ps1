#requires -Version 7.4
# Untersucht zwei unabhängige Parameter an separaten, lokalen Quellkopien.
# Produktquellen, vorhandener Lastbestand und das normale Buildziel bleiben unangetastet.
[CmdletBinding()]
param([ValidateRange(1,20)][int]$Runden=5)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
. "$PSScriptRoot\Paket.ps1"
Push-Location -LiteralPath $root
try {
    $qa=New-WorkFolder $root 'qa' -AllowExisting
    foreach($part in 'ref','ref\Bestand','ref\Bestand\Gruppe-00'){
        $dir=Join-Path $qa $part
        if(![IO.Directory]::Exists($dir) -or ([IO.File]::GetAttributes($dir) -band [IO.FileAttributes]::ReparsePoint)){
            throw 'Eine echte Testgruppe unter qa\ref\Bestand mit tools\Benchmark.ps1 -Erzeugen 1 erzeugen.'
        }
    }
    $work=New-WorkFolder $qa ("Puffer-"+[Guid]::NewGuid().ToString('N').Substring(0,12))
    $copy=New-WorkFolder $work 'Quellen'
    $target=New-WorkFolder $work 'Build'
    $names=@(Get-Content -LiteralPath "$root\tools\Quellen.txt" -Encoding utf8 | Where-Object {$_ -notmatch '^(docs|tools)/'})
    $inputs=Get-SourceFiles $root $names
    foreach($name in $inputs.Keys){
        $dest=Join-Path $copy $name
        $null=[IO.Directory]::CreateDirectory((Split-Path -Parent $dest))
        [IO.File]::Copy($inputs[$name],$dest,$false)
    }
    $scan=[IO.File]::ReadAllText((Get-PlainChild $copy 'src/scan.rs'))
    $fs=[IO.File]::ReadAllText((Get-PlainChild $copy 'src/fs/scan.rs'))
    if([regex]::Matches($scan,'Vec::with_capacity\(128\)').Count -ne 2 -or
       !$scan.Contains('entries.len() >= 128') -or !$fs.Contains('vec![0u64; 8192]')){
        throw 'Parameter im aktuellen Quellstand prüfen.'
    }
    $cases=@('128-64','32-64','512-64','128-16','128-128')
    foreach($variant in $cases){
        $batch,$kib=$variant.Split('-')
        $units=[int]$kib*128
        $a=$scan.Replace('Vec::with_capacity(128)',"Vec::with_capacity($batch)").Replace('entries.len() >= 128',"entries.len() >= $batch")
        $b=$fs.Replace('vec![0u64; 8192]',"vec![0u64; $units]")
        [IO.File]::WriteAllText((Get-PlainChild $copy 'src/scan.rs'),$a)
        [IO.File]::WriteAllText((Get-PlainChild $copy 'src/fs/scan.rs'),$b)
        & cargo build --offline --locked --release --example reference --manifest-path "$copy\Cargo.toml" --target-dir $target
        if($LASTEXITCODE){throw "Puffervariante $variant fehlgeschlagen."}
        [IO.File]::Copy("$target\release\examples\reference.exe","$work\$variant.exe",$false)
    }
    $first=$null
    $rows=foreach($i in 0..($Runden-1)){
        foreach($j in 0..($cases.Count-1)){
            $variant=$cases[($j+$i)%$cases.Count]
            $raw=& "$work\$variant.exe" scanner gruppe
            if($LASTEXITCODE){throw "Messung $variant fehlgeschlagen."}
            $entry=$raw|ConvertFrom-Csv -Delimiter ';'
            if($entry.Dateien -ne 50000 -or $entry.Ordner -ne 50 -or $entry.Ausgelassen -ne 0){throw 'Lastgruppe unvollständig.'}
            if(!$first){$first=$entry}
            foreach($key in 'Identitaeten','Logisch','Belegt','Eindeutig','ADS'){
                if($first.$key -ne $entry.$key){throw "Abweichung bei $key."}
            }
            $batch,$kib=$variant.Split('-')
            $entry | Select-Object @{n='Paket';e={$batch}},@{n='Puffer_KiB';e={$kib}},@{n='Runde';e={$i+1}},*
        }
    }
    $rows | Export-Csv -LiteralPath "$work\Puffer.csv" -NoClobber -Encoding utf8 -Delimiter ';'
    $rows | Format-Table Paket,Puffer_KiB,Runde,Zeit_ms,Erste_Meldung_ms,Sonstige_Anzahl,Private_Max
    Write-Host "Messungen in $work"
}finally{Pop-Location}
