#!/bin/bash
# Notarization Script for Gõ Việt (GoxViet)
# Submits DMG to Apple for notarization and staples the ticket

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

DMG_PATH=$1
PROFILE_NAME=${2:-"notary-profile"}

if [ -z "$DMG_PATH" ]; then
    echo -e "${RED}Error: DMG path required${NC}"
    echo "Usage: ./notarize.sh <dmg-path> [profile-name]"
    echo "Example: ./notarize.sh dist/GoxViet-1.0.0.dmg"
    echo ""
    echo "Before running this script, configure notarization credentials:"
    echo "  xcrun notarytool store-credentials \"notary-profile\" \\"
    echo "    --apple-id \"your-email@example.com\" \\"
    echo "    --team-id \"YOUR_TEAM_ID\" \\"
    echo "    --password \"xxxx-xxxx-xxxx-xxxx\""
    exit 1
fi

# Verify DMG exists
if [ ! -f "$DMG_PATH" ]; then
    echo -e "${RED}Error: DMG not found at $DMG_PATH${NC}"
    exit 1
fi

echo -e "${GREEN}========================================${NC}"
echo -e "${GREEN}Gõ Việt (GoxViet) Notarization${NC}"
echo -e "${GREEN}========================================${NC}"

DMG_NAME=$(basename "$DMG_PATH")
echo -e "\n${BLUE}DMG:${NC} $DMG_NAME"
echo -e "${BLUE}Path:${NC} $DMG_PATH"
echo -e "${BLUE}Profile:${NC} $PROFILE_NAME"

# Step 1: Verify DMG is signed
echo -e "\n${YELLOW}[1/5] Verifying DMG signature...${NC}"

codesign -dv "$DMG_PATH" 2>&1 | grep -q "Developer ID"
if [ $? -eq 0 ]; then
    echo -e "${GREEN}✓ DMG is signed with Developer ID${NC}"
    codesign -dvv "$DMG_PATH" 2>&1 | grep -E "Authority|Identifier|Signed Time" | head -3
else
    echo -e "${RED}✗ DMG is not signed with Developer ID${NC}"
    echo -e "${YELLOW}Sign the DMG first:${NC}"
    echo -e "  codesign --sign 'Developer ID Application: Your Name (TEAM_ID)' \\"
    echo -e "    --timestamp \\"
    echo -e "    $DMG_PATH"
    exit 1
fi

# Step 2: Verify notarytool is configured
echo -e "\n${YELLOW}[2/5] Checking notarization credentials...${NC}"

xcrun notarytool list --keychain-profile "$PROFILE_NAME" > /dev/null 2>&1
if [ $? -eq 0 ]; then
    echo -e "${GREEN}✓ Notarization profile '$PROFILE_NAME' found${NC}"
else
    echo -e "${RED}✗ Notarization profile '$PROFILE_NAME' not found${NC}"
    echo -e "\n${YELLOW}Setup instructions:${NC}"
    echo -e "  1. Create app-specific password at appleid.apple.com"
    echo -e "  2. Store credentials:"
    echo -e "     xcrun notarytool store-credentials \"$PROFILE_NAME\" \\"
    echo -e "       --apple-id \"your-email@example.com\" \\"
    echo -e "       --team-id \"YOUR_TEAM_ID\" \\"
    echo -e "       --password \"xxxx-xxxx-xxxx-xxxx\""
    exit 1
fi

# Step 3: Submit for notarization
echo -e "\n${YELLOW}[3/5] Submitting DMG for notarization...${NC}"
echo -e "${BLUE}This may take 5-10 minutes. Please wait...${NC}"

# Submit and capture submission ID
SUBMIT_OUTPUT=$(xcrun notarytool submit "$DMG_PATH" \
    --keychain-profile "$PROFILE_NAME" \
    --wait 2>&1)

echo "$SUBMIT_OUTPUT"

# Check if submission was successful
if echo "$SUBMIT_OUTPUT" | grep -q "status: Accepted"; then
    echo -e "\n${GREEN}✓ Notarization accepted!${NC}"
    SUBMISSION_ID=$(echo "$SUBMIT_OUTPUT" | grep "id:" | head -1 | awk '{print $2}')
    echo -e "${BLUE}Submission ID:${NC} $SUBMISSION_ID"
elif echo "$SUBMIT_OUTPUT" | grep -q "status: Invalid"; then
    echo -e "\n${RED}✗ Notarization rejected (Invalid)${NC}"
    SUBMISSION_ID=$(echo "$SUBMIT_OUTPUT" | grep "id:" | head -1 | awk '{print $2}')

    if [ ! -z "$SUBMISSION_ID" ]; then
        echo -e "\n${YELLOW}Fetching detailed log...${NC}"
        xcrun notarytool log "$SUBMISSION_ID" --keychain-profile "$PROFILE_NAME"
    fi

    echo -e "\n${YELLOW}Common issues:${NC}"
    echo -e "  - App not signed with Developer ID"
    echo -e "  - Missing entitlements"
    echo -e "  - Unsigned frameworks or libraries"
    echo -e "  - Hardened runtime not enabled"
    exit 1
else
    echo -e "\n${RED}✗ Notarization failed${NC}"
    exit 1
fi

# Step 4: Staple the ticket
echo -e "\n${YELLOW}[4/5] Stapling notarization ticket...${NC}"

xcrun stapler staple "$DMG_PATH"
if [ $? -eq 0 ]; then
    echo -e "${GREEN}✓ Notarization ticket stapled successfully${NC}"
else
    echo -e "${RED}✗ Failed to staple ticket${NC}"
    exit 1
fi

# Step 5: Verify notarization
echo -e "\n${YELLOW}[5/5] Verifying notarization...${NC}"

# Check with spctl
spctl -a -t open --context context:primary-signature -v "$DMG_PATH" 2>&1
if [ $? -eq 0 ]; then
    echo -e "${GREEN}✓ DMG passes Gatekeeper validation${NC}"
else
    echo -e "${YELLOW}⚠ Gatekeeper validation warning (may still work)${NC}"
fi

# Verify staple
xcrun stapler validate "$DMG_PATH" > /dev/null 2>&1
if [ $? -eq 0 ]; then
    echo -e "${GREEN}✓ Stapled ticket is valid${NC}"
else
    echo -e "${YELLOW}⚠ Staple validation warning${NC}"
fi

# Summary
echo -e "\n${GREEN}========================================${NC}"
echo -e "${GREEN}Notarization Complete!${NC}"
echo -e "${GREEN}========================================${NC}"

echo -e "\n${BLUE}DMG Information:${NC}"
echo -e "  File:          ${YELLOW}$DMG_NAME${NC}"
echo -e "  Status:        ${GREEN}Notarized & Stapled${NC}"
echo -e "  Submission ID: ${YELLOW}$SUBMISSION_ID${NC}"

# Calculate new checksum (stapling changes the file)
echo -e "\n${YELLOW}Calculating new checksum...${NC}"
NEW_SHA256=$(shasum -a 256 "$DMG_PATH" | cut -d' ' -f1)
echo -e "  SHA-256: ${YELLOW}$NEW_SHA256${NC}"

# Update checksum file
DMG_DIR=$(dirname "$DMG_PATH")
echo "$NEW_SHA256  $DMG_NAME" > "$DMG_DIR/$DMG_NAME.sha256"
echo -e "${GREEN}✓ Checksum updated${NC}"

# Next steps
echo -e "\n${YELLOW}Next Steps:${NC}"
echo -e "  1. Test installation on clean macOS system"
echo -e "  2. Verify no Gatekeeper warnings appear"
echo -e "  3. Upload to GitHub Releases"
echo -e "  4. Update download links"
echo -e "  5. Announce release to users"

echo -e "\n${BLUE}Download verification command for users:${NC}"
echo -e "  shasum -a 256 -c $DMG_NAME.sha256"

echo -e "\n${GREEN}Done!${NC}"