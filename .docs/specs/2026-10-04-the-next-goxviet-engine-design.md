# Design Spec: The Next GoxViet Engine (Core v3.0 / macOS v2.1)

**Date:** 2026-10-04
**Branch:** `feat/the-next-goxviet-engine`
**Status:** Approved by user (brainstorming session, 2026-10-04)

---

## 1. Summary

Four-phase upgrade of GoxViet, sequenced as **"port first, refactor second"** (Approach B):

1. **Phase 1 – Port:** Merge missing features/fixes from the reference implementation (snapshot ≈ releases) into the current Rust engine, monolith-vs-monolith, each item guarded by a regression test.
2. **Phase 2 – Refactor core:** Decompose the ~7,000-line `core/src/infrastructure/engine/mod.rs` into cohesive SOLID modules behind a stable facade, protected by the Phase-1 test net.
3. **Phase 3 – macOS:** Apple-Silicon-only build (drop Intel/x86_64), port reference macOS *behavioral* fixes, refactor the Swift layer toward MVC/SOLID. **The GoxViet UI is preserved** — no reference UI, branding, or names are copied.
3.5. **Phase 3.1 – Live double-tone fix:** English words with doubled Telex tone-marker consonants (ss/ff/rr/xx/jj) correct at the next keystroke, not only at word boundary. Core-only. **Shipped in 2.1.0.**
4. **Phase 4 – Windows plan (docs only):** A TSF + Rust-FFI architecture plan and milestone roadmap. No Windows code in this branch.

Reference sources:
- — Rust engine + macOS/Linux apps (port source for features/fixes).
- `.uvasx/x-unikey-1.0.4` — C/X11 IME (ukengine). **Algorithmic reference only** (diacritic/vowel handling validation). No new input methods (VIQR, Microsoft layout) are added from it.

## 2. Goals & Non-goals

**Goals**
- Feature/fix parity with the reference engine (see checklist §4.1), with GoxViet behavior for already-integrated items (US1–US5) preserved.
- Engine core v3.0.0: modular, SOLID-clean, hot path unchanged (<3 ms/key, no heap allocations in `process_key`, O(1) validation).
- macOS app 2.1.0: arm64-only distribution, Swift layer passing MVC/SOLID review per the `mvc-solid-clean-code` rules.
- A committed, actionable Windows platform plan.

**Non-goals**
- No new input methods (VIQR / Microsoft layout / AZERTY maps).
- No redesign of GoxViet settings UI, menu bar, or onboarding (minimal UI touch-ups only where a ported feature cannot be reached otherwise — see §6.3).
- No Windows implementation, only the plan.
- No FFI v3 API break: the existing `ime_*_v2` surface stays ABI-compatible; new capabilities ride on config bits / added functions only.

## 3. Constraints (binding)

1. **Brand:** display name `GoxViet` / `Gõ Việt`; identifiers `goxviet`, crate `goxviet-core`. Never use names from `.uvasx/` reference implementations (`.rules`).
2. **UI:** GoxViet's existing macOS UI stays. Any UI delta is written in GoxViet's own SwiftUI style.
3. **FFI:** `RustBridgeV2.swift` remains the **only** place with raw FFI calls; `defer { ime_free_string_v2(ptr) }` immediately after receipt; no panics across FFI (`catch_unwind`).
4. **Hot path:** no heap allocation in key processing; FSM-table lookups; `Engine` facade keeps signature compatibility with `presentation/ffi/api.rs` and `di/container.rs`.
5. **Versioning:** core `3.0.0`, macOS `2.1.0`; resolve the current 2.0.14/2.0.15/2.0.16 inconsistency in the first upgrade commit (pbxproj `MARKETING_VERSION`, `VERSION` file, `CHANGELOG.md`, `ime_get_version_v2`).
6. **Commits:** Conventional Commits, scopes `core|macos|windows|ffi`; feature branches per phase → PR → squash-merge per `.rules`.

## 4. Phase 1 — Port reference into the engine

### 4.1 Port checklist (working document)

Source of truth: (restored copy of the audited release notes). Each release item is classified `DONE` (already in GoxViet via /US1–US5), `PORT` (missing), or `N/A`. Verification is by direct diff, not by assumption.

Confirmed `PORT` clusters so far:

| Cluster | reference items | Engine area |
|---|---|---|
| Multi-line shortcut replacements | (`\n` in replacement, `↵` display, import/export escaping, case-matching, VK_RETURN note → we map to paste/insert path) | `infrastructure/engine/features` + `shortcut` table, FFI `ime_add_shortcut_v2` (verify no length/API change needed) |
| Auto-restore fixes | /139 (keep reverted word when it is valid English: "buss"→"bus", "memee"→"meme"), (multi-word chained restore, telex double restore on English words like "business"/"lowpass"), (buffer recovery after break key + backspace: "ddu." + ⌫ + f → "đù"), (missing horn on "dươ"+space+⌫ continuation) | `infrastructure/engine/state/` (history, restore), `transform/` |
| English dictionary data | (remove short words buf/les/mas/pas/sas), (add "momo"), (add "fomo") | `.docs/features/core-engine/data/*.txt` + `scripts/manage_dict.py add/remove/sync` per repo convention |
| Send-count guard | u8::MAX cap | **partially present** — verify all exit paths in `mod.rs` clamp (found at L468/489; audit shortcut & restore paths too) |
| Modifier-key bypass | (skip transform while Cmd/Ctrl/Option held) | **largely present** in `InputManager` (L624–638); audit engine-side `on_key_ext` shift semantics + leader-key (Neovim) case |

To be classified during diffing (unknown yet): items in and 135–137, 141–142 not covered by earlier integration commits.

### 4.2 Method

- Diff-driven: compare `reference/core/src/engine/{mod,transform,validation,syllable,shortcut,buffer}.rs` and `data/*` against `core/src/infrastructure/engine/*`. For each diff hunk: reproduce the reference behavior as a failing table-driven test in `core/tests/`, then port the fix.
- Port tests from the reference's own `#[cfg(test)]` suites (issue-numbered tests, e.g. `task5_multiline_replacement`) into goxviet integration tests — adapted to goxviet naming, never copying reference branding into test data beyond functional strings.
- Dictionary changes go exclusively through `./scripts/manage_dict.py` (add/remove/sync) — never hand-edit `.bin`.
- Conflict rule: where a ported reference behavior contradicts an existing US1–US5 behavior, **follow reference** (newer), keep a regression test for both paths, and note the decision in code comments + CHANGELOG.

### 4.3 Exit criteria Phase 1

- `cargo test` green; every checklist item is `DONE/PORT→done/N/A`;
- `cargo bench` shows no hot-path regression;
- ABI size assertion tests updated & passing;
- CHANGELOG `[Unreleased]` lists every ported item.

## 5. Phase 2 — SOLID refactor of the engine core

### 5.1 Target module structure

`Engine` stays a thin **facade** (public API of `infrastructure/engine/mod.rs` unchanged for FFI/DI). State is consolidated into one internal struct passed by `&mut` to free functions or small handlers — enabling unit testing without a god-object:

```
infrastructure/engine/
  mod.rs            # Engine facade: owns EngineState, forwards to handlers
  state/            # EngineState, buffer state, history (existing, expanded)
  key_handling/     # on_key / on_key_ext / handle_shift_backspace dispatch
  transform/        # pattern-based transformations (existing, expanded)
  validation/       # FSM + phonotactic-facing validation glue (adapters stay in infrastructure/adapters)
  restore/          # raw-rebuild, English auto-restore, chained restore (from state/)
  shortcuts/        # shortcut table incl. multi-line
  english/          # english-detection integration points (adapters stay external)
  config/           # config bits, getters/setters (EngineConfig surface)
```

- Each module ≤ ~600 lines; one reason to change; no `mod.rs` logic beyond facade.
- SOLID mapping per `mvc-solid-clean-code` skill: facade = single public responsibility; handlers = open/closed by registry over pattern tables where the existing code is table-driven already; dependency direction: engine modules depend on `domain/ports` + `shared/buffer`, never on `presentation/`.
- **Behavior-preserving:** golden test suite of telex/VNI key sequences → outputs, captured at end of Phase 1, must pass byte-identically after every refactor commit.
- `cargo fmt` + `cargo clippy` clean per commit; benchmarks gate every phase-2 PR.

### 5.2 Exit criteria Phase 2

- No public API or ABI change; Swift bridge untouched.
- Golden suite + unit + integration tests green; `mod.rs` < 300 lines; clippy clean.
- Docs updated: `.docs/features/core-engine/clean-architecture.md`, `.rules` (remove stale `unified_engine.rs` / `RustBridgeSafe` references, correct paths).

## 6. Phase 3 — macOS upgrade (Apple Silicon only)

### 6.1 Build pipeline (independent, may start alongside Phase 1)

- Replace `scripts/rust_build_lib_universal_for_macos.sh` with a **aarch64-only** build (`cargo build --release --target aarch64-apple-darwin`); drop `x86_64-apple-darwin` target and `lipo -create`. Output stays at `platforms/macos/goxviet/libgoxviet_core.a` (gitignored, untracked artifacts cleaned).
- `project.pbxproj`: set `ARCHS = arm64`, `ONLY_ACTIVE_ARCH = YES` for Debug, remove any stale arch overrides; deployment target stays `MACOSX_DEPLOYMENT_TARGET = 14.0`; `SWIFT_VERSION = 6.0`, hardened runtime unchanged.
- `scripts/build-release.sh` / `create-dmg.sh` / `release.sh`: single-arch artifact; DMG/zip named for arm64; Intel download removed from new releases (last universal version remains available; documented in CHANGELOG).
- Remove committed junk from the app folder: stale `dist/GoxViet-1.5.2-unsigned.dmg`, checked-in `libgoxviet_core.a`, `project.pbxproj.backup` (verify git status; if tracked, untrack in this phase).

### 6.2 Behavior ports (from the reference macOS release notes)

| Item | reference | GoxViet touch-point |
|---|---|---|
| Auto-disable when **Unicode Hex Input** is the selected input source | | New small `InputSourceWatcher` utility (CFKeyboardInputSourceCopyCurrent + notifications), consumed by `InputManager`/AppState |
| Stop `backgroundtaskmanagementd` 2 s polling spam → `didBecomeActiveNotification` | | Audit launch-at-login / updater polling in `AppDelegate.swift` + `Managers/Update/` (timer list found: AppDelegate L194, PerAppModeManagerEnhanced L410, UpdateManager L104) — replace polling that triggers BGTask queries |
| Browser injection delays → **medium** (Telegram Web compatibility) | | `TextInjectionHelper` delay profile for browser contexts |
| Foxit PDF Reader: char-by-char injection exception | | Per-app injection strategy registry (`.charByChar` case already exists) — add Foxit bundle-id mapping |

Each ported behavior gets a Swift unit test where feasible (strategy/policy object), else an entry in the manual test checklist (§8).

### 6.3 Swift MVC/SOLID refactor (UI preserved)

**Boundaries (View → Controller → Model, one-directional):**

- **Model layer** (`Core/`, `Managers/`): behind protocols, injected via DI at `AppDelegate` composition root.
  - `KeyboardEngine` protocol ← implemented by `RustEngineV2`; `RustBridgeV2` stays the sole raw-FFI file (rename to `FFI/RustBridge.swift` only if zero-risk for tests referencing `RustBridgeSafeTests`).
  - `SettingsProviding` protocol ← `SettingsManager`; `AppState` remains the central settings source of truth.
- **Controller layer:** decompose `InputManager.swift` (highest-risk file) into:
  - `EventTapController` — CGEventTap callback: filter, normalize key events only (thin),
  - `InputPipeline` — orchestrates: modifiers bypass → smart-mode check → engine.processKey → injection strategy decision,
  - `InjectionCoordinator` — wraps existing `TextInjectionHelper` (kept),
  - `InputModePolicy` — per-app smart-mode decision (uses `PerAppModeManagerEnhanced`, kept as collaborator, "Strategy", not rewritten).
  - EventTap stays on main run loop; MainActor for UI updates; engine calls synchronous.
- **View layer:** `UI/Settings/*`, `MenuBar/`, `Onboarding/` — **no visual redesign.** Only ViewModel/binding wiring changes if a controller API moved.
- **Minimal UI delta allowed only for feature reachability:** multi-line shortcut editing (Phase 1 cluster) — swap the single-line field in `ShortcutEditorSheet.swift` for a `TextEditor` with `⌥↩` hint and `↵` display in `TextExpansionSettingsView.swift`, styled with existing GoxViet components. This is the only user-visible change in v2.1.0.
- Version settings: `MARKETING_VERSION = 2.1.0`, `CURRENT_PROJECT_VERSION` bumped from 231.

### 6.4 Exit criteria Phase 3

- Release build produces arm64-only `.app` + DMG, notarizes successfully with the existing scripts;
- Manual checklist (§8) passes on M-series hardware;
- `goxvietTests` green; new pipeline/policy units covered by tests;
- Architecture review of changed Swift files against `mvc-solid-clean-code` checklist (boundaries, SRP, DI, no dead code, no out-of-scope refactors).

## 7. Phase 4 — Windows plan (documentation only)

Deliverables:

- `.docs/features/platform/windows/README.md` — architecture:
  - **Chosen: TSF (Text Services Framework)** COM DLL implementing `ITfTextInputProcessor` (+ `ITfFnComposition`/document-mgmt as needed), hosting the Rust core as a `cdylib` (`.dll`) built for `x86_64-pc-windows-msvc` + `aarch64-pc-windows-msvc`, reusing the existing **FFI v2** surface.
  - Rejected-but-documented alternative: `SetWindowsHookEx(WH_KEYBOARD_LL)` + SendInput injection (mirrors the macOS CGEventTap approach; noted as fallback for parity-risk scenarios, rejected for UWP/Store-app and security reasons).
  - Component map mirroring GoxViet's macOS structure: TSF text service (controller) → Rust engine FFI (model) → tray/settings app (view); per-app mode via foreground-process matching.
- `.docs/features/platform/windows/PLAN.md` — milestones (restored/adapted from old `roadmap_2026.json`):
  - Q1'27 **v2.2.0 Windows Foundation**: cargo Windows targets + CI matrix, TSF DLL scaffold, FFI bridge smoke test, VK→keycode map, raw-input pipeline;
  - Q2'27 **v2.3.0 Feature Parity**: settings UI (XAML/WPF or SwiftUI-via-Catalyst undecided — plan lists options), smart mode per-app, preedit/commit (TSF composition vs. direct commit), tray app;
  - Q3'27 **v2.4.0 Release**: perf (<16 ms end-to-end), x64+ARM64 packaging (MSI/WiX), signing, QA.
- Update `.rules`: Windows row "C# Windows app (planned)" → "Windows TSF text service + Rust FFI core (planned)" — resolves the C#-vs-Rust contradiction; roadmap file is referenced from `.docs`, `.planning/` stays deleted.

## 8. Testing strategy (all phases)

- **Rust:** table-driven integration tests in `core/tests/` (one file per scenario cluster: `port_shortcut_multiline_test.rs`, `port_restore_test.rs`, …); golden telex/VNI sequence corpus captured end of Phase 1 and re-verified after every Phase-2 commit; Criterion benches (`cargo bench`) gate hot-path perf; ABI size assertions kept.
- **macOS manual checklist** (runs on M-series Mac each phase): browsers (Safari/Chrome/Telegram Web), editors (VSCode/Zed/Neovim leader-key case), terminals, Foxit, Unicode Hex Input switching, per-app smart mode, shortcuts incl. multi-line, Ctrl-commit, free-diacritic toggle, onboarding/settings smoke.
- **Regression rule (`.rules`):** a failing repro test exists before any bug fix.

## 9. Risks & mitigations

| Risk | Mitigation |
|---|---|
| Ported behavior silently changes US1–US5 outcomes | conflict rule (§4.2) + golden corpus + dual regression tests |
| Phase-2 refactor destabilizes FFI/Swift ABI | facade signatures frozen; ABI assertion tests; no Swift edits in Phase 2 |
| `InputManager` split breaks event tap reliability | pipeline extracted behind tests first; keep CGEventTap minimal; staged merge behind feature flag not possible → revert plan per commit (each extraction is its own commit) |
| arm64-only breaks some user machines | Intel users keep last universal release; announced in CHANGELOG + release notes |
| reference snapshot lacks git history (no upstream diff baseline) | audited release-notes doc (restored) is the item-level source of truth; item classification `DONE/PORT/N/A` recorded in the checklist file |

## 10. Housekeeping included in this branch

- Restore → (port checklist); keep `.planning/` (roadmap, goTiengViet analysis) and `.specify/` deleted as decided.
- Update `.rules`: stale paths (`unified_engine.rs`, `FFI/RustBridgeSafe`, `engine/` notes), Windows row, macOS bridge description (`Core/RustBridgeV2.swift`).
- First upgrade commit aligns `core/Cargo.toml` → 3.0.0, `VERSION` → 3.0.0, CHANGELOG `[Unreleased]` scaffold, pbxproj → 2.1.0.

## 11. Sequencing & PR plan

```
feat(core): version alignment 3.0.0 + restore port reference docs   (chore)
Phase 1: feat(core): port clusters (≥1 PR per cluster)
Phase 2: refactor(core): engine decomposition (1 PR per module family)
Phase 3: build(macos) arm64-only ─┐ (can run parallel to Phase 1)
         feat(macos): behavior ports ─┤
         refactor(macos): MVC pipeline split (per-extraction commits)
Phase 3.1: fix(core): live double-tone correction (1 PR)
Phase 4: docs(windows): TSF plan + rules update (final PR)
```

All PRs target `develop`, rebase-before-merge, squash, delete branch per `.rules`.
