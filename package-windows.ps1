param(
    [string]$Version = ''
)

$ErrorActionPreference = 'Stop'
$Root = $PSScriptRoot

if ([string]::IsNullOrWhiteSpace($Version)) {
    $cargoToml = Get-Content -Raw -Path (Join-Path $Root 'Cargo.toml')
    $match = [regex]::Match($cargoToml, '(?m)^version\s*=\s*"([^"]+)"')
    if (-not $match.Success) { throw 'Could not read package version from Cargo.toml.' }
    $Version = $match.Groups[1].Value
}

$Exe = Join-Path $Root 'target\release\type68-driver.exe'
$LauncherExe = Join-Path $Root 'target\release\type68-control-center.exe'
if (-not (Test-Path $Exe)) { throw "Backend executable not found: $Exe" }
if (-not (Test-Path $LauncherExe)) { throw "GUI launcher executable not found: $LauncherExe" }

$Dist = Join-Path $Root 'dist'
$PackageName = "Type68-ControlCenter-v$Version-win-x64"
$PackageDir = Join-Path $Dist $PackageName
$ZipPath = Join-Path $Dist "$PackageName.zip"

if (Test-Path $PackageDir) { Remove-Item -Recurse -Force $PackageDir }
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }

$RuntimeExeDir = Join-Path $PackageDir 'target\release'
$ProfilesDir = Join-Path $PackageDir 'profiles'
New-Item -ItemType Directory -Force -Path $RuntimeExeDir, $ProfilesDir | Out-Null

Copy-Item $Exe (Join-Path $RuntimeExeDir 'type68-driver.exe')
Copy-Item $LauncherExe (Join-Path $PackageDir 'Type68-ControlCenter.exe')
Copy-Item (Join-Path $Root 'Type68-ControlCenter.ps1') $PackageDir
Copy-Item (Join-Path $Root 'Type68-ControlCenter.cmd') $PackageDir
Copy-Item (Join-Path $Root 'README-RU-START.md') $PackageDir
$Changelog = Join-Path $Root "CHANGELOG-v$Version-RU.md"
if (-not (Test-Path $Changelog)) { throw "Changelog not found: $Changelog" }
Copy-Item $Changelog $PackageDir
Copy-Item (Join-Path $Root 'LICENSE') $PackageDir
Copy-Item (Join-Path $Root 'THIRD-PARTY-NOTICES.md') $PackageDir
Copy-Item (Join-Path $Root 'profiles\*.json') $ProfilesDir

Compress-Archive -Path (Join-Path $PackageDir '*') -DestinationPath $ZipPath -CompressionLevel Optimal
Write-Host "Package created: $ZipPath" -ForegroundColor Green
