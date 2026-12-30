@echo off
rem Double-click entry point. Resolve the PowerShell launcher relative to this file.
rem Keep failures visible; successful application shutdown closes this launcher.
setlocal
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\start-rita.ps1" %*
set "ritaExitCode=%ERRORLEVEL%"
if not "%ritaExitCode%"=="0" (
    echo.
    echo RitaEngine could not start or exited with an error. See the message above.
    pause
)
exit /b %ritaExitCode%
