@echo off
REM BoxUniverse-RustWASM Advanced Build Script for Windows
REM This script provides advanced build options and optimization

setlocal enabledelayedexpansion

echo ========================================
echo BoxUniverse-RustWASM Advanced Build
echo ========================================

REM Parse command line arguments
set "BUILD_MODE=release"
set "OPTIMIZE=true"
set "TEST=true"
set "CLEAN=false"

:parse_args
if "%~1"=="" goto :start_build
if "%~1"=="--debug" (
    set "BUILD_MODE=debug"
    shift
    goto :parse_args
)
if "%~1"=="--release" (
    set "BUILD_MODE=release"
    shift
    goto :parse_args
)
if "%~1"=="--no-optimize" (
    set "OPTIMIZE=false"
    shift
    goto :parse_args
)
if "%~1"=="--no-test" (
    set "TEST=false"
    shift
    goto :parse_args
)
if "%~1"=="--clean" (
    set "CLEAN=true"
    shift
    goto :parse_args
)
if "%~1"=="--help" (
    echo Usage: build.bat [options]
    echo.
    echo Options:
    echo   --debug        Build in debug mode
    echo   --release      Build in release mode (default)
    echo   --no-optimize  Skip WASM optimization
    echo   --no-test      Skip running tests
    echo   --clean        Clean before building
    echo   --help         Show this help
    exit /b 0
)
echo Unknown option: %~1
exit /b 1

:start_build
echo Build mode: %BUILD_MODE%
echo Optimize: %OPTIMIZE%
echo Run tests: %TEST%
echo Clean: %CLEAN%
echo.

REM Check prerequisites
echo Checking prerequisites...

where cargo >nul 2>nul
if %errorlevel% neq 0 (
    echo ERROR: cargo not found. Please install Rust.
    exit /b 1
)

where wasm-pack >nul 2>nul
if %errorlevel% neq 0 (
    echo ERROR: wasm-pack not found. Please install with: cargo install wasm-pack
    exit /b 1
)

where node >nul 2>nul
if %errorlevel% neq 0 (
    echo ERROR: node not found. Please install Node.js.
    exit /b 1
)

echo All prerequisites found!

REM Clean if requested
if "%CLEAN%"=="true" (
    echo.
    echo Cleaning build artifacts...
    if exist "pkg" rmdir /s /q "pkg"
    if exist "js\dist" rmdir /s /q "js\dist"
    if exist "target" rmdir /s /q "target"
    echo Clean completed!
)

REM Run Clippy for code quality
echo.
echo Running Clippy for code quality...
cargo clippy --all-targets --all-features -- -D warnings
if %errorlevel% neq 0 (
    echo WARNING: Clippy found issues. Please fix them before building.
)

REM Run tests if requested
if "%TEST%"=="true" (
    echo.
    echo Running Rust tests...
    cargo test
    if %errorlevel% neq 0 (
        echo ERROR: Tests failed!
        exit /b 1
    )
    echo Tests passed!
)

REM Build WASM module
echo.
echo Building WASM module...
cd crates\boxengine-wasm

if "%BUILD_MODE%"=="release" (
    call wasm-pack build --target web --out-dir ..\..\pkg --release
) else (
    call wasm-pack build --target web --out-dir ..\..\pkg --dev
)

if %errorlevel% neq 0 (
    echo ERROR: WASM build failed!
    exit /b 1
)
cd ..\..

echo WASM module built successfully!

REM Optimize WASM if requested
if "%OPTIMIZE%"=="true" (
    if "%BUILD_MODE%"=="release" (
        echo.
        echo Optimizing WASM size...
        where wasm-opt >nul 2>nul
        if %errorlevel% equ 0 (
            set "WASM_SIZE_BEFORE=0"
            for %%A in (pkg\boxengine_bg.wasm) do set "WASM_SIZE_BEFORE=%%~zA"
            
            wasm-opt -Oz -o pkg\boxengine_bg.wasm pkg\boxengine_bg.wasm
            
            set "WASM_SIZE_AFTER=0"
            for %%A in (pkg\boxengine_bg.wasm) do set "WASM_SIZE_AFTER=%%~zA"
            
            set /a "SIZE_DIFF=%WASM_SIZE_BEFORE% - %WASM_SIZE_AFTER%"
            set /a "SIZE_PERCENT=%SIZE_DIFF% * 100 / %WASM_SIZE_BEFORE%"
            
            echo WASM optimized!
            echo   Before: %WASM_SIZE_BEFORE% bytes
            echo   After:  %WASM_SIZE_AFTER% bytes
            echo   Saved:  %SIZE_DIFF% bytes (!SIZE_PERCENT!%%)
        ) else (
            echo WARNING: wasm-opt not found. Skipping optimization.
            echo Install with: cargo install wasm-opt
        )
    )
)

REM Build JavaScript
echo.
echo Building JavaScript...
cd js

echo Installing npm dependencies...
call npm install
if %errorlevel% neq 0 (
    echo ERROR: npm install failed!
    exit /b 1
)

echo Building TypeScript...
call npm run build
if %errorlevel% neq 0 (
    echo ERROR: JavaScript build failed!
    exit /b 1
)

cd ..

echo JavaScript built successfully!

REM Run JavaScript tests if requested
if "%TEST%"=="true" (
    echo.
    echo Running JavaScript tests...
    cd js
    call npm test
    if %errorlevel% neq 0 (
        echo WARNING: Some JavaScript tests failed!
    )
    cd ..
)

REM Generate build report
echo.
echo ========================================
echo Build Report
echo ========================================

echo.
echo Output files:
if exist "pkg\boxengine_bg.wasm" (
    for %%A in (pkg\boxengine_bg.wasm) do echo   - WASM: %%~zA bytes
)
if exist "js\dist\index.js" (
    for %%A in (js\dist\index.js) do echo   - JS: %%~zA bytes
)

echo.
echo Build artifacts:
echo   - pkg/                    (WASM module)
echo   - js/dist/                (JavaScript bundle)
echo   - js/dist/index.d.ts      (TypeScript definitions)

echo.
echo Usage:
echo   1. Copy pkg/ folder to your web server
echo   2. Import: import { BoxEngine } from './boxengine_wasm.js';
echo   3. Or use the JavaScript API: import { BoxEngine } from './js/dist/index.js';

echo.
echo ========================================
echo Build completed successfully!
echo ========================================
echo.

endlocal
