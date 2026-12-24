@echo off
setlocal
REM BoxEngine reproducible build (Windows)
REM Usage: build.bat [--skip-wasm] [--skip-tests]

set SKIP_WASM=0
set SKIP_TESTS=0
for %%a in (%*) do (
  if "%%a"=="--skip-wasm" set SKIP_WASM=1
  if "%%a"=="--skip-tests" set SKIP_TESTS=1
)

echo ========================================
echo BoxEngine build
echo ========================================

where cargo >nul 2>nul || (echo ERROR: cargo not found & exit /b 1)
where node  >nul 2>nul || (echo ERROR: node not found & exit /b 1)

echo [1/5] cargo check
cargo check --workspace
if errorlevel 1 (echo ERROR: cargo check failed & exit /b 1)

if "%SKIP_WASM%"=="0" (
  where wasm-pack >nul 2>nul || (echo ERROR: wasm-pack not found. Install: cargo install wasm-pack & exit /b 1)
  echo [2/5] wasm-pack build
  pushd crates\boxengine-wasm
  call wasm-pack build --target web --out-dir ..\..\pkg --release
  if errorlevel 1 (popd & echo ERROR: wasm build failed & exit /b 1)
  popd
  REM wasm-pack already runs wasm-opt -O; -Oz buys extra headroom.
  call node tools\optimize-wasm.mjs pkg\boxengine_wasm_bg.wasm
  REM Mirror pkg/ into js/pkg so the npm `./wasm` export resolves.
  call node tools\sync-pkg.mjs
  if errorlevel 1 (echo ERROR: pkg sync failed & exit /b 1)

  REM P4-2 preview: independent wgpu wasm package, outside the core budget.
  pushd crates\boxengine-wgpu-spike
  call wasm-pack build --target web --out-dir ..\..\webgpu-pkg --release
  if errorlevel 1 (echo WARNING: webgpu preview build failed)
  popd
  REM Keep webgpu-pkg un-optimized: wgpu's wasm uses features the cached
  REM wasm-opt build rejects. It has its own (non-core) size budget.

  REM Gameplay package (ported from BoxUniverse): independent of the core
  REM budget. Its bundled wasm-opt pass is off in Cargo.toml; -Oz runs here
  REM with the features it needs enabled explicitly.
  pushd crates\boxengine-gameplay-wasm
  call wasm-pack build --target web --out-dir ..\..\gameplay-pkg --release
  if errorlevel 1 (popd & echo ERROR: gameplay wasm build failed & exit /b 1)
  popd
  call node tools\optimize-wasm.mjs gameplay-pkg\boxengine_gameplay_wasm_bg.wasm --enable-bulk-memory --enable-nontrapping-float-to-int
  call node tools\sync-pkg.mjs
) else (
  echo [2/5] skip wasm
)

echo [3/5] npm install
call npm --prefix js install --no-audit --no-fund
if errorlevel 1 (echo ERROR: npm install failed & exit /b 1)

echo [4/5] TypeScript + browser bundle
call npm --prefix js run build:js
if errorlevel 1 (echo ERROR: JS build failed & exit /b 1)
echo [packages] npm/PHP installability smoke
call node tools\verify-packages.mjs --skip-build
if errorlevel 1 (echo ERROR: package smoke failed & exit /b 1)

echo [docs] static documentation site
call node tools\build-docs-site.mjs
if errorlevel 1 (echo ERROR: docs site build failed & exit /b 1)
call node tools\verify-docs-site.mjs
if errorlevel 1 (echo ERROR: docs site verification failed & exit /b 1)

if "%SKIP_TESTS%"=="0" (
  echo [5/5] tests
  cargo test --workspace
  if errorlevel 1 (echo ERROR: Rust tests failed & exit /b 1)
  call npm --prefix js test
  if errorlevel 1 (echo ERROR: JS tests failed & exit /b 1)
  REM PHP SDK suite (P2-D); skipped when the php binary is absent.
  where php >nul 2>nul
  if not errorlevel 1 (
    call php php\tests\run.php
    if errorlevel 1 (echo ERROR: PHP SDK tests failed & exit /b 1)
  ) else (
    echo       skip PHP SDK tests: php not found
  )
) else (
  echo [5/5] skip tests
)

REM MCP server for ZCode: .zcode/config.json points at target/release/boxengine-mcp.exe
echo.
echo [MCP] cargo build -p boxengine-mcp --release
cargo build -p boxengine-mcp --release
if errorlevel 1 (echo WARNING: MCP build failed - the registered MCP server may be stale)

echo.
echo Build OK
echo   WASM: pkg\
echo   JS:   js\dist\
endlocal
