@echo off
setlocal EnableExtensions
chcp 65001 >nul
set "PYTHONUTF8=1"
cd /d "%~dp0"

if not exist ".venv\Scripts\python.exe" (
  echo [ssh-matrix] .venv not found. Run start.cmd once, then retry.
  exit /b 2
)

".venv\Scripts\python.exe" ssh_matrix.py %*
exit /b %errorlevel%
