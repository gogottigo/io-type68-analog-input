param(
    [double]$FullMm = 3.58,
    [double]$DeadzoneMm = 0.15,
    [string]$AnalogMap = '34,49,50,51',
    [string]$ButtonMap = 'none',
    [switch]$NoBlockKeys,
    [switch]$TraceAxes,
    [ValidateSet('subtract', 'neutral', 'last')]
    [string]$Socd = 'subtract'
)

$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'target\release\type68-driver.exe'
if (-not (Test-Path $exe)) {
    throw "Executable not found: $exe. Run .\build-windows.ps1 first."
}

$argsList = @('gamepad', '--full-mm', $FullMm.ToString([Globalization.CultureInfo]::InvariantCulture), '--deadzone-mm', $DeadzoneMm.ToString([Globalization.CultureInfo]::InvariantCulture), '--socd', $Socd, '--analog-map', $AnalogMap, '--button-map', $ButtonMap)
if ($NoBlockKeys) { $argsList += '--no-block-keys' }
if ($TraceAxes) { $argsList += '--trace-axes' }

& $exe @argsList
exit $LASTEXITCODE
