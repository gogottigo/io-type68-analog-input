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
cargo build --release --bins
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release --bins failed with exit code $LASTEXITCODE"
}

$backendExe = Join-Path $PSScriptRoot 'target\release\type68-driver.exe'
$launcherBuildExe = Join-Path $PSScriptRoot 'target\release\type68-control-center.exe'
if (-not (Test-Path $backendExe)) {
    throw "Build reported success, but backend executable was not found: $backendExe"
}
if (-not (Test-Path $launcherBuildExe)) {
    throw "Build reported success, but GUI launcher was not found: $launcherBuildExe"
}

# Cargo places the GUI executable under target\release, but the GUI script is
# in the project root. Put the user-facing launcher beside the script.
$rootLauncherExe = Join-Path $PSScriptRoot 'Type68-ControlCenter.exe'
Copy-Item -Path $launcherBuildExe -Destination $rootLauncherExe -Force

Write-Host "`nBuild completed successfully:" -ForegroundColor Green
Write-Host "  Backend: $backendExe" -ForegroundColor Green
Write-Host "  GUI:     $rootLauncherExe" -ForegroundColor Green
Write-Host "`nStart the GUI with .\Type68-ControlCenter.exe or .\Type68-ControlCenter.cmd" -ForegroundColor Cyan
Write-Host 'To create a portable ZIP, run .\package-windows.ps1 after this build.'
