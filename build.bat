@echo off
REM ============================================================
REM  Nava Player v2.0 - Build single-file native Nava.exe
REM  Requires Rust toolchain (https://rustup.rs) + MSVC Build Tools
REM ============================================================
setlocal
cd /d "%~dp0"

echo.
echo ============================================================
echo   Nava Player v2.0 - Building native Nava.exe
echo   folder: %CD%
echo ============================================================
echo.

where cargo >nul 2>&1 || goto :norust

echo [1/3] Running unit tests...
cargo test
if errorlevel 1 goto :buildfail

echo [2/3] Compiling optimized release binary...
cargo build --release
if errorlevel 1 goto :buildfail

echo [3/3] Packaging dist\Nava.exe...
if not exist dist mkdir dist
copy /Y target\release\Nava.exe dist\Nava.exe >nul

echo.
echo ============================================================
echo   Done! Your standalone native executable is ready:
echo       %CD%\dist\Nava.exe
echo.
echo   Tips:
echo     dist\Nava.exe --diagnose   (audio stack + memory check)
echo ============================================================
echo.
pause
exit /b 0

:norust
echo.
echo *** Rust / Cargo was not found in PATH. ***
echo  Install Rust from https://rustup.rs/ and Visual Studio C++ Build Tools,
echo  then reopen this terminal and run build.bat again.
echo.
pause
exit /b 1

:buildfail
echo.
echo *** Build failed. Check the compiler output above. ***
echo.
pause
exit /b 1
