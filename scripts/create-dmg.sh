#!/bin/bash
# Create DMG Script for Gõ Việt (GoxViet)
# Generates a distributable DMG file from the built application

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

VERSION=$1
if [ -z "$VERSION" ]; then
    echo -e "${RED}Error: Version number required${NC}"
    echo "Usage: ./create-dmg.sh <version>"
    echo "Example: ./create-dmg.sh 1.0.0"
    exit 1
fi

echo -e "${GREEN}========================================${NC}"
echo -e "${GREEN}Gõ Việt (GoxViet) DMG Creation v$VERSION${NC}"
echo -e "${GREEN}========================================${NC}"

# Get project root
SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$( cd "$SCRIPT_DIR/.." && pwd )"
MACOS_DIR="$PROJECT_ROOT/platforms/macos/goxviet"

# Paths
APP_PATH="$MACOS_DIR/dist/goxviet.app"
DMG_DIR="$MACOS_DIR/dmg"
DMG_NAME="GoxViet-$VERSION-arm64.dmg"
DMG_PATH="$MACOS_DIR/dist/$DMG_NAME"
VOLUME_NAME="Gõ Việt (GoxViet) $VERSION"

# Check if app exists
if [ ! -d "$APP_PATH" ]; then
    echo -e "${RED}Error: Application not found at $APP_PATH${NC}"
    echo -e "${YELLOW}Run ./build-release.sh $VERSION first${NC}"
    exit 1
fi

echo -e "\n${YELLOW}[1/6] Preparing DMG directory...${NC}"

# Clean and create DMG directory
if [ -d "$DMG_DIR" ]; then
    rm -rf "$DMG_DIR"
fi
mkdir -p "$DMG_DIR"

# Copy app to DMG directory
cp -R "$APP_PATH" "$DMG_DIR/"
echo -e "${GREEN}✓ App copied to DMG directory${NC}"

# Create Applications symlink
echo -e "\n${YELLOW}[2/6] Creating Applications symlink...${NC}"
ln -s /Applications "$DMG_DIR/Applications"
echo -e "${GREEN}✓ Applications symlink created${NC}"

# Create README for DMG
echo -e "\n${YELLOW}[3/6] Creating README...${NC}"
cat > "$DMG_DIR/README.txt" <<EOF
Gõ Việt (GoxViet) v$VERSION

Installation Instructions:
==========================

1. Drag "goxviet.app" to the Applications folder
2. Open Applications folder and double-click goxviet
3. Grant Accessibility permission when prompted
4. Click the menu bar icon to toggle Vietnamese/English

Requirements:
=============
- macOS 10.15 (Catalina) or later
- Accessibility permission required

Support:
========
- GitHub: https://github.com/yourusername/goxviet
- Issues: https://github.com/yourusername/goxviet/issues

License: GPL-3.0-or-later
EOF
echo -e "${GREEN}✓ README created${NC}"

# Create .DS_Store for nice window layout
echo -e "\n${YELLOW}[4/6] Setting up DMG layout...${NC}"

# Create temporary DMG for setting up appearance
TEMP_DMG="$MACOS_DIR/dist/temp-$DMG_NAME"

if [ -f "$TEMP_DMG" ]; then
    rm "$TEMP_DMG"
fi

hdiutil create -volname "$VOLUME_NAME" \
    -srcfolder "$DMG_DIR" \
    -ov -format UDRW \
    "$TEMP_DMG" > /dev/null

# Mount the temporary DMG
echo -e "${GREEN}✓ Temporary DMG created${NC}"

MOUNT_DIR="/Volumes/$VOLUME_NAME"
hdiutil attach "$TEMP_DMG" > /dev/null

# Wait for mount
sleep 2

# Set window appearance using AppleScript
osascript <<EOF > /dev/null 2>&1 || true
tell application "Finder"
    tell disk "$VOLUME_NAME"
        open
        set current view of container window to icon view
        set toolbar visible of container window to false
        set statusbar visible of container window to false
        set the bounds of container window to {100, 100, 600, 400}
        set viewOptions to the icon view options of container window
        set arrangement of viewOptions to not arranged
        set icon size of viewOptions to 72
        set background picture of viewOptions to file ".background:background.png"
        set position of item "goxviet.app" of container window to {120, 150}
        set position of item "Applications" of container window to {380, 150}
        set position of item "README.txt" of container window to {250, 280}
        close
        open
        update without registering applications
        delay 2
    end tell
end tell
EOF

echo -e "${GREEN}✓ DMG layout configured${NC}"

# Unmount
echo -e "\n${YELLOW}[5/6] Finalizing DMG...${NC}"
sync
hdiutil detach "$MOUNT_DIR" > /dev/null 2>&1 || true
sleep 2

# Convert to compressed DMG
if [ -f "$DMG_PATH" ]; then
    rm "$DMG_PATH"
fi

hdiutil convert "$TEMP_DMG" \
    -format UDZO \
    -imagekey zlib-level=9 \
    -o "$DMG_PATH" > /dev/null

# Clean up temporary DMG
rm "$TEMP_DMG"
echo -e "${GREEN}✓ DMG compressed and finalized${NC}"

# Step 6: Verify DMG
echo -e "\n${YELLOW}[6/6] Verifying DMG...${NC}"

# Get DMG size
DMG_SIZE=$(du -sh "$DMG_PATH" | cut -f1)

# Verify DMG is mountable
hdiutil verify "$DMG_PATH" > /dev/null 2>&1
if [ $? -eq 0 ]; then
    echo -e "${GREEN}✓ DMG verified successfully${NC}"
else
    echo -e "${RED}✗ DMG verification failed${NC}"
    exit 1
fi

# Calculate checksum
echo -e "\n${YELLOW}Calculating checksums...${NC}"
SHA256=$(shasum -a 256 "$DMG_PATH" | cut -d' ' -f1)

# Summary
echo -e "\n${GREEN}========================================${NC}"
echo -e "${GREEN}DMG Creation Complete!${NC}"
echo -e "${GREEN}========================================${NC}"

echo -e "\n${BLUE}DMG Information:${NC}"
echo -e "  File:     ${YELLOW}$DMG_NAME${NC}"
echo -e "  Path:     ${YELLOW}$DMG_PATH${NC}"
echo -e "  Size:     ${YELLOW}$DMG_SIZE${NC}"
echo -e "  SHA-256:  ${YELLOW}$SHA256${NC}"

# Save checksum to file
echo "$SHA256  $DMG_NAME" > "$MACOS_DIR/dist/$DMG_NAME.sha256"
echo -e "\n${GREEN}✓ Checksum saved to${NC} $DMG_NAME.sha256"

# Next steps
echo -e "\n${YELLOW}Next Steps:${NC}"
echo -e "  1. Test DMG: open $DMG_PATH"
echo -e "  2. Sign DMG: codesign --sign 'Developer ID Application' $DMG_PATH"
echo -e "  3. Notarize: ./scripts/notarize.sh $DMG_PATH"
echo -e "  4. Upload to GitHub Releases"

# Clean up DMG directory
rm -rf "$DMG_DIR"

echo -e "\n${GREEN}Done!${NC}"
