@echo off
cd /d "%~dp0app"
call cargo tauri android dev
pause
