# Task B — EngineState consolidation report

## Status: DONE (controller ruling resolved field-count discrepancy)

The original brief's 44-field figure was an unverified approximation. The controller confirmed the checked-in struct's 39-field count is authoritative: all 39 fields moved, leaving only private `state` on `Engine`.

## Step 1 — roster and baseline lock

### Sorted public function roster

Found 27 `pub fn` declarations across `impl Engine` blocks in `core/src/infrastructure/engine/`:

```text
analyze_phonotactic_english
auto_restore_confidence
clear
clear_all
get_buffer
handle_shift_backspace
new
on_key
on_key_ext
on_key_with_char
restore_word
set_auto_capitalise
set_bracket_shortcuts
set_enabled
set_english_auto_restore
set_esc_restore
set_foreign_consonants
set_free_tone
set_method
set_modern_tone
set_skip_w_shortcut
set_word_history_enabled
shortcuts
shortcuts_mut
should_auto_restore
validate_vietnamese_syllable
word_history_len
```

### Fields found in checked-in `Engine` (39; controller-confirmed source of truth)

```text
buf
method
enabled
last_transform
shortcuts
shortcuts_enabled
raw_input
raw_mode
has_non_letter_prefix
skip_w_shortcut
esc_restore_enabled
free_tone_enabled
modern_tone
instant_restore_enabled
bracket_shortcuts_enabled
last_bracket_key
foreign_consonants_enabled
auto_capitalise_enabled
word_history_enabled
word_history
spaces_after_commit
restored_pending_clear
restored_is_ascii
pending_u_horn_pos
cached_syllable_boundary
is_english_word
had_mark_revert
had_circumflex_revert
reverted_circumflex_key
had_vowel_triggered_circumflex
had_any_transform
telex_double_raw
telex_double_raw_len
triple_tone_suppressed
at_sentence_boundary
sentence_punct_pending
pending_punct_context
auto_capitalise_used
shortcut_prefix
```

### Baseline gates

- `cargo test --test golden_corpus_test`: **1 passed, 0 failed**.
- `cargo test --lib`: **765 passed, 0 failed, 1 ignored**.
- `cargo test --no-fail-fast` failure-list comparison against `.superpowers/sdd/2026-10-04-phase1-engine-port/baseline-failures.txt`: sole diff is the documented rustdoc line shift, `ToneMark::apply_to (line 172)` → `(line 168)`. `diff` exits 1 because this expected line-number shift is present; no other mismatch.
- All `tests/port_*.rs` batteries passed (0 failures): `port_break_and_chain` 16; `port_capitalize_neutral` 7; `port_circumflex_3vowel` 8; `port_circumflex_revert` 15; `port_dict_data` 6; `port_edit_after_restore` 9; `port_ffi_result` 4; `port_raw_shift` 4; `port_revert_keep_english` 30; `port_send_cap` 2; `port_shortcut_boundary` 8; `port_shortcut_case` 4; `port_shortcut_multiline` 6; `port_shortcut_retype` 3; `port_skip_w` 8.
- `cargo fmt --check`: passed.
- `cargo clippy -- -D warnings`: passed.
- `cargo test --lib types`: **33 passed, 0 failed**, 733 filtered out.

## Step 2 — EngineState and facade

- Added `core/src/infrastructure/engine/state/engine_state.rs`, holding all 39 fields (including the original field documentation and initialization values) and `pub(crate) fn new()`.
- `state/mod.rs` declares the module and re-exports `EngineState` crate-privately.
- `Engine` now has exactly one private field, `state: EngineState`; `Default` remains and `Engine::new()` delegates to `EngineState::new()`.
- `EngineState` fields use `pub(in crate::infrastructure::engine)` so all engine-descendant handler modules retain the original parent-private field access scope. The facade's `state` remains private.

## Steps 3–4 — moved blocks, forwarding, external field sites

| File | `impl Engine` blocks moved to `EngineState` | Original public forwarders |
|---|---:|---:|
| `engine/config/mod.rs` | 2 (including nested `input_method`) | 15 |
| `engine/state/mod.rs` | 1 | 3 |
| `engine/english/mod.rs` | 1 | 4 |
| `engine/shortcuts/mod.rs` | 1 | 0 |
| `engine/key_handling/dispatch.rs` | 1 | 3 |
| `engine/key_handling/modifier_routing.rs` | 1 | 0 |
| `engine/key_handling/on_key_ext.rs` | 1 | 1 |
| `engine/key_handling/post_transform.rs` | 1 | 0 |
| `engine/key_handling/pre_transform.rs` | 1 | 0 |
| `engine/key_handling/process.rs` | 1 | 0 |
| `engine/restore/boundary.rs` | 1 | 0 |
| `engine/restore/english.rs` | 1 | 0 |
| `engine/restore/mod.rs` | 1 | 0 |
| `engine/restore/rebuild.rs` | 1 | 0 |
| `engine/transform/letter.rs` | 1 | 0 |
| `engine/transform/mark.rs` | 1 | 0 |
| `engine/transform/revert.rs` | 1 | 0 |
| `engine/transform/stroke.rs` | 1 | 0 |
| `engine/transform/tone.rs` | 1 | 0 |
| `engine/validation/mod.rs` | 1 | 0 |
| `engine/mod.rs` | constructor initialization moved to `EngineState::new()` | `Engine::new()` delegates |

All original `pub fn` methods have facade forwarders in their source files. Existing `pub(super)` and `pub(in ...)` methods remained in the same modules and their visibility declarations were preserved; no visibility absolutizations were required. Original method bodies are unchanged except the constructor's `key_handling::AbbrevBuf` path is shortened to `AbbrevBuf` after moving it into `state/engine_state.rs`.

External field migration in `application/services/processor_service.rs`:

- The `esc_restore_enabled` read now uses `Engine::esc_restore_enabled() -> bool` (`pub(crate)`). The existing `set_esc_restore` setter was retained and is still the accessor used to change it.
- The `shortcuts_enabled` write now uses the new `Engine::set_shortcuts_enabled(bool)` (`pub`).
- Compiler-forced external integration-test accesses to the former public `is_english_word` field now use the new public `Engine::is_english_word() -> bool`; the former field was in `Engine`'s public surface but must move inside the private consolidated state.

Sanctioned accessor additions: `esc_restore_enabled` (crate-private getter), `set_shortcuts_enabled` (public setter), and `is_english_word` (public getter). Tests were changed only where field access no longer compiles: `core/src/infrastructure/engine/{english/tests.rs,state/tests.rs,restore/english/tests.rs,restore/boundary/tests/auto_restore.rs,restore/boundary/tests/boundary_cases.rs,validation/mod.rs}`, `core/tests/{dict_restore_test.rs,res_sac_test.rs,test_backward_bugs.rs}`. Test assertions/behavior were otherwise left unchanged.

## Step 5 — verification

### Public roster re-diff and field count

- Baseline roster: 27 `pub fn` names listed above.
- Current `Engine` roster: exactly those 27 plus sanctioned `is_english_word` and `set_shortcuts_enabled`; zero missing, renamed, or duplicate original methods. The additional crate-private `esc_restore_enabled` getter is not a `pub fn` and is separately listed above.
- `Engine` fields: exactly private `state`.
- `EngineState` fields: 39, matching the Step 1 source list one-for-one.

### Final gates

- `cargo check`: passed.
- `cargo test --no-run`: passed (all unit and integration test targets compile).
- Golden corpus: **1 passed, 0 failed**.
- `cargo test --lib`: **765 passed, 0 failed, 1 ignored**.
- Full `cargo test --no-fail-fast` failure-list diff against the Phase 1 baseline: only the documented doctest source-line shift remains, `ToneMark::apply_to (line 172)` → `(line 168)`; no other added/removed failure lines. `diff` returns 1 for this expected line-number-only difference.
- All 15 `tests/port_*.rs` batteries passed, 0 failed: `port_break_and_chain` 16; `port_capitalize_neutral` 7; `port_circumflex_3vowel` 8; `port_circumflex_revert` 15; `port_dict_data` 6; `port_edit_after_restore` 9; `port_ffi_result` 4; `port_raw_shift` 4; `port_revert_keep_english` 30; `port_send_cap` 2; `port_shortcut_boundary` 8; `port_shortcut_case` 4; `port_shortcut_multiline` 6; `port_shortcut_retype` 3; `port_skip_w` 8.
- `cargo test --lib types` (ABI): **33 passed, 0 failed**, 733 filtered out.
- `cargo fmt --check`: passed.
- `cargo clippy -- -D warnings`: passed.
- `git diff --stat -- platforms/`: empty.

### Engine `wc -l` table

| File | Lines |
|---|---:|
| `mod.rs` | 108 |
| `state/engine_state.rs` (new) | 156 |
| `state/mod.rs` | 409 |
| `state/history.rs` | 460 |
| `state/restore.rs` | 587 |
| `state/tests.rs` | 293 |
| `config/mod.rs` | 174 |
| `english/mod.rs` | 367 |
| `english/tests.rs` | 331 |
| `core_types/mod.rs` | 13 |
| `features/mod.rs` | 8 |
| `buffer/mod.rs` | 10 |
| `shortcuts/mod.rs` | 93 |
| `key_handling/mod.rs` | 213 |
| `key_handling/dispatch.rs` | 218 |
| `key_handling/modifier_routing.rs` | 485 |
| `key_handling/on_key_ext.rs` | 655 |
| `key_handling/post_transform.rs` | 22 |
| `key_handling/pre_transform.rs` | 372 |
| `key_handling/process.rs` | 24 |
| `restore/mod.rs` | 452 |
| `restore/rebuild.rs` | 110 |
| `restore/english.rs` | 341 |
| `restore/english/tests.rs` | 206 |
| `restore/tests.rs` | 42 |
| `restore/boundary.rs` | 681 |
| `restore/boundary/tests.rs` | 2 |
| `restore/boundary/tests/auto_restore.rs` | 444 |
| `restore/boundary/tests/boundary_cases.rs` | 226 |
| `transform/mod.rs` | 221 |
| `transform/letter.rs` | 531 |
| `transform/mark.rs` | 241 |
| `transform/revert.rs` | 289 |
| `transform/stroke.rs` | 331 |
| `transform/tone.rs` | 621 |
| `validation/mod.rs` | 546 |

The size exceptions remain the known large units: `key_handling/on_key_ext.rs` 655 (original 635 plus the facade forwarder and import plumbing), `transform/tone.rs` 621 (original 619 plus import plumbing), and `restore/boundary.rs` 681 (original 679 plus import plumbing). No other engine file exceeds ~600 lines; `mod.rs` is under 300.

## Step 6 — docs consequence check

Checked Task 14-touched docs (`.docs/features/core-engine/{clean-architecture.md,README.md,engine/overview.md}`, `STRUCTURE.md`, `.rules`) for file-level `state/` listings. `state/history.rs` and directory-level `state/` references remain valid. Corrected only the stale approximate facade size in `engine/overview.md` from `~245` to `~108` lines. No other doc edits.

## Self-review and changed files

- Roster diff is zero-missing; all 39 state fields are present and `Engine` has only private `state`.
- Five random move diffs (`transform/letter.rs`, `restore/boundary.rs`, `key_handling/pre_transform.rs`, `transform/revert.rs`, `restore/rebuild.rs`) show only the impl receiver type and import changes; method bodies are byte-identical. Constructor initialization is also identical apart from the noted module path.
- Forwarders preserve original public signatures, including reference-returning accessors. FFI/platform files were untouched; no new allocations or processing logic were added.
- No stray files were created. Pre-existing untracked `.claude/rules/` was left untouched. Task 14 docs were changed only as described in Step 6.
- **Files changed:** `.docs/features/core-engine/engine/overview.md`; `core/src/application/services/processor_service.rs`; `core/src/infrastructure/engine/{mod.rs,config/mod.rs,english/mod.rs,english/tests.rs,key_handling/{dispatch.rs,modifier_routing.rs,on_key_ext.rs,post_transform.rs,pre_transform.rs,process.rs},restore/{boundary.rs,english.rs,mod.rs,rebuild.rs,boundary/tests/auto_restore.rs,boundary/tests/boundary_cases.rs,english/tests.rs},shortcuts/mod.rs,state/{engine_state.rs,mod.rs,tests.rs},transform/{letter.rs,mark.rs,revert.rs,stroke.rs,tone.rs},validation/mod.rs}`; `core/tests/{dict_restore_test.rs,res_sac_test.rs,test_backward_bugs.rs}`; and this report.

## Step 7 — commit

One commit created with the required exact subject: `refactor(core): consolidate engine state into EngineState`.
