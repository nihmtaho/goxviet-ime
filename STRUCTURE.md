# GoxViet Project Structure

This document describes the organization of the GoxViet codebase. It serves as a guide for contributors to understand where files belong and how the project is structured.

## Overview

GoxViet is a high-performance Vietnamese input method editor (IME) with a hybrid architecture:
- **Core Engine (Rust)**: Handles linguistic logic, state management, and text transformation
- **Platform Layers (Native)**: OS-specific implementations (macOS, Windows)

## Directory Structure

```
goxviet/
├── .agent/                    # AI agent skills and references
├── .github/                   # GitHub configuration (workflows, templates)
├── .temp/                     # Temporary working files (gitignored)
├── core/                      # Rust core engine
├── docs/                      # Project state, specs, tasks, ADRs
├── .docs/                     # Architecture docs and guides
├── platforms/                 # Platform-specific implementations
│   ├── macos/                 # macOS app (Swift/SwiftUI)
│   └── windows/               # Windows port (planned; agent override file only today)
├── scripts/                   # Build scripts and utilities
├── CHANGELOG.md               # Release history
├── LICENSE                    # License file
├── README.md                  # Main project readme
└── VERSION                    # Current version
```

## Directory Details

Each top-level directory has one purpose; keep new files in the matching one.

### `.agent/`
**Purpose:** Shared references and skill files for AI agents

- `skills/git-commit/`, `skills/mvc-solid-clean-code/` - workflow skills
- `skills/references/` - Vietnamese IME, Rust, release and dictionary notes

Live, tool-specific skills live in `.claude/skills/`; `.agent/` holds the
portable copies and reference documents.

---

### `.github/`
**Purpose:** GitHub-specific configuration

- `workflows/` - GitHub Actions CI/CD workflows
- `instructions/` - Agent instruction templates
- `ISSUE_TEMPLATE/` - Issue templates
- `prompts/` - AI prompt templates
- `commands/` - Command configurations

---

### `core/`
**Purpose:** Rust core engine - the heart of GoxViet

**Key files:**
- `Cargo.toml` - Rust package configuration
- `src/lib.rs` - Main library entry point; hosts backward-compat re-export modules `engine`/`engine_v2`
- `src/domain/` - Entities, value objects, ports (pure Rust, no I/O)
- `src/application/` - Use cases, services, DTOs
- `src/infrastructure/` - Adapters (input, state, transformation, validation), engine facade + split modules (`engine/`), repositories, `external/` (updater + validation re-export facade)
- `src/presentation/` - C FFI API (`ffi/`) and DI container (`di/`)
- `src/shared/` - Cross-layer buffer & config types
- `src/data/` - Static linguistic data (chars/keys/constants, vowel phonology, syllable & English word lists; FSM tables live in `src/infrastructure/adapters/validation/fsm/tables/`)
- `src/input/` - Input method implementations (Telex, VNI)
- `tests/` - Integration tests
- `benches/` - Performance benchmarks

**Note:** `core/target/` is gitignored and should never be committed (contains build artifacts).

---

### `.docs/`
**Purpose:** All documentation – architecture, guides, and release notes

- `features/core-engine/` - Engine architecture documentation
- `features/platform/macos/` - macOS platform guides
- `guides/` - Feature-specific guides (output encoding, text expansion)
- `templates/` - Pull request templates

---

### `platforms/`
**Purpose:** Platform-specific application implementations

**macos/** (Active Development)
- `goxviet/` - Main macOS application
  - Xcode project files
  - Swift source files (60+ files)
  - UI components, settings, input management
  - `libgoxviet_core.a` - Compiled Rust library (gitignored)
- Contains GUI, event handling, OS integration

**windows/** (Planned)
- Contains only `AGENT.override.md` today; the Windows TSF text service + Rust FFI core is planned (see `.rules`)

**Note:** Platform-specific build artifacts (`.app`, `.dmg`) are gitignored.

---

### `scripts/`
**Purpose:** Build scripts and development utilities

- `build-release.sh`, `release.sh` - Release build and workflow
- `rust_build_lib_universal_for_macos.sh` - Rust static library for macOS
- `create-dmg.sh`, `notarize.sh` - DMG creation and notarization
- `build-dmg-unsigned.sh`, `create-homebrew-cask.sh` - Homebrew distribution
- `bump_version.sh`, `extract-changelog.sh` - Version and changelog helpers
- `manage_dict.py`, `generate_binary_dict.py`, `decode_dictionary.py`,
  `dict_config/` - Dictionary tooling
- `check-docs.sh`, `calc_hash.py` - Documentation check and word hash lookup

---

### `homebrew/`
**Purpose:** Homebrew formula for distribution

- `goxviet.rb` - Homebrew formula
- `README.md` - Installation instructions

---

### Root Files

- `README.md` - Project overview and quick start
- `CHANGELOG.md` - Detailed release history
- `LICENSE` - Project license
- `VERSION` - Current version number
- `AGENTS.md` → `.rules` (symlink to agent rules)
- `GEMINI.md` → `.rules` (symlink)
- `CLAUDE.md` - Claude Code instructions (standalone copy)

## File Placement Guidelines

Use these paths instead of adding new top-level directories.

### Where to add new code:

**Core engine changes:**
→ `core/src/` (Rust files)

**macOS UI changes:**
→ `platforms/macos/goxviet/goxviet/` (Swift files)

**Documentation:**
→ `docs/` (state, specs, tasks, ADRs) or `.docs/` (architecture, guides)

**Build/utility scripts:**
→ `scripts/`

**Agent skills:**
→ `.claude/skills/[skill-name]/` for Claude Code; `.agent/skills/` for shared copies

**CI/CD configuration:**
→ `.github/workflows/`

## Gitignore Rules

The following are **never** committed:
- `.DS_Store` files (macOS system files)
- `core/target/` (Rust build artifacts)
- `xcuserdata/` (Xcode user data)
- `*.dmg`, `*.app` (Distribution packages)
- `example-project/` (Reference implementations)
- `.temp/` (Temporary files)
- Environment files (`.env`, secrets)

## Questions?

See `.rules` for detailed development guidelines and conventions.
