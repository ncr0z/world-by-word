@echo off
title Every word is a world
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust is not installed yet.
  echo.
  echo 1. Your browser will open rustup.rs. Download and run rustup-init.exe.
  echo 2. Accept the default choices. If it offers to install the Visual Studio C++ tools, say yes.
  echo 3. Run this file again.
  echo.
  start "" https://rustup.rs
  pause
  exit /b 1
)
echo Building. This takes a few seconds the first time...
cargo build --release
if errorlevel 1 (
  echo.
  echo The build failed. Copy the text above and send it to Claude.
  pause
  exit /b 1
)
copy /y target\release\every-word.exe "Every word is a world.exe" >nul
start "" "Every word is a world.exe"
