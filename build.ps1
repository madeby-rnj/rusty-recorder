$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$tools = Join-Path $PSScriptRoot '.build/toolchain'
$env:TEMP = Join-Path $PSScriptRoot '.build'
$env:TMP = $env:TEMP
$env:PATH = "$tools\bin;$tools\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$env:SystemRoot\System32;$env:SystemRoot"
$compiler = "$tools\bin\rustc.exe"
if ((Get-FileHash $compiler).Hash -ne '367C3E35A480E00FB9110B175995A2AA4A23693AE71D268BF740DEBB5EEFBAB8') {throw 'Unexpected compiler'}
$versionLine = Select-String -Path src/updates.rs -Pattern '^pub const VERSION: &str = "([0-9]+\.[0-9]+\.[0-9]+)";$'
if (!$versionLine) { throw 'Missing app version' }
$version = $versionLine.Matches[0].Groups[1].Value
$output = "dist/test-$version/RustyRecorder.exe"
if(Test-Path $output){throw 'Existing candidate retained. Choose a new version.'}
New-Item -ItemType Directory -Force (Split-Path $output) | Out-Null
foreach ($dll in 'xmllite','shlwapi','mf','mfplat','mfreadwrite','d3d11','combase','dwmapi','d2d1','dwrite','winhttp','gdiplus') {
    & "$tools\lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe" -flavor link /lib /machine:x64 "/def:src/$dll.def" "/out:.build/lib$dll.a"
    if ($LASTEXITCODE) { throw "Cannot prepare $dll" }
}
& $compiler -L native=.build --edition=2021 -C link-self-contained=yes -C opt-level=2 src/main.rs -o $output
if ($LASTEXITCODE) {throw 'Compilation failed'}
& "$PSScriptRoot/icon.ps1" $output -AppVersion $version
$info = (Get-Item $output).VersionInfo
if ($info.FileVersion -ne "$version.0" -or $info.ProductVersion -ne $version) { throw 'Unexpected executable version' }


