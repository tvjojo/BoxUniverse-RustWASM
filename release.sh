#!/bin/bash
# BoxUniverse-RustWASM Release Script for Linux/macOS
# This script prepares and publishes a new release

set -e

echo "========================================"
echo "BoxUniverse-RustWASM Release Script"
echo "========================================"

# Check if version is provided
if [ -z "$1" ]; then
    echo "Usage: release.sh [version]"
    echo "Example: release.sh 0.2.0"
    exit 1
fi

VERSION=$1
echo "Preparing release v${VERSION}..."

# Validate version format
if ! echo "$VERSION" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$'; then
    echo "ERROR: Invalid version format. Use semantic versioning (e.g., 1.0.0)"
    exit 1
fi

# Check for uncommitted changes
if [ -n "$(git status --porcelain)" ]; then
    echo "WARNING: You have uncommitted changes."
    read -p "Continue anyway? (y/N): " CONTINUE
    if [ "$CONTINUE" != "y" ] && [ "$CONTINUE" != "Y" ]; then
        echo "Aborted."
        exit 0
    fi
fi

# Update version in Cargo.toml
echo ""
echo "Updating version in Cargo.toml..."
sed -i "s/version = \"[^\"]*\"/version = \"$VERSION\"/g" Cargo.toml

# Update version in package.json
echo "Updating version in package.json..."
cd js
sed -i "s/\"version\": \"[^\"]*\"/\"version\": \"$VERSION\"/g" package.json
cd ..

# Update version in composer.json
echo "Updating version in composer.json..."
cd php
sed -i "s/\"version\": \"[^\"]*\"/\"version\": \"$VERSION\"/g" composer.json
cd ..

# Update CHANGELOG.md
echo ""
echo "Updating CHANGELOG.md..."
cat >> CHANGELOG.md << EOF

## [$VERSION] - $(date +%Y-%m-%d)

### Added
- Release v$VERSION

EOF

# Run tests
echo ""
echo "Running tests..."
cargo test

# Build release
echo ""
echo "Building release..."
./build-advanced.sh --release --clean

# Create git tag
echo ""
echo "Creating git tag v${VERSION}..."
git add .
git commit -m "Release v$VERSION"
git tag -a "v$VERSION" -m "Release v$VERSION"

# Push to remote
echo ""
read -p "Push to remote? (y/N): " PUSH
if [ "$PUSH" = "y" ] || [ "$PUSH" = "Y" ]; then
    git push origin main
    git push origin "v$VERSION"
    echo "Pushed to remote!"
fi

# Publish npm package
echo ""
read -p "Publish npm package? (y/N): " PUBLISH_NPM
if [ "$PUBLISH_NPM" = "y" ] || [ "$PUBLISH_NPM" = "Y" ]; then
    cd js
    npm publish --access public
    cd ..
    echo "npm package published!"
fi

# Summary
echo ""
echo "========================================"
echo "Release v${VERSION} Summary"
echo "========================================"
echo ""
echo "Files updated:"
echo "  - Cargo.toml"
echo "  - js/package.json"
echo "  - php/composer.json"
echo "  - CHANGELOG.md"
echo ""
echo "Build artifacts:"
echo "  - pkg/ (WASM module)"
echo "  - js/dist/ (JavaScript bundle)"
echo ""
echo "Git:"
echo "  - Tag: v${VERSION}"
echo "  - Commit: Release v${VERSION}"
echo ""
echo "Next steps:"
echo "  1. Verify the release on GitHub"
echo "  2. Update documentation if needed"
echo "  3. Announce the release"
echo ""
echo "========================================"
echo "Release v${VERSION} completed!"
echo "========================================"
echo ""
