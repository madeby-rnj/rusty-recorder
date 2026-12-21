$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$app='dist/test-0.7.13/RustyRecorder.exe'
$out='dist/rc-0.7.13'
if(!(Test-Path $app)){throw 'Build the recorder first.'}
if(Test-Path "$out/Setup.exe"){throw 'Existing candidate retained. Choose another output directory.'}
$stage=Join-Path $PSScriptRoot ('.build/package-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $stage,$out|Out-Null
$env:TEMP=$env:TMP=$stage
$files=@('README.md','RELEASE-NOTES.md','docs/workflow.svg','NOTICES.md','LICENSE.md','build.ps1','build-setup.ps1','icon.ps1','prepare.ps1','assets/RustyRecorder.png','assets/RustyRecorder.ico','setup/Setup.cs','setup/asInvoker.manifest')
$files+=('cache canvas editor export feedback file_tests framing gif history main model options scene storage timeline ui updates wgc win audio audio/preview audio/wasapi win/live_menu win/placement win/take_tests win/target'.Split(' ') | ForEach-Object {"src/$_.rs"})
$files+=('combase d2d1 d3d11 dwmapi dwrite mfplat mfreadwrite winhttp'.Split(' ') | ForEach-Object {"src/$_.def"})
$files+=('Apache-2.0.txt BSD-2-Clause.txt CC-BY-SA-4.0.txt COPYRIGHT-library.html GCC-exception-3.1.txt GPL-2.0-only.txt GPL-3.0-or-later.txt ISC.txt LLVM-exception.txt MIT.txt NCSA.txt OFL-1.1.txt Unicode-3.0.txt'.Split(' ') | ForEach-Object {"Rust-licenses/$_"})
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip=[IO.Compression.ZipFile]::Open("$stage/Source.zip",'Create')
try {
 foreach($file in $files){
  $item=Get-Item -LiteralPath $file
  if($item.Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Check source path $file"}
  [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$item.FullName,$file)|Out-Null
 }
}finally{$zip.Dispose()}
$app=$app.Replace('/','\')
$out=$out.Replace('/','\')
& "$env:SystemRoot/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /win32manifest:setup\asInvoker.manifest /win32icon:assets\RustyRecorder.ico "/out:$out\Setup.exe" "/resource:$app,RustyRecorder.exe" "/resource:$stage\Source.zip,Source.zip" /resource:LICENSE.md,LICENSE.md /resource:NOTICES.md,NOTICES.md setup\Setup.cs
if($LASTEXITCODE){throw 'Setup compilation failed'}
Get-FileHash $app,"$out/Setup.exe"
