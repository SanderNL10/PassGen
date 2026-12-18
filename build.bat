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

copy /Y "%~dp0app\target\release\PassGen.exe" "%~dp0PassGen.exe" >nul
echo.
echo [OK] Built PassGen.exe
endlocal
