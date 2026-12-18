@echo off
rem BambuCam-HaYTooL — Python kaynak koddan hizli baslatici
cd /d "%~dp0"
where py >nul 2>nul
if %errorlevel%==0 (
  py -3 bambu_cam.py %*
) else (
  python bambu_cam.py %*
)
if errorlevel 1 pause
