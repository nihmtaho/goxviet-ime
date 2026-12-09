#!/bin/bash
# Complete Release Script for Gõ Việt (GoxViet)
# Orchestrates the entire release process from build to GitHub release

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
MAGENTA='\033[0;35m'
NC='\033[0m' # No Color

VERSION=$1
SKIP_NOTARIZATION=${2:-false}

if [ -z "$VERSION" ]; then
    echo -e "${RED}Error: Version number required${NC}"
    echo "Usage: ./release.sh <version> [skip-notarization]"
    echo "Example: ./release.sh 1.0.0"
    echo "         ./release.sh 1.0.0 true  (skip notarization for testing)"
    exit 1
fi

# Validate version format (semver)
if ! [[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo -e "${RED}Error: Invalid version format${NC}"
    echo "Version must be in format: MAJOR.MINOR.PATCH (e.g., 1.0.0)"
    exit 1
fi

echo -e "${MAGENTA}╔════════════════════════════════════════╗${NC}"
echo -e "${MAGENTA}║  Gõ Việt (GoxViet) Release Process        ║${NC}"
echo -e "${MAGENTA}║  Version: v$VERSION                      ║${NC}"
echo -e "${MAGENTA}╚════════════════════════════════════════╝${NC}"

# Get project root
SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$( cd "$SCRIPT_DIR/.." && pwd )"

echo -e "\n${BLUE}Project root:${NC} $PROJECT_ROOT"

# Check if we're in a git repository
if [ ! -d "$PROJECT_ROOT/.git" ]; then
    echo -e "${RED}Error: Not a git repository${NC}"
    exit 1
fi

# Check for uncommitted changes
if ! git diff-index --quiet HEAD --; then
    echo -e "${YELLOW}Warning: You have uncommitted changes${NC}"
    read -p "Continue anyway? (y/N) " -n 1 -r
    echo
    if [[ ! $REPLY =~ ^[Yy]$ ]]; then
        exit 1
    fi
fi

# Check if tag already exists
if git rev-parse "v$VERSION" >/dev/null 2>&1; then
    echo -e "${RED}Error: Tag v$VERSION already exists${NC}"
    echo -e "${YELLOW}Delete the tag first:${NC} git tag -d v$VERSION"
    exit 1
fi

# Pre-flight checks
echo -e "\n${MAGENTA}═══════════════════════════════════════${NC}"
echo -e "${MAGENTA}Pre-flight Checks${NC}"
echo -e "${MAGENTA}═══════════════════════════════════════${NC}"

# Check for required tools
echo -e "\n${YELLOW}Checking required tools...${NC}"

REQUIRED_TOOLS=("cargo" "xcodebuild" "codesign" "hdiutil" "git")
MISSING_TOOLS=()

for tool in "${REQUIRED_TOOLS[@]}"; do
    if command -v $tool >/dev/null 2>&1; then
        echo -e "  ${GREEN}✓${NC} $tool"
    else
        echo -e "  ${RED}✗${NC} $tool"
        MISSING_TOOLS+=($tool)
    fi
done

if [ ${#MISSING_TOOLS[@]} -gt 0 ]; then
    echo -e "\n${RED}Error: Missing required tools: ${MISSING_TOOLS[*]}${NC}"
    exit 1
fi

# Check for xcrun notarytool if not skipping notarization
if [ "$SKIP_NOTARIZATION" != "true" ]; then
    if command -v xcrun >/dev/null 2>&1; then
        echo -e "  ${GREEN}✓${NC} xcrun (for notarization)"
    else
        echo -e "  ${RED}✗${NC} xcrun"
        echo -e "${RED}Error: xcrun not found. Install Xcode Command Line Tools.${NC}"
        exit 1
    fi
fi

echo -e "\n${GREEN}✓ All required tools available${NC}"

# Update version in Info.plist
echo -e "\n${YELLOW}Updating version in Info.plist...${NC}"
INFO_PLIST="$PROJECT_ROOT/platforms/macos/goxviet/goxviet/Info.plist"

if [ -f "$INFO_PLIST" ]; then
    # Update CFBundleShortVersionString
    /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$INFO_PLIST" 2>/dev/null || true
    echo -e "${GREEN}✓ Version updated in Info.plist${NC}"
else
    echo -e "${YELLOW}⚠ Info.plist not found, skipping version update${NC}"
fi

# Step 1: Build
echo -e "\n${MAGENTA}═══════════════════════════════════════${NC}"
echo -e "${MAGENTA}Step 1: Building Release${NC}"
echo -e "${MAGENTA}═══════════════════════════════════════${NC}"

if [ -f "$SCRIPT_DIR/build-release.sh" ]; then
    bash "$SCRIPT_DIR/build-release.sh" "$VERSION"
else
    echo -e "${RED}Error: build-release.sh not found${NC}"
    exit 1
fi

# Step 2: Create DMG
echo -e "\n${MAGENTA}═══════════════════════════════════════${NC}"
echo -e "${MAGENTA}Step 2: Creating DMG${NC}"
echo -e "${MAGENTA}═══════════════════════════════════════${NC}"

if [ -f "$SCRIPT_DIR/create-dmg.sh" ]; then
    bash "$SCRIPT_DIR/create-dmg.sh" "$VERSION"
else
    echo -e "${RED}Error: create-dmg.sh not found${NC}"
    exit 1
fi

DMG_PATH="$PROJECT_ROOT/platforms/macos/goxviet/dist/GoxViet-$VERSION-arm64.dmg"

if [ ! -f "$DMG_PATH" ]; then
    echo -e "${RED}Error: DMG not created${NC}"
    exit 1
fi

# Step 3: Code Signing (if not already signed)
echo -e "\n${MAGENTA}═══════════════════════════════════════${NC}"
echo -e "${MAGENTA}Step 3: Code Signing${NC}"
echo -e "${MAGENTA}═══════════════════════════════════════${NC}"

# Check if DMG is already signed
if codesign -dv "$DMG_PATH" 2>&1 | grep -q "Developer ID"; then
    echo -e "${GREEN}✓ DMG is already signed${NC}"
else
    echo -e "${YELLOW}DMG is not signed yet${NC}"
    echo -e "\n${YELLOW}Sign the DMG with your Developer ID:${NC}"
    echo -e "  codesign --sign 'Developer ID Application: Your Name (TEAM_ID)' \\"
    echo -e "    --timestamp \\"
    echo -e "    $DMG_PATH"
    echo ""
    read -p "Press Enter after signing the DMG, or Ctrl+C to cancel..."
fi

# Step 4: Notarization (optional)
if [ "$SKIP_NOTARIZATION" = "true" ]; then
    echo -e "\n${YELLOW}Skipping notarization (testing mode)${NC}"
else
    echo -e "\n${MAGENTA}═══════════════════════════════════════${NC}"
    echo -e "${MAGENTA}Step 4: Notarization${NC}"
    echo -e "${MAGENTA}═══════════════════════════════════════${NC}"

    if [ -f "$SCRIPT_DIR/notarize.sh" ]; then
        bash "$SCRIPT_DIR/notarize.sh" "$DMG_PATH"
    else
        echo -e "${YELLOW}⚠ notarize.sh not found${NC}"
        echo -e "${YELLOW}Skipping notarization. Run manually:${NC}"
        echo -e "  ./scripts/notarize.sh $DMG_PATH"
    fi
fi

# Step 5: Git Tag
echo -e "\n${MAGENTA}═══════════════════════════════════════${NC}"
echo -e "${MAGENTA}Step 5: Creating Git Tag${NC}"
echo -e "${MAGENTA}═══════════════════════════════════════${NC}"

# Get current branch
CURRENT_BRANCH=$(git rev-parse --abbrev-ref HEAD)
echo -e "${BLUE}Current branch:${NC} $CURRENT_BRANCH"

# Create annotated tag
echo -e "\n${YELLOW}Creating tag v$VERSION...${NC}"
git tag -a "v$VERSION" -m "Release version $VERSION"
echo -e "${GREEN}✓ Tag created: v$VERSION${NC}"

# Ask to push tag
echo -e "\n${YELLOW}Push tag to remote?${NC}"
read -p "Push v$VERSION to origin? (Y/n) " -n 1 -r
echo
if [[ ! $REPLY =~ ^[Nn]$ ]]; then
    git push origin "v$VERSION"
    echo -e "${GREEN}✓ Tag pushed to origin${NC}"
else
    echo -e "${YELLOW}⚠ Tag not pushed. Push manually: git push origin v$VERSION${NC}"
fi

# Step 6: Generate Release Notes
echo -e "\n${MAGENTA}═══════════════════════════════════════${NC}"
echo -e "${MAGENTA}Step 6: Release Notes${NC}"
echo -e "${MAGENTA}═══════════════════════════════════════${NC}"

RELEASE_NOTES_FILE="$PROJECT_ROOT/platforms/macos/goxviet/dist/RELEASE_NOTES_v$VERSION.md"

# Get commits since last tag
LAST_TAG=$(git describe --tags --abbrev=0 HEAD^ 2>/dev/null || echo "")

if [ -z "$LAST_TAG" ]; then
    echo -e "${YELLOW}No previous tag found, using all commits${NC}"
    COMMITS=$(git log --pretty=format:"- %s" --no-merges)
else
    echo -e "${BLUE}Previous tag:${NC} $LAST_TAG"
    COMMITS=$(git log $LAST_TAG..HEAD --pretty=format:"- %s" --no-merges)
fi

# Create release notes
cat > "$RELEASE_NOTES_FILE" <<EOF
# Gõ Việt (GoxViet) v$VERSION

Released: $(date +"%Y-%m-%d")

## 📦 Installation

1. Download \`GoxViet-$VERSION-arm64.dmg\`
2. Open the DMG file
3. Drag \`goxviet.app\` to Applications folder
4. Launch and grant Accessibility permission
5. Click menu bar icon to toggle Vietnamese/English

## 📋 Requirements

- macOS 10.15 (Catalina) or later
- 50MB disk space
- Accessibility permission

## 🔐 Verification

\`\`\`bash
# Verify checksum
shasum -a 256 -c GoxViet-$VERSION-arm64.dmg.sha256

# Expected SHA-256
$(shasum -a 256 "$DMG_PATH" | cut -d' ' -f1)
\`\`\`

## 📝 Changes

$COMMITS

## 🐛 Known Issues

- None reported

## 💬 Support

- GitHub Issues: https://github.com/yourusername/goxviet/issues
- Documentation: https://github.com/yourusername/goxviet/docs

## 📄 License

GPL-3.0-or-later
EOF

echo -e "${GREEN}✓ Release notes created: $RELEASE_NOTES_FILE${NC}"
cat "$RELEASE_NOTES_FILE"

# Step 7: Summary
echo -e "\n${MAGENTA}╔════════════════════════════════════════╗${NC}"
echo -e "${MAGENTA}║  Release Complete!                     ║${NC}"
echo -e "${MAGENTA}╚════════════════════════════════════════╝${NC}"

echo -e "\n${GREEN}Release Artifacts:${NC}"
echo -e "  ${BLUE}DMG:${NC}           $DMG_PATH"
echo -e "  ${BLUE}Checksum:${NC}      ${DMG_PATH}.sha256"
echo -e "  ${BLUE}Release Notes:${NC} $RELEASE_NOTES_FILE"
echo -e "  ${BLUE}Git Tag:${NC}       v$VERSION"

# Get file sizes
DMG_SIZE=$(du -sh "$DMG_PATH" | cut -f1)
echo -e "\n${BLUE}DMG Size:${NC} $DMG_SIZE"

# Final checklist
echo -e "\n${YELLOW}═══════════════════════════════════════${NC}"
echo -e "${YELLOW}Final Checklist${NC}"
echo -e "${YELLOW}═══════════════════════════════════════${NC}"

echo -e "\n${BLUE}Manual Steps Remaining:${NC}"
echo -e "  1. Test installation on clean macOS system"
echo -e "  2. Create GitHub Release:"
echo -e "     - Go to: https://github.com/yourusername/goxviet/releases/new"
echo -e "     - Tag: v$VERSION"
echo -e "     - Title: Gõ Việt (GoxViet) v$VERSION"
echo -e "     - Copy content from: $RELEASE_NOTES_FILE"
echo -e "     - Upload: $DMG_PATH"
echo -e "     - Upload: ${DMG_PATH}.sha256"
echo -e "  3. Update documentation:"
echo -e "     - Update README.md with download link"
echo -e "     - Update CHANGELOG.md"
echo -e "  4. Announce release:"
echo -e "     - Social media"
echo -e "     - Mailing list"
echo -e "     - Discord/Slack"

echo -e "\n${BLUE}Quick Commands:${NC}"
echo -e "  # Test DMG installation"
echo -e "  open $DMG_PATH"
echo -e ""
echo -e "  # Verify checksum"
echo -e "  cd $(dirname "$DMG_PATH")"
echo -e "  shasum -a 256 -c GoxViet-$VERSION-arm64.dmg.sha256"
echo -e ""
echo -e "  # View git tag"
echo -e "  git show v$VERSION"
echo -e ""
echo -e "  # If needed, delete tag and retry"
echo -e "  git tag -d v$VERSION"
echo -e "  git push origin :refs/tags/v$VERSION"

echo -e "\n${GREEN}╔════════════════════════════════════════╗${NC}"
echo -e "${GREEN}║  Thank you for using Gõ Việt (GoxViet)!   ║${NC}"
echo -e "${GREEN}╚════════════════════════════════════════╝${NC}"
