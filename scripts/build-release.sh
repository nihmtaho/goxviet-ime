#!/bin/bash
# Build Release Script for Gõ Việt (GoxViet)
# Creates production-ready build of the application

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

VERSION=$1
if [ -z "$VERSION" ]; then
    echo -e "${RED}Error: Version number required${NC}"
    echo "Usage: ./build-release.sh <version>"
    echo "Example: ./build-release.sh 1.0.0"
    exit 1
fi

echo -e "${GREEN}========================================${NC}"
echo -e "${GREEN}Gõ Việt (GoxViet) Release Build v$VERSION${NC}"
echo -e "${GREEN}========================================${NC}"

# Get project root (assuming script is in scripts/ directory)
SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$( cd "$SCRIPT_DIR/.." && pwd )"

echo -e "\n${YELLOW}Project root: $PROJECT_ROOT${NC}"

# Step 1: Clean previous builds
echo -e "\n${YELLOW}[1/5] Cleaning previous builds...${NC}"
cd "$PROJECT_ROOT/core"
cargo clean
echo -e "${GREEN}✓ Rust build cleaned${NC}"

cd "$PROJECT_ROOT/platforms/macos/goxviet"
if [ -d "build" ]; then
    rm -rf build
fi
if [ -d "dist" ]; then
    rm -rf dist
fi
xcodebuild clean -project goxviet.xcodeproj -scheme goxviet -configuration Release > /dev/null 2>&1 || true
echo -e "${GREEN}✓ Xcode build cleaned${NC}"

# Step 2: Build Rust core in release mode
echo -e "\n${YELLOW}[2/5] Building Rust core (release mode)...${NC}"
cd "$PROJECT_ROOT/core"
# arm64-only build; places the fresh lib at the path Xcode links
"$SCRIPT_DIR/rust_build_lib_universal_for_macos.sh"

if [ ! -f "../platforms/macos/goxviet/libgoxviet_core.a" ]; then
    echo -e "${RED}Error: Rust library not found${NC}"
    exit 1
fi

echo -e "${GREEN}✓ Rust core built successfully${NC}"
file ../platforms/macos/goxviet/libgoxviet_core.a

# Step 3: Verify library
echo -e "\n${YELLOW}[3/5] Verifying Rust library...${NC}"
ar -t ../platforms/macos/goxviet/libgoxviet_core.a | head -5
echo -e "${GREEN}✓ Library verified${NC}"

# Step 4: Build macOS app
echo -e "\n${YELLOW}[4/5] Building macOS application...${NC}"
cd "$PROJECT_ROOT/platforms/macos/goxviet"

# Create build directory
mkdir -p build

# Archive the app
xcodebuild archive \
    -project goxviet.xcodeproj \
    -scheme goxviet \
    -configuration Release \
    -archivePath build/goxviet.xcarchive
# shortcut: no output grep — set -e must see xcodebuild's real exit code

if [ ! -d "build/goxviet.xcarchive" ]; then
    echo -e "${RED}Error: Archive failed${NC}"
    exit 1
fi

echo -e "${GREEN}✓ Archive created successfully${NC}"

# Step 5: Export app
echo -e "\n${YELLOW}[5/5] Exporting application...${NC}"

# Create dist directory
mkdir -p dist

# Check if ExportOptions.plist exists
if [ ! -f "ExportOptions.plist" ]; then
    echo -e "${YELLOW}Creating ExportOptions.plist...${NC}"
    cat > ExportOptions.plist <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>method</key>
    <string>developer-id</string>
    <key>teamID</key>
    <string>YOUR_TEAM_ID</string>
    <key>signingStyle</key>
    <string>manual</string>
</dict>
</plist>
EOF
    echo -e "${YELLOW}Note: Update YOUR_TEAM_ID in ExportOptions.plist${NC}"
fi

# Export archive
xcodebuild -exportArchive \
    -archivePath build/goxviet.xcarchive \
    -exportPath dist/ \
    -exportOptionsPlist ExportOptions.plist
# shortcut: no output grep — set -e must see xcodebuild's real exit code

if [ ! -d "dist/goxviet.app" ]; then
    echo -e "${RED}Error: Export failed${NC}"
    echo -e "${YELLOW}Make sure to configure code signing in ExportOptions.plist${NC}"
    exit 1
fi

echo -e "${GREEN}✓ Application exported successfully${NC}"

# Summary
echo -e "\n${GREEN}========================================${NC}"
echo -e "${GREEN}Build Complete!${NC}"
echo -e "${GREEN}========================================${NC}"
echo -e "\n${GREEN}Output:${NC}"
echo -e "  App Bundle: ${YELLOW}dist/goxviet.app${NC}"
echo -e "  Archive:    ${YELLOW}build/goxviet.xcarchive${NC}"

# Get app size
APP_SIZE=$(du -sh dist/goxviet.app | cut -f1)
echo -e "\n${GREEN}App Size:${NC} $APP_SIZE"

# Next steps
echo -e "\n${YELLOW}Next Steps:${NC}"
echo -e "  1. Test the app: open dist/goxviet.app"
echo -e "  2. Create DMG: ./scripts/create-dmg.sh $VERSION"
echo -e "  3. Code sign: codesign --sign 'Developer ID' dist/goxviet.app"
echo -e "  4. Notarize: ./scripts/notarize.sh dist/GoxViet-$VERSION-arm64.dmg"
echo -e "  5. Release: ./scripts/release.sh $VERSION"

echo -e "\n${GREEN}Done!${NC}"
