@echo off
setlocal
cd /d "%~dp0"
echo Starting Type68 Control Center...
powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File "%~dp0Type68-ControlCenter.ps1"
set "PS_EXIT=%ERRORLEVEL%"
if not "%PS_EXIT%"=="0" (
  echo.
  echo Type68 Control Center failed with exit code %PS_EXIT%.
  echo Send a screenshot of this window or copy the error text.
  pause
)
exit /b %PS_EXIT%
