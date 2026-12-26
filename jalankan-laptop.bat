@echo off
cd /d "%~dp0"
cargo build --release || (pause & exit /b 1)
start "" target\release\awanku.exe
