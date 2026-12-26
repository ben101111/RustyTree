# Invoked from Desktop.ps1 on its own isolated test process.
param($ProcessToMeasure,[IntPtr]$Window,[IntPtr]$List,[IntPtr]$Status,[IntPtr]$Edit,
      $Launch,[string]$Workload,[string]$Small,[int]$Cycles,[string]$OutDir)
$ErrorActionPreference='Stop'
$proc=$ProcessToMeasure
function Read-Count { [TestWindow]::SendMessage($List,4100,0,0).ToInt32() }
function Read-State { [TestWindow]::Text($Status) }
function Wait-RowCount([int]$Minimum){
    $t=[Diagnostics.Stopwatch]::StartNew()
    while ((Read-Count) -lt $Minimum){
        if($proc.HasExited -or $t.Elapsed.TotalSeconds -gt 30){throw "Missing rows. $(Read-State)"}
        Start-Sleep -Milliseconds 2
    }
}
function Wait-StatusMatch([string]$Expected) {
    $t=[Diagnostics.Stopwatch]::StartNew()
    do{
        $state=Read-State
        if($state -match $Expected){return $state}
        if($proc.HasExited -or $t.Elapsed.TotalSeconds -gt 90){throw "Missing $Expected, got $state"}
        Start-Sleep -Milliseconds 3
    }while($true)
}
function Measure-State([string]$Stage) {
    $proc.Refresh()
    [pscustomobject]@{
        Stage=$Stage
        PrivateBytes=$proc.PrivateMemorySize64
        PeakCommit=$proc.PeakPagedMemorySize64
        WorkingSet=$proc.WorkingSet64
        Handles=$proc.HandleCount
        Threads=$proc.Threads.Count
        Gdi=[TestWindow]::GetGuiResources($proc.Handle,0)
        User=[TestWindow]::GetGuiResources($proc.Handle,1)
        CpuMs=[math]::Round($proc.TotalProcessorTime.TotalMilliseconds,3)
    }
}
function Submit-Path([string]$Path) {
    $null=[TestWindow]::PutString($Edit,12,0,$Path)
    $null=[TestWindow]::SendMessage($Window,273,3,0)
}
function Show-Frame {
    $null=[TestWindow]::UpdateWindow($List)
    $null=[TestWindow]::UpdateWindow($Status)
    $null=[TestWindow]::DwmFlush()
}
function Percentile([double[]]$Values,[double]$Ratio){
    $sort=$Values|Sort-Object
    [math]::Round($sort[[math]::Ceiling($Values.Length*$Ratio)-1],3)
}
function Measure-Input([int]$Key) {
    $prev=[TestWindow]::SendMessage($List,4108,-1,1).ToInt32()
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $null=[TestWindow]::PostMessage($List,256,$Key,0)
    $null=[TestWindow]::PostMessage($List,257,$Key,0)
    do{
        $next=[TestWindow]::SendMessage($List,4108,-1,1).ToInt32()
        if ($next -ne $prev) {break}
        if ($watch.Elapsed.TotalMilliseconds -gt 1500){throw "Input timed out, key=$Key prev=$prev next=$next $(Read-State)"}
        [Threading.Thread]::Sleep(1)
    }while ($true)
    Show-Frame
    [math]::Round($watch.Elapsed.TotalMilliseconds,3)
}
Wait-RowCount 1
Show-Frame
$ready=[math]::Round($Launch.Elapsed.TotalMilliseconds,3)
Start-Sleep -Milliseconds 250
$base=Measure-State 'idle'
if ($Workload -eq 'start'){
    Start-Sleep -Milliseconds 1500
    $after=Measure-State 'idle2'
    [pscustomobject]@{StartMs=$ready;PrivateBytes=$after.PrivateBytes;IdleCpuMs=$after.CpuMs-$base.CpuMs;Handles=$after.Handles;Gdi=$after.Gdi;Threads=$after.Threads}
    return
}
$bigPath=(Resolve-Path -LiteralPath $Workload).Path
$smallPath=(Resolve-Path -LiteralPath $Small).Path
$cyclesLog=[Collections.Generic.List[object]]::new()
$states=[Collections.Generic.List[object]]::new()
$states.Add($base)
$elapsed=[Diagnostics.Stopwatch]::StartNew()
Submit-Path $bigPath
Wait-RowCount 2
Show-Frame
$first=[math]::Round($elapsed.Elapsed.TotalMilliseconds,3)
$keysMeasured=@()
if ($Workload -notlike '*.tfg'){
    $null=Wait-StatusMatch '\d+\.\d+ Dateien'
    $null=[TestWindow]::SendMessage($Window,273,14,0)
    $null=Wait-StatusMatch 'Pausiert'
    Start-Sleep -Milliseconds 140
    $pause=Read-State
    Start-Sleep -Milliseconds 170
    if((Read-State) -ne $pause){throw 'unstable pause'}
    $null=[TestWindow]::SendMessage($Window,273,14,0)
    $null=Wait-StatusMatch 'Analysiere|Auswertung'
    $null=[TestWindow]::PostMessage($List,256,36,0)
    Start-Sleep -Milliseconds 50
    for ($i=0;$i -lt 100;$i++){
        if((Read-State) -notmatch 'Analysiere') {break}
        $key=if (($i%30) -lt 15){40}else{38}
        $keysMeasured+=Measure-Input $key
    }
}
$finished=Wait-StatusMatch 'Fertig|Bestand · offline'
$scanMs=[math]::Round($elapsed.Elapsed.TotalMilliseconds,3)
$states.Add((Measure-State 'scan'))
$elapsed.Restart()
$null=[TestWindow]::SendMessage($Window,273,12,0)
Wait-RowCount 1000000
Show-Frame
$rankMs=[math]::Round($elapsed.Elapsed.TotalMilliseconds,3)
if((Read-Count) -ne 1000000){throw 'Expected one million visible items'}
$states.Add((Measure-State 'rank'))
$scroll=@()
for($i=0;$i -lt 40;$i++){$scroll+=Measure-Input 34}
$top=[TestWindow]::SendMessage($List,4135,0,0).ToInt32()
if($top -lt 100){throw "scroll did not advance, $top"}
$null=[TestWindow]::SendMessage($Window,273,25,0)
$filter=[TestWindow]::GetDlgItem($Window,26)
$term=if($Workload -like '*.tfg'){'Rechnung'}else{'messung-0998.img'}
$null=[TestWindow]::PutString($filter,12,0,$term)
$elapsed.Restart()
$null=[TestWindow]::SendMessage($Window,273,27,0)
$match=Wait-StatusMatch '1\.000 Treffer|50\.001 Treffer'
Show-Frame
$searchMs=[math]::Round($elapsed.Elapsed.TotalMilliseconds,3)
$states.Add((Measure-State 'search'))
$null=[TestWindow]::SendMessage($Window,273,8,0)
Wait-RowCount 1000000
Start-Sleep -Milliseconds 100
$restored=[TestWindow]::SendMessage($List,4135,0,0).ToInt32()
if ($restored -ne $top){throw "scroll position $top restored to $restored"}
if ($Workload -notlike '*.tfg'){
    for($i=1;$i -le $Cycles;$i++){
        Submit-Path $bigPath
        $null=Wait-StatusMatch '\d+\.\d+ Dateien'
        $elapsed.Restart()
        $null=[TestWindow]::SendMessage($Window,273,15,0)
        $null=Wait-StatusMatch 'Abbruch|Teilergebnis'
        Show-Frame
        $ack=[math]::Round($elapsed.Elapsed.TotalMilliseconds,3)
        $done=$null
        if($i%2 -eq 1){
            $null=Wait-StatusMatch 'Teilergebnis'
            $done=[math]::Round($elapsed.Elapsed.TotalMilliseconds,3)
        }
        Submit-Path $smallPath
        $null=Wait-StatusMatch 'Fertig.+101 Dateien.+2 Ordner'
        Start-Sleep -Milliseconds 160
        if((Read-State) -notmatch 'Fertig.+101 Dateien.+2 Ordner' -or (Read-Count) -ne 2){throw 'Stale scan information'}
        $entry=Measure-State "cycle$i"
        $entry|Add-Member -NotePropertyName FeedbackMs -NotePropertyValue $ack
        $entry|Add-Member -NotePropertyName StoppedMs -NotePropertyValue $done
        $cyclesLog.Add($entry)
    }
    $cyclesLog|Export-Csv (Join-Path $OutDir 'Zyklen.csv') -NoTypeInformation
}
$states.Add((Measure-State 'after'))
$states|Export-Csv (Join-Path $OutDir 'Ressourcen.csv') -NoTypeInformation
$report=[ordered]@{
    StartMs=$ready;FirstRowsMs=$first;DoneIncludingTestsMs=$scanMs;EndState=$finished
    RankingMs=$rankMs;SearchMs=$searchMs;Search=$match;TopRestored=$restored
    ScrollP95Ms=(Percentile $scroll .95);ScrollSamples=$scroll
}
if ($keysMeasured.Count -gt 0){
    $report.InputP95Ms=Percentile $keysMeasured .95
    $report.InputSamples=$keysMeasured
    $report.StopP95Ms=Percentile ($cyclesLog.FeedbackMs) .95
    $report.StopDoneP95Ms=Percentile @($cyclesLog.StoppedMs|Where-Object {$_}) .95
}
$report|ConvertTo-Json -Depth 4|Set-Content -Encoding utf8 -LiteralPath (Join-Path $OutDir 'Messung.json')
[pscustomobject]$report|Select-Object -ExcludeProperty InputSamples,ScrollSamples
$states|Format-Table -AutoSize
if($cyclesLog.Count){$cyclesLog|Format-Table -AutoSize}
