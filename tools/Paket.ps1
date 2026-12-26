# Funktionen zur Paketprüfung. Die Dateiliste ist bewusst explizit, ohne
# rekursives Einsammeln von Arbeitsverzeichnis, Benutzerdateien oder Caches.
function Get-PlainChild([string]$Root,[string]$Relative) {
    if($Relative -notmatch '^[a-zA-Z0-9._/-]+$' -or $Relative.StartsWith('/') -or $Relative.Contains('//')){
        throw "Ungültiger Paketpfad $Relative"
    }
    $path=$Root
    foreach($part in $Relative.Split('/')){
        if($part -in '.','..' -or !$part){throw "Ungültiger Paketpfad $Relative"}
        $path=Join-Path $path $part
        if([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint){
            throw "Verweis in der Paketquelle $Relative"
        }
    }
    if(![IO.File]::Exists($path)){throw "Fehlende Datei $Relative"}
    $path
}

function New-WorkFolder([string]$Parent,[string]$Name,[switch]$AllowExisting) {
    $dest=Join-Path $Parent $Name
    if($AllowExisting -and [IO.Directory]::Exists($dest)){
        if([IO.File]::GetAttributes($dest) -band [IO.FileAttributes]::ReparsePoint){
            throw "Verweis im Arbeitsbereich $Name"
        }
    }else{
        $null=New-Item -ItemType Directory -Path $dest -ErrorAction Stop
    }
    $dest
}

function Get-Sha256([string]$FileName) {
    (Get-FileHash -LiteralPath $FileName -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Assert-Identical([string]$Original,[string]$Copy) {
    if((Get-Sha256 $Original) -cne (Get-Sha256 $Copy)){
        throw "Prüfsumme stimmt nicht mit dem Original überein. $Copy"
    }
}

function New-TestedZip([string]$ZipFile,[System.Collections.IDictionary]$Files,[string]$ExpandTo){
    $stream=[IO.File]::Open($ZipFile,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    try{
        $zip=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create,$true,[Text.Encoding]::UTF8)
        try{
            foreach($name in $Files.Keys){
                $item=$zip.CreateEntry($name,[IO.Compression.CompressionLevel]::Optimal)
                $item.LastWriteTime=[DateTimeOffset]::new(2026,1,1,0,0,0,[TimeSpan]::Zero)
                $item.ExternalAttributes=0
                $inputStream=[IO.File]::OpenRead($Files[$name])
                try {
                    $outputStream=$item.Open()
                    try{$inputStream.CopyTo($outputStream)}finally{$outputStream.Dispose()}
                }finally{$inputStream.Dispose()}
            }
        }finally{$zip.Dispose()}
    }finally{$stream.Dispose()}

    # Nur die soeben erzeugten, bekannten Einträge auspacken. Jeder Eintrag
    # muss einem Original entsprechen und genau einmal vorkommen.
    $zip=[IO.Compression.ZipFile]::OpenRead($ZipFile)
    try {
        $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        if($zip.Entries.Count -ne $Files.Count){throw 'Abweichende Zahl von Archiveinträgen.'}
        foreach($item in $zip.Entries) {
            $name=$item.FullName
            if($name -cnotin $Files.Keys -or !$seen.Add($name)){throw "Unerwarteter Archiveintrag $name"}
            $target=Join-Path $ExpandTo $name
            $null=[IO.Directory]::CreateDirectory((Split-Path -Parent $target))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($item,$target,$false)
            Assert-Identical $Files[$name] $target
        }
    }finally{$zip.Dispose()}
    Write-Host "$([IO.Path]::GetFileName($ZipFile)) vollständig entpackt und mit $($Files.Count) Originalen verglichen."
}

function Get-SourceFiles([string]$Root,[string[]]$Names) {
    $files=[ordered]@{}
    foreach($name in $Names){
        $path=Get-PlainChild $Root $name
        if($files.Contains($name)){throw "Doppelter Quellpfad $name"}
        if([IO.Path]::GetExtension($name) -ne '.png'){
            $content=[IO.File]::ReadAllText($path,[Text.UTF8Encoding]::new($false,$true)).Replace('\\','\')
            if($content.IndexOf($Root,[StringComparison]::OrdinalIgnoreCase) -ge 0 -or
                $content.IndexOf($HOME,[StringComparison]::OrdinalIgnoreCase) -ge 0 -or
                $content -match '(?i)[a-z]:[\\/](?:users|dokumente und einstellungen)[\\/](?!public[\\/])' -or
                $content -match '-----BEGIN (?:OPENSSH |RSA |EC )?PRIVATE KEY-----'){
                throw "Privater Pfad oder Schlüssel in $name"
            }
        }
        $files.Add($name,$path)
    }
    return $files
}

function New-HashManifest([string]$Folder,[string[]]$Names) {
    $lines=foreach($name in $Names){
        $file=Get-PlainChild $Folder $name
        "$(Get-Sha256 $file)  $name"
    }
    [IO.File]::WriteAllLines((Join-Path $Folder 'SHA256SUMS.txt'),[string[]]$lines,[Text.UTF8Encoding]::new($false))
}

function Test-HashManifest([string]$Folder,[string[]]$Names) {
    $lines=[IO.File]::ReadAllLines((Get-PlainChild $Folder 'SHA256SUMS.txt'))
    if($lines.Length -ne $Names.Count){throw 'Anzahl der Prüfsummen stimmt nicht.'}
    foreach($name in $Names){
        $file=Get-PlainChild $Folder $name
        if("$(Get-Sha256 $file)  $name" -cnotin $lines){throw "Fehlende oder falsche Prüfsumme für $name"}
    }
}

function Copy-Delivery([string]$Stage,[string]$Target,[string[]]$Names) {
    Test-HashManifest $Stage $Names
    # Nur exakt gleichlautende, unveränderte Ergebnisse eines früheren Builds
    # können wiederverwendet werden. Keine fremden Dateien überschreiben.
    $all=@($Names)+@('SHA256SUMS.txt')
    foreach($name in $all) {
        $dest=Join-Path $Target $name
        if($name.Contains('/')){
            $null=New-WorkFolder $Target ($name.Split('/')[0]) -AllowExisting
        }
        if (Test-Path -LiteralPath $dest){
            $existing=Get-PlainChild $Target $name
            if((Get-Sha256 $existing) -cne (Get-Sha256 (Get-PlainChild $Stage $name))){
                throw "In dist liegt bereits eine abweichende Datei $name. Überprüfte Pakete liegen in $Stage."
            }
        }
    }
    foreach($name in $all) {
        $dest=Join-Path $Target $name
        if(![IO.File]::Exists($dest)){
            [IO.File]::Copy((Get-PlainChild $Stage $name),$dest,$false)
        }
    }
    Test-HashManifest $Target $Names
}
function Remove-TestSources([string]$TempFolder,[string]$Dir,[hashtable]$Initial){
    # The only deletion is of individual, still byte-identical files made by
    # this extraction. Never descend into or remove unknown directories.
    $resolved=(Resolve-Path -LiteralPath $Dir).Path
    $parent=[IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($TempFolder))
    if((Split-Path -Parent $resolved) -ne $parent -or $resolved -ne $Dir -or
       (Split-Path -Leaf $resolved) -notmatch '^RustyTree Quellprüfung [a-f0-9]{32}$' -or
       ([IO.File]::GetAttributes($resolved) -band [IO.FileAttributes]::ReparsePoint)){
        throw 'Unerwartetes Ziel für die Bereinigung der entpackten Testquellen.'
    }
    $dirs=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach($name in $Initial.Keys){
        $path=Get-PlainChild $resolved $name
        if((Get-Sha256 $path) -cne $Initial[$name]){throw "Unerwartete Änderung an $name"}
        [IO.File]::Delete($path)
        $part=Split-Path -Parent $path
        while($part -ne $resolved){
            if(!$part.StartsWith(($resolved+'\'),[StringComparison]::OrdinalIgnoreCase)){throw 'Ungültiges Prüfverzeichnis.'}
            $null=$dirs.Add($part)
            $part=Split-Path -Parent $part
        }
    }
    foreach($part in ($dirs | Sort-Object -Descending -Property Length)){
        if([IO.File]::GetAttributes($part) -band [IO.FileAttributes]::ReparsePoint){throw 'Unerwarteter Verweis bei der Bereinigung.'}
        [IO.Directory]::Delete($part,$false)
    }
    [IO.Directory]::Delete($resolved,$false)
}
