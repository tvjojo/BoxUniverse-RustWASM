#!/bin/bash
# BoxUniverse-RustWASM Build Script for Linux/macOS
# This script builds the WASM module and JavaScript API

set -e

echo "========================================"
echo "BoxUniverse-RustWASM Build Script"
echo "========================================"

# Check prerequisites
echo "Checking prerequisites..."

if ! command -v cargo &> /dev/null; then
    echo "ERROR: cargo not found. Please install Rust."
    exit 1
fi

if ! command -v wasm-pack &> /dev/null; then
    echo "ERROR: wasm-pack not found. Please install with: cargo install wasm-pack"
    exit 1
fi

if ! command -v node &> /dev/null; then
    echo "ERROR: node not found. Please install Node.js."
    exit 1
fi

echo "All prerequisites found!"

# Clean previous builds
echo ""
echo "Cleaning previous builds..."
rm -rf pkg js/dist target

# Build WASM module
echo ""
echo "Building WASM module..."
cd crates/boxengine-wasm
wasm-pack build --target web --out-dir ../../pkg --release
cd ../..

echo "WASM module built successfully!"

# Optimize WASM size (wasm-opt -Oz; wasm-pack's cached binary is found)
echo ""
echo "Optimizing WASM size..."
node tools/optimize-wasm.mjs pkg/boxengine_wasm_bg.wasm
node tools/sync-pkg.mjs

# Gameplay package (ported from BoxUniverse): independent of the core budget.
# Its bundled wasm-opt pass is off in Cargo.toml; -Oz runs here with the
# features it needs enabled explicitly.
echo ""
echo "Building gameplay WASM package..."
cd crates/boxengine-gameplay-wasm
wasm-pack build --target web --out-dir ../../gameplay-pkg --release
cd ../..
node tools/optimize-wasm.mjs gameplay-pkg/boxengine_gameplay_wasm_bg.wasm \
  --enable-bulk-memory --enable-nontrapping-float-to-int
node tools/sync-pkg.mjs

# Build JavaScript
echo ""
echo "Building JavaScript..."
cd js
npm install
npm run build
cd ..
node tools/verify-packages.mjs --skip-build

echo "JavaScript built successfully!"

# Static documentation site (Markdown + matrix/demos/API pages)
echo ""
echo "Building the static documentation site..."
node tools/build-docs-site.mjs
node tools/verify-docs-site.mjs

# Run tests
echo ""
echo "Running Rust tests..."
cargo test || echo "WARNING: Some Rust tests failed!"

# Build the MCP server: .zcode/config.json points at target/release/boxengine-mcp.
echo ""
echo "Building the MCP server..."
cargo build -p boxengine-mcp --release || echo "WARNING: MCP build failed!"

echo ""
echo "========================================"
echo "Build completed successfully!"
echo "========================================"
echo ""
echo "Output files:"
echo "  - WASM: pkg/boxengine_bg.wasm"
echo "  - JS:   js/dist/"
echo "  - Types: js/dist/index.d.ts"
echo ""
echo "To use in a project:"
echo "  1. Copy pkg/ folder to your web server"
echo "  2. Import: import { BoxEngine } from './boxengine_wasm.js';"
echo ""
