@echo off
setlocal
cd /d "%~dp0"
where rustc >nul 2>&1 || (echo Rust MSVC not found. & exit /b 1)
where cargo >nul 2>&1 || (echo Cargo not found. & exit /b 1)
where npm >nul 2>&1 || (echo Node.js/npm not found. & exit /b 1)
call npm ci
if errorlevel 1 (echo npm ci failed. & exit /b 1)
call npm run tauri -- build --bundles nsis
if errorlevel 1 (echo Tauri build failed. & exit /b 1)
if not exist "src-tauri\target\release\questnet.exe" (echo questnet.exe not found. & exit /b 1)
copy /y "src-tauri\target\release\questnet.exe" "QuestNet.exe" >nul
if errorlevel 1 (echo Copy failed. & exit /b 1)
if exist "src-tauri\target\release\WebView2Loader.dll" copy /y "src-tauri\target\release\WebView2Loader.dll" "WebView2Loader.dll" >nul
echo Built: %CD%\QuestNet.exe
echo Installer: %CD%\src-tauri\target\release\bundle\nsis
exit /b 0
