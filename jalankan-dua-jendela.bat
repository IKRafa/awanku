@echo off
cargo build --release || (pause & exit /b 1)
start "" target\release\awanku.exe "Laptop A" laptop
start "" target\release\awanku.exe "HP B" hp
