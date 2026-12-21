# Pinned SHA-256 values from the Rust release manifest signed by
# 108F 6620 5EAE B0AA A8DD 5E1C 85AB 96E6 FA1B E5FE.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (Test-Path .build) {throw 'Use a clean source directory. Existing tools will not be overwritten.'}
New-Item -ItemType Directory .build/toolchain | Out-Null
Set-Location .build
$hashes = @{
 'rustc'='d22d212fae56034ed225dc690816add8c5c66e79ef9b1bf2099487abec7a7e35'
 'rust-std'='3a0f58898d137dd68c8cfc3533989914420d7f4135cde62fbefec2d9a83058d6'
 'rust-mingw'='57952de9d26e918229a67875aac81729e18932592af6c21a2de1224594da63a6'
}
$target = 'x86_64-pc-windows-gnu'
foreach ($pkg in 'rustc','rust-std','rust-mingw') {
    $name = "$pkg-1.100.1-$target"
    & "$env:SystemRoot\System32\curl.exe" -q -fsS -o "$name.tar.xz" "https://static.rust-lang.org/dist/2026-11-27/$name.tar.xz"
    if ($LASTEXITCODE -or (Get-FileHash "$name.tar.xz").Hash -ne $hashes[$pkg]) {throw "Unverified component $pkg"}
    & "$env:SystemRoot\System32\tar.exe" -xf "$name.tar.xz"
    if ($LASTEXITCODE) {throw "Extraction failed for $pkg"}
    $dir = "$name/$pkg"
    if ($pkg -eq 'rust-std') {$dir += "-$target"}
    Copy-Item "$dir/*" -Destination (Resolve-Path toolchain).Path -Recurse -Force
}
Set-Location $PSScriptRoot
