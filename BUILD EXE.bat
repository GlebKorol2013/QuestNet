@echo off
setlocal
cd /d "%~dp0"
rem Output is shown live AND saved to build.log. First build takes 5-20 minutes: do NOT press Ctrl+C.
if /i not "%~1"=="inner" (
  echo Building QuestNet... first build can take 5-20 minutes, please wait. Log: %CD%\build.log
  powershell -NoProfile -ExecutionPolicy Bypass -Command "cmd /c '\"%~f0\" inner' 2>&1 | ForEach-Object { $_.ToString() } | Tee-Object -FilePath build.log"
  echo.
  if exist QuestNet.exe (echo DONE: QuestNet.exe is in this folder.) else (echo BUILD FAILED. Send the file build.log from this folder.)
  pause
  exit /b 0
)
where rustc >nul 2>&1 || (echo Rust MSVC not found. & exit /b 1)
where cargo >nul 2>&1 || (echo Cargo not found. & exit /b 1)
where npm >nul 2>&1 || (echo Node.js/npm not found. & exit /b 1)
if exist QuestNet.exe del /q QuestNet.exe
echo [1/3] Installing npm packages...
call npm ci
if errorlevel 1 (echo npm ci failed. & exit /b 1)
echo [2/3] Compiling Rust and building the app (the longest step, lines 'Compiling ...' mean it is working)...
call npm run tauri -- build --bundles nsis
if errorlevel 1 (echo Tauri build failed. & exit /b 1)
if not exist "src-tauri\target\release\questnet.exe" (echo questnet.exe not found. & exit /b 1)
copy /y "src-tauri\target\release\questnet.exe" "QuestNet.exe" >nul
if errorlevel 1 (echo Copy failed. & exit /b 1)
if exist "src-tauri\target\release\WebView2Loader.dll" copy /y "src-tauri\target\release\WebView2Loader.dll" "WebView2Loader.dll" >nul
echo [3/3] Finished.
echo Built: %CD%\QuestNet.exe
echo Installer: %CD%\src-tauri\target\release\bundle\nsis
exit /b 0
