@echo off
setlocal DisableDelayedExpansion
if not exist "%~dp0..\verified\SHA256SUMS.txt" exit /b 1
if not exist "%~dp0.temporary-profile\" exit /b 1
start "" /d "%~dp0Portable" "%~dp0Portable\App\Nhevio.exe" --gui --data-dir "%~dp0.temporary-profile"
