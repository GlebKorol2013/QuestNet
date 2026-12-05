@echo off
setlocal
cd /d "%~dp0"
if not exist "QuestNet.exe" (
  echo QuestNet.exe not found. Building...
  call "%~dp0BUILD EXE.bat"
  if errorlevel 1 (echo ERROR: Build failed. QuestNet was not launched. & pause & exit /b 1)
)
if not exist "QuestNet.exe" (echo ERROR: QuestNet.exe was not produced. & pause & exit /b 1)
start "" "%~dp0QuestNet.exe"
exit /b 0
