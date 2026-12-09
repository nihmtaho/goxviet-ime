#!/bin/bash
# Build GoxViet static library for Apple Silicon (arm64 only)
# Output: platforms/macos/goxviet/libgoxviet_core.a for Xcode integration

set -e

cd "$(dirname "$0")/../core"

OUTPUT="../platforms/macos/goxviet/libgoxviet_core.a"

# Build for Apple Silicon (arm64)
cargo build --release --target aarch64-apple-darwin

# Place single-arch library at the path Xcode links
cp target/aarch64-apple-darwin/release/libgoxviet_core.a "$OUTPUT"

# Verify
file "$OUTPUT"
echo "arm64 libgoxviet_core.a created at $OUTPUT"
