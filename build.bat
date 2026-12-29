@echo off
setlocal
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

pushd "%~dp0app"
cargo fmt --check
if errorlevel 1 goto :fail_build
cargo clippy --profile release-fast --all-targets -- -D warnings
if errorlevel 1 goto :fail_build
cargo test --profile release-fast
if errorlevel 1 goto :fail_build
cargo build --release
if errorlevel 1 goto :fail_build
popd

copy /Y "%~dp0app\target\release\PassGen.exe" "%~dp0PassGen.exe" >nul
if errorlevel 1 goto :fail_copy

echo.
echo [OK] Built PassGen.exe. Build cache kept for fast rebuilds.
endlocal
exit /b 0

:fail_build
popd
:fail_copy
echo.
echo [FAIL] Build failed.
endlocal
exit /b 1
