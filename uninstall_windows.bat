@echo off
setlocal EnableExtensions

set "ZEPA_BIN=%USERPROFILE%\.zepa\bin"
set "ZEPA_EXE=%ZEPA_BIN%\zepa.exe"
set "LEGACY_ZAP_BIN=%USERPROFILE%\.zap\bin"
set "LEGACY_ZAP_EXE=%LEGACY_ZAP_BIN%\zap.exe"

if exist "%ZEPA_EXE%" (
  del /F /Q "%ZEPA_EXE%" >nul
  if errorlevel 1 (
    echo Zepa executable ကို ဖယ်ရှား၍ မရပါ။
    exit /b 1
  )
  echo Zepa executable ကို ဖယ်ရှားပြီးပါပြီ။
) else (
  echo Zepa executable မတွေ့ပါ။
)

if exist "%LEGACY_ZAP_EXE%" (
  del /F /Q "%LEGACY_ZAP_EXE%" >nul
  echo Legacy Zap executable ကို ဖယ်ရှားပြီးပါပြီ။
)
powershell -NoProfile -ExecutionPolicy Bypass -Command "$bins=@([Environment]::ExpandEnvironmentVariables('%ZEPA_BIN%'),[Environment]::ExpandEnvironmentVariables('%LEGACY_ZAP_BIN%')); $current=[Environment]::GetEnvironmentVariable('Path','User'); if ($null -ne $current) { $parts=$current -split ';' | Where-Object { $_ -and ($bins -notcontains $_) }; [Environment]::SetEnvironmentVariable('Path', ($parts -join ';'), 'User') }"
if errorlevel 1 (
  echo User PATH မှ legacy Zap entry ကို ဖယ်ရှား၍ မရပါ။
  exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -Command "$bin=[Environment]::ExpandEnvironmentVariables('%ZEPA_BIN%'); $current=[Environment]::GetEnvironmentVariable('Path','User'); if ($null -ne $current) { $parts=$current -split ';' | Where-Object { $_ -and ($_ -ne $bin) }; [Environment]::SetEnvironmentVariable('Path', ($parts -join ';'), 'User') }"
if errorlevel 1 (
  echo User PATH မှ Zepa entry ကို ဖယ်ရှား၍ မရပါ။
  exit /b 1
)

echo Zepa uninstall completed. Command Prompt အသစ်ဖွင့်ပြီး PATH ပြောင်းလဲမှုကို အသုံးပြုပါ။
endlocal
