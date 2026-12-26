#requires -Version 7.4
<#
.SYNOPSIS
  Sauberer Windows-x64-Build mit Tests, Archivprüfung und separatem Wiederaufbau.
.EXAMPLE
  pwsh -NoLogo -NoProfile -File .\Build.ps1 -Offline -MitLastmessung
#>
[CmdletBinding()]
param(
    [switch]$Offline,
    [Alias('WithLoadTest')][switch]$MitLastmessung,
    # Create an upload folder and a matching ZIP locally. No network upload.
    [switch]$GitHub,
    # Entwicklungsdurchlauf ohne Behauptung, dass ein bestehender Prüfbericht
    # zur neu gebauten EXE gehört. Geprüfte Dateien verbleiben unter qa.
    [Alias('VerifyOnly')][switch]$Pruefstand
)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$false
$root=$PSScriptRoot
$priorTarget=$env:CARGO_TARGET_DIR
$priorPath=$env:Path
$phase=1
. "$root\tools\Paket.ps1"
. "$root\tools\GitHub.ps1"

function Invoke-BuildCommand([string]$Command,[string[]]$Arguments,[string]$LogName) {
    Write-Host "[$phase] $([IO.Path]::GetFileName($Command)) $($Arguments -join ' ')"
    if($LogName){
        & $Command @Arguments | Tee-Object -FilePath (Join-Path $run $LogName) -Encoding utf8
    }else{
        & $Command @Arguments
    }
    if ($LASTEXITCODE -ne 0){
        throw "Fehler bei $([IO.Path]::GetFileName($Command)) $($Arguments -join ' ') mit Exitcode $LASTEXITCODE."
    }
}

Push-Location -LiteralPath $root
try {
    if($Pruefstand -and $GitHub){throw 'Use -GitHub only with an approved release build.'}
    if(!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64'){
        throw 'PowerShell 7 x64 für Windows erforderlich.'
    }
    $principal=[Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
    if($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){
        throw 'Bitte ohne erhöhte Rechte im interaktiven Windows-Desktop ausführen.'
    }
    if($root.Contains(';')){throw 'Für die Desktopprüfung einen Pfad ohne Semikolon verwenden.'}
    if(!(Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue)){
        $env:Path="$(Join-Path $HOME '.cargo\bin');$env:Path"
    }
    $cargo=(Get-Command cargo.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    $product=(Get-Content -LiteralPath "$root\assets\product.txt" -Encoding utf8 -Raw).Trim()
    $ver=[regex]::Match((Get-Content -LiteralPath "$root\Cargo.toml" -Raw),'(?m)^version\s*=\s*"([\d.]+)"').Groups[1].Value
    if($product -notmatch '^[A-Za-z0-9_-]+$' -or $ver -notmatch '^\d+\.\d+\.\d+$'){throw 'Ungültige Produktkennung.'}
    $name="$product-$ver"
    $base="$name-x64.exe"
    $portable="$name-portable.zip"
    $source="$name-source.zip"
    $report="$name-Pruefbericht.md"
    $qa=New-WorkFolder $root 'qa' -AllowExisting
    $null=New-WorkFolder $qa 'archive' -AllowExisting
    $null=New-WorkFolder $qa 'ref' -AllowExisting
    $run=New-WorkFolder $qa ("Bau-"+[Guid]::NewGuid().ToString('N').Substring(0,12))
    $stage=New-WorkFolder $run 'Pakete'
    $expanded=New-WorkFolder $run 'Mobile Prüfung'
    # Keep the second source outside this tree. Cargo searches ancestor
    # directories for config.toml and must not inherit the original project.
    $temp=[IO.Path]::GetFullPath([IO.Path]::GetTempPath())
    if ($temp.StartsWith(($root+'\'),[StringComparison]::OrdinalIgnoreCase)){
        throw 'Für den isolierten Nachbau muss TEMP außerhalb des Projekts liegen.'
    }
    $rebuild=New-WorkFolder $temp ("RustyTree Quellprüfung "+[Guid]::NewGuid().ToString('N'))
    $testData=New-WorkFolder $run 'Daten'
    $env:CARGO_TARGET_DIR=New-WorkFolder $run 'Build'
    $release=Join-Path $env:CARGO_TARGET_DIR 'release'
    Write-Host "Getrennter Prüflauf $run"
    $srcNames=@(Get-Content -LiteralPath "$root\tools\Quellen.txt" -Encoding utf8)
    $proof=@()
    if(!$Pruefstand){
        $proof=@(Get-Content -LiteralPath "$root\tools\Nachweise.txt" -Encoding utf8)
        $srcNames+='docs/Pruefbericht.md'
        foreach($file in $proof){
            if($file -notmatch '^(screenshots|metrics)/[A-Za-z0-9._-]+\.(png|csv|json|txt)$'){throw "Ungültiger Beleg $file"}
            $srcNames+="docs/$file"
        }
    }
    $files=Get-SourceFiles $root $srcNames
    $initial=@{}
    foreach($path in $files.Keys){$initial[$path]=Get-Sha256 $files[$path]}
    $phase=2
    $pin=[regex]::Match((Get-Content -LiteralPath "$root\rust-toolchain.toml" -Raw),'channel\s*=\s*"([^"]+)"').Groups[1].Value
    $rust=& rustc.exe -vV
    if($LASTEXITCODE -ne 0 -or "host: x86_64-pc-windows-msvc" -notin $rust -or
       "release: $($pin.Split('-')[0])" -notin $rust){throw "Erwartet wird die Toolchain $pin."}
    $rust | Tee-Object -FilePath "$run\Rust.txt" -Encoding utf8
    if (!$Offline) { Invoke-BuildCommand $cargo @('fetch','--locked','--target','x86_64-pc-windows-msvc') }
    $opts=@('--locked','--offline')
    Invoke-BuildCommand $cargo @('fmt','--all','--','--check')
    Invoke-BuildCommand $cargo (@('clippy')+$opts+@('--all-targets','--all-features','--','-D','warnings'))
    Invoke-BuildCommand $cargo (@('tree')+$opts+@('--all-features')) 'Pakete.txt'
    $phase=3
    Invoke-BuildCommand $cargo (@('test')+$opts+@('--release','--all-targets','--no-fail-fast')) 'Rusttests.txt'
    Invoke-BuildCommand $cargo (@('test')+$opts+@('--release','--doc'))
    $phase=4
    $build=@('build')+$opts+@('--release','--bin','rustytree')
    Invoke-BuildCommand $cargo ($build+@('--examples'))
    $app=Join-Path $stage $base
    [IO.File]::Copy((Join-Path $release 'rustytree.exe'),$app,$false)
    $image=& "$root\tools\Imports.ps1" -Exe $app -Version $ver
    $image|Format-List
    $image|ConvertTo-Json|Set-Content "$run\Programm.json" -Encoding utf8
    $hash=Get-Sha256 $app
    if(!$Pruefstand -and !(Get-Content -Raw -Encoding utf8 -LiteralPath $files['docs/Pruefbericht.md']).Contains($hash,[StringComparison]::OrdinalIgnoreCase)){
        throw 'Die EXE stimmt nicht mit dem historischen Bericht überein. Mit -Pruefstand eine eigene, vollständige Prüfung ohne Zuordnung zum alten Bericht ausführen.'
    }
    $phase=5
    $portableFiles=[ordered]@{}
    $portableFiles[$base]=$app
    $portableFiles['Guide.md']=$files['docs/Guide.md']
    $portableFiles['Bedienung.md']=$files['docs/Bedienung.md']
    $portableFiles['Lizenzen.txt']=$files['docs/Lizenzen.txt']
    $portablePath=Join-Path $stage $portable
    New-TestedZip $portablePath $portableFiles $expanded
    $portableHash=Get-Sha256 $portablePath
    $sourcePath=Join-Path $stage $source
    New-TestedZip $sourcePath $files $rebuild
    $sourceHash=Get-Sha256 $sourcePath
    $extractedExe=Join-Path $expanded $base
    $phase=6
    Push-Location -LiteralPath $rebuild
    $firstTarget=$env:CARGO_TARGET_DIR
    try {
        $env:CARGO_TARGET_DIR=New-WorkFolder $run 'Zweiter Build'
        Invoke-BuildCommand $cargo $build
        Assert-Identical $app "$env:CARGO_TARGET_DIR\release\rustytree.exe"
        Write-Host "EXE aus entpacktem Quellarchiv ist bytegleich. SHA-256 $hash"
    }finally{
        $env:CARGO_TARGET_DIR=$firstTarget
        Pop-Location
    }
    $phase=7
    Push-Location -LiteralPath $testData
    try {
        $ref=Join-Path $release 'examples\reference.exe'
        $lab=Join-Path $release 'examples\labor.exe'
        Invoke-BuildCommand $ref @('daten')
        Invoke-BuildCommand $ref @('soll') 'Soll.txt'
        Invoke-BuildCommand $lab @('alle') 'Labor.txt'
        Invoke-BuildCommand $lab @('sortieren') 'Sortierung.txt'
    }finally{Pop-Location}
    $sample=(Resolve-Path -LiteralPath "$testData\qa\ref\Daten").Path
    $labor=(Resolve-Path -LiteralPath "$testData\qa\labor").Path
    $small=Join-Path $sample '01-Mengen'
    $large=$null
    if($MitLastmessung){
        $large=Join-Path $root 'qa\ref\Bestand'
        if(![IO.Directory]::Exists($large)){
            Write-Host 'Erzeuge den getrennten echten Lastbestand mit 20 Gruppen.'
            Invoke-BuildCommand $ref @('bestand','20')
        }
        foreach($check in 'qa\ref','qa\ref\Bestand'){
            if([IO.File]::GetAttributes((Join-Path $root $check)) -band [IO.FileAttributes]::ReparsePoint){
                throw 'Der Lastbestand liegt auf einem Verweis.'
            }
        }
        foreach($g in 0..19) {
            $folder=Join-Path $large ('Gruppe-{0:00}' -f $g)
            if(![IO.Directory]::Exists($folder) -or ([IO.File]::GetAttributes($folder) -band [IO.FileAttributes]::ReparsePoint)){
                throw 'Für die Lastmessung ist der vollständige Lastbestand in qa/ref/Bestand erforderlich.'
            }
        }
    }

    $phase=8
    $probe=& "$root\tools\PortableProbe.ps1" -Exe $app -Archiv $portablePath -Quelle $small
    $probe|Format-List
    $details=@($probe | Where-Object { $_.PSObject.Properties.Name -contains 'ArchivEntpackt' })
    if($details.Count -ne 1 -or !$details[0].ArchivEntpackt -or $details[0].EintraegeInProfil -ne 0){
        throw 'Portable Ausführung oder leeres Profil nicht bestätigt.'
    }
    $details[0]|ConvertTo-Json|Set-Content "$run\Portabel.json" -Encoding utf8
    $phase=9
    & "$root\tools\Rechteprobe.ps1" -Exe $extractedExe | ConvertTo-Json | Set-Content "$run\Lesetest.json" -Encoding utf8
    & "$root\tools\UIA.ps1" -Exe $extractedExe | Tee-Object -FilePath "$run\UIA.txt" -Encoding utf8
    & "$root\tools\Bedienprobe.ps1" -Exe $extractedExe -Daten $sample -Labor $labor -Protokoll "$run\Desktop" -Lastbestand $large |
        Tee-Object -FilePath "$run\Bedienprobe.txt" -Encoding utf8
    & "$root\tools\LanguageTest.ps1" -Exe $extractedExe -Daten $sample -Labor $labor -Protokoll "$run\Languages" -Lastbestand $large |
        Tee-Object -FilePath "$run\Languages.txt" -Encoding utf8
    $phase=10
    $startMeasurements=foreach($n in 1..8){
        & "$root\tools\Desktop.ps1" -Exe $extractedExe -Language en -Workload start -OutDir "$run\Start"
    }
    if(@($startMeasurements).Count -ne 8){throw 'Unvollständige Startmessung.'}
    $startMeasurements|Export-Csv -Encoding utf8 -LiteralPath "$run\Start.csv" -NoClobber
    $startMeasurements|Format-Table -AutoSize
    & "$root\tools\Desktop.ps1" -Exe $extractedExe -Language en -Workload "$labor\Million.tfg" -OutDir "$run\Synthetisch" -Small $small
    if($MitLastmessung){
        $phase=11
        & "$root\tools\Desktop.ps1" -Exe $extractedExe -Language en -Workload $large -OutDir "$run\NTFS" -Small $small -Cycles 20
        $profile=@(& "$root\tools\Benchmark.ps1" -OhneBuild -Ziel alles -Durchlaeufe 3 -Ausgabe "$run\Referenz.csv")
        if($profile.Count -ne 6 -or @($profile | Where-Object {$_.Dateien -ne 1000000 -or $_.Ordner -ne 1020}).Count){
            throw 'Die Messung muss exakt 1.000.000 Dateien und 1.020 Ordner für beide Verfahren enthalten.'
        }
        $queries=@(& "$root\tools\Benchmark.ps1" -OhneBuild -Ziel alles -Durchlaeufe 3 -Ausgabe "$run\Abfragen.csv" -Abfragen)
        if($queries.Count -ne 27){throw 'Unvollständige Abfragemessung.'}
    }
    $phase=12
    Assert-Identical $app $extractedExe
    if((Get-Sha256 $app) -cne $hash){throw 'Die EXE wurde während der Prüfung verändert.'}
    if((Get-Sha256 $portablePath) -cne $portableHash -or (Get-Sha256 $sourcePath) -cne $sourceHash){
        throw 'Ein geprüftes Archiv wurde während der Abnahme verändert.'
    }
    foreach($path in $files.Keys){
        if((Get-Sha256 (Get-PlainChild $rebuild $path)) -cne $initial[$path] -or
            (Get-Sha256 (Get-PlainChild $root $path)) -cne $initial[$path]){
            throw "Quelle oder Nachweis wurde im Lauf verändert. $path"
        }
    }
    $names=@($base,$portable,$source)
    if(!$Pruefstand){
        [IO.File]::Copy((Get-PlainChild $rebuild 'docs/Pruefbericht.md'),(Join-Path $stage $report),$false)
        $names+=$report
        foreach($item in $proof){
            $dest=Join-Path $stage $item
            $null=[IO.Directory]::CreateDirectory((Split-Path -Parent $dest))
            [IO.File]::Copy((Get-PlainChild $rebuild "docs/$item"),$dest,$false)
            $names+=$item
        }
    }
    New-HashManifest $stage $names
    Test-HashManifest $stage $names
    Remove-TestSources $temp $rebuild $initial
    if(!$Pruefstand) {
        $dist=New-WorkFolder $root 'dist' -AllowExisting
        $dest=New-WorkFolder $dist $name -AllowExisting
        Copy-Delivery $stage $dest $names
        Assert-Identical (Join-Path $dest $base) $extractedExe
        Write-Host "Geprüfte Lieferung in $dest"
        if($GitHub){
            $phase=13
            New-GitHubFolder -Root $root -Run $run -Product $product -Sources $files -Initial $initial -Executable $extractedExe -Expected $hash
        }
    }else{
        Write-Host "Prüfstand erfolgreich in $stage"
    }
    Write-Host "Messungen und lokale Testprotokolle in $run"
} catch {
    [Console]::Error.WriteLine("Bau abgebrochen in Schritt $phase. $($_.Exception.Message)")
    [Console]::Error.WriteLine($_.ScriptStackTrace)
    exit $phase
} finally {
    $env:Path=$priorPath
    $env:CARGO_TARGET_DIR=$priorTarget
    Pop-Location
}
exit 0
