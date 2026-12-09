#!/bin/bash
# Gõ Việt (GoxViet) - Version Bump Script
# Created: 2025-12-21
# Purpose: Helper script to bump version and prepare for release

set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Get script directory
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

# Files to update
VERSION_FILE="$PROJECT_ROOT/VERSION"
CARGO_TOML="$PROJECT_ROOT/core/Cargo.toml"
INFO_PLIST="$PROJECT_ROOT/platforms/macos/goxviet/goxviet/Info.plist"
CHANGELOG="$PROJECT_ROOT/CHANGELOG.md"
HOMEBREW_CASK="$PROJECT_ROOT/homebrew/goxviet.rb"

# Function to print colored messages
print_info() {
    echo -e "${BLUE}ℹ ${NC}$1"
}

print_success() {
    echo -e "${GREEN}✓${NC} $1"
}

print_error() {
    echo -e "${RED}✗${NC} $1"
}

print_warning() {
    echo -e "${YELLOW}⚠${NC} $1"
}

# Function to get current version
get_current_version() {
    if [ -f "$VERSION_FILE" ]; then
        cat "$VERSION_FILE" | tr -d '[:space:]'
    else
        echo "0.0.0"
    fi
}

# Function to validate version format
validate_version() {
    local version=$1
    if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
        return 1
    fi
    return 0
}

# Function to parse version
parse_version() {
    local version=$1
    IFS='.' read -r major minor patch <<< "$version"
    echo "$major $minor $patch"
}

# Function to bump version
bump_version() {
    local current=$1
    local bump_type=$2

    read -r major minor patch <<< "$(parse_version "$current")"

    case $bump_type in
        major)
            major=$((major + 1))
            minor=0
            patch=0
            ;;
        minor)
            minor=$((minor + 1))
            patch=0
            ;;
        patch)
            patch=$((patch + 1))
            ;;
        *)
            print_error "Invalid bump type: $bump_type"
            exit 1
            ;;
    esac

    echo "$major.$minor.$patch"
}

# Function to update VERSION file
update_version_file() {
    local new_version=$1
    echo "$new_version" > "$VERSION_FILE"
    print_success "Updated VERSION file to $new_version"
}

# Function to update Cargo.toml
update_cargo_toml() {
    local new_version=$1

    if [ -f "$CARGO_TOML" ]; then
        sed -i.bak "s/^version = \".*\"/version = \"$new_version\"/" "$CARGO_TOML"
        rm -f "$CARGO_TOML.bak"
        print_success "Updated Cargo.toml to $new_version"
    else
        print_warning "Cargo.toml not found, skipping"
    fi
}

# Function to update Info.plist
update_info_plist() {
    local new_version=$1

    if [ -f "$INFO_PLIST" ]; then
        /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $new_version" "$INFO_PLIST" 2>/dev/null || true
        # /usr/libexec/PlistBuddy -c "Set :CFBundleVersion $new_version" "$INFO_PLIST" 2>/dev/null || true
        print_success "Updated Info.plist to $new_version"
    else
        print_warning "Info.plist not found, skipping"
    fi
}

# Function to update Homebrew cask
update_homebrew_cask() {
    local new_version=$1

    if [ -f "$HOMEBREW_CASK" ]; then
        sed -i.bak "s/^  version \".*\"/  version \"$new_version\"/" "$HOMEBREW_CASK"
        rm -f "$HOMEBREW_CASK.bak"
        print_success "Updated Homebrew cask to $new_version"
    else
        print_warning "Homebrew cask not found, skipping"
    fi
}

# Function to update CHANGELOG.md
update_changelog() {
    local new_version=$1
    local date=$(date +%Y-%m-%d)

    if [ -f "$CHANGELOG" ]; then
        # Create backup
        cp "$CHANGELOG" "$CHANGELOG.bak"

        # Add new version section at the top (after the header)
        local temp_file=$(mktemp)
        local header_found=false

        while IFS= read -r line; do
            echo "$line" >> "$temp_file"
            if [[ $line == "# Changelog"* ]] || [[ $line == "# CHANGELOG"* ]]; then
                header_found=true
                echo "" >> "$temp_file"
                echo "## [$new_version] - $date" >> "$temp_file"
                echo "" >> "$temp_file"
                echo "### Added" >> "$temp_file"
                echo "- " >> "$temp_file"
                echo "" >> "$temp_file"
                echo "### Changed" >> "$temp_file"
                echo "- " >> "$temp_file"
                echo "" >> "$temp_file"
                echo "### Fixed" >> "$temp_file"
                echo "- " >> "$temp_file"
                echo "" >> "$temp_file"
            fi
        done < "$CHANGELOG"

        if [ "$header_found" = true ]; then
            mv "$temp_file" "$CHANGELOG"
            print_success "Updated CHANGELOG.md with new version section"
            print_warning "Please edit CHANGELOG.md to add release notes"
        else
            rm -f "$temp_file"
            print_warning "Could not find changelog header, skipping"
        fi

        rm -f "$CHANGELOG.bak"
    else
        print_warning "CHANGELOG.md not found, skipping"
    fi
}

# Function to show git status
show_git_status() {
    print_info "Git status:"
    git status --short
}

# Function to commit and tag
commit_and_tag() {
    local new_version=$1
    local current_branch=$(git rev-parse --abbrev-ref HEAD)

    echo ""
    print_info "Current branch: $current_branch"
    print_info "Files to commit:"
    git status --short

    echo ""
    read -p "$(echo -e ${YELLOW}Do you want to commit these changes? [y/N]:${NC} )" -n 1 -r
    echo

    if [[ $REPLY =~ ^[Yy]$ ]]; then
        git add "$VERSION_FILE" "$INFO_PLIST" "$HOMEBREW_CASK" "$CHANGELOG" 2>/dev/null || true
        git commit -m "chore: bump version to $new_version"
        print_success "Changes committed"

        echo ""
        read -p "$(echo -e ${YELLOW}Do you want to push to origin/$current_branch? [y/N]:${NC} )" -n 1 -r
        echo

        if [[ $REPLY =~ ^[Yy]$ ]]; then
            git push origin "$current_branch"
            print_success "Pushed to origin/$current_branch"
            print_info "Next: git tag -a v$new_version -m 'GoxViet $new_version' && git push origin v$new_version"
        else
            print_warning "Skipped push. Run 'git push origin $current_branch' manually"
        fi
    else
        print_warning "Skipped commit. Review changes and commit manually"
    fi
}

# Main script
main() {
    print_info "Gõ Việt (GoxViet) Version Bump Script"
    echo ""

    # Get current version
    CURRENT_VERSION=$(get_current_version)
    print_info "Current version: $CURRENT_VERSION"

    # Check if version is valid
    if ! validate_version "$CURRENT_VERSION"; then
        print_error "Invalid current version format: $CURRENT_VERSION"
        exit 1
    fi

    # Determine bump type
    if [ $# -eq 0 ]; then
        echo ""
        echo "Bump type:"
        echo "  1) patch  (0.0.x) - Bug fixes"
        echo "  2) minor  (0.x.0) - New features"
        echo "  3) major  (x.0.0) - Breaking changes"
        echo "  4) custom - Enter version manually"
        echo ""
        read -p "Select bump type [1-4]: " choice

        case $choice in
            1) BUMP_TYPE="patch" ;;
            2) BUMP_TYPE="minor" ;;
            3) BUMP_TYPE="major" ;;
            4) BUMP_TYPE="custom" ;;
            *)
                print_error "Invalid choice"
                exit 1
                ;;
        esac
    else
        BUMP_TYPE=$1
    fi

    # Calculate new version
    if [ "$BUMP_TYPE" = "custom" ]; then
        echo ""
        read -p "Enter new version (x.y.z): " NEW_VERSION
        if ! validate_version "$NEW_VERSION"; then
            print_error "Invalid version format: $NEW_VERSION"
            exit 1
        fi
    else
        NEW_VERSION=$(bump_version "$CURRENT_VERSION" "$BUMP_TYPE")
    fi

    echo ""
    print_info "Version bump: $CURRENT_VERSION → $NEW_VERSION"
    echo ""
    read -p "$(echo -e ${YELLOW}Continue? [y/N]:${NC} )" -n 1 -r
    echo

    if [[ ! $REPLY =~ ^[Yy]$ ]]; then
        print_error "Aborted"
        exit 1
    fi

    # Update files
    echo ""
    print_info "Updating version files..."
    update_version_file "$NEW_VERSION"
    # update_cargo_toml "$NEW_VERSION" # Managed manually by user request
    # update_info_plist "$NEW_VERSION"
    update_homebrew_cask "$NEW_VERSION"
    update_changelog "$NEW_VERSION"

    echo ""
    print_success "Version bumped successfully to $NEW_VERSION"
    echo ""

    # Show git status
    show_git_status

    # Ask to commit and push
    echo ""
    commit_and_tag "$NEW_VERSION"

    echo ""
    print_success "Done!"
    echo ""
    print_info "Next steps:"
    echo "  1. Edit CHANGELOG.md to add release notes"
    echo "  2. Review changes: git diff HEAD~1"
    echo "  3. Create tag: git tag -a v$NEW_VERSION -m 'GoxViet $NEW_VERSION'"
    echo "  4. Push tag: git push origin v$NEW_VERSION"
    echo "  5. GitHub Actions will automatically create release and upload DMG"
}

# Show usage
usage() {
    echo "Usage: $0 [patch|minor|major|custom]"
    echo ""
    echo "Examples:"
    echo "  $0              # Interactive mode"
    echo "  $0 patch        # Bump patch version (0.0.x)"
    echo "  $0 minor        # Bump minor version (0.x.0)"
    echo "  $0 major        # Bump major version (x.0.0)"
    echo "  $0 custom       # Enter custom version"
    exit 1
}

# Handle help flag
if [ "$1" = "-h" ] || [ "$1" = "--help" ]; then
    usage
fi

# Run main
main "$@"