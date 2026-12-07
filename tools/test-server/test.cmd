@echo off
setlocal EnableExtensions
chcp 65001 >nul
set "PYTHONUTF8=1"
cd /d "%~dp0"

if not exist ".venv\Scripts\python.exe" (
  echo [test-server] .venv missing; run start.cmd once first.
  exit /b 1
)

".venv\Scripts\python.exe" -m unittest discover -s tests -t . -v
exit /b %errorlevel%
