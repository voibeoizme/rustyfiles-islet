@echo off
chcp 65001 >nul
title Build Rustyfiles-Islet (nhanh, bo test)
echo Build Rustyfiles-Islet NHANH: keo code moi, KHONG chay test, build ban release, dong goi zip vao dist.
echo Mat khoang 6-10 phut. Dung tat cua so nay giua chung.
echo.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0packaging-islet\build.ps1" -SkipTests
echo.
if errorlevel 1 (
  echo *** BUILD LOI. Xem cac dong "error" o tren. ***
) else (
  echo Xong. File zip nam trong: %~dp0dist
  start "" "%~dp0dist"
)
echo.
pause
