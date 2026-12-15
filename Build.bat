@echo off
setlocal
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

pushd "%~dp0app"
cargo fmt --check
if errorlevel 1 (
    popd
    exit /b 1
)
cargo clippy --all-targets -- -D warnings
if errorlevel 1 (
    popd
    exit /b 1
)
cargo test
if errorlevel 1 (
    popd
    exit /b 1
)
cargo build --release
if errorlevel 1 (
    popd
    exit /b 1
)
popd

copy /Y "%~dp0app\target\release\PassGen.exe" "%~dp0PassGen.exe" >nul
echo.
echo [OK] Built pure Rust native PassGen.exe in %~dp0
endlocal
