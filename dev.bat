@echo off
REM BoxUniverse-RustWASM Development Script for Windows
REM This script starts the development server with hot reload

echo ========================================
echo BoxUniverse-RustWASM Dev Server
echo ========================================

REM Build first
echo Building project...
call build.bat
if %errorlevel% neq 0 (
    echo Build failed!
    exit /b 1
)

REM Start development server
echo.
echo Starting development server...
echo Open http://localhost:8080 in your browser
echo Press Ctrl+C to stop
echo.

cd examples\basic
npx serve -l 8080 -s .
