@echo off
cd /d "%~dp0app"
if "%NDK_HOME%"=="" (echo NDK_HOME belum diatur & pause & exit /b 1)
if not exist gen\android call cargo tauri android init
if not exist gen\android (echo Init Android gagal & pause & exit /b 1)
powershell -NoProfile -ExecutionPolicy Bypass -File "..\siapkan-android.ps1" || (pause & exit /b 1)
call cargo tauri icon "..\awanku-icon.png"
echo Selesai. Lanjut klik jalankan-hp.bat
pause
