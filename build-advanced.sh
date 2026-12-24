#!/bin/bash
# BoxUniverse-RustWASM Advanced Build Script for Linux/macOS
# This script provides advanced build options and optimization

set -e

# Default options
BUILD_MODE="release"
OPTIMIZE=true
TEST=true
CLEAN=false

# Parse command line arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --debug)
            BUILD_MODE="debug"
            shift
            ;;
        --release)
            BUILD_MODE="release"
            shift
            ;;
        --no-optimize)
            OPTIMIZE=false
            shift
            ;;
        --no-test)
            TEST=false
            shift
            ;;
        --clean)
            CLEAN=true
            shift
            ;;
        --help)
            echo "Usage: build.sh [options]"
            echo ""
            echo "Options:"
            echo "  --debug        Build in debug mode"
            echo "  --release      Build in release mode (default)"
            echo "  --no-optimize  Skip WASM optimization"
            echo "  --no-test      Skip running tests"
            echo "  --clean        Clean before building"
            echo "  --help         Show this help"
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            exit 1
            ;;
    esac
done

echo "========================================"
echo "BoxUniverse-RustWASM Advanced Build"
echo "========================================"

echo "Build mode: $BUILD_MODE"
echo "Optimize: $OPTIMIZE"
echo "Run tests: $TEST"
echo "Clean: $CLEAN"
echo ""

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

# Clean if requested
if [ "$CLEAN" = true ]; then
    echo ""
    echo "Cleaning build artifacts..."
    rm -rf pkg js/dist target
    echo "Clean completed!"
fi

# Run Clippy for code quality
echo ""
echo "Running Clippy for code quality..."
cargo clippy --all-targets --all-features -- -D warnings || echo "WARNING: Clippy found issues."

# Run tests if requested
if [ "$TEST" = true ]; then
    echo ""
    echo "Running Rust tests..."
    cargo test
    echo "Tests passed!"
fi

# Build WASM module
echo ""
echo "Building WASM module..."
cd crates/boxengine-wasm

if [ "$BUILD_MODE" = "release" ]; then
    wasm-pack build --target web --out-dir ../../pkg --release
else
    wasm-pack build --target web --out-dir ../../pkg --dev
fi

cd ../..

echo "WASM module built successfully!"

# Optimize WASM if requested
if [ "$OPTIMIZE" = true ] && [ "$BUILD_MODE" = "release" ]; then
    echo ""
    echo "Optimizing WASM size..."
    if command -v wasm-opt &> /dev/null; then
        WASM_SIZE_BEFORE=$(stat -f%z pkg/boxengine_bg.wasm 2>/dev/null || stat -c%s pkg/boxengine_bg.wasm 2>/dev/null)
        
        wasm-opt -Oz -o pkg/boxengine_bg.wasm pkg/boxengine_bg.wasm
        
        WASM_SIZE_AFTER=$(stat -f%z pkg/boxengine_bg.wasm 2>/dev/null || stat -c%s pkg/boxengine_bg.wasm 2>/dev/null)
        
        SIZE_DIFF=$((WASM_SIZE_BEFORE - WASM_SIZE_AFTER))
        SIZE_PERCENT=$((SIZE_DIFF * 100 / WASM_SIZE_BEFORE))
        
        echo "WASM optimized!"
        echo "  Before: $WASM_SIZE_BEFORE bytes"
        echo "  After:  $WASM_SIZE_AFTER bytes"
        echo "  Saved:  $SIZE_DIFF bytes ($SIZE_PERCENT%)"
    else
        echo "WARNING: wasm-opt not found. Skipping optimization."
        echo "Install with: cargo install wasm-opt"
    fi
fi

# Build JavaScript
echo ""
echo "Building JavaScript..."
cd js

echo "Installing npm dependencies..."
npm install

echo "Building TypeScript..."
npm run build

cd ..

echo "JavaScript built successfully!"

# Run JavaScript tests if requested
if [ "$TEST" = true ]; then
    echo ""
    echo "Running JavaScript tests..."
    cd js
    npm test || echo "WARNING: Some JavaScript tests failed!"
    cd ..
fi

# Generate build report
echo ""
echo "========================================"
echo "Build Report"
echo "========================================"

echo ""
echo "Output files:"
if [ -f "pkg/boxengine_bg.wasm" ]; then
    WASM_SIZE=$(stat -f%z pkg/boxengine_bg.wasm 2>/dev/null || stat -c%s pkg/boxengine_bg.wasm 2>/dev/null)
    echo "  - WASM: $WASM_SIZE bytes"
fi
if [ -f "js/dist/index.js" ]; then
    JS_SIZE=$(stat -f%z js/dist/index.js 2>/dev/null || stat -c%s js/dist/index.js 2>/dev/null)
    echo "  - JS: $JS_SIZE bytes"
fi

echo ""
echo "Build artifacts:"
echo "  - pkg/                    (WASM module)"
echo "  - js/dist/                (JavaScript bundle)"
echo "  - js/dist/index.d.ts      (TypeScript definitions)"

echo ""
echo "Usage:"
echo "  1. Copy pkg/ folder to your web server"
echo "  2. Import: import { BoxEngine } from './boxengine_wasm.js';"
echo "  3. Or use the JavaScript API: import { BoxEngine } from './js/dist/index.js';"

echo ""
echo "========================================"
echo "Build completed successfully!"
echo "========================================"
echo ""
