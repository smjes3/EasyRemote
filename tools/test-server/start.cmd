@echo off
setlocal EnableExtensions
chcp 65001 >nul
set "PYTHONUTF8=1"
cd /d "%~dp0"

if not exist ".venv\Scripts\python.exe" (
  where py >nul 2>nul
  if not errorlevel 1 (
    py -3 -m venv .venv
  ) else (
    python -m venv .venv
  )
  if errorlevel 1 goto :fail
)

".venv\Scripts\python.exe" -c "import paramiko" >nul 2>nul
if errorlevel 1 (
  echo [test-server] installing Paramiko ...
  ".venv\Scripts\python.exe" -m pip install --disable-pip-version-check -r requirements.txt
  if errorlevel 1 goto :fail
)

".venv\Scripts\python.exe" run.py %*
exit /b %errorlevel%

:fail
echo.
echo [test-server] failed to prepare Python. Install Python 3.10+ and retry.
exit /b 1
