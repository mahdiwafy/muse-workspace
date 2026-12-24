@echo off
rem Menjalankan muse-workspace dengan data login di folder .data
cd /d "%~dp0"
if not exist "target\debug\muse-workspace.exe" (
  echo Program belum dibangun. Jalankan dulu: cargo build -p muse-workspace --features desktop
  pause
  exit /b 1
)
set "MUSE_WORKSPACE_DIR=%~dp0.data"
start "muse-workspace" "target\debug\muse-workspace.exe"
