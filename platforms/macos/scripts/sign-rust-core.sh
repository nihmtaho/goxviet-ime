#!/bin/bash

# Sign Rust Core Library for macOS
#
# Why this matters:
# - macOS Accessibility permission (TCC) is tied to the app's code signing identity.
# - If you ship a DMG built with an unstable identity (e.g., "Apple Development"),
#   the OS can treat each rebuild/update as a different app, and users may need to
#   re-grant Accessibility permission after every update.
#
# Recommended usage:
# - Local dev builds: Apple Development
# - DMG / distribution builds: Developer ID Application (stable across releases)
#
# Run this script after `cargo build --release` in the core directory.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
CORE_TARGET="$PROJECT_ROOT/core/target/release"

# Code signing identity
# - Development: "Apple Development"
# - Distribution (DMG): "Developer ID Application: Your Name (TEAM_ID)"
SIGNING_IDENTITY="${SIGNING_IDENTITY:-Apple Development}"

# Optional: if you embed Rust dylibs inside an app bundle, pass:
#   APP_BUNDLE=/path/to/GoxViet.app ./sign-rust-core.sh
APP_BUNDLE="${APP_BUNDLE:-}"

# Signing options:
# - --timestamp: required/recommended for distribution notarization flows
# - --options runtime: recommended when Hardened Runtime is enabled
# Note: Some identities may not support all flags; we keep it conservative.
CODESIGN_FLAGS=(--force --timestamp)

echo "🔐 Signing Rust core libraries..."
echo "   Project root: $PROJECT_ROOT"
echo "   Signing identity: $SIGNING_IDENTITY"

if [[ "$SIGNING_IDENTITY" == "Apple Development" ]]; then
    echo "   ⚠️  Warning: Using 'Apple Development' for DMG/updates can cause macOS to require"
    echo "      Accessibility permission again after rebuild/update."
    echo "      For stable releases, export:"
    echo "        SIGNING_IDENTITY='Developer ID Application: Your Name (TEAM_ID)'"
fi

sign_one() {
    local path="$1"
    if [[ ! -f "$path" ]]; then
        return 0
    fi
    echo "   Signing: $path"
    if ! codesign -s "$SIGNING_IDENTITY" "${CODESIGN_FLAGS[@]}" "$path" 2>/dev/null; then
        echo "   ⚠️  Warning: Could not sign $path (check certificate / keychain access)"
    fi
}

# 1) Sign dylibs produced by Rust build
if [[ ! -d "$CORE_TARGET" ]]; then
    echo "   ⚠️  Warning: Rust release directory not found: $CORE_TARGET"
    echo "      Did you run: (cd core && cargo build --release) ?"
else
    find "$CORE_TARGET" -name "*.dylib" -print0 | while IFS= read -r -d '' dylib; do
        sign_one "$dylib"
    done
fi

# 2) If provided, also sign any embedded dylibs inside the app bundle
if [[ -n "$APP_BUNDLE" ]]; then
    if [[ -d "$APP_BUNDLE" ]]; then
        echo "📦 Signing embedded libraries inside app bundle:"
        echo "   App bundle: $APP_BUNDLE"
        find "$APP_BUNDLE" -name "*.dylib" -print0 | while IFS= read -r -d '' dylib; do
            sign_one "$dylib"
        done
    else
        echo "   ⚠️  Warning: APP_BUNDLE is set but not a directory: $APP_BUNDLE"
    fi
fi

echo "✅ Done signing Rust core libraries"
echo ""
echo "💡 Tip (DMG stability):"
echo "   - Use a stable 'Developer ID Application' identity for Release DMG builds"
echo "   - Keep PRODUCT_BUNDLE_IDENTIFIER stable (com.goxviet.ime)"
echo "   - Sign the entire .app consistently before packaging into DMG"