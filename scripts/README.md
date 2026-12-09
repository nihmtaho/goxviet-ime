# Deployment Scripts for Gõ Việt (GoxViet)

Automated scripts for building, packaging, and releasing Gõ Việt (GoxViet) to production.

**Date:** 2025-12-20
**Version:** 1.0.0

---

## 📋 Overview

This directory contains automation scripts for the complete deployment workflow:

1. **Build** - Compile Rust core and macOS app in release mode
2. **Package** - Create distributable DMG file
3. **Notarize** - Submit to Apple for notarization
4. **Release** - Complete end-to-end release process

---

## 🚀 Quick Start

### Complete Release (Recommended)

```bash
# Run complete release process
./scripts/release.sh 1.0.0
```

This will:
- ✅ Build Rust core (release mode)
- ✅ Build macOS app (archive & export)
- ✅ Create DMG with Applications symlink
- ✅ Submit for notarization
- ✅ Staple notarization ticket
- ✅ Create git tag
- ✅ Generate release notes

### Step-by-Step Release

If you prefer manual control:

```bash
# 1. Build app
./scripts/build-release.sh 1.0.0

# 2. Create DMG
./scripts/create-dmg.sh 1.0.0

# 3. Sign DMG (if not already signed)
codesign --sign "Developer ID Application: Your Name (TEAM_ID)" \
  --timestamp \
  platforms/macos/goxviet/dist/GoxViet-1.0.0.dmg

# 4. Notarize
./scripts/notarize.sh platforms/macos/goxviet/dist/GoxViet-1.0.0.dmg

# 5. Create git tag
git tag -a v1.0.0 -m "Release version 1.0.0"
git push origin v1.0.0
```

---

## 📜 Script Details

### 1. `build-release.sh`

**Purpose:** Build production-ready app bundle

**Usage:**
```bash
./scripts/build-release.sh <version>
```

**Example:**
```bash
./scripts/build-release.sh 1.0.0
```

**What it does:**
1. Clean previous builds (Rust + Xcode)
2. Build Rust core in release mode
3. Verify library exists and is valid
4. Build macOS app (Archive)
5. Export app to `dist/` folder

**Output:**
- `platforms/macos/goxviet/dist/GoxViet.app`
- `platforms/macos/goxviet/build/goxviet.xcarchive`

**Time:** ~5-10 minutes

---

### 2. `create-dmg.sh`

**Purpose:** Create distributable DMG file

**Usage:**
```bash
./scripts/create-dmg.sh <version>
```

**Example:**
```bash
./scripts/create-dmg.sh 1.0.0
```

**What it does:**
1. Prepare DMG directory with app bundle
2. Create Applications symlink (for drag-to-install)
3. Add README.txt with installation instructions
4. Configure DMG window appearance
5. Create compressed DMG
6. Calculate SHA-256 checksum

**Output:**
- `platforms/macos/goxviet/dist/GoxViet-1.0.0.dmg`
- `platforms/macos/goxviet/dist/GoxViet-1.0.0.dmg.sha256`

**Time:** ~2-3 minutes

---

### 3. `notarize.sh`

**Purpose:** Submit DMG to Apple for notarization

**Usage:**
```bash
./scripts/notarize.sh <dmg-path> [profile-name]
```

**Example:**
```bash
./scripts/notarize.sh platforms/macos/goxviet/dist/GoxViet-1.0.0.dmg
```

**Prerequisites:**
1. Apple Developer account enrolled
2. App-specific password created
3. Notarytool credentials stored:
   ```bash
   xcrun notarytool store-credentials "notary-profile" \
     --apple-id "your-email@example.com" \
     --team-id "YOUR_TEAM_ID" \
     --password "xxxx-xxxx-xxxx-xxxx"
   ```

**What it does:**
1. Verify DMG is signed with Developer ID
2. Check notarization credentials configured
3. Submit DMG for notarization (waits for approval)
4. Staple notarization ticket to DMG
5. Verify Gatekeeper acceptance
6. Update checksum (stapling modifies file)

**Output:**
- Notarized DMG with stapled ticket
- Updated checksum file

**Time:** ~5-10 minutes (Apple processing time)

---

### 4. `release.sh`

**Purpose:** Complete end-to-end release orchestration

**Usage:**
```bash
./scripts/release.sh <version> [skip-notarization]
```

**Example:**
```bash
# Full release with notarization
./scripts/release.sh 1.0.0

# Testing without notarization
./scripts/release.sh 1.0.0 true
```

**What it does:**
1. Pre-flight checks (tools, git status)
2. Update version in Info.plist
3. Run build-release.sh
4. Run create-dmg.sh
5. Check code signing
6. Run notarize.sh (unless skipped)
7. Create git tag
8. Generate release notes
9. Display summary and next steps

**Output:**
- Complete release artifacts
- Git tag `v1.0.0`
- `RELEASE_NOTES_v1.0.0.md`

**Time:** ~15-20 minutes (full release with notarization)

---

## 🔧 Prerequisites

### Required Tools

All scripts require these tools installed:

- **Rust & Cargo** - Build Rust core
- **Xcode** - Build macOS app
- **Command Line Tools** - codesign, hdiutil, etc.
- **Git** - Version control

Check installation:
```bash
cargo --version
xcodebuild -version
codesign --version
hdiutil --version
git --version
```

### Apple Developer Setup

For notarization, you need:

1. **Apple Developer Account** ($99/year)
2. **Developer ID Application Certificate**
   - Create at: https://developer.apple.com/account/resources/certificates/list
   - Download and install in Keychain Access

3. **App-Specific Password**
   - Create at: https://appleid.apple.com → Security
   - Store with notarytool:
     ```bash
     xcrun notarytool store-credentials "notary-profile" \
       --apple-id "your@email.com" \
       --team-id "YOUR_TEAM_ID" \
       --password "xxxx-xxxx-xxxx-xxxx"
     ```

---

## 📝 Configuration

### Code Signing

Update `ExportOptions.plist` with your Team ID:

```xml
<key>teamID</key>
<string>YOUR_TEAM_ID</string>
```

Find your Team ID:
```bash
# In Xcode
Xcode → Preferences → Accounts → View Details

# Or via command line
security find-identity -v -p codesigning
```

### Notarization Profile

Default profile name: `notary-profile`

To use different profile:
```bash
./scripts/notarize.sh path/to/app.dmg my-custom-profile
```

---

## 🐛 Troubleshooting

### "Permission denied" when running scripts

**Solution:**
```bash
chmod +x scripts/*.sh
```

### "Code signing failed"

**Solution:**
- Verify certificate installed in Keychain Access
- Check certificate not expired
- Verify Team ID in ExportOptions.plist

### "Notarization rejected"

**Solution:**
```bash
# Get detailed log
xcrun notarytool log SUBMISSION_ID --keychain-profile "notary-profile"

# Common issues:
# - Unsigned libraries → Sign all .dylib files
# - Missing entitlements → Add required entitlements
# - Hardened runtime not enabled → Add --options runtime to codesign
```

### "DMG creation failed"

**Solution:**
- Check app exists in dist/ folder
- Verify sufficient disk space
- Ensure no other DMG mounted with same name

### "Build failed"

**Solution:**
```bash
# Clean everything
cd core && cargo clean
cd ../platforms/macos/goxviet
xcodebuild clean -project goxviet.xcodeproj -scheme goxviet

# Rebuild
cd ../../../
./scripts/build-release.sh 1.0.0
```

---

## 📊 Script Output Structure

After running `release.sh`, you'll have:

```
platforms/macos/goxviet/
├── build/
│   └── goxviet.xcarchive               # Xcode archive
├── dist/
│   ├── GoxViet.app                     # App bundle
│   ├── GoxViet-1.0.0.dmg               # Distributable DMG
│   ├── GoxViet-1.0.0.dmg.sha256        # Checksum
│   └── RELEASE_NOTES_v1.0.0.md         # Release notes
└── ExportOptions.plist                  # Export configuration
```

---

## ✅ Testing Releases

Before announcing:

1. **Test DMG Installation**
   ```bash
   open platforms/macos/goxviet/dist/GoxViet-1.0.0.dmg
   # Drag app to Applications
   # Launch and test
   ```

2. **Verify Checksum**
   ```bash
   cd platforms/macos/goxviet/dist
   shasum -a 256 -c GoxViet-1.0.0.dmg.sha256
   # Should output: OK
   ```

3. **Test on Clean macOS**
   - Use VM or clean Mac without dev tools
   - Verify no Gatekeeper warnings
   - Test all functionality

---

## 🚀 Next Steps After Scripts

Scripts don't handle:

1. **GitHub Release**
   - Go to: https://github.com/yourusername/goxviet/releases/new
   - Tag: `v1.0.0`
   - Upload DMG and checksum
   - Copy release notes

2. **Documentation Updates**
   - Update README.md download link
   - Update CHANGELOG.md
   - Update version in docs

3. **Announcements**
   - Social media
   - Email list
   - Community channels

---

## 📚 Related Documentation

- **[DEPLOYMENT_GUIDE.md](../docs/DEPLOYMENT_GUIDE.md)** - Complete deployment guide
- **[DEPLOYMENT_CHECKLIST.md](../docs/DEPLOYMENT_CHECKLIST.md)** - Deployment checklist
- **[CHANGELOG.md](../CHANGELOG.md)** - Version history

---

## 🔄 Script Maintenance

### Adding New Steps

To add new deployment steps:

1. Create new script in `scripts/` directory
2. Make executable: `chmod +x scripts/new-script.sh`
3. Use consistent naming: `action-target.sh`
4. Follow existing script structure (colors, error handling)
5. Update this README

### Script Conventions

All scripts follow these conventions:

- **Error handling:** `set -e` (exit on error)
- **Colors:** Green (success), Yellow (warning), Red (error)
- **Output:** Clear section headers and progress indicators
- **Documentation:** Comments explaining each step
- **Verification:** Check prerequisites before starting

---

## 📄 License

These scripts are part of Gõ Việt (GoxViet) project.

**License:** GPL-3.0-or-later

---

**Status:** ✅ Production Ready
**Last Updated:** 2025-12-21
**Maintainer:** Gõ Việt (GoxViet) Team