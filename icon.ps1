param([string]$Executable,[string]$AppVersion)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.IO;
using System.Text;
using System.Runtime.InteropServices;
public class IconWriter {
 static void Align(BinaryWriter w) {
  while ((w.BaseStream.Position & 3)!=0) w.Write((byte)0);
 }
 static byte[] Block(string key, bool text, byte[] value, params byte[][] children) {
  using(var stream=new MemoryStream())
  using(var w=new BinaryWriter(stream)) {
   w.Write((ushort)0);
   w.Write((ushort)(text ? value.Length/2 : value.Length));
   w.Write((ushort)(text ? 1 : 0));
   w.Write(Encoding.Unicode.GetBytes(key+"\0"));
   Align(w);
   w.Write(value);
   foreach(var child in children){ Align(w); w.Write(child); }
   stream.Position=0;
   w.Write(checked((ushort)stream.Length));
   return stream.ToArray();
  }
 }
 static byte[] Field(string key,string value) {
  return Block(key,true,Encoding.Unicode.GetBytes(value+"\0"));
 }
 public static byte[] VersionResource(string version) {
  var v=new Version(version);
  var empty=new byte[0];
  var fixedInfo=new MemoryStream();
  var w=new BinaryWriter(fixedInfo);
  w.Write(0xFEEF04BDu); w.Write(0x10000);
  for(int i=0;i<2;i++){
   w.Write(checked((ushort)v.Minor)); w.Write(checked((ushort)v.Major));
   w.Write((ushort)0); w.Write(checked((ushort)v.Build));
  }
  foreach(int n in new[]{63,0,0x40004,1,0,0,0}) w.Write(n);
  var table=Block("040904B0",true,empty,
   Field("FileDescription","Rusty Recorder"),Field("ProductName","Rusty Recorder"),
   Field("FileVersion",version+".0"),Field("ProductVersion",version),
   Field("OriginalFilename","RustyRecorder.exe"),Field("InternalName","RustyRecorder"));
  return Block("VS_VERSION_INFO",false,fixedInfo.ToArray(),
   Block("StringFileInfo",true,empty,table),
   Block("VarFileInfo",true,empty,Block("Translation",false,new byte[]{9,4,176,4})));
 }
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
 if($AppVersion){
  $versionBytes=[IconWriter]::VersionResource($AppVersion)
  if(![IconWriter]::UpdateResource($h,16,1,1033,$versionBytes,$versionBytes.Length)){throw 'Version write failed'}
 }
 $cancel=$false
}finally{if(![IconWriter]::EndUpdateResource($h,$cancel)){throw 'Icon commit failed'}}
