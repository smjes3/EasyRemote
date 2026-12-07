@echo off
setlocal EnableExtensions
if defined CARGO_HOME set "PATH=%CARGO_HOME%\bin;%PATH%"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cd /d "%~dp0src-tauri"

where cargo >nul 2>nul
if errorlevel 1 (
  echo [run] cargo not found. Install Rust stable and make sure cargo is on PATH.
  exit /b 1
)

rem 直接由 cargo 启动，便于增量编译和调试。
rem run.cmd             debug 构建并启动
rem run.cmd --release   release 构建并启动；不会复制到 dist
echo [run] cargo run %*
cargo run --locked %*
