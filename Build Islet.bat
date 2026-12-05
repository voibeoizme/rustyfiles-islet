@echo off
chcp 65001 >nul
title Build Rustyfiles-Islet
echo Build Rustyfiles-Islet: keo code moi tu GitHub, chay test, build ban release, dong goi zip vao thu muc dist.
echo Mat khoang 10-15 phut. Dung tat cua so nay giua chung.
echo.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0packaging-islet\build.ps1" %*
echo.
if errorlevel 1 (
  echo *** BUILD LOI. Xem cac dong "error" o tren. ***
) else (
  echo Xong. File zip nam trong: %~dp0dist
  start "" "%~dp0dist"
)
echo.
pause
