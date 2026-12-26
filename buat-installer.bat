@echo off
cd /d "%~dp0app"
if exist "%USERPROFILE%\.tauri\awanku.key" set "TAURI_SIGNING_PRIVATE_KEY=%USERPROFILE%\.tauri\awanku.key"
call cargo tauri build --bundles nsis || (pause & exit /b 1)
echo.
echo Installer selesai dibuat di:
echo %~dp0target\release\bundle\nsis\
pause
