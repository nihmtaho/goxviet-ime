# Phase 2 — GoxViet Core Refactor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Decompose the 8,559-line `infrastructure/engine/mod.rs` facade into the spec §5.1 target module structure (each file ≤ ~600 lines, `mod.rs` < 300), close every Phase-1 deferred/backlog item, and restore the Criterion benchmark gate — behavior-preserving under the golden corpus, with zero public API/ABI change.

**Architecture:** `Engine` stays a thin facade (public API of `core/src/infrastructure/engine/mod.rs` unchanged for FFI/DI); state consolidates into one `&mut`-passed struct; handlers become small free functions/impl blocks in `state/`, `key_handling/`, `transform/`, `validation/`, `restore/`, `shortcuts/`, `english/`, `config/`. Dependency direction: engine modules depend on `domain/ports` + `shared/buffer`, never on `presentation/`. Extraction order goes leaf-first (config → dispatch → transform families → restore/english → facade slim-down), one module family per PR (spec §11).

**Tech Stack:** Rust 2021, `cargo test` + golden corpus (`core/tests/golden_corpus_test.rs` + `core/tests/data/golden_phase1.json`), Criterion (`core/benches/`), clippy `-D warnings`.

**Spec:** `.docs/specs/2026-10-04-the-next-goxviet-engine-design.md` §5 (Phase 2 — SOLID refactor), §4.3 (bench gate), §8 (testing), §9 (risks). Backlog authority: `.docs/plans/2026-10-04-phase1-engine-port.md` lines 37–49 (Deferred + Phase-2 Backlog + Benchmark Gate Amendment) and line 35 (baseline gate).

## Global Constraints

- **No public API or ABI change**; Swift bridge untouched (no Swift edits in Phase 2 — spec §9); no new `FfiConfig_v2` fields; `FfiProcessResult_v2` layout frozen (size 16, offsets 0/8/9/10 asserted in `types.rs:367-393`).
- **Behavior-preserving:** golden corpus must pass **byte-identically after every refactor commit** (spec §5.1); `GOLDEN_UPDATE=1` regeneration is forbidden inside extraction tasks.
- Hot path (`process_key`/`on_key`): no new unconditional heap allocations; FSM/O(1) lookups stay.
- `cargo fmt` + `cargo clippy -- -D warnings` clean per commit; **benchmarks gate every Phase-2 PR** (spec §5.1).
- Baseline gate (Phase-1 amendment, plan line 35): no NEW failures vs `baseline-failures.txt` (74) via `cargo test --no-fail-fast 2>&1 | grep FAILED | sort` diff; `cargo test --lib` must stay 0.
- Exit thresholds: `mod.rs` < 300 lines; every engine file ≤ ~600 lines; clippy clean (spec §5.2).
- No new Cargo crates; core stays `3.0.0`.
- Behavior fixes get a failing regression test **before** the fix (`.rules`); table-driven preferred.
- Conventional Commits: `refactor(core): …`, `fix(core): …`, `test(core): …`, `chore(core): …`, `docs(core): …`.
- Deviations → `CHANGELOG.md [Unreleased] → Deviations`.

## Review Focus

1. **Silent behavior drift during extraction** — moving code between modules can change method resolution, `&mut` borrow splits, or dead-code reachability without a compile error; expected: golden corpus byte-identical + all 15 `port_*` batteries green after *each* extraction commit (Tasks 4–8).
2. **`key_consumed` FFI regression** — making the 4th out-param write unconditional must not disturb the Swift pre-init caller or ABI; expected: `port_ffi_result_test` + size/offset tests pass, `ime_restore_to_raw_v2` writes `key_consumed=false` even into a caller-initialized `true` (Task 3).
3. **u8/byte-count fixes flipping backspace counts** — `text.len() as u8` counts UTF-8 bytes, not visible chars; expected: new regression test with multi-byte `đ/ơ/ư` input fails before the fix, passes after (Task 9).
4. **Benchmark noise misread as regression** — Phase 1 measured ±55% swing as noise; expected: min-of-5-runs comparison against the Phase-1 recorded baseline (567.78/475.59 ns/key) before declaring any gate failure (Task 1, Task 10).
5. **Special-char prefix remainder changing existing shortcut semantics** — the partial port at `:460` must gain the missing prefix behavior without altering the shortcut-cluster behavior Task 6 already landed; expected: shortcut batteries + golden stay green, new prefix vectors pin the addition (Task 12).

---

### Task 1: Restore the Criterion benchmark gate

**Files:**
- Modify: `core/benches/clean_arch_bench.rs`, `clean_arch_ffi_bench.rs`, `memory_bench.rs`, `backspace_bench.rs`, `encoding_bench.rs`, `shortcut_bench.rs`, `english_detection_bench.rs`, `sprint_d_bench.rs`

**Interfaces:**
- Consumes: `KeyEvent` constructors (`core/src/domain/entities/key_event.rs:37 new, :49 with_caps, :76 simple, :88 with_shift, :100 with_ctrl` — there is **no** `KeyEvent::text`); `ime_*_v2` exports (`core/src/presentation/ffi/api.rs`); `presentation::di::Container` (as `sprint_d_bench.rs` already uses).
- Produces: a compiling `cargo bench --no-run` — the perf gate every later task relies on.

- [ ] **Step 1: Inventory stale symbols.** Run `cargo bench --no-run 2>&1 | grep -E '^error' | sort -u` and confirm the known classes: `KeyEvent::text` (`clean_arch_bench.rs:18,26,78`), v1 `ime_init`/`ime_key`/`ime_free` (36 hits in `memory_bench.rs`), `ime_free_string` (`clean_arch_ffi_bench.rs:15,44,55,94`), legacy `goxviet_core::engine::*` imports (`shortcut_bench.rs:8`, `backspace_bench.rs:9-10`, `encoding_bench.rs:11`).
- [ ] **Step 2: Rewrite each bench to the current API** — `KeyEvent::text(...)` → the equivalent current constructor; v1 `ime_*` calls → their `ime_*_v2` counterparts with out-params (or delete the memory bench's dead sections if no v2 equivalent exists — note the deletion in the commit body); legacy paths → `infrastructure::*` / `features::*` paths. Keep each bench's measured workload identical (same iteration counts, same inputs) so numbers stay comparable.
- [ ] **Step 3: Verify compile.** Run: `cd core && cargo bench --no-run` → Expected: success, 0 errors.
- [ ] **Step 4: Record the reference numbers.** Run: `cargo bench 2>/dev/null | grep -E 'process_key|time:' | head -20` → save output to the task report; compare `process_key` against Phase-1 peeks (567.78 ns/key `tieesng `, 475.59 ns/key `dduowc `, min-of-5) — no regression beyond noise.
- [ ] **Step 5: Commit** `chore(core): rebuild criterion bench targets for v3 api`

---

### Task 2: Pin the golden corpus root profile set

**Files:**
- Test: `core/tests/golden_corpus_test.rs` (assert mode at `:595+`, per-profile key-set check at `:632-640`)

**Interfaces:**
- Consumes: existing assert-mode harness (`golden_corpus_phase1_matches_snapshot` `:549`).
- Produces: root profile-set equality assertion — later tasks rely on it failing when a stale top-level profile object appears.

- [ ] **Step 1: Write the failing test** — inside assert mode add: `let root = ...; assert_eq!(root.keys().collect::<BTreeSet<_>>(), ["default","history_enabled","shortcut343"].into_iter().collect::<BTreeSet<_>>(), "root profile set must match exactly");`
- [ ] **Step 2: Run** `cd core && cargo test --test golden_corpus_test` → Expected: PASS (the JSON is currently correct — this is a pin, not a fix). If it fails, the corpus is stale: investigate before proceeding; do **not** `GOLDEN_UPDATE` blindly.
- [ ] **Step 3: Verify determinism.** Run `GOLDEN_UPDATE=1 cargo test --test golden_corpus_test && git diff --stat core/tests/data/golden_phase1.json` → Expected: empty diff (byte-identical regen).
- [ ] **Step 4: Commit** `test(core): pin golden corpus root profile set`

---

### Task 3: FFI `key_consumed` — unconditional write

**Files:**
- Test: `core/tests/port_ffi_result_test.rs`
- Modify: `core/src/presentation/ffi/api.rs:757-764` (`ime_restore_to_raw_v2`), `core/src/presentation/ffi/conversions.rs:185-206`, invariant comments in both

**Interfaces:**
- Consumes: `FfiProcessResult_v2` (size 16; offsets text@0, backspace_count@8, consumed@9, key_consumed@10).
- Produces: every FFI result-returning path writes all 4 out-fields; ABI tests still green.

- [ ] **Step 1: Write the failing test** — pre-initialize `out` with `key_consumed = true` (a `0xAA`-filled pattern for the other fields is acceptable only if the struct is fully overwritten afterwards), call `ime_restore_to_raw_v2`, assert `key_consumed == false` and the other three fields written as documented.
- [ ] **Step 2: Run** `cargo test --test port_ffi_result_test` → Expected: FAIL (restore leaves `key_consumed` at the caller's value).
- [ ] **Step 3: Implement** — write `key_consumed: false` unconditionally in `ime_restore_to_raw_v2` (the restore path never consumes the key); update `to_ffi_process_result_v2` so the hardcoded `false` becomes an explicit, documented default rather than a latent trap; refresh the two invariant comments to state the write is now unconditional.
- [ ] **Step 4: Run** `cargo test --test port_ffi_result_test && cargo test --lib types` → Expected: PASS including `test_ffi_process_result_v2_size_stable` / `_offsets_stable`.
- [ ] **Step 5: Commit** `fix(ffi): write key_consumed unconditionally in restore-to-raw`

---

### Task 4: Extract `config/` + `state/` from the facade

**Files:**
- Create: `core/src/infrastructure/engine/config/mod.rs`
- Modify: `core/src/infrastructure/engine/mod.rs` (config surface `:400-478`; buffer/raw helpers `clear` `:4393`, `clear_all` `:4430`, `restore_word` `:4446`, string/validity helpers `:4471-4734`), `core/src/infrastructure/engine/state/mod.rs`

**Interfaces:**
- Produces: `engine::config` (getters/setters over `EngineConfig`), expanded `engine::state` (raw-buffer + validity helpers as `impl` on the state struct). Public `Engine` methods keep their signatures by delegating.

- [ ] **Step 1: Baseline lock.** Run golden + lib + baseline diff (save outputs to the task report).
- [ ] **Step 2: Move** the config getters/setters and the buffer/validity helpers into the new modules, leaving one-line delegating wrappers on `Engine` where external callers (`presentation/ffi/api.rs`, `di/container.rs`, tests) touch them. Compiler-guided: `cargo check` until 0 errors — **no signature changes**.
- [ ] **Step 3: Verify** golden byte-identical + `cargo test --lib` 0 failures + baseline diff unchanged + fmt/clippy clean.
- [ ] **Step 4: Commit** `refactor(core): extract config and state helpers from engine facade`

---

### Task 5: Extract `key_handling/` (dispatch family)

**Files:**
- Create: `core/src/infrastructure/engine/key_handling/mod.rs` (+ `dispatch.rs` as needed)
- Modify: `core/src/infrastructure/engine/mod.rs` (`commit_and_break_sequence` `:497`, `handle_shift_backspace` `:544`, `on_key` `:596`, `on_key_ext` `:609-1234`, `on_key_with_char` `:1235`, `process` `:1283-2110`)

**Interfaces:**
- Consumes: `engine::state`, `engine::config` (Task 4), transform/shortcut/restore entry points (moved in later tasks — call them through the facade until then).
- Produces: `key_handling` entry points invoked by `Engine::{on_key, on_key_ext, on_key_with_char}`; `process` split into phase helpers (`pre_transform`, `modifier_routing`, `post_transform`) so no file exceeds ~600 lines.

- [ ] **Step 1: Baseline lock** (golden + lib + baseline diff saved).
- [ ] **Step 2: Move the dispatch family** into `key_handling/`, splitting `process` (828 lines) into phase functions **without reordering any branch** — pure moves, same conditions, same order.
- [ ] **Step 3: Verify** golden byte-identical + lib 0 + baseline unchanged + fmt/clippy + `port_*` batteries green (this is the hottest path — run all 15).
- [ ] **Step 4: Commit** `refactor(core): extract key handling dispatch from engine facade`

---

### Task 6: Extract `transform/` (stroke, tone, mark, revert families)

**Files:**
- Create: `core/src/infrastructure/engine/transform/{mod,stroke,tone,mark,revert,letter}.rs`
- Modify: `core/src/infrastructure/engine/mod.rs` (`try_stroke` `:2364`, `can_apply_diacritical` `:2523`, `try_tone` `:2681`, `try_mark` `:3162`, compound/reposition `:3387-3516`, reverts `:3517-3762`, `try_remove` `:3763`, `handle_normal_letter` `:3783-4076`, `try_w_as_vowel` `:2196`)

**Interfaces:**
- Produces: `transform::{stroke, tone, mark, revert, letter}` operating on the shared state struct; existing `engine/transform/mod.rs` compat shim (currently re-exports `adapters/transformation`) is **merged** into the new directory — keep its public re-exports so `crate::infrastructure::engine::transform::*` paths don't break (bench imports from Task 1, `lib.rs` re-exports).

- [ ] **Step 1: Baseline lock.**
- [ ] **Step 2: Move** the pattern handlers family-wise (`stroke` first, then `tone`, `mark`, `revert`, `letter`), keeping the compat re-exports intact. Compiler-guided; no logic edits.
- [ ] **Step 3: Verify** golden byte-identical + lib 0 + baseline unchanged + fmt/clippy + circumflex/shortcut batteries (`port_circumflex_revert` 15/15, `port_circumflex_3vowel` 8/8, `port_skip_w` 8/8, `port_capitalize_neutral` 7/7).
- [ ] **Step 4: Commit** `refactor(core): extract transform handlers from engine facade`

---

### Task 7: Extract `shortcuts/` + `english/` detection glue

**Files:**
- Create: `core/src/infrastructure/engine/shortcuts/mod.rs`, `core/src/infrastructure/engine/english/mod.rs`
- Modify: `core/src/infrastructure/engine/mod.rs` (`try_word_boundary_shortcut_with_char` `:2111`, `try_break_char_shortcut` `:2156`; English detection `has_vietnamese_transforms` `:4700`, `has_english_word_pattern` `:4814`, `is_raw_input_valid_english` `:4882`, `is_english_by_phonotactic` `:4914`, public analysis fns `:6530-6621`), existing `engine/english/mod.rs` shim (5 lines, phonotactic re-export — absorbed)

**Interfaces:**
- Consumes: `domain/ports` validation + `data::is_english_word` (adapters stay in `infrastructure/adapters/` — glue only, spec §5.1).
- Produces: `shortcuts::{word_boundary, break_char}` and `english::{detect, qualify}` helpers.

- [ ] **Step 1: Baseline lock.**
- [ ] **Step 2: Move** shortcut-trigger dispatch and English-detection glue; keep `features/shortcut.rs` (`ShortcutTable`) untouched (it lives outside the facade).
- [ ] **Step 3: Verify** golden + lib + baseline + fmt/clippy + batteries: `port_break_and_chain` 16/16, `port_shortcut_*` (multiline/case/boundary/retype), `port_revert_keep_english` 30/30, `port_dict_data` 6/6.
- [ ] **Step 4: Commit** `refactor(core): extract shortcut and english glue from engine facade`

---

### Task 8: Extract `restore/` + `validation/`, slim the facade below 300 lines

**Files:**
- Create: `core/src/infrastructure/engine/restore/{mod,rebuild,english,boundary}.rs`, `core/src/infrastructure/engine/validation/mod.rs`
- Modify: `core/src/infrastructure/engine/mod.rs` (rebuild `:4222-4282`, restore ladder `instant_restore_to_raw_with_char` `:5037`, `instant_restore_english` `:5353`, `try_auto_restore_on_break` `:5366`, `auto_restore_english_with_space` `:5379`, `restore_english_exact` `:5454`, `check_and_restore_english_at_boundary` `:5548`, `restore_to_raw` `:6203`, `check_and_restore_english` `:6247`; inline `#[cfg(test)]` block `:6649-8559` — 65 unit tests split into the owning modules' `#[cfg(test)]` sections)

**Interfaces:**
- Consumes: everything from Tasks 4–7.
- Produces: the final facade — `mod.rs` holds the `Engine` struct, `Default`, public method signatures, and delegating one-liners only (**< 300 lines**).

- [ ] **Step 1: Baseline lock.**
- [ ] **Step 2: Move** restore/rebuild + validation glue; relocate the 65 inline unit tests beside the functions they test (same test bodies — renames allowed only where module paths force them; record every rename in the commit body).
- [ ] **Step 3: Verify** golden byte-identical + lib 0 (unit tests all still run) + baseline unchanged + fmt/clippy + full `port_*` suite.
- [ ] **Step 4: Measure exit threshold.** Run `wc -l core/src/infrastructure/engine/mod.rs core/src/infrastructure/engine/**/*.rs` → Expected: `mod.rs` < 300, every file ≤ ~600 (list any exceptions with justification in the task report).
- [ ] **Step 5: Commit** `refactor(core): extract restore and validation, slim engine facade`

---

### Task 9: Fix the deferred u8/byte-count correctness items (test-first)

**Files:**
- Test: `core/tests/port_send_cap_test.rs` (extend) or a new `core/tests/byte_count_backspace_test.rs`
- Modify: `core/src/infrastructure/adapters/transformation/vietnamese_mark_adapter.rs:129` and `:170` (`text.len() as u8` — byte length of multi-byte `CharSequence`), `core/src/infrastructure/engine/mod.rs:2148` + `core/src/presentation/ffi/conversions.rs:204` (`backspace_count as u8` pre-cast), `core/src/shared/types/types.rs:122`, `core/src/shared/buffer/rebuild.rs:236,268`, `core/src/infrastructure/engine/state/restore.rs:178,234,288` (redundant-clamp survey from Task 2 of Phase 1)

**Interfaces:**
- Produces: backspace counts always derived from *char* counts clamped to `u8::MAX`, never raw UTF-8 bytes.

- [ ] **Step 1: Write the failing regression test** — table-driven: multi-byte mark text (e.g. `ă`/`đ` strings) transformed via the mark adapter; assert `backspace_count ==` visible-char count (and a 255/256/257-char boundary case for the pre-cast).
- [ ] **Step 2: Run** the new test → Expected: FAIL on the byte-length cases.
- [ ] **Step 3: Implement** — `chars().count().min(u8::MAX as usize)` at the two `vietnamese_mark_adapter` sites; explicit clamped conversion at the two `backspace_count` sites. Leave in-place call-site clamps in place (Task 10 removes them).
- [ ] **Step 4: Verify** new test PASS + golden + lib 0 + baseline unchanged.
- [ ] **Step 5: Commit** `fix(core): derive backspace counts from char counts with u8 clamp`

---

### Task 10: Deferred allocation reductions (bench-gated)

**Files:**
- Modify: `core/src/infrastructure/engine/mod.rs` — `to_lowercase()` lookups (`:4484`, `:5407`, `:5712` → case-insensitive compare helper instead of allocating), boundary-path `Vec` (`ends_with_double_modifier` `:4737-4743` → slice indexing), keep_english unconditional block (`:5552/:5560/:5681/:5716` → guard by a cheap precondition, keeping *identical* outcomes); redundant send/delete clamps (survey list in Task 9) removed after Task 9's constructors clamp centrally.

**Interfaces:**
- Consumes: Task 1 bench gate, Task 9 clamps.
- Produces: measurable reduction in per-key allocations with identical outputs.

- [ ] **Step 1: Baseline bench** — `cargo bench --bench <relevant>` min-of-5 (or release-mode timing peek if a targeted bench doesn't exist) recorded in the task report.
- [ ] **Step 2: Implement each reduction separately** (one commit per item), keeping golden byte-identical after each.
- [ ] **Step 3: Verify per commit** — golden + lib 0 + baseline unchanged; final bench vs Step 1: no regression (improvement expected, not required).
- [ ] **Step 4: keep_english decision** — if the guard cannot prove outcome-identity from code review + golden + `port_revert_keep_english` 30/30, **keep it unconditional** and record why in the CHANGELOG Deviations.
- [ ] **Step 5: Commit** (per item) `perf(core): <item>`

---

### Task 11: Code-hygiene — `ShortcutTable::add()` readability

**Files:**
- Modify: `core/src/features/shortcut.rs:240` (`add()` dedup condition conflates table-full vs replace)

- [ ] **Step 1: Write the failing test** distinguishing "table full, not added" from "replaced existing" return semantics (assert current behavior in both branches first — this is a readability refactor, not a behavior change).
- [ ] **Step 2: Run → FAIL** only if the current code can't distinguish (it can — the test pins both paths), then **Refactor**: split the conjoined condition into named branches; behavior identical.
- [ ] **Step 3: Verify** test PASS + `port_shortcut_*` batteries + golden.
- [ ] **Step 4: Commit** `refactor(core): clarify shortcut table add dedup branches`

---

### Task 12: Port the special-char prefix remainder

**Files:**
- Test: `core/tests/port_shortcut_boundary_test.rs` (or `port_shortcut_case_test.rs` — whichever covers prefix gating)
- Modify: the shortcut line marked `partial` at `mod.rs:460` (parenthesis/Shift-CapsLock prefix behavior); authority: `.superpowers/sdd/2026-10-04-phase1-engine-port/task-6-report.md`

**Interfaces:**
- Consumes: Task 6's word-boundary/break-char shortcut work (Phase 1) — the cluster portion already landed; this adds the remaining prefix gating.
- Produces: full prefix behavior + vectors; the `partial` marker at `:460` becomes `port`/removal.

- [ ] **Step 1: Derive the missing vectors from the Task 6 report authority**; write them as failing tests (parenthesis-prefixed, Shift-CapsLock-prefixed sequences).
- [ ] **Step 2: Run → Expected: FAIL** on the missing cases, PASS on the already-ported cluster cases.
- [ ] **Step 3: Implement** the prefix gating remainder only.
- [ ] **Step 4: Verify** new tests PASS + shortcut batteries + golden + baseline unchanged (expect no baseline movement).
- [ ] **Step 5: Commit** `feat(core): complete special-char prefix gating`

---

### Task 13: Decide the `common_*chars` generated-file fate

**Files:**
- Modify (one of): `.gitignore` + `scripts/manage_dict.py` docs, **or** delete `common_2..8chars.txt`/`.bin` from `core/src/infrastructure/external/data/`; never touch `.release-notes/release_note_2.0.13.md`.

- [ ] **Step 1: Verify the claim** — confirm the files are unreferenced by the v3 runtime (`rg 'common_[2-8]chars' core/src` → only tooling/docs hits) and that the release note records them as deleted (`.release-notes/release_note_2.0.13.md:64-67`).
- [ ] **Step 2: Choose** — (a) remove from the tracked tree (if `manage_dict.py sync/reverse_sync` can be made to not regenerate them), or (b) keep + document as explicit `manage_dict.py` tooling artifacts (README/GUIDE + script docstring) reconciling the release-note contradiction in the documentation text (not by editing the note).
- [ ] **Step 3: Verify** `rg` shows the chosen state consistently; `cargo test --test port_dict_data_test` 6/6.
- [ ] **Step 4: Commit** `chore(core): resolve common_*chars generated file status`

---

### Task 14: Documentation truth-up (spec §5.2)

**Files:**
- Modify: `.docs/features/core-engine/clean-architecture.md` (stale rows: `entities/engine_buffer.rs`, `value_objects/engine_types.rs`, `adapters/validation/english/dictionary.rs`, `unified_engine.rs`), `.rules` (stale `unified_engine.rs` / `RustBridgeSafe` rows + module table reality, incl. "Phase 2 will split it" → actual new module map), `STRUCTURE.md` `core/` section (still lists nonexistent `src/engine/`, `src/engine_v2/`) and `windows/` placeholder rows, `.docs/features/core-engine/engine/overview.md` banner (point at the new structure), `.docs/features/platform/macos/rust_integration.md` stale arch note (delegated to Phase 3 if preferred — verify it isn't fixed there first).

**Interfaces:**
- Consumes: final module map from Tasks 4–8.
- Produces: docs matching the tree (spec §5.2 exit criterion).

- [ ] **Step 1: After each doc**, run the reality check that disproves the stale claim (e.g. `ls core/src/domain/entities/` vs the row) — the fix must cite what exists now.
- [ ] **Step 2: Verify** `rg 'unified_engine|RustBridgeSafe|src/engine_v2' .docs .rules STRUCTURE.md` → Expected: 0 hits (except historical CHANGELOG context, which stays).
- [ ] **Step 3: Commit** `docs(core): truth-up architecture docs for the split engine`

---

### Task 15: Phase-2 exit gate

- [ ] **Step 1: Full gate run** — `cargo fmt && cargo clippy -- -D warnings && cargo test --no-fail-fast 2>&1 | grep FAILED | sort | diff <(sort .superpowers/sdd/2026-10-04-phase1-engine-port/baseline-failures.txt) -` → Expected: no new names (shrinkage allowed); `cargo test --lib` 0; golden byte-identical.
- [ ] **Step 2: Spec §5.2 checklist** — no public API/ABI change (`cargo doc` public items diff or ABI tests), `mod.rs` < 300 lines, all engine files ≤ ~600 (or justified), Swift bridge untouched (`git diff --stat platforms/` empty), docs updated (Task 14).
- [ ] **Step 3: Bench gate** — `cargo bench` compiles and `process_key` ≤ Phase-1 baseline + noise (min-of-5).
- [ ] **Step 4: CHANGELOG** `[Unreleased]` entries for behavior-adjacent fixes (Task 9/10/12) + Deviations (any kept-unconditional decisions).
- [ ] **Step 5: Commit** `docs(core): record phase-2 exit status`
