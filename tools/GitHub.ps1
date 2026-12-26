# Local publication bundle. No GitHub account, credentials or network calls.
# Only proven source files, a copy of the tested EXE and its checksum belong
# here. Never copy a checkout recursively or modify an existing repository.
function New-GitHubFolder {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Root,
        [Parameter(Mandatory)][string]$Run,
        [Parameter(Mandatory)][string]$Product,
        [Parameter(Mandatory)][System.Collections.IDictionary]$Sources,
        [Parameter(Mandatory)][hashtable]$Initial,
        [Parameter(Mandatory)][string]$Executable,
        [Parameter(Mandatory)][string]$Expected
    )
    if ($Product -cnotmatch '^[A-Za-z0-9_-]+$' -or (Get-Sha256 $Executable) -cne $Expected) {
        throw 'Unexpected release name or executable.'
    }
    $stage=New-WorkFolder $Run 'Upload'
    $exe="$Product.exe"
    $sum=Join-Path $stage 'SHA256SUMS.txt'
    [IO.File]::WriteAllText($sum,"$Expected  $exe"+[char]10,[Text.UTF8Encoding]::new($false))
    $entries=[ordered]@{}
    foreach($path in $Sources.Keys) {
        if($path -match '(^|/)(\.git|\.env|qa|target|dist|GitHub)(/|$)|\.(pdb|exe|dll|tfg|zip|log)$' -or
           (Get-Sha256 (Get-PlainChild $Root $path)) -cne $Initial[$path]){
            throw "Unexpected or changed source $path"
        }
        $entries.Add("$Product/$path",$Sources[$path])
    }
    $entries.Add("$Product/$exe",$Executable)
    $entries.Add("$Product/SHA256SUMS.txt",$sum)
    $zipName="$Product-GitHub.zip"
    $archive=Join-Path $stage $zipName
    $expanded=New-WorkFolder $stage 'Verified'
    New-TestedZip $archive $entries $expanded
    $checked=Get-PlainChild $expanded "$Product/$exe"
    Assert-Identical $Executable $checked
    Test-HashManifest (Join-Path $expanded $Product) @($exe)

    $output=New-WorkFolder $Root 'GitHub' -AllowExisting
    $dest=Join-Path $output $Product
    $zipTarget=Join-Path $output $zipName
    if((Test-Path -LiteralPath $dest) -or (Test-Path -LiteralPath $zipTarget)){
        throw "An upload folder or ZIP already exists. Move it before building again. Verified ZIP available in $stage"
    }
    $null=New-WorkFolder $output $Product
    foreach($path in $entries.Keys) {
        $copy=Join-Path $output $path
        $null=[IO.Directory]::CreateDirectory((Split-Path -Parent $copy))
        [IO.File]::Copy((Get-PlainChild $expanded $path),$copy,$false)
        Assert-Identical $entries[$path] (Get-PlainChild $output $path)
    }
    [IO.File]::Copy($archive,$zipTarget,$false)
    Assert-Identical $archive $zipTarget
    Write-Host "Verified upload folder with $($entries.Count) files at $dest"
    Write-Host "Matching ZIP at $zipTarget"
}
