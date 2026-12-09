#!/bin/bash
# Create Homebrew Cask Formula for Gõ Việt (GoxViet)
# Generates cask formula for homebrew-cask distribution

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

VERSION=$1
DMG_URL=$2

if [ -z "$VERSION" ]; then
    echo -e "${RED}Error: Version number required${NC}"
    echo "Usage: ./create-homebrew-cask.sh <version> [dmg-url]"
    echo ""
    echo "Examples:"
    echo "  # Generate cask with placeholder URL (edit manually)"
    echo "  ./create-homebrew-cask.sh 1.0.0"
    echo ""
    echo "  # Generate cask with actual GitHub release URL"
    echo "  ./create-homebrew-cask.sh 1.0.0 https://github.com/user/repo/releases/download/v1.0.0/GoxViet-1.0.0-unsigned.dmg"
    exit 1
fi

echo -e "${GREEN}========================================${NC}"
echo -e "${GREEN}Gõ Việt (GoxViet) Homebrew Cask Generator${NC}"
echo -e "${GREEN}========================================${NC}"

# Get project root
SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$( cd "$SCRIPT_DIR/.." && pwd )"

# Paths
DMG_NAME="GoxViet-${VERSION}-unsigned.dmg"
DMG_PATH="$PROJECT_ROOT/platforms/macos/goxviet/dist/$DMG_NAME"
OUTPUT_DIR="$PROJECT_ROOT/homebrew"
CASK_FILE="$OUTPUT_DIR/goxviet.rb"

echo -e "\n${BLUE}Version:${NC} $VERSION"

# Create output directory
mkdir -p "$OUTPUT_DIR"

# Calculate SHA256 if DMG exists locally
if [ -f "$DMG_PATH" ]; then
    echo -e "\n${YELLOW}Calculating SHA-256 checksum...${NC}"
    SHA256=$(shasum -a 256 "$DMG_PATH" | cut -d' ' -f1)
    echo -e "${GREEN}✓ SHA-256: $SHA256${NC}"
else
    echo -e "\n${YELLOW}⚠️  DMG not found locally${NC}"
    echo -e "${YELLOW}You'll need to add SHA-256 checksum manually after uploading to GitHub${NC}"
    SHA256="<REPLACE_WITH_ACTUAL_SHA256>"
fi

# Determine URL
if [ -z "$DMG_URL" ]; then
    # Use placeholder URL
    DMG_URL="https://github.com/YOURUSERNAME/goxviet/releases/download/v#{version}/$DMG_NAME"
    echo -e "\n${YELLOW}⚠️  Using placeholder URL${NC}"
    echo -e "${YELLOW}Update YOURUSERNAME in the generated cask file${NC}"
else
    echo -e "\n${GREEN}✓ Using provided URL: $DMG_URL${NC}"
fi

# Generate Homebrew Cask formula
echo -e "\n${YELLOW}Generating Homebrew Cask formula...${NC}"

cat > "$CASK_FILE" <<EOF
cask "goxviet" do
  version "$VERSION"
  sha256 "$SHA256"

  url "$DMG_URL"
  name "Gõ Việt (GoxViet)"
  desc "Fast Vietnamese input method editor for macOS"
  homepage "https://github.com/YOURUSERNAME/goxviet"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: ">= :catalina"

  app "goxviet.app"

  postflight do
    puts ""
    puts "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
    puts "  Gõ Việt (GoxViet) v${VERSION} installed successfully!"
    puts "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
    puts ""
    puts "⚠️  IMPORTANT: Gatekeeper Bypass Required"
    puts ""
    puts "This app is not code-signed. You need to bypass Gatekeeper:"
    puts ""
    puts "Option 1: Remove quarantine (Recommended)"
    puts "  xattr -cr /Applications/goxviet.app"
    puts ""
    puts "Option 2: Right-click Open"
    puts "  1. Go to Applications folder"
    puts "  2. Right-click on goxviet.app"
    puts "  3. Select 'Open' from menu"
    puts "  4. Click 'Open' in dialog"
    puts ""
    puts "After bypassing Gatekeeper:"
    puts "  • Grant Accessibility permission when prompted"
    puts "  • Menu bar icon will appear (🇻🇳)"
    puts "  • Click icon to toggle Vietnamese/English"
    puts "  • Or use: Cmd+Shift+V"
    puts ""
    puts "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
  end

  uninstall quit: "com.vietnamese.ime"

  zap trash: [
    "~/Library/Logs/GoxViet",
    "~/Library/Preferences/com.vietnamese.ime.plist",
    "~/Library/Caches/com.vietnamese.ime",
  ]

  caveats <<~EOS
    Gõ Việt (GoxViet) requires Accessibility permission to function.

    System Preferences → Security & Privacy → Privacy → Accessibility

    Add Gõ Việt (GoxViet) to the list and enable it.
  EOS
end
EOF

echo -e "${GREEN}✓ Cask formula generated${NC}"

# Create README for Homebrew directory
cat > "$OUTPUT_DIR/README.md" <<EOF
# Homebrew Cask for Gõ Việt (GoxViet)

This directory contains the Homebrew Cask formula for Gõ Việt (GoxViet).

## Installation

### From Custom Tap (Recommended)

\`\`\`bash
# Add your custom tap
brew tap YOURUSERNAME/goxviet https://github.com/YOURUSERNAME/homebrew-goxviet

# Install the cask
brew install --cask goxviet
\`\`\`

### Direct Install (Testing)

\`\`\`bash
# Install directly from local cask file
brew install --cask homebrew/goxviet.rb
\`\`\`

## Post-Installation

1. **Bypass Gatekeeper:**
   \`\`\`bash
   xattr -cr /Applications/goxviet.app
   \`\`\`

2. **Launch the app:**
   \`\`\`bash
   open /Applications/goxviet.app
   \`\`\`

3. **Grant Accessibility permission** when prompted

4. **Start using:**
   - Menu bar icon appears (🇻🇳)
   - Click to toggle Vietnamese/English
   - Or use keyboard shortcut: Cmd+Shift+V

## Updating the Cask

When releasing a new version:

1. Build new unsigned DMG:
   \`\`\`bash
   ./scripts/build-dmg-unsigned.sh 1.1.0
   \`\`\`

2. Upload DMG to GitHub Releases

3. Generate new cask:
   \`\`\`bash
   ./scripts/create-homebrew-cask.sh 1.1.0 https://github.com/USER/REPO/releases/download/v1.1.0/GoxViet-1.1.0-unsigned.dmg
   \`\`\`

4. Update tap repository:
   \`\`\`bash
   cd ../homebrew-goxviet
   cp ../goxviet/homebrew/goxviet.rb Casks/
   git add Casks/goxviet.rb
   git commit -m "Update Gõ Việt (GoxViet) to v1.1.0"
   git push
   \`\`\`

5. Users update with:
   \`\`\`bash
   brew upgrade --cask goxviet
   \`\`\`

## Creating Your Own Tap

1. **Create new repository:** \`homebrew-goxviet\`

2. **Create Casks directory:**
   \`\`\`bash
   mkdir -p Casks
   cp goxviet.rb Casks/
   \`\`\`

3. **Commit and push:**
   \`\`\`bash
   git init
   git add .
   git commit -m "Initial commit"
   git remote add origin https://github.com/YOURUSERNAME/homebrew-goxviet.git
   git push -u origin main
   \`\`\`

4. **Users can now install:**
   \`\`\`bash
   brew tap YOURUSERNAME/goxviet
   brew install --cask goxviet
   \`\`\`

## Submitting to Official Homebrew Cask

To submit to official homebrew-cask repository:

1. Fork: https://github.com/Homebrew/homebrew-cask

2. Add your cask:
   \`\`\`bash
   cp goxviet.rb /path/to/homebrew-cask/Casks/v/
   \`\`\`

3. Test locally:
   \`\`\`bash
   brew install --cask Casks/v/goxviet.rb
   brew audit --cask goxviet
   \`\`\`

4. Submit PR to homebrew-cask

**Note:** Official homebrew-cask has strict requirements:
- Must have 75+ GitHub stars
- Must be actively maintained
- Must pass all audits

For smaller projects, using a custom tap is recommended.

## Files Generated

- \`goxviet.rb\` - Homebrew Cask formula
- \`README.md\` - This file

## Testing

\`\`\`bash
# Audit cask
brew audit --cask goxviet.rb

# Test installation
brew install --cask goxviet.rb

# Test uninstallation
brew uninstall --cask goxviet

# Test upgrade
brew upgrade --cask goxviet
\`\`\`

## Troubleshooting

### "App is damaged and can't be opened"

\`\`\`bash
xattr -cr /Applications/goxviet.app
\`\`\`

### "App doesn't have permission"

Grant Accessibility permission:
- System Preferences → Security & Privacy → Privacy → Accessibility
- Add Gõ Việt (GoxViet) and enable

### Reinstall

\`\`\`bash
brew uninstall --cask goxviet
brew install --cask goxviet
xattr -cr /Applications/goxviet.app
\`\`\`

## Support

- GitHub Issues: https://github.com/YOURUSERNAME/goxviet/issues
- Documentation: https://github.com/YOURUSERNAME/goxviet/docs

---

**Generated:** $(date +"%Y-%m-%d")
**Version:** $VERSION
EOF

echo -e "${GREEN}✓ README generated${NC}"

# Summary
echo -e "\n${GREEN}========================================${NC}"
echo -e "${GREEN}Homebrew Cask Generated!${NC}"
echo -e "${GREEN}========================================${NC}"

echo -e "\n${BLUE}Output Files:${NC}"
echo -e "  Cask:     ${YELLOW}$CASK_FILE${NC}"
echo -e "  README:   ${YELLOW}$OUTPUT_DIR/README.md${NC}"

echo -e "\n${BLUE}Cask Information:${NC}"
echo -e "  Name:     ${YELLOW}goxviet${NC}"
echo -e "  Version:  ${YELLOW}$VERSION${NC}"
echo -e "  SHA-256:  ${YELLOW}$SHA256${NC}"

if [ "$SHA256" = "<REPLACE_WITH_ACTUAL_SHA256>" ]; then
    echo -e "\n${YELLOW}⚠️  Action Required:${NC}"
    echo -e "  1. Upload DMG to GitHub Releases"
    echo -e "  2. Calculate SHA-256:"
    echo -e "     ${BLUE}shasum -a 256 $DMG_NAME${NC}"
    echo -e "  3. Update SHA-256 in: ${YELLOW}$CASK_FILE${NC}"
fi

echo -e "\n${YELLOW}Next Steps:${NC}"

echo -e "\n${BLUE}Option A: Create Custom Tap (Recommended)${NC}"
echo -e "  1. Create GitHub repo: ${YELLOW}homebrew-goxviet${NC}"
echo -e "  2. Create Casks directory:"
echo -e "     ${BLUE}mkdir -p Casks${NC}"
echo -e "  3. Copy cask file:"
echo -e "     ${BLUE}cp $CASK_FILE Casks/${NC}"
echo -e "  4. Commit and push"
echo -e "  5. Users install with:"
echo -e "     ${BLUE}brew tap YOURUSERNAME/goxviet${NC}"
echo -e "     ${BLUE}brew install --cask goxviet${NC}"

echo -e "\n${BLUE}Option B: Test Locally${NC}"
echo -e "  ${BLUE}brew install --cask $CASK_FILE${NC}"

echo -e "\n${BLUE}Option C: Submit to Official Homebrew${NC}"
echo -e "  1. Fork: ${YELLOW}https://github.com/Homebrew/homebrew-cask${NC}"
echo -e "  2. Add cask to ${YELLOW}Casks/v/${NC}"
echo -e "  3. Test: ${BLUE}brew audit --cask goxviet${NC}"
echo -e "  4. Submit PR"
echo -e "  ${YELLOW}Note: Requires 75+ GitHub stars${NC}"

echo -e "\n${YELLOW}Testing Commands:${NC}"
echo -e "  # Audit cask"
echo -e "  ${BLUE}brew audit --cask $CASK_FILE${NC}"
echo -e ""
echo -e "  # Test installation"
echo -e "  ${BLUE}brew install --cask $CASK_FILE${NC}"
echo -e ""
echo -e "  # Bypass Gatekeeper"
echo -e "  ${BLUE}xattr -cr /Applications/goxviet.app${NC}"
echo -e ""
echo -e "  # Launch app"
echo -e "  ${BLUE}open /Applications/goxviet.app${NC}"

echo -e "\n${GREEN}Done!${NC}"