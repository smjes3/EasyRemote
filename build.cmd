@echo off
setlocal EnableExtensions
if defined CARGO_HOME set "PATH=%CARGO_HOME%\bin;%PATH%"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cd /d "%~dp0src-tauri"

where cargo >nul 2>nul
if errorlevel 1 (
  echo [build] cargo not found. Install Rust stable and make sure cargo is on PATH.
  exit /b 1
)

rem 优先使用 MSVC：WebView2Loader 会静态链接，产物是单个 exe。
rem 没有 MSVC 时回退 GNU，此时必须能找到 gcc，并随 exe 分发 WebView2Loader.dll。
set "MSVC=0"
if exist "%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" (
  for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "MSVC=1"
)
where link.exe >nul 2>nul && set "MSVC=1"

if "%MSVC%"=="1" (
  set "TOOLCHAIN=+stable-x86_64-pc-windows-msvc"
  echo [build] toolchain: MSVC ^(single exe, WebView2Loader linked statically^)
) else (
  if exist "%USERPROFILE%\tools\mingw64\bin\gcc.exe" set "PATH=%USERPROFILE%\tools\mingw64\bin;%PATH%"
  where gcc >nul 2>nul
  if errorlevel 1 (
    echo [build] MSVC not found and gcc is not on PATH.
    echo [build] Install Visual Studio Build Tools with the C++ workload, or put MinGW-w64 gcc on PATH.
    exit /b 1
  )
  set "TOOLCHAIN=+stable-x86_64-pc-windows-gnu"
  echo [build] toolchain: GNU ^(exe + WebView2Loader.dll^)
)

cargo %TOOLCHAIN% build --release --locked
if errorlevel 1 exit /b 1

set "OUT=%~dp0dist"
if not exist "%OUT%" mkdir "%OUT%"
copy /Y target\release\easyremote.exe "%OUT%\easyremote.exe" >nul
if errorlevel 1 (
  echo [build] Cannot replace %OUT%\easyremote.exe. Close EasyRemote and retry.
  exit /b 1
)

if "%MSVC%"=="1" (
  if exist "%OUT%\WebView2Loader.dll" del /Q "%OUT%\WebView2Loader.dll"
  echo Build done: %OUT%\easyremote.exe ^(single file^)
) else (
  copy /Y target\release\WebView2Loader.dll "%OUT%\WebView2Loader.dll" >nul
  if errorlevel 1 exit /b 1
  echo Build done: %OUT%\easyremote.exe + WebView2Loader.dll
)
