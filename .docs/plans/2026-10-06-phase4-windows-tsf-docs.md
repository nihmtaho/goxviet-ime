# Phase 4 — Windows TSF Documentation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Produce a committed, actionable Windows platform plan — a TSF + Rust-FFI architecture document and milestone roadmap — plus the contradiction/staleness cleanup the spec assigns to this phase. **No Windows code in this branch** (spec §7 non-goal).

**Architecture:** Deliverables live in `.docs/features/platform/windows/` (currently absent — authored from scratch): `README.md` (architecture: TSF COM text service hosting the Rust core as a `cdylib`, mirroring the macOS controller/model/view component map), `PLAN.md` (milestones Q1'27→Q3'27), and an FFI reference covering the full `ime_*_v2` surface a non-Swift host must honor. The chosen design is TSF (`ITfTextInputProcessor` + composition/document management); the rejected `SetWindowsHookEx(WH_KEYBOARD_LL)` + `SendInput` approach is documented as fallback with its UWP/security rationale.

**Tech Stack:** Markdown documentation; sources of truth are `core/src/presentation/ffi/{api.rs,types.rs,conversions.rs}` (21 `ime_*` exports + 2 updater exports) and the design spec §7.

**Spec:** `.docs/specs/2026-10-04-the-next-goxviet-engine-design.md` §7 (`:151-163` — deliverables, chosen/rejected architectures, milestones, `.rules` update), §3 constraints (`:36-43`), goal/non-goal (`:28,:33`), §11 PR plan (`:196`).

## Global Constraints

- **Documentation only** — no Windows source files, no CI workflow changes that build Windows (the CI *matrix proposal* is documented, not implemented), no FFI code changes in this phase (the `key_consumed` pre-init question is **documented**, executed in Phase 2).
- FFI v2 stays ABI-stable: docs describe the surface as-is (`ime_*_v2`, size-16 `FfiProcessResult_v2`, offsets 0/8/9/10); no v3 proposals that imply a break.
- Milestones quoted from spec §7 verbatim: Q1'27 v2.2.0 Foundation, Q2'27 v2.3.0 Feature Parity, Q3'27 v2.4.0 Release — with the spec's two `undecided` markers preserved as open questions (settings-UI toolkit; preedit/commit technique), never silently decided in a doc.
- Stale-text cleanup must not edit historical release notes or CHANGELOG history entries (disambiguate in place instead).
- Conventional Commits: `docs(windows): …` (spec §11: final PR `docs(windows): TSF plan + rules update`, scope `windows`/`docs`, targets `develop`, squash per `.rules`).
- Verification after every task: the doc's claims greppable back to sources (each task lists its check command).

## Review Focus

1. **Doc/code drift in the FFI reference** — a signature or field table that doesn't match `api.rs` would send a Windows implementer into a wall; expected: every exported name in the doc verified by `rg` against `api.rs`/`types.rs` in the task's verify step (Task 2).
2. **The 3-of-4 out-param contract stated wrong** — `ime_restore_to_raw_v2` writes 3 of 4 fields today, relying on caller pre-init; expected: the doc states the exact current rule *and* records the Phase-2 unconditional-write backlog, so a non-pre-initializing host is warned (Task 2, Task 7).
3. **`panic = "abort"` vs `catch_unwind` tension left undocumented** — release profile sets `panic = "abort"` while every boundary doc claims `catch_unwind` containment; expected: the doc flags it as a verification item for the implementers rather than asserting safety (Task 4).
4. **C#/TSF contradiction survives** — `platforms/windows/AGENT.override.md` still prescribes C#/.NET + `SetWindowsHookEx`; expected: cleanup matrix greps show zero stale C#-as-primary rows (Task 6).
5. **Milestones growing spec-invented detail** — PLAN.md items must trace to spec §7 or be labeled `[proposed]`; expected: each milestone bullet carries its provenance (Task 3).

---

### Task 1: Create `.docs/features/platform/windows/README.md` (architecture)

**Files:**
- Create: `.docs/features/platform/windows/README.md`

**Interfaces:**
- Consumes: spec §7 (`:155-158`); component-map precedent `.docs/features/platform/macos/overview.md`.
- Produces: the architecture doc every later task links to.

- [ ] **Step 1: Write the sections**, each grounded in its spec line:
  - **Overview** — TSF text service (controller) → Rust engine FFI (model) → tray/settings app (view) (spec `:158`).
  - **Chosen architecture** — COM DLL implementing `ITfTextInputProcessor` (+ composition/document-management interfaces as needed), hosting the Rust core as a `cdylib` built for `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`, reusing the existing FFI v2 surface (spec `:156`).
  - **Rejected alternative** — `SetWindowsHookEx(WH_KEYBOARD_LL)` + `SendInput` (mirrors the macOS CGEventTap approach), documented as fallback for parity-risk scenarios, rejected for UWP/Store-app and security reasons (spec `:157`).
  - **Per-app mode** — foreground-process matching (spec `:158`), mapped against macOS `PerAppModeManagerEnhanced` semantics (link `.docs/features/platform/macos/settings_features.md`).
  - **Key pipeline pointer** — see Task 5's section (link, don't duplicate).
- [ ] **Step 2: Verify** — every architectural claim has a spec §7 line number cited in the doc's footnotes; `rg 'SetWindowsHookEx|ITfTextInputProcessor|cdylib' .docs/features/platform/windows/README.md` returns the expected rows.
- [ ] **Step 3: Commit** `docs(windows): tsf architecture readme`

---

### Task 2: Create `.docs/features/platform/windows/FFI.md` (host contract) + fix `lib.md`

**Files:**
- Create: `.docs/features/platform/windows/FFI.md`
- Modify: `.docs/features/core-engine/lib.md` (missing 9 of 21 exports, missing `key_consumed` field, missing 6 config fields, missing 5 status codes, wrong `ime_get_version_v2` signature at `:136` — takes no engine param)

**Interfaces:**
- Consumes: `core/src/presentation/ffi/api.rs` (21 `ime_*_v2` exports `:32-901`), `types.rs` (`FfiStatusCode` 14 codes `:128-167`, `FfiProcessResult_v2` `:185-198`, `FfiConfig_v2` 12 fields `:212-239`, `FfiShortcutExt_v2` `:262-275`, `FfiVersionInfo` `:278-289`, ABI tests `:367-393`), `conversions.rs:185-206` (pre-init invariant), `updater/mod.rs:71,112` (2 non-`ime_` exports).
- Produces: a single host-contract doc; Windows Task-4's build doc links here.

- [ ] **Step 1: Write the tables** — full export inventory (name, file:line, purpose); struct layouts with size/offset rows (result = 16 bytes: text@0, backspace_count@8, consumed@9, key_consumed@10); all 14 status codes; all 12 config fields; out-param write matrix (`process_key`/`_ext`/`key_with_char` = 4/4 fields; `restore_to_raw` = 3/4 **caller must pre-init `key_consumed`** — with the note that Phase 2 makes this unconditional); ownership rules (caller frees result strings via `ime_free_string_v2`; caller-owned inputs never freed by Rust); threading (`Arc<Mutex<...>>` interior serialization — callers may call from any thread, calls serialize); panic containment (`catch_unwind` → `ErrorPanic = -99`); key mapping (`data/keys::from_ascii` — ASCII in, engine keycode out, `ErrorInvalidKey` otherwise).
- [ ] **Step 2: Fix `lib.md`** — correct the `ime_get_version_v2` signature (no engine param), add the missing `key_consumed` row, add the omitted exports (or link to `FFI.md` as canonical to avoid dual-maintenance — prefer the link).
- [ ] **Step 3: Verify** — script the cross-check: `rg -o 'ime_[a-z_0-9]+_v2' .docs/features/platform/windows/FFI.md | sort -u` vs `rg -o 'ime_[a-z_0-9]+_v2' core/src/presentation/ffi/api.rs | sort -u` → Expected: identical sets; ABI numbers match `types.rs` tests.
- [ ] **Step 4: Commit** `docs(windows): ffi v2 host contract reference`

---

### Task 3: Create `.docs/features/platform/windows/PLAN.md` (milestones)

**Files:**
- Create: `.docs/features/platform/windows/PLAN.md`

**Interfaces:**
- Consumes: spec `:159-162` (milestones); the stated source `roadmap_2026.json` no longer exists — note the provenance gap explicitly in the doc header.
- Produces: milestone roadmap with per-bullet provenance.

- [ ] **Step 1: Write the three milestones verbatim-grounded:**
  - **Q1'27 v2.2.0 Windows Foundation** — cargo Windows targets + CI matrix, TSF DLL scaffold, FFI bridge smoke test, VK→keycode map, raw-input pipeline (spec `:160`).
  - **Q2'27 v2.3.0 Feature Parity** — settings UI, smart mode per-app, preedit/commit, tray app (spec `:161`); record the two `undecided` markers: settings-UI toolkit (XAML/WPF vs SwiftUI-via-Catalyst) and preedit/commit technique (TSF composition vs direct commit).
  - **Q3'27 v2.4.0 Release** — perf (<16 ms end-to-end per `.rules` goals), x64+ARM64 packaging (MSI/WiX), signing, QA (spec `:162`).
- [ ] **Step 2: Add an Open Questions section** — the two undecided markers + anything Task 4/5 flags (e.g. updater `version_compare`/`version_has_update` exposure decision — cite `updater/mod.rs:71,112`).
- [ ] **Step 3: Verify** — every non-`[proposed]` bullet cites a spec §7 line; `rg 'undecided' .docs/features/platform/windows/PLAN.md` finds both markers.
- [ ] **Step 4: Commit** `docs(windows): milestone plan with open questions`

---

### Task 4: Build & CI prerequisites section

**Files:**
- Modify: `.docs/features/platform/windows/PLAN.md` (or `README.md` — whichever links better; keep one build section)

**Interfaces:**
- Consumes: `core/Cargo.toml:11` (`crate-type = ["staticlib", "rlib"]` — no `cdylib` today), `core/Cargo.toml:29-34` (`panic = "abort"` release profile), `.github/workflows/release.yml` (Apple-only matrix today), `.gitignore:76-90` (Windows ignore rules already provisioned under `platforms/windows/`).

- [ ] **Step 1: Document the prerequisites** — add `cdylib` to `crate-type` (a *documented* required change for the implementation phase, not made now); Windows target toolchain (`x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`); proposed CI matrix rows mirroring `release.yml` structure (proposal only — no workflow edit in this phase).
- [ ] **Step 2: Flag the panic-profile tension** — `panic = "abort"` in release vs `catch_unwind` containment claims: mark as **[verify before v2.2.0]** with file:line cites, do not assert either way.
- [ ] **Step 3: Verify** `rg 'cdylib|panic|ci matrix' .docs/features/platform/windows/` returns the section; no `.github/workflows` file modified (`git diff --stat .github/` empty).
- [ ] **Step 4: Commit** `docs(windows): build and ci prerequisites`

---

### Task 5: Windows key pipeline section

**Files:**
- Modify: `.docs/features/platform/windows/README.md`

**Interfaces:**
- Consumes: spec `:160` ("VK→keycode map, raw-input pipeline"), `core/src/data/keys.rs:152-166` (ASCII → engine keycode, macOS-virtual-keycode legacy), `api.rs:161-166` (`ErrorInvalidKey` path).

- [ ] **Step 1: Document the pipeline** — Windows VK (+ modifiers) → normalized char/codepoint → `ime_process_key_ext_v2` / `ime_key_with_char_v2` (`char_code` override for non-ASCII) → engine; spell out which VK set maps today via ASCII and where the `char_code` path is required (non-ASCII, IME-relevant keys); state `ErrorInvalidKey` as the unmapped-input contract.
- [ ] **Step 2: Verify** — each named function greps back to `api.rs`; no promise of behavior the engine doesn't have (cite file:line for every claim).
- [ ] **Step 3: Commit** `docs(windows): key pipeline from vk to engine`

---

### Task 6: Contradiction & staleness cleanup matrix

**Files:**
- Modify: `platforms/windows/AGENT.override.md` (C#/.NET + `SetWindowsHookEx` framing → TSF + Rust cdylib, keeping the UTF-16/P-Invoke-encoding rules that remain true for the C interop boundary), `.github/copilot-instructions.md:60` (stale `C# Windows app (planned)` row), `STRUCTURE.md:24,108-109` (windows placeholder rows) + its stale `.planning/` section (`:17,60-66`), `README.md:27` (`TSF Provider, Visual Studio 2022` row — keep TSF, drop the implied-current VS-only toolchain if inaccurate), `core/ARCHITECTURE.md:495-538,590-593` (non-existent FFI example signature + "backward compatibility with legacy FFI" claim), `platforms/macos/goxviet/goxviet/Core/FFI_MEMORY_MANAGEMENT.md` (v1-era `ime_free`/`ImeResult`/single-threaded claims — banner it as superseded by `lib.md`, or update inline), `CHANGELOG.md` (old "Phase 4" label `:1117` — disambiguate with a pointer, do not rewrite history)

**Interfaces:**
- Consumes: Task 1/2 docs (the corrected truth they link to).
- Produces: one authority row per topic; every stale row links forward.

- [ ] **Step 1: Work the matrix top to bottom** — for each file, quote the stale line (file:line), write the replacement, link to the new windows README/FFI doc or `lib.md`.
- [ ] **Step 2: Verify** — `rg -n 'C# Windows app|ime_init\(|ime_key\(|ImeResult\*|RustBridgeSafe' . STRUCTURE.md README.md core/ARCHITECTURE.md platforms/windows platforms/macos/goxviet/goxviet/Core/FFI_MEMORY_MANAGEMENT.md` → Expected: only deliberate "legacy/rejected/superseded" mentions remain (list them); `.rules`/`AGENTS.md` Windows row already carries the new text (verify only).
- [ ] **Step 3: Tick the Phase-1 carryover** — `.docs/plans/2026-10-04-phase1-engine-port.md:99` Step 3 remains unchecked for the `.rules` module-table portion; if Task 14 of Phase 2 already fixed those rows, tick this box in the same commit with a note; otherwise leave a pointer to Phase 2 Task 14 (do not half-tick).
- [ ] **Step 4: Commit** `docs(windows): resolve c#-era contradictions and stale ffi docs`

---

### Task 7: Decision log + final consistency review

**Files:**
- Modify: `.docs/features/platform/windows/README.md` (Decision log section) — entries: (1) TSF chosen / hook rejected (spec `:156-157`); (2) FFI `key_consumed` pre-init contract: current rule documented, unconditional write scheduled Phase 2 Task 3 (cite phase-2 plan); (3) per-app mode = foreground-process matching; (4) open: settings-UI toolkit, preedit/commit, updater-export exposure.

- [ ] **Step 1: Write the decision log** with one line each, every entry citing its authority (spec line, phase-2 plan task, or code file:line).
- [ ] **Step 2: Consistency sweep** — read all three new docs start to finish against the spec §7 checklist: architecture ✓ rejected-alt ✓ component map ✓ milestones ✓ undecided markers ✓ `.rules` update ✓; verify no banned provenance tokens slipped in by running the Phase-1 scrub verification sweep (token families + command list recorded in the Phase-1 operation record, `.superpowers/sdd/2026-10-04-phase1-engine-port/progress.md`) scoped to `.docs/features/platform/windows/` → Expected: 0 hits; also `git grep -nE 'PR #[0-9]+|[A-Za-z] #[0-9]+' .docs/features/platform/windows/` reviewed for GV-only refs.
- [ ] **Step 3: Commit** `docs(windows): decision log and consistency pass`

---

### Task 8: Final PR

- [ ] **Step 1: Full gate** — `git status` clean except intended files; links between README/PLAN/FFI.md resolve (`rg '\]\(' .docs/features/platform/windows/*.md` checked manually); no code files changed in the phase (`git diff --stat 930b9e6..HEAD -- core/ platforms/ scripts/ .github/workflows/` shows only docs-era files from earlier phases — this phase's diff is docs-only).
- [ ] **Step 2: CHANGELOG** `[Unreleased] → Docs`: Windows TSF plan committed.
- [ ] **Step 3: Commit + PR** — `docs(windows): tsf plan + rules update` → branch `feature/windows-tsf-docs` from `develop` → PR → squash per `.rules` (spec §11).
