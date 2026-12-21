$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$tools = Join-Path $PSScriptRoot '.build/toolchain'
$env:TEMP = Join-Path $PSScriptRoot '.build'
$env:TMP = $env:TEMP
$env:PATH = "$tools\bin;$tools\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$env:SystemRoot\System32;$env:SystemRoot"
$compiler = "$tools\bin\rustc.exe"
if ((Get-FileHash $compiler).Hash -ne '367C3E35A480E00FB9110B175995A2AA4A23693AE71D268BF740DEBB5EEFBAB8') {throw 'Unexpected compiler'}
if(Test-Path dist/test-0.7.14/RustyRecorder.exe){throw 'Existing candidate retained. Choose a new version.'}
New-Item -ItemType Directory -Force dist/test-0.7.14 | Out-Null
foreach ($dll in 'mfplat','mfreadwrite','d3d11','combase','dwmapi','d2d1','dwrite','winhttp') {
    & "$tools\lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe" -flavor link /lib /machine:x64 "/def:src/$dll.def" "/out:.build/lib$dll.a"
    if ($LASTEXITCODE) { throw "Cannot prepare $dll" }
}
& $compiler -L native=.build --edition=2021 -C link-self-contained=yes -C opt-level=2 src/main.rs -o dist/test-0.7.14/RustyRecorder.exe
if ($LASTEXITCODE) {throw 'Compilation failed'}
& "$PSScriptRoot/icon.ps1" dist/test-0.7.14/RustyRecorder.exe


