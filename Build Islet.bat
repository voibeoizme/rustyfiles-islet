@echo off
chcp 65001 >nul
title Build Rustyfiles-Islet
echo Build Islet Fast - mac dinh dong goi vao dist\fast.
echo Lan dau co the lau do tao cache. Dung tat cua so nay giua chung.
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
