@echo off
setlocal
cd /d "%~dp0"
where rustc >nul 2>&1 || (echo ERROR: Rust not found. Install Rust from https://rustup.rs/ and restart this window. & exit /b 1)
where cargo >nul 2>&1 || (echo ERROR: Cargo not found. Install Rust from https://rustup.rs/. & exit /b 1)
where node >nul 2>&1 || (echo ERROR: Node.js not found. Install Node.js LTS from https://nodejs.org/. & exit /b 1)
where npm >nul 2>&1 || (echo ERROR: npm not found. Reinstall Node.js with npm. & exit /b 1)
echo Installing npm dependencies...
call npm ci
if errorlevel 1 (echo ERROR: npm dependency installation failed. & exit /b 1)
cargo tauri --version 2>nul | findstr /C:"2.12.4" >nul
if errorlevel 1 (
  echo Installing Tauri CLI 2.12.4...
  cargo install tauri-cli --version 2.12.4 --locked --force
  if errorlevel 1 (echo ERROR: Tauri CLI installation failed. & exit /b 1)
)
echo Generating rounded icons from the supplied QuestNet logo...
cargo tauri icon src-tauri/icons/logo-rounded.png
if errorlevel 1 (echo ERROR: Icon generation failed. & exit /b 1)
echo Building QuestNet...
cargo tauri build --bundles nsis
if errorlevel 1 (echo ERROR: Build failed. No executable will be launched. & exit /b 1)
if not exist "src-tauri\target\release\questnet.exe" (echo ERROR: Expected executable not found in src-tauri\target\release. & exit /b 1)
copy /y "src-tauri\target\release\questnet.exe" "QuestNet.exe" >nul
if errorlevel 1 (echo ERROR: Could not copy QuestNet.exe. & exit /b 1)
if exist "src-tauri\target\release\WebView2Loader.dll" (
  copy /y "src-tauri\target\release\WebView2Loader.dll" "WebView2Loader.dll" >nul
  if errorlevel 1 (echo ERROR: Could not copy WebView2Loader.dll. & exit /b 1)
)
echo Build complete: %CD%\QuestNet.exe
echo NSIS installer folder: %CD%\src-tauri\target\release\bundle\nsis
exit /b 0
