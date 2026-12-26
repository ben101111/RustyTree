# Windows desktop test harness. Only sends commands to the instance it starts.
param(
    [string]$Exe='target\release\tiefgang.exe',
    [string]$Source='',
    [string]$OutDir='qa\ui',
    [string]$Steps='shot=start',
    [int]$Width=1100,[int]$Height=710,
    [switch]$Leave
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
if (-not ('TestWindow' -as [type])) {
 Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public class TestWindow {
 [StructLayout(LayoutKind.Sequential)] public struct R { public int x,y,r,b; }
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr z,int x,int y,int w,int ht,int flags);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,int flags);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int child);
 [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,int msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr GetString(IntPtr h,int msg,IntPtr w,StringBuilder l);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr PutString(IntPtr h,int msg,IntPtr w,string l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern bool PostMessage(IntPtr h,int msg,IntPtr w,IntPtr l);
 public static string Text(IntPtr h) {
    var b = new StringBuilder(32768); GetString(h,13,(IntPtr)b.Capacity,b); return b.ToString();
 }
 delegate bool Callback(IntPtr h, IntPtr context);
 [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback,IntPtr context);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder name,int len);
 public static IntPtr Find(int target) {
   IntPtr result=IntPtr.Zero;
   EnumWindows((h,c)=>{ int pid; GetWindowThreadProcessId(h,out pid);
     if (pid==target) {var text=new StringBuilder(256);GetClassName(h,text,256);
      if (text.ToString()=="TiefgangMainWindow"){result=h;return false;}} return true;
   }, IntPtr.Zero);
   return result;
 }
}
'@
}
function Save-TestWindow($Handle,$Name) {
  $r=New-Object 'TestWindow+R'
  if(![TestWindow]::GetWindowRect($Handle,[ref]$r)){throw "window unavailable"}
  $b=New-Object Drawing.Bitmap ($r.r-$r.x),($r.b-$r.y)
  $g=[Drawing.Graphics]::FromImage($b)
  $dc=$g.GetHdc()
  try {
    if(![TestWindow]::PrintWindow($Handle,$dc,2)){throw "PrintWindow failed"}
  } finally {$g.ReleaseHdc($dc);$g.Dispose()}
  $b.Save((Join-Path $OutDir "$Name.png"),[Drawing.Imaging.ImageFormat]::Png)
  $b.Dispose()
}
$Exe=(Resolve-Path -LiteralPath $Exe).Path
$null=New-Item $OutDir -ItemType Directory -Force
$OutDir=(Resolve-Path -LiteralPath $OutDir).Path
$old=[TestWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
$arg=@{}
if ($Source){$arg.ArgumentList='"'+[IO.Path]::GetFullPath($Source)+'"'}
$clock=[Diagnostics.Stopwatch]::StartNew()
$proc=Start-Process -FilePath $Exe @arg -WindowStyle Hidden -PassThru
try {
    do {
        $proc.Refresh()
        if ($proc.HasExited){throw "process exited before window ($($proc.ExitCode))"}
        if ($clock.Elapsed.TotalSeconds -gt 15){throw 'window startup timeout'}
        $window=[TestWindow]::Find($proc.Id)
        Start-Sleep -Milliseconds 10
    } until ($window -ne [IntPtr]::Zero -and [TestWindow]::GetDlgItem($window,2) -ne [IntPtr]::Zero)
    $null=[TestWindow]::ShowWindow($window,5)
    $null=[TestWindow]::SetWindowPos($window,0,10,10,$Width,$Height,4)
    $null=[TestWindow]::SetForegroundWindow($window)
    $list=[TestWindow]::GetDlgItem($window,2)
    $status=[TestWindow]::GetDlgItem($window,6)
    $edit=[TestWindow]::GetDlgItem($window,1)
    function Get-TestStatus { [TestWindow]::Text($status) }
    function Get-TestCount { [TestWindow]::SendMessage($list,4100,0,0).ToInt32() }
    foreach($step in $Steps.Split(';')){
        $op,$s=$step.Split('=',2)
        switch ($op) {
            'shot' {Start-Sleep -Milliseconds 200;Save-TestWindow $window $s; "$s | $(Get-TestCount) | $(Get-TestStatus)"}
            'now' {Save-TestWindow $window $s}
            'wait' {Start-Sleep -Milliseconds ([int]$s)}
            'ready' {
                $t=[Diagnostics.Stopwatch]::StartNew()
                while ((Get-TestStatus) -notmatch $s){
                    if($t.Elapsed.TotalSeconds -gt 60 -or $proc.HasExited){throw "timeout waiting for $s, got $(Get-TestStatus)"}
                    Start-Sleep -Milliseconds 15
                }
            }
            'cmd' {$null=[TestWindow]::PostMessage($window,273,[int]$s,0)}
            'click' {$h=[TestWindow]::GetDlgItem($window,[int]$s);if(![TestWindow]::IsWindowVisible($h)){throw "control hidden $s"};$null=[TestWindow]::PostMessage($h,245,0,0)}
            'size' {$x,$y=$s.Split('x');$null=[TestWindow]::SetWindowPos($window,0,10,10,[int]$x,[int]$y,4)}
            'path' {$null=[TestWindow]::PutString($edit,12,0,[IO.Path]::GetFullPath($s))}
            'key' {$null=[TestWindow]::PostMessage($list,256,[int]$s,0);$null=[TestWindow]::PostMessage($list,257,[int]$s,0)}
            'count' {if ((Get-TestCount) -ne [int]$s){throw "Expected $s rows, got $(Get-TestCount)"}}
            'uia' {
                Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
                $root=[Windows.Automation.AutomationElement]::FromHandle($window)
                $all=$root.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
                $all | Select-Object -First 55 | ForEach-Object {"$($_.Current.ControlType.ProgrammaticName) $($_.Current.AutomationId) $($_.Current.Name)"}
            }
            default {throw "Unknown step $step"}
        }
        if ($proc.HasExited){throw "abnormal exit $($proc.ExitCode)"}
    }
} finally {
    $null=[TestWindow]::SetThreadDpiAwarenessContext($old)
    if (!$Leave -and !$proc.HasExited) {
        if ($window){$null=[TestWindow]::PostMessage($window,16,0,0)}
        if (!$proc.WaitForExit(3000)){$proc.Kill();throw 'test process did not close'}
    }
}
