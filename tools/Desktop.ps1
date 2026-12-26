# Windows desktop test harness. Only sends commands to the instance it starts.
param(
    [string]$Exe='target\release\rustytree.exe',
    [string]$Source='',
    [ValidateSet('en','de','')][string]$Language='',
    [string]$OutDir='qa\ui',
    [string]$Steps='shot=start',
    [int]$Width=1100,[int]$Height=710,
    [switch]$Leave,
    [string]$Workload='',
    [string]$FreshProfileDir='',
    [string]$Small='qa\ref\Daten\01-Mengen',
    [ValidateRange(1,100)][int]$Cycles=20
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
 [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr w);
 [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr w);
 [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr w);
 [DllImport("user32.dll")] public static extern bool UpdateWindow(IntPtr w);
 [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr h,int flag);
 [DllImport("dwmapi.dll")] public static extern int DwmFlush();
 [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr w,int prop,out R rect,int size);
 [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr dest,int x,int y,int width,int height,IntPtr src,int sx,int sy,uint op);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int child);
 [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,int msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr GetString(IntPtr h,int msg,IntPtr w,StringBuilder l);
 [DllImport("user32.dll",EntryPoint="SendMessageW",CharSet=CharSet.Unicode)] public static extern IntPtr PutString(IntPtr h,int msg,IntPtr w,string l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern bool PostMessage(IntPtr h,int msg,IntPtr w,IntPtr l);
 public static string Text(IntPtr h) {
    var b = new StringBuilder(32768); GetString(h,13,(IntPtr)b.Capacity,b); return b.ToString();
 }
 [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint flags,UIntPtr size);
 [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr h);
 [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr h);
 [DllImport("kernel32.dll")] static extern IntPtr GlobalFree(IntPtr h);
 public static void DropPath(IntPtr window,string path){
    byte[] names=Encoding.Unicode.GetBytes(path+"\0\0");
    var mem=GlobalAlloc(0x42,(UIntPtr)(20+names.Length));
    if(mem==IntPtr.Zero) throw new OutOfMemoryException();
    var addr=GlobalLock(mem);
    if(addr==IntPtr.Zero){GlobalFree(mem);throw new OutOfMemoryException();}
    Marshal.WriteInt32(addr,0,20);Marshal.WriteInt32(addr,16,1);
    Marshal.Copy(names,0,IntPtr.Add(addr,20),names.Length);
    GlobalUnlock(mem);
    if(!PostMessage(window,0x233,mem,IntPtr.Zero)){
        GlobalFree(mem);throw new Exception("WM_DROPFILES failed");
    }
 }
 delegate bool Callback(IntPtr h, IntPtr context);
 [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback,IntPtr context);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr owner, Callback callback,IntPtr context);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder name,int len);
 public static int Pid(IntPtr window){ int pid; GetWindowThreadProcessId(window,out pid);return pid;}
 [StructLayout(LayoutKind.Sequential)] struct GUITHREADINFO {
    public int size,flags; public IntPtr active,focus,capture,menu,move,caret; public R rect;
 }
 [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread,ref GUITHREADINFO info);
 public static int Focused(IntPtr window){
    var info=new GUITHREADINFO();info.size=Marshal.SizeOf(info);
    int pid;return GetGUIThreadInfo(GetWindowThreadProcessId(window,out pid),ref info)?GetDlgCtrlID(info.focus):-1;
 }
 public static string ClassName(IntPtr window){
    var text = new StringBuilder(256); GetClassName(window,text,256); return text.ToString();
 }
 public static IntPtr FindChild(IntPtr w,string clazz,int id) {
    IntPtr result=IntPtr.Zero;
    EnumChildWindows(w,(h,c)=>{
        if (ClassName(h)==clazz && (id<0 || GetDlgCtrlID(h)==id) && IsWindowVisible(h)){
             result=h;return false;
        }
        return true;
    },IntPtr.Zero);
    return result;
 }
 public static IntPtr Find(int target){return FindTop(target,"RustyTreeMainWindow");}
 public static IntPtr FindTop(int target,string clazz) {
   IntPtr result=IntPtr.Zero;
   EnumWindows((h,c)=>{ int pid; GetWindowThreadProcessId(h,out pid);
     if (pid==target) {var text=new StringBuilder(256);GetClassName(h,text,256);
      if (text.ToString()==clazz && (clazz=="RustyTreeMainWindow" || IsWindowVisible(h))){result=h;return false;}} return true;
   }, IntPtr.Zero);
   return result;
 }
}
'@
}
function Save-TestWindow($Handle,$Name) {
  $r=New-Object 'TestWindow+R'
  if(![TestWindow]::GetWindowRect($Handle,[ref]$r)){throw "window unavailable"}
  $v=New-Object 'TestWindow+R'
  if([TestWindow]::DwmGetWindowAttribute($Handle,9,[ref]$v,16) -ne 0 -or $v.r -le $v.x){$v=$r}
  $raw=New-Object Drawing.Bitmap ($r.r-$r.x),($r.b-$r.y)
  $captured=[Drawing.Graphics]::FromImage($raw)
  $sourceDc=$captured.GetHdc()
  $b=New-Object Drawing.Bitmap ($v.r-$v.x),($v.b-$v.y)
  $g=[Drawing.Graphics]::FromImage($b)
  $dc=$g.GetHdc()
  try {
    if(![TestWindow]::PrintWindow($Handle,$sourceDc,2)){throw "PrintWindow failed"}
    if(![TestWindow]::BitBlt($dc,0,0,$b.Width,$b.Height,$sourceDc,($v.x-$r.x),($v.y-$r.y),0x00CC0020)){throw "visible frame unavailable"}
  } finally {$captured.ReleaseHdc($sourceDc);$captured.Dispose();$raw.Dispose();$g.ReleaseHdc($dc);$g.Dispose()}
  $b.Save((Join-Path $OutDir "$Name.png"),[Drawing.Imaging.ImageFormat]::Png)
  $b.Dispose()
}
$Exe=(Resolve-Path -LiteralPath $Exe).Path
$null=New-Item $OutDir -ItemType Directory -Force
$OutDir=(Resolve-Path -LiteralPath $OutDir).Path
$old=[TestWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
$arg=@{}
$options=@()
if ($Language){$options+="--lang=$Language"}
if ($Source){$options+='"'+([IO.Path]::GetFullPath($Source) -replace '\\$','\\')+'"'}
if ($options.Count){$arg.ArgumentList=$options}
$clock=[Diagnostics.Stopwatch]::StartNew()
if($FreshProfileDir) {
    $start=[Diagnostics.ProcessStartInfo]::new($Exe)
    $start.UseShellExecute=$false
    $start.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
    $start.WorkingDirectory=Split-Path -Parent $Exe
    $start.Environment.Clear()
    foreach($name in 'SystemRoot','windir','ComSpec','OS','Processor_Architecture','Number_of_Processors','ProgramFiles','SystemDrive','Public','ProgramData'){
        $start.Environment[$name]=[Environment]::GetEnvironmentVariable($name)
    }
    $start.Environment['Path']="$env:windir\System32;$env:windir"
    foreach($name in 'HOME','USERPROFILE','APPDATA','LOCALAPPDATA','TEMP','TMP'){
        $start.Environment[$name]=$FreshProfileDir
    }
    if($Language){$start.ArgumentList.Add("--lang=$Language")}
    if($Source){$start.ArgumentList.Add([IO.Path]::GetFullPath($Source))}
    $proc=[Diagnostics.Process]::Start($start)
} else {
    $proc=Start-Process -FilePath $Exe @arg -WindowStyle Hidden -PassThru
}
try {
    do {
        $proc.Refresh()
        if ($proc.HasExited){throw "process exited before window ($($proc.ExitCode))"}
        if ($clock.Elapsed.TotalSeconds -gt 15){throw 'window startup timeout'}
        $window=[TestWindow]::Find($proc.Id)
        Start-Sleep -Milliseconds 10
    } until ($window -ne [IntPtr]::Zero -and [TestWindow]::GetDlgItem($window,2) -ne [IntPtr]::Zero)
    $null=[TestWindow]::ShowWindow($window,5)
    if ($Width -gt 0){$null=[TestWindow]::SetWindowPos($window,0,10,10,$Width,$Height,4)}
    $null=[TestWindow]::SetForegroundWindow($window)
    $list=[TestWindow]::GetDlgItem($window,2)
    $status=[TestWindow]::GetDlgItem($window,6)
    $edit=[TestWindow]::GetDlgItem($window,1)
    if($Workload){
        & "$PSScriptRoot\Lasttest.ps1" -ProcessToMeasure $proc -Window $window -List $list -Status $status -Edit $edit -Launch $clock -Workload $Workload -Small $Small -Cycles $Cycles -OutDir $OutDir
        return
    }
    function Get-TestStatus { [TestWindow]::Text($status) }
    function Get-TestCount { [TestWindow]::SendMessage($list,4100,0,0).ToInt32() }
    function Wait-TestPopup {
        $timeout=[Diagnostics.Stopwatch]::StartNew()
        do {
            $handle=[TestWindow]::FindTop($proc.Id,'#32768')
            if ($handle -ne [IntPtr]::Zero -and [TestWindow]::IsWindowVisible($handle)){return $handle}
            Start-Sleep -Milliseconds 20
        } while ($timeout.Elapsed.TotalSeconds -lt 4)
        throw "missing test menu ($step, status $(Get-TestStatus), enabled $([TestWindow]::IsWindowEnabled($window)))"
    }
    function Wait-OwnDialog {
        $timeout=[Diagnostics.Stopwatch]::StartNew()
        do {
            $handle=[TestWindow]::FindTop($proc.Id,'#32770')
            if ($handle -ne [IntPtr]::Zero -and [TestWindow]::IsWindowVisible($handle)){return $handle}
            Start-Sleep -Milliseconds 20
        } while ($timeout.Elapsed.TotalSeconds -lt 6)
        throw "missing test dialog ($step, status $(Get-TestStatus))"
    }
    function Send-OwnKeys([string]$Keys) {
        Add-Type -AssemblyName System.Windows.Forms
        $target=[TestWindow]::GetForegroundWindow()
        if ([TestWindow]::Pid($target) -ne $proc.Id){
            $shell=New-Object -ComObject WScript.Shell
            $null=$shell.AppActivate($proc.Id)
            $null=[TestWindow]::SetForegroundWindow($window)
            Start-Sleep -Milliseconds 180
            $target=[TestWindow]::GetForegroundWindow()
        }
        if ([TestWindow]::Pid($target) -ne $proc.Id){
            Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
            $autoWindow=[Windows.Automation.AutomationElement]::FromHandle($window)
            try { $autoWindow.SetFocus() } catch {}
            $null=[TestWindow]::SetForegroundWindow($window)
            Start-Sleep -Milliseconds 200
            $target=[TestWindow]::GetForegroundWindow()
        }
        if ([TestWindow]::Pid($target) -ne $proc.Id){throw "test program not in foreground ($([TestWindow]::ClassName($target)))"}
        [Windows.Forms.SendKeys]::SendWait($Keys)
        Start-Sleep -Milliseconds 70
    }
    foreach($step in $Steps.Split(';')){
        $op,$s=$step.Split('=',2)
        switch ($op) {
            'shot' {Start-Sleep -Milliseconds 200;Save-TestWindow $window $s; "$s | $(Get-TestCount) | $(Get-TestStatus)"}
            'now' {Save-TestWindow $window $s}
            'popup' {
                Start-Sleep -Milliseconds 100
                $popup=[TestWindow]::FindTop($proc.Id,'#32768')
                if ($popup -eq [IntPtr]::Zero){"No popup"}
                else {Save-TestWindow $popup $s;"Popup $s"}
            }
            'keys' {Send-OwnKeys $s}
            'state' {
                $current=[TestWindow]::FindTop($proc.Id,'#32770')
                $title=if($current -ne [IntPtr]::Zero){[TestWindow]::Text($current)}else{'-'}
                "$s | enabled $([TestWindow]::IsWindowEnabled($window)) | $current $title | $(Get-TestStatus)"
            }
            'filter' {$null=[TestWindow]::PutString([TestWindow]::GetDlgItem($window,26),12,0,$s)}
            'dialog' {$null=Wait-OwnDialog}
            'dlg' {$dlg=Wait-OwnDialog;Start-Sleep -Milliseconds 300;Save-TestWindow $dlg $s;[TestWindow]::Text($dlg)}
            {$_ -in 'ok','cancel'} {
                $dlg=Wait-OwnDialog
                $buttonId=if($op -eq 'ok'){1}else{2}
                $button=[TestWindow]::GetDlgItem($dlg,$buttonId)
                if ($op -eq 'ok' -and [TestWindow]::Text($dlg) -eq 'RustyTree') {
                    $button=[TestWindow]::FindChild($dlg,'Button',-1)
                    if ($button -ne [IntPtr]::Zero) {
                        # Windows 11 can assign IDCANCEL to the sole OK button.
                        if ([TestWindow]::Text($button) -notmatch '^&?OK$'){throw 'unexpected dialog'}
                    }
                }
                if ($button -eq [IntPtr]::Zero) {throw "missing $op button"}
                if ([TestWindow]::Pid($button) -ne $proc.Id -or ![TestWindow]::IsWindowEnabled($button)) {
                    throw "Button unavailable for $op"
                }
                # Address the actual button ID even when the information box
                # has lost foreground activation between test steps.
                if ($op -eq 'ok' -and [TestWindow]::Text($dlg) -eq 'RustyTree') {
                    $id=[TestWindow]::GetDlgCtrlID($button)
                    if ($id -notin 1,2 -or [TestWindow]::GetParent($button) -ne $dlg) {throw "unexpected OK button"}
                    $sent=[TestWindow]::PostMessage($dlg,273,$id,$button)
                } else {
                    $sent=[TestWindow]::PostMessage($button,245,0,0)
                }
                if (!$sent) {throw "Failed to activate $op"}
                $timeout=[Diagnostics.Stopwatch]::StartNew()
                while([TestWindow]::IsWindowVisible($dlg)){
                    if ($timeout.Elapsed.TotalSeconds -gt 4){throw "Dialog not closed after $op"}
                    Start-Sleep -Milliseconds 15
                }
                Start-Sleep -Milliseconds 100
            }
            'filename' {
                $dlg=Wait-OwnDialog
                Start-Sleep -Milliseconds 450
                $deadline=[Diagnostics.Stopwatch]::StartNew()
                do {
                    $dlg=Wait-OwnDialog
                    $control=[TestWindow]::FindChild($dlg,'Edit',-1)
                    if ($control -ne [IntPtr]::Zero){break}
                    Start-Sleep -Milliseconds 50
                } while($deadline.Elapsed.TotalSeconds -lt 4)
                if ($control -eq [IntPtr]::Zero){throw 'file input not found'}
                $null=[TestWindow]::PutString($control,12,0,[IO.Path]::GetFullPath($s))
                $null=[TestWindow]::PostMessage($dlg,273,1,0)
                Start-Sleep -Milliseconds 400
            }
            'explorer' {
                # Only close a newly created Explorer window for the requested test file.
                $expected=(Resolve-Path -LiteralPath $s).Path
                $parent=Split-Path -Parent $expected
                $shell=New-Object -ComObject Shell.Application
                $before=@($shell.Windows() | ForEach-Object {$_.HWND})
                $ctrl=[TestWindow]::GetDlgItem($window,22)
                if (![TestWindow]::IsWindowVisible($ctrl)){throw 'Explorer button hidden'}
                $null=[TestWindow]::PostMessage($ctrl,245,0,0)
                $watch=[Diagnostics.Stopwatch]::StartNew()
                $proven=$false
                do {
                    Start-Sleep -Milliseconds 100
                    foreach($folder in $shell.Windows()){
                        if($folder.Document.Folder.Self.Path -ne $parent) {continue}
                        $items=$folder.Document.SelectedItems()
                        if ($items.Count -eq 1 -and $items.Item(0).Path -eq $expected) {
                            $proven=$true
                            if($folder.HWND -notin $before) {$folder.Quit()}
                            break
                        }
                    }
                } until ($proven -or $watch.Elapsed.TotalSeconds -gt 12)
                if(!$proven){throw 'Explorer did not select the expected test file'}
                'Explorer selection verified'
                Start-Sleep -Milliseconds 230
                $null=[TestWindow]::SetForegroundWindow($window)
            }
            'selected' {
                $row=[TestWindow]::SendMessage($list,4108,-1,2).ToInt32()
                if($row -ne [int]$s){throw "Expected selection at $s, got $row"}
            }
            'rows' {
                $watch=[Diagnostics.Stopwatch]::StartNew()
                while((Get-TestCount) -ne [int]$s) {
                    if ($watch.Elapsed.TotalSeconds -gt 12){throw "Expected $s rows, got $(Get-TestCount) | $(Get-TestStatus)"}
                    Start-Sleep -Milliseconds 12
                }
            }
            'context' {
                $null=[TestWindow]::PostMessage($window,123,$list,-1)
                $null=Wait-TestPopup
            }
            'activekey' {
                foreach($code in $s.Split(',')){
                    $id=[TestWindow]::Focused($window)
                    if($id -lt 1 -or $id -gt 64){throw "No focused test control ($id)"}
                    $handle=[TestWindow]::GetDlgItem($window,$id)
                    if([TestWindow]::Pid($handle) -ne $proc.Id){throw 'Test control changed'}
                    $null=[TestWindow]::PostMessage($handle,256,[int]$code,1)
                    $null=[TestWindow]::PostMessage($handle,257,[int]$code,0)
                    Start-Sleep -Milliseconds 80
                }
            }
            'choose' {
                $null=Wait-TestPopup
                Start-Sleep -Milliseconds 75
                foreach($code in (@(40)*[int]$s + @(13))) {
                    $null=[TestWindow]::PostMessage($window,256,$code,1)
                    $null=[TestWindow]::PostMessage($window,257,$code,0)
                    Start-Sleep -Milliseconds 26
                }
                Start-Sleep -Milliseconds 170
            }
            'expect' {
                $id,$pattern=$s.Split(',',2)
                $caption=[TestWindow]::Text([TestWindow]::GetDlgItem($window,[int]$id))
                if($caption -notmatch $pattern){throw "Expected $id matching $pattern, got $caption"}
            }
            'focus' {
                $id=[TestWindow]::Focused($window)
                if ($s -and [int]$s -ne $id){throw "Expected focus $s, got $id"}
                "Focus $id"
            }
            'tap' {
                $id,$x,$y=$s.Split(',')
                $child=[TestWindow]::GetDlgItem($window,[int]$id)
                $pt=[int]$x+65536*[int]$y
                $null=[TestWindow]::SendMessage($child,512,0,$pt)
                $null=[TestWindow]::SendMessage($child,513,1,$pt)
                $null=[TestWindow]::SendMessage($child,514,0,$pt)
                Start-Sleep -Milliseconds 140
            }
            'text' {[TestWindow]::Text([TestWindow]::GetDlgItem($window,[int]$s))}
            'wait' {Start-Sleep -Milliseconds ([int]$s)}
            'ready' {
                $t=[Diagnostics.Stopwatch]::StartNew()
                while ((Get-TestStatus) -notmatch $s){
                    if($t.Elapsed.TotalSeconds -gt 180 -or $proc.HasExited){throw "timeout waiting for $s, got $(Get-TestStatus)"}
                    Start-Sleep -Milliseconds 15
                }
            }
            'cmd' {$null=[TestWindow]::PostMessage($window,273,[int]$s,0)}
            'click' {
                $h=[TestWindow]::GetDlgItem($window,[int]$s)
                if(![TestWindow]::IsWindowVisible($h)){throw "control hidden $s"}
                if(![TestWindow]::IsWindowEnabled($h)){throw "control disabled $s"}
                $null=[TestWindow]::PostMessage($h,245,0,0)
            }
            'size' {$x,$y=$s.Split('x');$null=[TestWindow]::SetWindowPos($window,0,10,10,[int]$x,[int]$y,4)}
            'path' {$null=[TestWindow]::PutString($edit,12,0,[IO.Path]::GetFullPath($s))}
            'drop' {[TestWindow]::DropPath($window,(Resolve-Path -LiteralPath $s).Path)}
            'key' {$null=[TestWindow]::PostMessage($list,256,[int]$s,0);$null=[TestWindow]::PostMessage($list,257,[int]$s,0)}
            'menu' {
                $top=[TestWindow]::FindTop($proc.Id,'#32768')
                if ($top -eq [IntPtr]::Zero){throw 'menu missing'}
                foreach($code in $s.Split(',')){
                    $null=[TestWindow]::PostMessage($window,256,[int]$code,0)
                    $null=[TestWindow]::PostMessage($window,257,[int]$code,0)
                }
                Start-Sleep -Milliseconds 120
            }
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
        if ($proc.ExitCode -ne 0){throw "abnormal exit on close ($($proc.ExitCode))"}
    } elseif (!$Leave) {
        throw "premature process exit ($($proc.ExitCode))"
    }
}
