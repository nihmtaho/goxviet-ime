# Phase 3 — macOS arm64 + Swift MVC Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship GoxViet macOS 2.1.0 as an Apple-Silicon-only build (drop x86_64), port the four remaining reference macOS behaviors, and refactor the Swift layer to MVC/SOLID behind protocols — with the GoxViet UI visually preserved (spec §6).

**Architecture:** Three independent tracks, each its own PR per spec §11: (1) build pipeline → `aarch64-apple-darwin` only; (2) behavior ports behind strategy/policy objects; (3) `InputManager` (1,057 lines) decomposed into `EventTapController` → `InputPipeline` → `InjectionCoordinator` → `InputModePolicy`, with `KeyboardEngine`/`SettingsProviding` protocols injected at the `AppDelegate` composition root. `RustBridgeV2.swift` remains the sole raw-FFI file; `TextInjectionHelper` and `PerAppModeManagerEnhanced` are kept as collaborators, not rewritten.

**Tech Stack:** Swift 6.0 / SwiftUI + AppKit bridges, Xcode (`goxviet.xcodeproj`), `xcodebuild` release scripts, Rust `staticlib` for `aarch64-apple-darwin`, `goxvietTests` (XCTest).

**Spec:** `.docs/specs/2026-10-04-the-next-goxviet-engine-design.md` §6 (Phase 3 — build, behavior ports, MVC refactor, exit criteria), §8 (manual checklist), §9 (risks), §11 (PR plan). Platform rules: `platforms/macos/AGENT.override.md`, `.rules` Swift-layer section.

> **Scope note:** the item-level release-note rows are not in the tracked tree (the audit checklist was retired with the provenance scrub); spec §6 **is** the complete Phase-3 scope. Nothing else is in scope.

## Global Constraints

- **GoxViet UI preserved** — no reference UI, branding, or names; no visual redesign (spec `:15`, §6.3) with exactly **one** allowed user-visible change: the multiline shortcut editor (Task 6).
- arm64-only: `ARCHS = arm64`; `MACOSX_DEPLOYMENT_TARGET = 14.0` stays; `SWIFT_VERSION = 6.0` stays; hardened runtime unchanged; bundle id `com.goxviet.ime` unchanged.
- Version: `MARKETING_VERSION = 2.1.0`, `CURRENT_PROJECT_VERSION` bumped from 231; resolve the 2.0.14/15/16 inconsistency in the first upgrade commit (spec §42); core `VERSION` stays `3.0.0`.
- FFI: `RustBridgeV2.swift` is the **only** raw-FFI file; `defer { ime_free_string_v2(ptr) }` immediately; no new FFI use outside it.
- Concurrency: EventTap on main run loop; all UI updates on MainActor; engine calls synchronous and fast.
- Never commit `libgoxviet_core.a`, `*.dmg`, `*.app`, `xcuserdata` (`.rules`).
- Conventional Commits: `build(macos)`, `feat(macos)`, `refactor(macos)`, `test(macos)`, `docs(macos)` — one behavior port per commit, one extraction per commit (spec §11, §9: revert plan per commit because a feature flag is impossible).
- Tests after every task: `xcodebuild test -project platforms/macos/goxviet/goxviet.xcodeproj -scheme goxviet` green (7 existing test files), plus new units for each new policy object.
- Reference anchors: none (Phase 3 ports GoxViet-side behavior only — spec §6.2 rows have no external code citations).

## Review Focus

1. **Event-tap reliability after the split** — a broken CGEventTap silently kills typing app-wide; expected: each extraction lands as its own commit that passes the full manual smoke (tap alive, smart mode, injection) before the next extraction starts (Task 5).
2. **Injection timing regressions** — changing delay profiles can drop text in Telegram Web or double-insert in terminals; expected: strategy-object unit tests for each profile + manual browser/terminal passes (Task 4, Task 7).
3. **Unicode Hex Input watcher false-triggers** — the auto-disable watcher must react only to that specific input source, not to ordinary source switches; expected: unit test over simulated source-change notifications with unrelated sources (Task 3).
4. **Settings propagation breaks under protocol/DI extraction** — views observe `SettingsManager` directly today; introducing `SettingsProviding` must not change propagation timing; expected: `SettingsManagerTests` + `PerAppModeManagerEnhancedTests` green and a manual settings smoke after each DI step (Task 5).
5. **Intel users stranded silently** — arm64-only distribution is a deliberate cut; expected: CHANGELOG + release-notes announcement that the last universal release remains available (Task 8).

---

### Task 1: arm64-only Rust library build

**Files:**
- Modify: `scripts/rust_build_lib_universal_for_macos.sh`
- Verify: output stays at `platforms/macos/goxviet/libgoxviet_core.a` (gitignored)

**Interfaces:**
- Produces: a single-arch `aarch64-apple-darwin` static lib at the same path Xcode already links (`project.pbxproj` links `libgoxviet_core.a` at `:10,15,31,58`).

- [ ] **Step 1: Rewrite the script** — keep only `cargo build --release --target aarch64-apple-darwin`; delete the x86_64 build and `lipo -create` steps (spec §6.1); same output path.
- [ ] **Step 2: Verify** run `./scripts/rust_build_lib_universal_for_macos.sh` then `file platforms/macos/goxviet/libgoxviet_core.a` → Expected: `arm64` only.
- [ ] **Step 3: Release scripts single-arch** — in `scripts/build-release.sh`, `create-dmg.sh`, `release.sh`: make artifact naming single-arch (arm64 in the DMG/zip name), remove the Intel download offer from newly generated release notes (existing published releases stay untouched); verify with `rg -n 'x86_64|Intel|lipo' scripts/build-release.sh scripts/create-dmg.sh scripts/release.sh` → Expected: 0 hits except deliberate historical notes.
- [ ] **Step 4: Commit** `build(macos): build rust staticlib for aarch64 only`

---

### Task 2: Xcode arch settings + junk cleanup + version 2.1.0

**Files:**
- Modify: `platforms/macos/goxviet/goxviet.xcodeproj/project.pbxproj`
- Untrack/delete if tracked: `platforms/macos/goxviet/libgoxviet_core.a`, `platforms/macos/libgoxviet_core.a` (stray second copy), `project.pbxproj.backup`
- Modify: `VERSION`-adjacent truth — `pbxproj` `MARKETING_VERSION` (`:300,:353`) `2.0.14 → 2.1.0`; `CURRENT_PROJECT_VERSION` (`:281,:334`) bump from 231; `CHANGELOG.md`; `ime_get_version_v2` already reports core `3.0.0` (verify, don't change)

**Interfaces:**
- Produces: `ARCHS = arm64` present in both configs; `ONLY_ACTIVE_ARCH = YES` Debug-only (verify existing `:203`); deployment target 14.0 / Swift 6.0 / hardened runtime unchanged.

- [ ] **Step 1: Add** `ARCHS = arm64;` to Release and Debug build settings (grep shows **no** existing `ARCHS|VALID_ARCHS|EXCLUDED_ARCHS` entries — nothing to remove, note this in the commit body); confirm `ONLY_ACTIVE_ARCH = YES` appears only in Debug.
- [ ] **Step 2: Version bump** — `MARKETING_VERSION = 2.1.0`, bump `CURRENT_PROJECT_VERSION`; grep the repo for the remaining 2.0.14/15/16 strings (`rg '2\.0\.1[456]' --hidden -g '!CHANGELOG.md'`) and resolve every non-historical hit in this commit (spec §42).
- [ ] **Step 3: Junk cleanup** — `git ls-files | rg 'libgoxviet_core\.a|pbxproj\.backup|\.dmg'` → untrack any hits (`git rm --cached`); verify no `dist/*.dmg` exists on disk (spec §6.1 expects none).
- [ ] **Step 4: Verify** `xcodebuild -project ... -scheme goxviet -configuration Release build` → Expected: BUILD SUCCEEDED for arm64; `git status` shows no artifacts staged.
- [ ] **Step 5: Commit** `build(macos): set arm64 arch, bump version to 2.1.0, untrack build junk`

---

### Task 3: Behavior port — auto-disable on Unicode Hex Input

**Files:**
- Create: `platforms/macos/goxviet/goxviet/Services/InputSourceWatcher.swift`
- Modify: `Managers/Input/InputManager.swift` / `AppState` consumers (spec §6.2 row: "consumed by InputManager/AppState")
- Test: `goxvietTests/InputSourceWatcherTests.swift` (new)

**Interfaces:**
- Produces: `InputSourceWatcher` (CFKeyboardInputSourceCopyCurrent + DistributedNotificationCenter subscription) exposing a callback `onCurrentSourceChanged(sourceID: String)`; consumers check `sourceID == "com.apple.inputmethod.KeyboardViewer"`-style Unicode Hex identifiers to auto-disable.

- [ ] **Step 1: Write the failing test** — simulated source-change notifications: (a) Unicode Hex source → disable callback fires; (b) unrelated source (ABC, Telex) → no fire; (c) initial current-source query correct.
- [ ] **Step 2: Run → Expected: FAIL** (type doesn't exist).
- [ ] **Step 3: Implement** the watcher + wire consumption into InputManager/AppState using existing smart-mode disable machinery (no new state store).
- [ ] **Step 4: Verify** test PASS + existing 7 test files green.
- [ ] **Step 5: Commit** `feat(macos): auto-disable when unicode hex input is active`

---

### Task 4: Behavior ports — polling audit, browser delay, Foxit exception (one commit each)

**Files:**
- Modify: `App/AppDelegate.swift` (timer at `:194`), `Managers/PerAppModeManagerEnhanced.swift` (`:410`), `Managers/Update/UpdateManager.swift` (`:104`) — spec §6.2 row: stop `backgroundtaskmanagementd` 2 s polling spam → `didBecomeActiveNotification`
- Modify: `Managers/Injection/TextInjectionHelper.swift` — add a `medium` delay profile for browser contexts (Telegram Web compatibility)
- Modify: `Managers/PerAppInjectionProfile.swift` / `PerAppInjectionManager.swift` — map Foxit bundle id → existing `.charByChar` strategy
- Test: strategy/policy unit tests for delay profile selection + registry mapping (spec §6.2: unit test where feasible)

- [ ] **Step 1 (4a):** replace the three listed timers/polls with `didBecomeActiveNotification`-driven refresh; unit-test the refresh function; commit `feat(macos): drive refresh from app activation instead of polling`.
- [ ] **Step 2 (4b):** write failing test — browser bundle ids select the `medium` delay profile; implement the profile in `TextInjectionHelper`; verify; commit `feat(macos): medium injection delay for browsers`.
- [ ] **Step 3 (4c):** write failing test — Foxit bundle id maps to `.charByChar`; add the registry entry (strategy case exists); verify; commit `feat(macos): char-by-char injection for foxit pdf reader`.
- [ ] **Step 4:** after each commit run the full test target + manual spot check per spec §6.2 row note.

---

### Task 5: MVC/SOLID extraction — `InputManager` split (per-extraction commits)

**Files:**
- Create (in order): `Managers/Input/EventTapController.swift` (thin CGEventTap callback), `Managers/Input/InputPipeline.swift` (modifiers bypass → smart-mode check → `engine.processKey` → injection decision), `Managers/Input/InjectionCoordinator.swift` (wraps kept `TextInjectionHelper`), `Managers/Input/InputModePolicy.swift` (per-app decision using kept `PerAppModeManagerEnhanced`)
- Modify: `Managers/Input/InputManager.swift` (1,057 lines → thin coordinator), `App/AppDelegate.swift` (composition root: DI wiring)
- Create: `Core/KeyboardEngine.swift` (protocol), `Core/SettingsProviding.swift` (protocol)
- Test: `goxvietTests/InputPipelineTests.swift`, `InputModePolicyTests.swift` (new)

**Interfaces:**
- Consumes: `RustEngineV2` (608 lines — protocol impl), `SettingsManager` (1,079 lines — protocol impl), `TextInjectionHelper`, `PerAppModeManagerEnhanced`.
- Produces: `KeyboardEngine` (`func processKey(...) -> ProcessResult` mirroring today's call), `SettingsProviding` (read/write surface actually used by pipeline/policy), `EventTapController` (install/uninstall + callback forwarding), `InputPipeline.handle(_:)->Bool`.

- [ ] **Step 1: Extract `EventTapController`** (pure move of tap install/callback; `InputManager` forwards); run tests + manual smoke (tap alive); commit `refactor(macos): extract event tap controller`.
- [ ] **Step 2: Extract `InputPipeline`** with unit tests over the decision order (bypass-modifiers → smart-mode → engine → injection); tests written **before** the move (pin current ordering with mocks); commit `refactor(macos): extract input pipeline`.
- [ ] **Step 3: Extract `InjectionCoordinator`** (wrap, don't rewrite, `TextInjectionHelper`); commit `refactor(macos): extract injection coordinator`.
- [ ] **Step 4: Extract `InputModePolicy`** + unit tests (per-app enable/disable decision matrix); commit `refactor(macos): extract input mode policy`.
- [ ] **Step 5: Introduce `KeyboardEngine` + `SettingsProviding` protocols** and wire through `AppDelegate` composition root; `RustBridgeV2.swift` untouched (rename forbidden unless `RustBridgeSafeTests` provably unaffected — spec §6.3); commit `refactor(macos): inject engine and settings protocols at app delegate`.
- [ ] **Step 6: Verify after every commit** — 7 test files + new units green; EventTap on main run loop; MainActor boundaries unchanged; `git diff` shows no `RustBridgeV2.swift` raw-FFI additions.

---

### Task 6: The single allowed UI change — multiline shortcut editor

**Files:**
- Modify: `UI/Settings/ShortcutEditorSheet.swift` (418 lines — swap single-line field for `TextEditor` with `⌥↩` hint), `UI/Settings/TextExpansionSettingsView.swift` (460 lines — display `↵` for multiline expansions)

- [ ] **Step 1: Implement** exactly the spec §6.3 delta — nothing else in `UI/` changes in this phase.
- [ ] **Step 2: Verify** visual smoke (record a multiline shortcut, see `↵` in the list, replay works) + `SettingsManagerTests` green.
- [ ] **Step 3: Commit** `feat(macos): multiline shortcut editor field`

---

### Task 7: Test + architecture review gate

- [ ] **Step 1: Full test run** — `xcodebuild test ... -scheme goxviet` → Expected: all files green (7 existing + `InputSourceWatcher`, `InputPipeline`, `InputModePolicy`, delay/registry units).
- [ ] **Step 2: Architecture review** of every changed Swift file against the `mvc-solid-clean-code` checklist (boundaries, SRP, DI, dead code, no out-of-scope refactors) — record verdicts in the task report; fix findings as review rounds.
- [ ] **Step 3: Confirm exit criteria** (spec §6.4): arm64-only app + DMG builds, tests green, review passed.
- [ ] **Step 4: Commit** any review fixes `refactor(macos): address architecture review findings`.

---

### Task 8: Manual QA on M-series + docs + release

**Files:**
- Modify: `.docs/features/platform/macos/rust_integration.md:170-171` (universal-build note → arm64-only), any other arch mentions (`rg 'universal|x86_64|lipo' .docs/features/platform/macos/ .rules`), `.rules` build section (`:31-32` "Build universal macOS static library"), `CHANGELOG.md`
- Run: `scripts/release.sh`

- [ ] **Step 1: Run the spec §8 manual checklist on an M-series Mac** — browsers (Safari/Chrome/Telegram Web), editors (VSCode/Zed/Neovim leader-key case), terminals, Foxit, Unicode Hex Input switching, per-app smart mode, shortcuts incl. multi-line, Ctrl-commit, free-diacritic toggle, onboarding/settings smoke — record pass/fail per line in the task report.
- [ ] **Step 2: Docs** — rewrite the universal-build references to aarch64-only; `CHANGELOG.md` announces arm64-only 2.1.0 and that **Intel users keep the last universal release** (spec §9).
- [ ] **Step 3: Release** — `./scripts/release.sh 2.1.0` → Expected: arm64 DMG built, signed, notarized, tagged; download page no longer offers an Intel artifact for this version.
- [ ] **Step 4: Commit** `docs(macos): arm64-only build docs and 2.1.0 release notes`
