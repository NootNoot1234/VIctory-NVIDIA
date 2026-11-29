@echo off
rem One-click GTA VI on VIctory-NVIDIA (FSR 3.1 upscaler + FSR 3 frame generation). ASCII only.
rem   PLAY_FRAMEGEN.cmd          menu
rem   PLAY_FRAMEGEN.cmd 1..6     start that mode directly
rem   PLAY_FRAMEGEN.cmd check    only show paths and what is ready
setlocal
set "PS1=%~dp0scripts\play-gta6-framegen.ps1"
set "PSH=powershell"
where pwsh >nul 2>nul && set "PSH=pwsh"
if not exist "%PS1%" (
  echo Not found: %PS1%
  pause
  exit /b 1
)
if /i not "%~1"=="check" goto :menu
%PSH% -NoProfile -ExecutionPolicy Bypass -File "%PS1%" -Check
pause
rem The check's answer is what callers read: a failed check says so.
exit /b %errorlevel%
:menu
set "PICK=%~1"
if not "%PICK%"=="" goto :run

echo ================================================
echo   GTA VI - VIctory-NVIDIA, FSR 3.1 + frame generation
echo   (frame generation is AMD FSR 3, the only kind in this build)
echo ================================================
echo   1. Series X 1440p + frame gen   (recommended)
echo   2. Series X 1440p, no frame gen
echo   3. Series S + frame gen         (faster, softer)
echo   4. Series X 1440p + frame gen + big pools + High priority
echo   5. EXTREME Series S: frame gen + big pools + High priority
echo   6. EXTREME Series X: 1440p frame gen + big pools + High priority
echo   Q. Quit
echo.
choice /c 123456Q /n /m "Choose 1-6 or Q: "
if errorlevel 7 goto :end
if errorlevel 6 (set "PICK=6") else if errorlevel 5 (set "PICK=5") else if errorlevel 4 (set "PICK=4") else if errorlevel 3 (set "PICK=3") else if errorlevel 2 (set "PICK=2") else (set "PICK=1")

:run
echo.
%PSH% -NoProfile -ExecutionPolicy Bypass -File "%PS1%" -Mode %PICK%

:end
echo.
pause
