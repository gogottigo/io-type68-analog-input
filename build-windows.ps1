$ErrorActionPreference = 'Stop'

if ($env:OS -ne 'Windows_NT') {
    throw 'Run this script from Windows PowerShell, not Linux/WSL.'
}

# Detect the OS architecture without RuntimeInformation so this also works
# in Windows PowerShell 5.1 on older .NET Framework installations.
$nativeArch = $env:PROCESSOR_ARCHITEW6432
if ([string]::IsNullOrWhiteSpace($nativeArch)) {
    $nativeArch = $env:PROCESSOR_ARCHITECTURE
}
if ([string]::IsNullOrWhiteSpace($nativeArch)) {
    $nativeArch = if ([Environment]::Is64BitOperatingSystem) { 'AMD64' } else { 'x86' }
}

switch -Regex ($nativeArch) {
    '^(AMD64|x64)$' { $arch = 'X64'; break }
    '^(ARM64)$'    { $arch = 'ARM64'; break }
    default        { $arch = 'X86' }
}

if ($arch -ne 'X64') {
    throw "This prototype is currently packaged for Windows x64; detected: $arch ($nativeArch)"
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Cargo was not found. Install Rust with the x86_64-pc-windows-msvc toolchain, reopen PowerShell, and retry.'
}

if (-not (Get-Command rustc -ErrorAction SilentlyContinue)) {
    throw 'rustc was not found. Install the Rust toolchain and reopen PowerShell.'
}

Write-Host '== Rust toolchain ==' -ForegroundColor Cyan
rustc --version
cargo --version

Write-Host "`n== Running tests on Windows ==" -ForegroundColor Cyan
cargo test
if ($LASTEXITCODE -ne 0) {
    throw "cargo test failed with exit code $LASTEXITCODE"
}

Write-Host "`n== Building release executable ==" -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release failed with exit code $LASTEXITCODE"
}

$exe = Join-Path $PSScriptRoot 'target\release\type68-driver.exe'
if (-not (Test-Path $exe)) {
    throw "Build reported success, but executable was not found: $exe"
}

Write-Host "`nBuild completed: $exe" -ForegroundColor Green
Write-Host 'Next: close IO Hub, then run .\target\release\type68-driver.exe list'
