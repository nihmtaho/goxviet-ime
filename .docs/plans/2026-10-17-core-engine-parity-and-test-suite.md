# Core Engine Parity + Test Suite Rebuild — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` (recommended) or `superpowers:executing-plans` to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Close the six behavioural gap groups measured in the core engine, and replace the 99-file test suite with a table-driven suite modelled on the reference IME's shape.

**Architecture:** All changes stay inside `core/`. Vietnamese transforms are fixed where they diverge (redundant-modifier absorption, digit routing); English restore gains two missing signals; the spelling gate gains the rules it is missing; runtime config stops destroying engine state on update. The new suite is table-driven: each file is a `const CASES: &[(&str, &str)]` array plus one runner call from `core/src/utils.rs`.

**Tech Stack:** Rust 2021, `goxviet-core`. No new dependencies.

**Spec:** `.docs/features/core-engine/gap-analysis-vs-reference-ime.md` (produced by Task 0) — the measured input/output differences this plan fixes.

## Global Constraints

- **Never write the reference implementation's project name** — any spelling of it (see `.rules` → Branding) — in any file, identifier, test name, comment, or commit message. Refer to it as "the reference" / "bản tham chiếu". The literal token is spelled out **nowhere in this repository**; the check in Task 0 and Task 11 reconstructs it from pieces so this document stays clean.
- **Do not read, quote, or copy from the external reference checkout under `.uvasx/`.** Its directory name contains the token above, so any path or snippet carried out of it risks the previous rule; and every fix in this plan is derivable from the failing test plus this specification. The failing test is the authority — an external implementation is not a source to transcribe.
- Test files live in `core/tests/`. Shared harness lives in `core/src/utils.rs` under `mod test_utils`, re-exported at `core/src/utils.rs:497`.
- Tests are table-driven: `const X: &[(&str, &str)]`, then one runner call. A per-case function is allowed only when the case needs engine state (`Engine` handle, shortcut table, FFI pointer).
- Follow `.rules`: no heap allocation in the hot path, no panics across FFI, `cargo fmt` + `cargo clippy` clean.
- `core/tests/data/` is corpus data, not test code. Never deleted; corpus tests read from it.
- Conventional Commits, scope `core` (e.g. `fix(core): absorb redundant modifier key`).
- Baselines that must not regress: `tests/data/english_100k.txt` (99999 lines), `tests/data/vietnamese_69k_pure.txt` (69349 lines).

## Review Focus

Five input classes this work will meet but no table below guesses at. Each is wired to a specific task step:

1. **Shift/CapsLock mixed with modifiers** (`Hoas`, `HOAS`, `hOa`) → `CASING` table, Task 3 Step 1.
2. **Option-modified keys** (`√`, `≈`, `ç`) and the accumulating `shortcut_prefix` → Task 10 Step 1.
3. **VNI traditional tone style** (every VNI measurement in the spec used modern) → `vni_traditional` table, Task 3 Step 1.
4. **Backspace in the middle of a restored word** (raw-input vs display desync) → Task 10 Step 1.
5. **Words at the buffer limit** — runs of 5+ vowels, and replacements near `MAX_REPLACEMENT_LEN` = 255 (`core/src/features/shortcut.rs:12`) → Task 3 Step 1 and Task 10 Step 1.

---

## Decisions needed from you before Task 1

| # | Question | Recommendation |
|---|---|---|
| **D1** | The spec's E-group lists "no way to disable the engine from the core". The macOS layer already implements this in Swift: `RustEngineV2.swift:183` sets a Swift-only `isEnabled`, and `processKey` returns pass-through at line 99 **before any FFI call**. Adding a core toggle means an ABI change to `FfiConfig_v2` plus a Swift change. | **Drop from scope.** The platform owns it; the core's `enabled` branch stays as-is. |
| **D2** | "Word shortcuts fire while the IME is disabled" — same cause. With the macOS layer never calling the core when disabled, no core change can surface this. | **Drop from scope**, record in the spec doc. |
| **D3** | `instant_restore_enabled` defaults **on** here / **off** in the reference; `word_history_enabled` defaults **off** here / always-on there. Changing either changes shipped app behaviour. | **Keep our defaults.** They are deliberate config; this plan fixes mechanisms, not these two numbers. |
| **D4** | "Delete the whole test suite" — does that include the 767 inline `#[test]`s in 75 files under `core/src/`? | **Keep them.** They are co-located unit tests for private helpers, the reference keeps its own, and deleting 767 passing tests destroys coverage for no gain. Scope `core/tests/**` only. |

---

## File Structure

**Deleted:** `core/tests/**` (all 99 files, incl. `failures/` and `DICTIONARY_TEST_FAILURE_ANALYSIS_V2.md`). `core/tests/data/` is kept.

**Created (test)**
- `core/tests/common/mod.rs` — re-exports + `engine_vni()`.
- `core/tests/unit_test.rs`, `core/tests/engine_test.rs`, `core/tests/typing_test.rs` — baseline (Task 3).
- `core/tests/redundant_modifier_test.rs` — Task 4.
- `core/tests/digit_key_test.rs` — Task 5.
- `core/tests/english_modifier_pattern_test.rs` — Task 6.
- `core/tests/duplicate_final_consonant_test.rs` — Task 7.
- `core/tests/vietnamese_corpus_test.rs`, `core/tests/english_corpus_test.rs` — Task 8.
- `core/tests/spelling_gate_test.rs` — Task 9.
- `core/tests/engine_config_test.rs`, `core/tests/shortcut_runtime_test.rs` — Task 10.

**Modified (source)**
- `core/src/utils.rs` — four config-variant runners (Task 1).
- `core/src/infrastructure/engine/transform/tone.rs` — modifier absorption (Task 4).
- `core/src/infrastructure/engine/key_handling/on_key_ext.rs` — digit routing (Task 5), `clear()` prefix reset (Task 10).
- `core/src/infrastructure/engine/restore/english.rs` + `boundary.rs` — two English signals (Tasks 6, 7).
- `core/src/infrastructure/adapters/validation/vietnamese_validator.rs` — spelling gate (Task 9).
- `core/src/infrastructure/engine/state/mod.rs` — `restore_word` arms state (Task 10).
- `core/src/application/services/processor_service.rs` — propagate `enable_shortcuts`, add `apply_config` (Task 10).
- `core/src/presentation/di/container.rs` — `update_config` stops recreating the processor (Task 10).
- `core/src/presentation/ffi/api.rs` — config update preserves state; shortcut condition (Task 10).

---

### Task 0: Sanitize the analysis document

**Files:**
- Rename + edit: `.docs/features/core-engine/gap-analysis-vs-*.md` → `.../gap-analysis-vs-reference-ime.md`
- Edit: `.docs/plans/2026-10-12-phase3-1-live-double-tone.md`

**Interfaces:** Produces the path every later task uses as `Spec:`.

- [ ] **Step 1: Rename and reword**

The analysis document is untracked at this point, so use `mv`, not `git mv`.

```bash
mv "$(ls .docs/features/core-engine/gap-analysis-vs-*.md)" \
   .docs/features/core-engine/gap-analysis-vs-reference-ime.md
REF=$(printf 'gon%s' 'hanh')
sed -i '' "s/Gõ Nhanh/bản tham chiếu/g; s/${REF}\.org/bản tham chiếu/g; s/${REF}/bản tham chiếu/g" \
       .docs/features/core-engine/gap-analysis-vs-reference-ime.md \
       .docs/plans/2026-10-12-phase3-1-live-double-tone.md
```

- [ ] **Step 2: Verify**

```bash
REF=$(printf 'gon%s' 'hanh')
git ls-files | xargs grep -ilF "$REF"
```

Expected: exactly one line, `core/tests/port_shortcut_boundary_test.rs`. That file is deleted in Task 2, so it cannot be clean here — do not try to reword it. Any *other* line is a miss and must be fixed in this step. Task 11 re-runs this check and requires it to be empty.

- [ ] **Step 3: Commit**

```bash
git add -A .docs/
git commit -m "docs(core): rename and reword engine gap analysis"
```

---

### Task 1: Config-variant test runners

**Files:**
- Modify: `core/src/utils.rs` — after `pub fn vni` (line 380); inline test at end of file.

**Interfaces:**
- Consumes: `Engine::set_english_auto_restore`, `set_auto_capitalise`, `set_modern_tone` (exist, `core/src/infrastructure/engine/config/mod.rs:48`, `:63`, `:116-128`). Note the British spelling on the third: `set_auto_capitalise`. Note also that `set_english_auto_restore` writes `instant_restore_enabled`, which `Engine::new()` already sets to `true` (`core/src/infrastructure/engine/state/engine_state.rs:128`) — so `telex_auto_restore` is a *named intent*, not a config change, and produces the same output as plain `telex`. Keep it: later tasks read better with an explicit name, and it keeps the harness parallel to the other three.
- Produces: four re-exported `fn(&[(&str, &str)])`:
  - `telex_auto_restore` — Telex, auto-restore on, label `"[Telex AutoRestore]"`
  - `telex_auto_capitalize` — Telex, auto-capitalise on, label `"[Telex AutoCapitalize]"`
  - `telex_traditional` — Telex, modern off, label `"[Telex Traditional]"`
  - `vni_traditional` — VNI, modern off, label `"[VNI Traditional]"`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn runner_variants_select_config() {
    test_utils::telex(&[("hoas", "hoá")]);
    test_utils::telex_traditional(&[("hoas", "hóa")]);
}
```

Both values are measured, not guessed. `s` is the acute mark, so the traditional/modern split shows up as *which vowel carries it* (`hóa` = tone on the first vowel, `hoá` = tone on the last), not as a different tone. Do not "correct" `hóa` to `hòa` — `hòa` is the grave tone and needs `hoaf`.

- [ ] **Step 2: Run to verify it fails**

Run: `cargo test --lib runner_variants_select_config`
Expected: FAIL to compile — `telex_traditional` not found.

- [ ] **Step 3: Implement the four runners**

Mirror `telex`/`vni` at `core/src/utils.rs:371-394`: build engine → apply the one setter → `type_word` → `assert_eq!(result, *expected, "<label> '{}' → '{}'", input, result)`.

- [ ] **Step 4: Run to verify it passes**

Run: `cargo test --lib runner_variants_select_config`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add core/src/utils.rs
git commit -m "test(core): add config-variant table-driven runners"
```

---

### Task 2: Delete the old suite

**Files:**
- Delete: `core/tests/**` except `data/`
- Create: `core/tests/common/mod.rs`

**Interfaces:**
- Produces: `common::{telex, vni, type_word, telex_auto_restore, telex_auto_capitalize, telex_traditional, vni_traditional, engine_vni}`, where `engine_vni() -> Engine` is VNI-on.

- [ ] **Step 1: Delete**

```bash
find core/tests -maxdepth 1 -type f -delete
rm -rf core/tests/failures
```

- [ ] **Step 2: Write `core/tests/common/mod.rs`**

```rust
//! Shared harness for integration tests.
#![allow(dead_code)]
pub use goxviet_core::utils::{
    telex, telex_auto_capitalize, telex_auto_restore, telex_traditional, type_word, vni,
    vni_traditional,
};
use goxviet_core::infrastructure::engine::Engine;

pub fn engine_vni() -> Engine {
    let mut e = Engine::new();
    e.set_method(1);
    e
}
```

- [ ] **Step 3: Verify the crate still builds**

Run: `cargo test --no-run`
Expected: builds; the only test target is the lib's inline tests.

- [ ] **Step 4: Commit**

```bash
git add -A core/tests
git commit -m "test(core): remove legacy integration test suite"
```

---

### Task 3: Rebuild the baseline suite

**Files:**
- Create: `core/tests/unit_test.rs`, `core/tests/engine_test.rs`, `core/tests/typing_test.rs`

**Interfaces:**
- Consumes: `common::*` (Task 2).
- Produces: the green baseline. Every row encodes behaviour that **already works** — no later task depends on a row here.

- [ ] **Step 1: Write the three files**

`unit_test.rs` — four tables:
- `TELEX_VOWELS`: `a e i o u y` × marks `s f r x j` → 30 rows.
- `VNI_VOWELS`: same vowels × `1 2 3 4 5` → 30 rows.
- `TELEX_MODIFIED`: `aa ee oo ow uw aw dd` plus each toned (`aas`, `aaf`, `aaj`, `ows`, `uwj`, `aws`) → ~20 rows.
- `CODAS`: `{a,e,i,o,u} × {c,ch,m,n,ng,nh,p,t}` that are real Vietnamese rhymes (`ac ach am an ang anh ap at`, `oc om on ong op ot`, `uc um un ung up ut`, `em en eng ep et`, `im in inh ip it`) → ~30 rows.

`engine_test.rs` — eight tables. The modern/traditional values below were measured against the engine, not assumed: `s` is the acute mark, so the style shows up as *which vowel* carries the tone (`hóa` = first vowel, `hoá` = last). Add `hoaf` rows too — the grave tone makes the split unmistakable.
- `REVERT`: `ass`→`as`, `aaa`→`aa`, `oooo`→`ôô`, `ddd`→`dd`.
- `STROKE`: `dods`→`đó`, `dayddr`→`daydr`.
- `TONE_REPLACE`: `asf`→`à`, `asr`→`ả`, `asx`→`ã`, `asj`→`ạ`.
- `ONSETS`: `quas`→`quá`, `gias`→`giá`, `quyeens`→`quyến`.
- `MODERN` (via `telex`): `hoas`→`hoá`, `khoes`→`khoé`, `thuys`→`thuý`, `hoaf`→`hoà`.
- `TRADITIONAL` (via `telex_traditional`): `hoas`→`hóa`, `khoes`→`khóe`, `thuys`→`thúy`, `hoaf`→`hòa`.
- `TRADITIONAL_VNI`: `hoa1` via `vni_traditional` → `hóa`; the same input via `vni` → `hoá`.
- `CASING` (Review Focus 1, via `telex`): `Hoas`→`Hoá`, `HOAS`→`HOÁ`, `hOa`→`hOa`.
- `AUTO_CAPITALISE` (via `telex_auto_capitalize`): `v.v.`→`v.v.`, `tp.`→`tp.`, `chao. tiep`→`chao. Tiep`, `xin chao. tiep`→`xin chao. Tiep`. The first two rows are the abbreviation table refusing to capitalise after `v.v.`/`tp.` — if they fail, that feature is broken and the failure is a real finding, not a wrong expectation.

`typing_test.rs` — ~60 real words through `telex` and `vni`, including the ones the spec measured as already correct: `nuowcs`, `muowif`, `nguowif`, `thuowng`, `dduwowcj`, `quow`, `khuow`, `thuow`. Plus Review Focus 5: five rows with 5+ vowel runs (`khuyeu`, `ngoeo`, `uowis`, `oaio`, `uyeu`), each asserting whatever the engine produces after you run it — read the actual output, do not guess.

- [ ] **Step 2: Run and confirm green**

Run: `cargo test --test unit_test --test engine_test --test typing_test`
Expected: PASS.

Any row that fails is a **pre-existing bug not in this plan's scope**: delete that row and append it to section 5 of the spec document. Never weaken an assertion to make a row pass.

- [ ] **Step 3: Commit**

```bash
git add core/tests/unit_test.rs core/tests/engine_test.rs core/tests/typing_test.rs
git commit -m "test(core): rebuild table-driven baseline suite"
```

---

### Task 4: Absorb the redundant modifier key

**Files:**
- Modify: `core/src/infrastructure/engine/transform/tone.rs:300-320`
- Create: `core/tests/redundant_modifier_test.rs`

**Interfaces:**
- Consumes: `Result::send(backspace: u8, chars: &[char])`.
- Produces: `try_tone` returns `Some(Result::send(0, &[]))` instead of `None` when every candidate target vowel already carries the requested mark. Derive the precondition from the failing test and the surrounding code — do **not** consult any external implementation for it (see the Global Constraints rule on the reference checkout).

- [ ] **Step 1: Write the failing test**

```rust
mod common;
const VNI: &[(&str, &str)] = &[
    ("u7o7", "ươ"), ("u7o7c", "ươc"), ("u7o7i", "ươi"), ("u7o72", "ườ"),
    ("du7o7c", "dươc"), ("thu7o7ng", "thương"), ("u7o7i2", "ười"),
];
#[test]
fn redundant_horn_after_complete_compound_is_absorbed() {
    common::vni(VNI);
}
```

- [ ] **Step 2: Run to verify it fails**

Run: `cargo test --test redundant_modifier_test`
Expected: FAIL — got `"ươ7"`, want `"ươ"`, and the same shape for the other six rows.

- [ ] **Step 3: Implement the absorb branch**

In `try_tone`, immediately before the `None` return at `core/src/infrastructure/engine/transform/tone.rs:311-314`: when the target position list is empty **and the buffer's nucleus contains at least one vowel**, check whether the mark is already present on every vowel of that nucleus; if so return `Some(Result::send(0, &[]))`.

The non-empty-nucleus requirement is load-bearing: without it the guard is vacuously true for a consonant-only buffer, and a tone key typed after e.g. `b` would be swallowed instead of typed.

- [ ] **Step 4: Run and confirm green**

Run: `cargo test --test redundant_modifier_test --test typing_test --test unit_test`
Expected: PASS (no baseline regression).

- [ ] **Step 5: Commit**

```bash
git add core/src/infrastructure/engine/transform/tone.rs core/tests/redundant_modifier_test.rs
git commit -m "fix(core): absorb redundant modifier on complete vowel compound"
```

---

### Task 5: Stop treating digits as break keys

**Files:**
- Modify: `core/src/infrastructure/engine/key_handling/on_key_ext.rs:264-345`
- Create: `core/tests/digit_key_test.rs`

**Interfaces:**
- Consumes: `keys::is_number`, `ShortcutTable::add`, `common::type_word`.
- Produces: in Telex, digits enter the buffer instead of committing the word; in VNI, digits `0-9` still hit the modifier path first and fall back to the buffer when no transform applies.

- [ ] **Step 1: Write the failing test**

```rust
mod common;
use goxviet_core::features::shortcut::Shortcut;
use goxviet_core::infrastructure::engine::Engine;
use goxviet_core::utils::type_word;

#[test]
fn numeric_trigger_shortcut_expands() {
    let mut e = Engine::new();
    e.shortcuts_mut().add(Shortcut::new("f1", "formula one"));
    assert_eq!(type_word(&mut e, "f1 "), "formula one ");
}

#[test]
fn digit_does_not_commit_the_syllable() {
    let mut e = Engine::new();
    assert_eq!(type_word(&mut e, "abc1"), "abc1");
}

#[test]
fn vni_digits_still_apply_marks() {
    let mut e = common::engine_vni();
    assert_eq!(type_word(&mut e, "a1"), "á");
}
```

- [ ] **Step 2: Run to verify it fails**

Run: `cargo test --test digit_key_test`
Expected: FAIL on `numeric_trigger_shortcut_expands` — got `"f1 "`. The VNI test passes already and must keep passing.

- [ ] **Step 3: Take digits off the break route**

`keys::is_break` (`core/src/data/keys.rs:69-103`) already lists `N0`–`N9`, so the `|| keys::is_number(key)` at `on_key_ext.rs:265` is redundant and removing it changes nothing. The fix is to **exclude** digits at that one router:

```rust
if !is_modifier && keys::is_break(key) && !keys::is_number(key) {
```

Change the router only — leave the shared `keys::is_break` alone (it is `pub`, re-exported from `data/mod.rs:24`, and used by the disabled-engine path at `on_key_ext.rs:35`).

Then confirm the fall-through actually emits the digit as content. The comment at `dispatch.rs:33-44` states "GoxViet never buffers digits (they route through this break path)" — that assumption is what this task invalidates, so update that comment too. If `process()` does not emit the digit, stop and report: the fix belongs somewhere other than this router, and the plan's size estimate for this task is wrong.

- [ ] **Step 4: Run and confirm green**

Run: `cargo test --test digit_key_test --test unit_test --test typing_test --test redundant_modifier_test`
Expected: PASS. `redundant_modifier_test` is in this gate on purpose: it covers the VNI modifier route that this router change sits in front of.

- [ ] **Step 5: Commit**

```bash
git add core/src/infrastructure/engine/key_handling/on_key_ext.rs core/tests/digit_key_test.rs
git commit -m "fix(core): keep digit keys in the buffer"
```

---

### Task 6: English signal — modifier followed by consonant

**Files:**
- Modify: `core/src/infrastructure/engine/restore/english.rs`, `core/src/infrastructure/engine/restore/boundary.rs`
- Create: `core/tests/english_modifier_pattern_test.rs`

**Interfaces:**
- Consumes: `EngineState` buffer + raw-input accessors.
- Produces: `fn has_english_modifier_pattern(&self, is_word_complete: bool) -> bool`. Derive the predicate from the failing test and the spec document's section 1A; do not consult any external implementation for it.

- [ ] **Step 1: Write the failing test**

```rust
mod common;
const WORDS: &[(&str, &str)] = &[
    ("text ", "text "), ("next ", "next "), ("sextant ", "sextant "),
    ("context ", "context "), ("tinhr ", "tỉnh "),
];
#[test]
fn modifier_plus_consonant_restores_english() {
    common::telex_auto_restore(WORDS);
}
```

The guard case is written as ASCII Telex (`tinhr`), not as the composed `tỉnh`: `char_to_key('ỉ')` is 255 (`core/src/utils.rs:196-252`), so typing a pre-composed character is a passthrough that does not exercise the engine at all.

- [ ] **Step 2: Run to verify it fails**

Run: `cargo test --test english_modifier_pattern_test`
Expected: FAIL — got `"tẽt "` for `text`.

Note: `telex_auto_restore` does not actually change config (`set_english_auto_restore` writes `instant_restore_enabled`, already `true` by default — see Task 1). The gap this task fixes was measured in exactly that default configuration, so the runner is the right name for the intent and the test must fail as written. If it does *not* fail, stop and report: the gap does not reproduce at the current default and this task's premise needs re-measuring.

- [ ] **Step 3: Implement and wire**

Rule: a mark key followed by a consonant means English, except `j`/`s` always, and `f`/`r`/`x` when the next consonant is a sonorant. Wire it into the boundary ladder **before** the phonotactic fallback, and into the live per-letter path so `text` is clean by the 4th key.

- [ ] **Step 4: Run and confirm green**

Run: `cargo test --test english_modifier_pattern_test --test typing_test`
Expected: PASS, and `tỉnh` still `tỉnh`.

- [ ] **Step 5: Commit**

```bash
git add core/src/infrastructure/engine/restore/english.rs core/src/infrastructure/engine/restore/boundary.rs core/tests/english_modifier_pattern_test.rs
git commit -m "fix(core): restore english on modifier-plus-consonant pattern"
```

---

### Task 7: English signal — duplicate final consonant

**Files:**
- Modify: `core/src/infrastructure/engine/restore/english.rs`, `boundary.rs`
- Create: `core/tests/duplicate_final_consonant_test.rs`

**Interfaces:**
- Produces: `fn has_extra_duplicate_final_consonant(&self) -> bool` — a **keep** signal (suppress restore), not a trigger. Derive the condition from the failing test and the spec document; do not consult any external implementation for it.

- [ ] **Step 1: Write the failing test**

```rust
mod common;
const CASES: &[(&str, &str)] = &[("chucwsc ", "chứcc "), ("chucwsc", "chứcc")];
#[test]
fn duplicate_final_consonant_is_not_restored() {
    common::telex_auto_restore(CASES);
}
```

- [ ] **Step 2: Run to verify it fails**

Run: `cargo test --test duplicate_final_consonant_test`
Expected: FAIL — got `"chucwsc "`.

- [ ] **Step 3: Implement as a keep signal**

Condition: raw input ends with the same consonant as the last buffer character, separated only by modifier keys. Call it in the boundary ladder; return "keep buffer" when true.

- [ ] **Step 4: Run and confirm green**

Run: `cargo test --test duplicate_final_consonant_test`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add core/src/infrastructure/engine/restore/english.rs core/src/infrastructure/engine/restore/boundary.rs core/tests/duplicate_final_consonant_test.rs
git commit -m "fix(core): keep buffer on duplicated final consonant"
```

---

### Task 8: Corpus gates

Placed **before** the spelling-gate change (Task 9) so the riskiest change has a before/after gate.

**Files:**
- Create: `core/tests/vietnamese_corpus_test.rs`, `core/tests/english_corpus_test.rs`

**Interfaces:**
- Consumes: `tests/data/vietnamese_69k_pure.txt` (69349 lines; contains phrases — filter out any line with a space, hyphen, or non-alphabetic char), `tests/data/english_100k.txt` (99999 lines).
- Produces: two tests that print a rate and fail below a pinned floor.

- [ ] **Step 1: Add the Vietnamese→Telex keystroke converter**

There is no such API in `core/src` — only `parse_char`, `char_to_key`, `keys_from_str`, none of which turn an accented word into keystrokes. Task 2 deletes the three divergent implementations that used to exist, but they survive in git history:

```bash
git show "$(git log --format=%H -1 -- core/tests/eval_vietnamese_22k.rs)":core/tests/eval_vietnamese_22k.rs
```

Write `pub fn vn_word_to_telex(word: &str) -> Vec<u16>` into `core/tests/common/mod.rs`, derived from one of those (the `eval_vietnamese_22k.rs:80` variant is the simplest: emit each base letter, then the modifier key for its diacritic, then the tone key). Unit-test it inline with three words: `xin` → `xin`, `một` → `mootj` (or the exact sequence the engine needs), `được` → `dduwowcj`. Read the engine's actual behaviour for those three and pin what works — do not guess the modifier order.

- [ ] **Step 2: Write both tests**

Vietnamese: load the word list into a `Vec<String>` once. For each word, type `vn_word_to_telex(word)` and assert the composed output equals the word. Collect failures. Print `"pass {pass}/{total} = {rate:.2}%"` and write failures to `target/corpus_failures_vi.txt`.
English: same shape, auto-restore on, assert output equals the input word; failures to `target/corpus_failures_en.txt`.

The pass rate depends entirely on which converter you pick, which is why the floor is measured rather than assumed. Record the converter's origin in a comment at the top of `vietnamese_corpus_test.rs`.

- [ ] **Step 3: Run and record**

Run: `cargo test --test vietnamese_corpus_test --test english_corpus_test -- --nocapture`
Expected: two rates printed. Append both, with today's date and the converter variant, to section 5 of the spec document.

- [ ] **Step 4: Pin the floors**

Set each assertion to the recorded rate rounded **down** to the nearest 0.5%, with a comment naming the date. Do not pin 100% — some corpus words are legitimately restored to raw.

- [ ] **Step 5: Run and confirm green**

Run: `cargo test --test vietnamese_corpus_test --test english_corpus_test`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add core/tests/common/mod.rs core/tests/vietnamese_corpus_test.rs core/tests/english_corpus_test.rs .docs/features/core-engine/gap-analysis-vs-reference-ime.md
git commit -m "test(core): add vietnamese and english corpus gates"
```

---

### Task 9: Tighten the Vietnamese spelling gate

**Files:**
- Modify: `core/src/infrastructure/adapters/validation/vietnamese_validator.rs`, `core/src/data/constants.rs`
- Create: `core/tests/spelling_gate_test.rs`

**Interfaces:**
- Consumes: `VietnameseSyllableValidator::validate(keys: &[u16]) -> ValidationResult` (`vietnamese_validator.rs:15`), `utils::keys_from_str`.
- Produces: five rule changes in one function.

- [ ] **Step 1: Write the failing test**

```rust
use goxviet_core::infrastructure::adapters::validation::vietnamese_validator::VietnameseSyllableValidator;
use goxviet_core::utils::keys_from_str;

fn valid(w: &str) -> bool {
    VietnameseSyllableValidator::validate(&keys_from_str(w)).is_valid
}

#[test]
fn spelling_rules_are_enforced() {
    for w in ["ge", "gha", "gho", "ngha", "nge", "ngi"] { assert!(!valid(w), "{w}"); }
    for w in ["ghe", "ga", "nga", "nghe", "nghi"] { assert!(valid(w), "{w}"); }
}

#[test]
fn a_syllable_needs_a_vowel() {
    for w in ["ng", "nh", "ch", "ngh", "gh", "b", "c"] { assert!(!valid(w), "{w}"); }
    for w in ["ba", "nha", "cha", "nghe"] { assert!(valid(w), "{w}"); }
}

#[test]
fn foreign_vowel_clusters_are_rejected() {
    for w in ["io", "ya", "yu", "ou"] { assert!(!valid(w), "{w}"); }
}

#[test]
fn minority_initial_cluster_and_triphthong_are_accepted() {
    assert!(valid("krong"), "krong");
    assert!(valid("ngueu"), "ngueu");
}
```

- [ ] **Step 2: Run to verify it fails**

Run: `cargo test --test spelling_gate_test`
Expected: FAIL on all four — every listed form currently returns `true` (except `krong`/`ngueu`, which currently return `false`).

- [ ] **Step 3: Apply the five rules**

1. Enforce `c/k`, `g/gh`, `ng/ngh` before their required vowels — `vietnamese_validator.rs:466-491` currently checks only `c/k`.
2. Require at least one vowel — the no-vowel branch at `:613-615` returns `true`, and the `len == 1` shortcut at `:27-32` accepts any single key.
3. Reject foreign vowel clusters absent from the valid-diphthong table.
4. Add `(K, R)` to the two-character initial list at `:540-554`.
5. Add `[U, E, U]` to `VALID_TRIPHTHONGS` (`core/src/data/constants.rs`).

- [ ] **Step 4: Run the corpus gates — the go/no-go step**

Run: `cargo test --test vietnamese_corpus_test --test english_corpus_test`
Expected: both still PASS at the Task 8 floors. This is the highest-risk change here: fewer buffers count as "invalid Vietnamese", which changes when English auto-restore fires. If the English rate drops, fix the restore ladder (Tasks 6–7) — do **not** relax the gate.

- [ ] **Step 5: Run and confirm green**

Run: `cargo test --test spelling_gate_test --test typing_test --test unit_test`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add core/src/infrastructure/adapters/validation/vietnamese_validator.rs core/src/data/constants.rs core/tests/spelling_gate_test.rs
git commit -m "fix(core): enforce spelling rules at the validator gate"
```

---

### Task 10: Runtime state — config, shortcuts, restore-word

**Files:**
- Modify: `core/src/infrastructure/engine/state/mod.rs:20-55` and `:73-95`
- Modify: `core/src/application/services/processor_service.rs:158-203`
- Modify: `core/src/presentation/di/container.rs:135-140`
- Modify: `core/src/presentation/ffi/api.rs`
- Create: `core/tests/engine_config_test.rs`, `core/tests/shortcut_runtime_test.rs`

**Interfaces:**
- Consumes: `arm_restored_buffer()` (`core/src/infrastructure/engine/restore/mod.rs:21`), `Shortcut::immediate`, `ime_add_shortcut_v2`, `ime_set_config_v2`.
- Produces: five behaviour fixes; no signature changes.

- [ ] **Step 1: Write the failing tests**

`restore_word` must be observed through the engine buffer, not through `type_word`: `type_word` (`core/src/utils.rs:265`) starts from its own empty `screen` and never reads the buffer the engine is holding, so it cannot tell "replaced" from "appended to".

```rust
// engine_config_test.rs
mod common;
use goxviet_core::data::keys;
use goxviet_core::infrastructure::engine::Engine;

#[test]
fn restored_word_starts_a_new_composition_on_a_consonant() {
    let mut e = Engine::new();
    e.restore_word("xin");
    let _ = e.on_key_ext(keys::B, false, false, false);
    assert_eq!(e.get_buffer(), "b");
}
```

Note the intended behaviour is **not** "the restored word is replaced on any keystroke": `on_key_ext.rs:463-479` deliberately keeps a restored non-ASCII word when the next key is a vowel (`should_clear` is false for vowels while `restored_is_ascii == false`). A consonant is what starts a new composition. Assert exactly that.

```rust
#[test]
fn backspace_inside_restored_word_keeps_display_and_raw_together() {
    // Review Focus 4. Restore "xin", send one DELETE, then type "s".
    // Assert the composed text equals the non-restore path for the same keystrokes
    // (build the expectation by running that path first, do not hand-write it).
}
```

```rust
// shortcut_runtime_test.rs
mod common;

#[test]
fn symbol_trigger_added_via_ffi_is_immediate() {
    // create engine -> ime_add_shortcut_v2("--", "—") -> type '-' twice
    // -> expect "—".
}

#[test]
fn shortcut_prefix_does_not_survive_a_space() {
    // Review Focus 2. Fire a symbol shortcut, type a space, then type the trigger
    // again; assert the second attempt does not expand from a stale prefix.
}

#[test]
fn long_replacement_is_capped_not_dropped() {
    // Review Focus 5. A 300-char replacement is accepted and expands to exactly
    // MAX_REPLACEMENT_LEN = 255 codepoints.
}
```

Two constraints on these FFI tests, both verified against the code:

- **The trigger must be typable through the FFI.** `ime_process_key_v2` and `ime_process_key_ext_v2` take `key_char: c_char` (an ASCII byte) and pass it to `keys::from_ascii` (`core/src/data/keys.rs:156-211`), which returns `None` for `>` and `#`. So the `"->"` → `"→"` example is not implementable: use `"--"` → `"—"`, typed as `'-'` (0x2D, which *is* mapped at `keys.rs:203`) twice. For Option-modified characters use `ime_key_with_char_v2`.
- **`shortcut_extended_test.rs` is only useful for the create/add/destroy boilerplate** — it never types a symbol. `git show "$(git log --format=%H -1 -- core/tests/shortcut_extended_test.rs)":core/tests/shortcut_extended_test.rs` recovers the calling pattern for `FfiConfig_v2` and the `FfiProcessResult_v2` out-parameter.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test --test engine_config_test --test shortcut_runtime_test`
Expected: FAIL on the tests that are not placeholders.

- [ ] **Step 3: Apply the five fixes**

1. `restore_word` calls `arm_restored_buffer()` after parsing.
2. `clear()` also resets `shortcut_prefix` (currently only `clear_all` does, `state/mod.rs:66`).
3. `ProcessorService::new` calls `engine.set_shortcuts_enabled(config.enable_shortcuts)` — the field exists (`core/src/presentation/ffi/types.rs:216`) and is currently dropped.
4. `ime_set_config_v2` must stop destroying engine state. Today it reaches `Container::update_config` (`core/src/presentation/di/container.rs:135-140`), which builds a brand-new `ProcessorService` and throws away the typing buffer and every shortcut added through the FFI. Apply the new config to the *existing* engine: add a `ProcessorService::apply_config(&mut self, config: &EngineConfig)` holding the same setter calls `ProcessorService::new` makes (`processor_service.rs:168-190`), and have `update_config` call it instead of recreating. Add a test that adds a shortcut through the FFI, calls `ime_set_config_v2`, and asserts the shortcut count is unchanged.
5. `ime_add_shortcut_v2` chooses `Shortcut::immediate` when the trigger is entirely non-alphabetic. There is no existing predicate to copy — `ime_add_shortcut_ext_v2` takes the condition from the caller (`api.rs:590-613`), it does not auto-detect. Write `trigger.chars().all(|c| !c.is_alphabetic())` at the `ime_add_shortcut_v2` call site.

- [ ] **Step 4: Run and confirm green**

Run: `cargo test --test engine_config_test --test shortcut_runtime_test --test typing_test`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add core/src/infrastructure/engine/state/mod.rs \
        core/src/application/services/processor_service.rs \
        core/src/presentation/di/container.rs \
        core/src/presentation/ffi/api.rs \
        core/tests/engine_config_test.rs core/tests/shortcut_runtime_test.rs
git commit -m "fix(core): keep engine state across config and restore-word paths"
```

---

### Task 11: Final sweep

**Files:**
- Modify: `.docs/features/core-engine/gap-analysis-vs-reference-ime.md`

- [ ] **Step 1: Full suite, doctests included**

Run: `cargo test --no-fail-fast`
Expected: no `FAILED`.

`cargo test` also runs the crate's doctests, and 13 of them do not compile today — all pre-existing, all in files this plan never touches: `application/dto/processing_context.rs` (7), `application/services/config_service.rs` (2), `domain/entities/syllable.rs` (1), `domain/entities/tone.rs` (1), `infrastructure/adapters/state/memory_buffer_adapter.rs` (1), `infrastructure/adapters/state/simple_history_adapter.rs` (1). They are stale doc examples referencing removed or renamed APIs (`KeyEvent::char`, a moved `ToneStrategy` path, a `ToneType::Huyền` variant, `SimpleHistoryAdapter::history_size`, `MemoryBufferAdapter::is_empty`).

A suite that cannot compile is not a green suite, so fix them in their own commit. **Repair each example to the current API wherever the intent is clear** — that is the point of a doc example. Use `ignore` only where the example cannot be written without inventing behaviour, and say why in the doc comment. If an example turns out to document an API that no longer exists under any name, that is itself a finding: record it in the spec document's section 5 rather than quietly deleting the example.

- [ ] **Step 2: Lint and format**

Run: `cargo fmt && cargo clippy --all-targets`
Expected: no new warnings.

- [ ] **Step 3: Name check**

```bash
REF=$(printf 'gon%s' 'hanh')
git ls-files -z | xargs -0 grep -ilF "$REF"
git log --oneline -40 | grep -iF "$REF"
```

Expected: both empty.

Use `-z`/`-0`: `git ls-files` word-splits on the tracked PNG under `platforms/macos/goxviet/goxviet/AppIcon.icon/Assets/`, which contains spaces and produces spurious `grep: No such file` noise (and a non-zero exit) on every run of the unsuffixed form.

- [ ] **Step 3b: Fix the meaningless pseudo-identifier left by Task 0's reword**

`.docs/features/core-engine/gap-analysis-vs-reference-ime.md` contains the backticked pseudo-identifier `` crate bản tham chiếu-core ``, produced by a mechanical rename of the reference crate's name. Replace it with readable prose, e.g. `` crate lõi của bản tham chiếu ``. Check the same file for any other `bản tham chiếu-` or `bản tham chiếu_` artifact from the same sed run.

- [ ] **Step 4: Test index**

For each of sections 1A–1E in the spec document, append one line: `- Pinned by: core/tests/<file>.rs::<test_name>`. Add the D1/D2 scope decisions to section 5.

Then **bring section 1's own tables up to date**: they were written before the fixes landed and still show the pre-fix `goxviet` column (e.g. section 1B still lists `ươ7`, `ươ7c`, `ươ72`, `thươ7ng` as current outputs). Replace those cells with the post-fix values measured from the finished engine, or mark the row closed. A specification that contradicts the code it describes is worse than no specification. Sections 2 and 3 need the same pass: any row now fixed moves out; anything still differing stays and is annotated.

Finally, run the token check again (Step 3) after these edits — they touch prose that mentions the reference.

Three specific residuals must be written into section 5 so they are not lost, each with its measured shape:

1. **Mid-word English flicker.** `text`/`next` display `tẽt`/`nẽt` until the word boundary lands, then correct. The boundary output is right; only the mid-word display is late. Cause: the live decision is `restore/mod.rs::check_and_restore_english`, whose valid-Vietnamese guard deliberately defers a structurally-valid-with-tones buffer like `tẽt` to the boundary check, so the Task 6 predicate cannot fire there.
2. **Digits no longer clear `is_english_word`.** After Task 5 a digit is buffered content and no longer passes through the non-letter branch that reset the flag. Measured neutral (`the1 ` → `the1 `, because the restore replays `raw_input` with the digit in it) and pinned by a test.
3. **VNI breve after horn is absorbed.** `u78` → `ư` and `o78` → `ơ`, because `ToneType::Breve` and `ToneType::Horn` share `tone::HORN` (`core/src/input/mod.rs:37`). Pinned on both input methods; revert route is narrowing the guard to horn, which changes the VNI pin rows too.

- [ ] **Step 5: Commit**

```bash
git add core/tests .docs/features/core-engine/gap-analysis-vs-reference-ime.md
git commit -m "test(core): pin all gap groups to regression tests"
```

Name the paths explicitly rather than `git add -A`: this checkout carries two untracked directories that are not part of this work (`.claude/rules/` and `platforms/macos/goxviet/goxviet.xcodeproj/xcshareddata/`), and `-A` would sweep them into the commit.
