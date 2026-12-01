@echo off
REM play-victory-rdna2.cmd - CMD entry to the VIctory RDNA 2 launcher.
REM
REM This is a thin wrapper around scripts\play-victory-rdna2.ps1, which holds
REM all the logic (profiles, config, preflight, backup, launch, logging). It is
REM the launcher for double-clicking or for scripts that want CMD.
REM
REM Arguments pass straight through to the PowerShell launcher, for example:
REM   play-victory-rdna2.cmd                       (menu)
REM   play-victory-rdna2.cmd -Profile Normal
REM   play-victory-rdna2.cmd -Profile Diagnostic
REM   play-victory-rdna2.cmd -Profile Performance -FrameGen 0
REM   play-victory-rdna2.cmd -Check
REM
REM Run with Windows PowerShell 5.1. No profile, execution policy bypassed so
REM the launcher runs from any folder without a policy change.

setlocal
set "ROOT=%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%play-victory-rdna2.ps1" %*
set "RC=%ERRORLEVEL%"
endlocal & exit /b %RC%
