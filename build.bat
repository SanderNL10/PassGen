@echo off
setlocal
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

pushd "%~dp0app"
cargo fmt --check
if errorlevel 1 (
    popd
    exit /b 1
)
cargo clippy --profile release-fast --all-targets -- -D warnings
if errorlevel 1 (
    popd
    exit /b 1
)
cargo test --profile release-fast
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

if not exist "%~dp0dist" mkdir "%~dp0dist"
copy /Y "%~dp0app\target\release\PassGen.exe" "%~dp0dist\PassGen.exe" >nul
echo.
echo [OK] Built dist\PassGen.exe
endlocal
