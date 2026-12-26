# Windows 11 / PowerShell 7. Nur eigene Testdateien im Temp-Verzeichnis.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
public class Probe {
    [DllImport("kernel32", SetLastError=true,CharSet=CharSet.Unicode)]
    static extern SafeFileHandle CreateFile(string p,uint access,uint share,IntPtr sa,uint create,uint flags,IntPtr template);
    [DllImport("kernel32", SetLastError=true)]
    static extern bool GetFileInformationByHandleEx(SafeFileHandle h,uint t,byte[] buf,uint len);
    [DllImport("kernel32", SetLastError=true)]
    static extern bool DeviceIoControl(SafeFileHandle h,uint code,byte[] data,uint len,IntPtr outp,uint olen,out uint done,IntPtr ov);
    [DllImport("kernel32", SetLastError=true,CharSet=CharSet.Unicode)]
    static extern uint GetCompressedFileSize(string p,out uint high);
    public static void Mark(string p, bool sparse){
      using(var h=CreateFile(p,0xc0000000,7,IntPtr.Zero,2,0,IntPtr.Zero)){
        uint done=0;
        if(!DeviceIoControl(h,sparse?0x900c4u:0x9c040u,new byte[]{1,0},sparse?0u:2u,IntPtr.Zero,0,out done,IntPtr.Zero)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
      }
    }
    public static void Show(string p){
      uint high = 0;
      Console.WriteLine(Path.GetFileName(p)+" GetCompressedFileSize="+GetCompressedFileSize(p,out high));
      bool dir = Directory.Exists(p);
      using(var h=CreateFile(p,dir?129u:128u,7,IntPtr.Zero,3,0x23100000,IntPtr.Zero)){
        if(h.IsInvalid) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        foreach(uint t in (dir?new uint[]{0,1,7,8,18,19}:new uint[]{0,1,7,8,18})){
          var b = new byte[16384];
          if(!GetFileInformationByHandleEx(h,t,b,(uint)b.Length)){
            Console.WriteLine("  t="+t+" error="+Marshal.GetLastWin32Error());
            continue;
          }
          switch(t){
            case 0:
              Console.WriteLine("  LastWrite="+BitConverter.ToInt64(b,16)+" attr="+BitConverter.ToUInt32(b,32).ToString("X"));
              break;
            case 1:
              Console.WriteLine("  AllocationSize="+BitConverter.ToInt64(b,0)+" EOF="+BitConverter.ToInt64(b,8)+" Links="+BitConverter.ToInt32(b,16));
              break;
            case 8:
              Console.WriteLine("  CompressedFileSize="+BitConverter.ToInt64(b,0));
              break;
            case 18:
              Console.WriteLine("  Volume ID="+BitConverter.ToUInt64(b,0)+" ID="+BitConverter.ToString(b,8,16));
              break;
            case 7:
            case 19:
              for(int i=0;;i+=BitConverter.ToInt32(b,i)){
                int len=BitConverter.ToInt32(b,i+(t==7?4:60));
                Console.Write("  "+System.Text.Encoding.Unicode.GetString(b,i+(t==7?24:88),len));
                if(t==7)Console.WriteLine(" StreamSize="+BitConverter.ToInt64(b,i+8)+" StreamAllocationSize="+BitConverter.ToInt64(b,i+16));
                else Console.WriteLine(" AllocationSize="+BitConverter.ToInt64(b,i+48)+" EOF="+BitConverter.ToInt64(b,i+40)+" ID="+BitConverter.ToString(b,i+72,16)+" attr="+BitConverter.ToUInt32(b,i+56).ToString("X"));
                if(BitConverter.ToInt32(b,i)==0)break;
              }
              break;
          }
        }
      }
    }
}
'@
$d = [IO.Directory]::CreateTempSubdirectory("fsprobe-").FullName
try {
    [IO.File]::WriteAllBytes("$d\tiny",[byte[]]::new(100))
    [IO.File]::WriteAllBytes("$d\normal",[byte[]]::new(9000))
    [IO.File]::WriteAllBytes("$d\ads",[byte[]]::new(10))
    [IO.File]::WriteAllBytes("$d\ads:Z",[byte[]]::new(9000))
    [IO.File]::WriteAllBytes($d + ":Teste",[byte[]]::new(9333))
    [Probe]::Mark("$d\sparse",$true)
    $f = [IO.File]::OpenWrite("$d\sparse")
    try { $f.SetLength(1024*1024); $f.WriteByte(1); $f.Flush($true) } finally { $f.Dispose() }
    [Probe]::Mark("$d\compact",$false)
    $f = [IO.File]::OpenWrite("$d\compact")
    try { $f.Write([byte[]]::new(524288)); $f.Flush($true) } finally { $f.Dispose() }
    [Probe]::Mark("$d\compactads:data",$false)
    $f = [IO.File]::OpenWrite("$d\compactads:data")
    try { $f.Write([byte[]]::new(524288)); $f.Flush($true) } finally { $f.Dispose() }
    [Probe]::Show($d)
    foreach($f in [IO.Directory]::EnumerateFiles($d)){[Probe]::Show($f)}
    [Probe]::Show("$d\compactads:data")
} finally {
    foreach ($name in 'tiny','normal','ads','sparse','compact','compactads') { [IO.File]::Delete("$d\$name") }
    [IO.Directory]::Delete($d, $false)
}
