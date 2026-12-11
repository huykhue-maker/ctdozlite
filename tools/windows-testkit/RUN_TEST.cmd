@echo off
if /i "%~1"=="--ci-preflight" goto preflight
start "" "%~dp0TestKit\TestKit.exe"
exit /b %errorlevel%
:preflight
start "" /wait "%~dp0TestKit\TestKit.exe" --ci-preflight
exit /b %errorlevel%
