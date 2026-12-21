param([string]$Executable)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class IconWriter {
 [DllImport("kernel32",CharSet=CharSet.Unicode,SetLastError=true)] public static extern IntPtr BeginUpdateResource(string file,bool clear);
 [DllImport("kernel32",CharSet=CharSet.Unicode,SetLastError=true)] public static extern bool UpdateResource(IntPtr h,IntPtr type,IntPtr id,ushort lang,byte[] bytes,uint length);
 [DllImport("kernel32",CharSet=CharSet.Unicode,SetLastError=true)] public static extern bool EndUpdateResource(IntPtr h,bool cancel);
}
'@
$source=[Drawing.Image]::FromFile("$PSScriptRoot\assets\RustyRecorder.png")
$sizes=16,20,24,32,40,48,64,96,128,256
$ico=[IO.BinaryWriter]::new([IO.MemoryStream]::new())
$group=[IO.BinaryWriter]::new([IO.MemoryStream]::new())
foreach($writer in $ico,$group){$writer.Write([int]65536);$writer.Write([uint16]$sizes.Count)}
$offset=6+16*$sizes.Count
$data=[Collections.Generic.List[byte[]]]::new()
foreach($size in $sizes){
 $img=[Drawing.Bitmap]::new($size,$size)
 $g=[Drawing.Graphics]::FromImage($img)
 $g.InterpolationMode='HighQualityBicubic'
 $g.PixelOffsetMode='HighQuality'
 $g.DrawImage($source,0,0,$size,$size)
 $stream=[IO.MemoryStream]::new()
 $img.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
 $data.Add($stream.ToArray())
 foreach($writer in $ico,$group){
  $writer.Write([int](($size%256)*257))
  $writer.Write([uint16]1)
  $writer.Write([uint16]32)
  $writer.Write([int]$stream.Length)
 }
 $group.Write([uint16]$data.Count)
 $ico.Write([int]$offset)
 $offset+=$stream.Length
 $stream.Dispose()
 $g.Dispose()
 $img.Dispose()
}
$source.Dispose()
foreach($chunk in $data){$ico.Write($chunk)}
if(!(Test-Path "$PSScriptRoot\assets\RustyRecorder.ico")){[IO.File]::WriteAllBytes("$PSScriptRoot\assets\RustyRecorder.ico",$ico.BaseStream.ToArray())}
$h=[IconWriter]::BeginUpdateResource((Resolve-Path $Executable).Path,$false)
if(!$h){throw 'Unable to open icon resources'}
$cancel=$true
try{
 for($i=0;$i -lt $data.Count;$i++){
  if(![IconWriter]::UpdateResource($h,3,($i+1),0,$data[$i],$data[$i].Length)){throw 'Icon write failed'}
 }
 $bytes=$group.BaseStream.ToArray()
 if(![IconWriter]::UpdateResource($h,14,1,0,$bytes,$bytes.Length)){throw 'Icon group failed'}
 $cancel=$false
}finally{if(![IconWriter]::EndUpdateResource($h,$cancel)){throw 'Icon commit failed'}}
