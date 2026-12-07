@echo off
setlocal EnableExtensions
if defined CARGO_HOME set "PATH=%CARGO_HOME%\bin;%PATH%"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
  echo [test] cargo not found. Install Rust stable and make sure cargo is on PATH.
  exit /b 1
)
where node >nul 2>nul
if errorlevel 1 (
  echo [test] node not found. Install Node.js 22 and make sure node is on PATH.
  exit /b 1
)

echo [1/5] i18n lint ...
node "tools\i18n-lint.js"
if errorlevel 1 exit /b 1

echo [2/5] JavaScript syntax ...
for %%f in ("frontend\*.js") do (
  node --check "%%~ff"
  if errorlevel 1 exit /b 1
)
for %%f in ("frontend\js\*.js") do (
  node --check "%%~ff"
  if errorlevel 1 exit /b 1
)
for %%f in ("tests\frontend\*.js") do (
  node --check "%%~ff"
  if errorlevel 1 exit /b 1
)

echo [3/5] Rust formatting + unit tests + static contract tests ...
cd /d "%~dp0src-tauri"
cargo fmt --all -- --check
if errorlevel 1 exit /b 1
cargo test --locked
if errorlevel 1 exit /b 1

echo [4/5] Frontend logic + drag + keymap + theme + width + mouse tests (node) ...
cd /d "%~dp0tests\frontend"
for %%t in (logic.test.js drag.test.js clipboard.test.js i18n.test.js keys.test.js settings.test.js themes.test.js width.test.js mouse.test.js password-toggle.test.js) do (
  node "%%t"
  if errorlevel 1 exit /b 1
)

echo [5/5] SSH compatibility matrix ...
cd /d "%~dp0"
if exist "tools\test-server\.venv\Scripts\python.exe" (
  call "tools\test-server\test.cmd"
  if errorlevel 1 exit /b 1
  call "tools\test-server\ssh-matrix.cmd"
  if errorlevel 1 exit /b 1
) else (
  echo   skipped: tools\test-server\.venv not found; run tools\test-server\start.cmd once.
)

echo All tests passed.
