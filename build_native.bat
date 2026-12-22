@echo off
setlocal
cd /d "%~dp0"
cargo build --release --manifest-path native\Cargo.toml
if errorlevel 1 exit /b 1
if not exist "bin" mkdir "bin"
copy /Y "native\target\release\zepa.exe" "bin\zepa.exe" >nul
echo Built standalone binary: %~dp0bin\zepa.exe
echo Run: bin\zepa.exe examples\native_hello.zp
