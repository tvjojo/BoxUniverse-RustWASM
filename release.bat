@echo off
REM BoxUniverse-RustWASM Release Script for Windows
REM This script prepares and publishes a new release

setlocal enabledelayedexpansion

echo ========================================
echo BoxUniverse-RustWASM Release Script
echo ========================================

REM Check if version is provided
if "%~1"=="" (
    echo Usage: release.bat [version]
    echo Example: release.bat 0.2.0
    exit /b 1
)

set "VERSION=%~1"
echo Preparing release v%VERSION%...

REM Validate version format
echo %VERSION% | findstr /r "^[0-9]*\.[0-9]*\.[0-9]*$" >nul
if %errorlevel% neq 0 (
    echo ERROR: Invalid version format. Use semantic versioning (e.g., 1.0.0)
    exit /b 1
)

REM Check for uncommitted changes
git status --porcelain >nul 2>&1
if %errorlevel% equ 0 (
    echo WARNING: You have uncommitted changes.
    set /p CONTINUE="Continue anyway? (y/N): "
    if /i not "!CONTINUE!"=="y" (
        echo Aborted.
        exit /b 0
    )
)

REM Update version in Cargo.toml
echo.
echo Updating version in Cargo.toml...
powershell -Command "(Get-Content Cargo.toml) -replace 'version = \"[^\"]*\"', 'version = \"%VERSION%\"' | Set-Content Cargo.toml"

REM Update version in package.json
echo Updating version in package.json...
cd js
powershell -Command "(Get-Content package.json) -replace '\"version\": \"[^\"]*\"', '\"version\": \"%VERSION%\"' | Set-Content package.json"
cd ..

REM Update version in composer.json
echo Updating version in composer.json...
cd php
powershell -Command "(Get-Content composer.json) -replace '\"version\": \"[^\"]*\"', '\"version\": \"%VERSION%\"' | Set-Content composer.json"
cd ..

REM Update CHANGELOG.md
echo.
echo Updating CHANGELOG.md...
echo. >> CHANGELOG.md
echo ## [%VERSION%] - %DATE% >> CHANGELOG.md
echo. >> CHANGELOG.md
echo ### Added >> CHANGELOG.md
echo - Release v%VERSION% >> CHANGELOG.md
echo. >> CHANGELOG.md

REM Run tests
echo.
echo Running tests...
cargo test
if %errorlevel% neq 0 (
    echo ERROR: Tests failed! Fix issues before releasing.
    exit /b 1
)

REM Build release
echo.
echo Building release...
call build-advanced.bat --release --clean
if %errorlevel% neq 0 (
    echo ERROR: Build failed!
    exit /b 1
)

REM Create git tag
echo.
echo Creating git tag v%VERSION%...
git add .
git commit -m "Release v%VERSION%"
git tag -a "v%VERSION%" -m "Release v%VERSION%"

REM Push to remote
echo.
set /p PUSH="Push to remote? (y/N): "
if /i "!PUSH!"=="y" (
    git push origin main
    git push origin "v%VERSION%"
    echo Pushed to remote!
)

REM Publish npm package
echo.
set /p PUBLISH_NPM="Publish npm package? (y/N): "
if /i "!PUBLISH_NPM!"=="y" (
    cd js
    npm publish --access public
    cd ..
    echo npm package published!
)

REM Summary
echo.
echo ========================================
echo Release v%VERSION% Summary
echo ========================================
echo.
echo Files updated:
echo   - Cargo.toml
echo   - js/package.json
echo   - php/composer.json
echo   - CHANGELOG.md
echo.
echo Build artifacts:
echo   - pkg/ (WASM module)
echo   - js/dist/ (JavaScript bundle)
echo.
echo Git:
echo   - Tag: v%VERSION%
echo   - Commit: Release v%VERSION%
echo.
echo Next steps:
echo   1. Verify the release on GitHub
echo   2. Update documentation if needed
echo   3. Announce the release
echo.
echo ========================================
echo Release v%VERSION% completed!
echo ========================================
echo.

endlocal
