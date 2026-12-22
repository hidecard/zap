@echo off
setlocal EnableExtensions
cd /d "%~dp0"

REM Zepa standalone Windows installer.
REM The release archive already contains bin\zepa.exe; no extra runtime is required.
set "ZEPA_SOURCE=%~dp0bin\zepa.exe"
if not exist "%ZEPA_SOURCE%" (
  echo Zepa binary မတွေ့ပါ: "%ZEPA_SOURCE%"
  echo Official Windows archive ထဲက bin\zepa.exe ပါသော package ကို အသုံးပြုပါ။
  exit /b 1
)

set "ZEPA_BIN=%USERPROFILE%\.zepa\bin"
if not exist "%ZEPA_BIN%" mkdir "%ZEPA_BIN%"
if errorlevel 1 (
  echo Zepa installation directory ဖန်တီး၍ မရပါ: "%ZEPA_BIN%"
  exit /b 1
)

copy /Y "%ZEPA_SOURCE%" "%ZEPA_BIN%\zepa.exe" >nul
if errorlevel 1 (
  echo zepa.exe ကို copy လုပ်၍ မရပါ။
  exit /b 1
)

REM Persist the user-level PATH without setx's length/truncation limitations.
powershell -NoProfile -ExecutionPolicy Bypass -Command "$bin=[Environment]::ExpandEnvironmentVariables('%ZEPA_BIN%'); $current=[Environment]::GetEnvironmentVariable('Path','User'); if ([string]::IsNullOrWhiteSpace($current)) {$current=''}; $parts=$current -split ';' | Where-Object { $_ -and ($_ -ne $bin) }; [Environment]::SetEnvironmentVariable('Path', (($parts + $bin) -join ';'), 'User')"
if errorlevel 1 (
  echo User PATH ကို update လုပ်၍ မရပါ။ Direct path ဖြင့် ဆက်သုံးနိုင်ပါသည်:
  echo "%ZEPA_BIN%\zepa.exe" --version
) else (
  echo User PATH ကို update လုပ်ပြီးပါပြီ။
)

set "PATH=%ZEPA_BIN%;%PATH%"
echo.
echo Zepa executable ကို install လုပ်ပြီးပါပြီ။
"%ZEPA_BIN%\zepa.exe" --version
echo.
echo လက်ရှိ Command Prompt မှာ ချက်ချင်းသုံးရန်:
echo   "%ZEPA_BIN%\zepa.exe" main.zp
echo.
echo Command Prompt အသစ်ဖွင့်ပြီး မည်သည့် folder မှာမဆို သုံးရန်:
echo   zepa main.zp
endlocal
