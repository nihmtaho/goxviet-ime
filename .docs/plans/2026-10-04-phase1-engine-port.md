# Phase 1 — GoxViet Engine Port Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bring `goxviet-core` to behavioral parity with the reference engine (releases + structural gaps found by audit), each port guarded by a regression test, without breaking the existing test suite, FFI v2 ABI, or hot-path rules.

**Architecture:** Ports land inside `core/src/infrastructure/engine/` (the monolith `mod.rs` + `state/`, `transform/`, `buffer/` submodules) and `core/src/features/shortcut.rs`. Diff-driven method: reference implementations live in the reference checkout (paths abbreviated **ref:** below; goxviet paths abbreviated **GV:** = `core/src/`). **Never** copy reference names/branding into public APIs, comments beyond `// Issue #NNN` provenance notes, or data files' headers.

**Tech Stack:** Rust 2021, `cargo test` (integration tests in `core/tests/`), `rstest`/table-driven style, `serial_test` only where a test mutates process-global state, Criterion benches for the perf gate.

**Spec:** `.docs/specs/2026-10-04-the-next-goxviet-engine-design.md` (§4 Phase 1, §4.2 conflict rule, §8 testing). Port checklist: (restored in Task 1).

## Execution Status (SDD, Phase 1 closed out 2026-10-05)

Execution method: **subagent-driven** (fresh implementer per task + task review + fix loops). Workspace/ledger: `.superpowers/sdd/2026-10-04-phase1-engine-port/` (gitignored — resume instructions in `NEXT-SESSION.md` there).

| # | Task | Status | Commits |
|---|---|---|---|
| 1 | Housekeeping — 3.0.0, checklist doc, `.rules` | ✅ reviewed | `ef9171e` |
| 1.5 | *(controller-added)* baseline triage → lib green | ✅ reviewed (1 fix round) | `769613a ac8a968 95f9eea 7c66e0a 5d56c25` |
| 2 | Centralize u8 send-cap | ✅ reviewed | `1729712` |
| 3 | Shortcut backspace by `chars().count()` | ✅ reviewed | `bfe9535` |
| 4 | Case-insensitive triggers + MatchCase + ext-FFI | ✅ reviewed | `cf0eb7d` |
| 5 | Port multi-line regression tests | ✅ reviewed (1 fix round) | `9570d61 26560b9` |
| 6 | Word-boundary shortcuts on punctuation/Enter | ✅ reviewed (1 fix round) | `e89a573 2a2205f` |
| 7 | Revert-exactness base (telex_double_raw/ESC/English-keep) | ✅ reviewed (2 fix rounds) | `dfdad63 5c35942 8894b5d 70c41a8` |
| 8 | Shift bit in `RawInputBuffer` | ✅ reviewed | `00bc0e6` |
| — | style baseline (whole-crate rustfmt, controller) | ✅ | `c48b6cc` |
| 9–18 | Tasks 9–18 | ✅ complete | `d7a5818..7071b5d` (task details in SDD ledger) |
| 19 | Phase 1 close-out | ✅ complete | This close-out commit (SHA in task-19-report.md) |
| — | Broad whole-branch review (base `930b9e6`) | ✅ approved after fix round 1 | `101ec76` → `02671f5` (re-review: all findings addressed; gates: lib 764/0, baseline 74/74, fmt clean) |

**PHASE 1 COMPLETE** — 19/19 tasks + broad review approved at `02671f5` (2026-10-05). Next: Plans 2–4 (core refactor, macOS arm64 + Swift MVC, Windows TSF docs).

**Gate amendment (controller ruling, applies to every task):** `cargo test` was never green at plan-base — 61 integration + 13 doc-test failures pre-date this branch (repo has a tracked-failures convention: `core/tests/failures/*.txt`). The "0 failures" gate is replaced by: **no NEW failures vs `.superpowers/sdd/2026-10-04-phase1-engine-port/baseline-failures.txt` (74)** — checked per task via `cargo test --no-fail-fast 2>&1 | grep FAILED | sort` diff; `cargo test --lib` must stay 0. Port tasks should shrink the baseline for their cluster; expectation flips require reference file:line authority.

**Deferred to Phase 2 (do not fix in Phase 1):** lookup `to_lowercase()` alloc (parity); `backspace_count as u8` pre-cast (engine/mod.rs:1939); `vietnamese_mark_adapter.rs:129,170` byte-len; boundary-path Vec/String allocs (parity-commented in engine); `ShortcutTable::add()` dedup readability; keep_english block at engine/mod.rs:4741-4756 unconditional (pre-existing, 3a84a62).

### Phase-2 Backlog additions (broad review, Phase 1 close)

Durable follow-up items surfaced by the Phase-1 broad whole-branch review (previously recorded only in the gitignored SDD ledger/task reports). All are tracked here so they survive the ledger:

- **FFI latent trap — `to_ffi_process_result_v2` hardcodes `key_consumed: false`** (`GV:presentation/ffi/conversions.rs:184-203`) while `ime_restore_to_raw_v2` (`GV:presentation/ffi/api.rs:757-761`) writes only 3 of the 4 out-param fields. Today this is safe only because callers (Swift `RustBridgeV2`) pre-initialize `out` before the call — a non-pre-initializing caller would observe a garbage/stale `key_consumed`. Phase-1 close added in-site invariant comments only; Phase 2 must make the 4th-field write unconditional (or formally freeze the pre-init contract in the FFI docs + a C-level test).
- **Golden corpus top-level profile-set assertion gap** (`GV:tests/golden_corpus_test.rs:605-632`): assert mode checks exact key sets *within* each profile but never checks `root`'s profile set — a stale or extra top-level profile object would pass. Add a `root` profile-set equality check when the corpus is rebuilt alongside the Phase-2 refactor.
- **`common_*chars` generated-file reintroduction**: Task 16's `manage_dict.py reverse_sync` re-added `common_2..8chars.txt`/`.bin` — dead in the v3 runtime (phonotactic-only detection since v2.0.11; referenced only by legacy README/GUIDE docs and the tool itself). This conflicts with `.release-notes/release_note_2.0.13.md:64-67`, which records those exact files as deleted. Phase-2 decision required (this entry is the durable rationale record): either remove them from the tracked tree, or document them explicitly as `manage_dict.py` tooling artifacts and reconcile the contradiction. Do NOT edit the historical release notes.
- ** special-char prefix residual**: the parenthesis/Shift-CapsLock shortcut line is marked `partial` at `:460` — Task 6 ported the shortcut-cluster portion but not the full prefix behavior. Phase 2: port the remainder (reference authority per the Task 6 report, `.superpowers/sdd/.../task-6-report.md`).
- **Bench-target rebuild**: `cargo bench` is blocked by stale pre-3.0 bench targets (`KeyEvent::text`, legacy FFI symbols `ime_init`/`ime_key`/`ime_free`, etc. — 55 compile errors), pre-existing at plan base `930b9e6` and still failing at Phase-1 head. Rebuild the Criterion benches alongside the Phase-2 refactor to restore the spec §4.3 perf gate.

**Benchmark Gate Amendment (Phase 1 close, broad review):** spec §4.3's benchmark gate (Global Constraints: `cargo bench` after Tasks 2/12/13, no regression beyond noise) is not independently runnable — `cargo bench` fails to compile at both base `930b9e6` and head due to the stale pre-3.0 bench targets above (pre-existing, **not** a Phase-1 regression). The gate was satisfied in substance by release-mode `process_key` timing peeks recorded per task instead: Task 12 ~0.51 µs/key, Task 13 ~0.5–1.2 µs/key (within run-to-run variance), Task 19 final 567.78 ns/key (`tieesng `) and 475.59 ns/key (`dduowc `), 100k iterations. Conclusion: core latency was stable within Phase 1 — no regression beyond noise across the port, well inside the <3 ms core budget. The full Criterion gate is deferred to Phase 2 with the bench-target rebuild backlog item above.

## Global Constraints

- Crate `goxviet-core` version → `3.0.0` (Task 1); no other Cargo dependency additions except `phf` reuse — no new crates.
- FFI: v2 surface ABI-stable. **Exception pinned by spec:** `FfiProcessResult_v2` may gain behavior (`key_consumed` populated) but **no struct layout change**; no new fields in `FfiConfig_v2` (audit decision: goxviet `instant_restore_enabled` already covers reference `english_auto_restore`; document deviation instead).
- Hot path (`process_key`/`on_key`): no new unconditional heap allocations; prefer fixed buffers (`[u8; N]`, `Option<String>` only on revert events, which are rare and small). The existing heap-backed `Result::send` stays as-is (out of scope).
- `RawInputBuffer` stays a **bounded ring** (`RAW_INPUT_CAPACITY = 64`) — do NOT copy reference's unbounded `Vec`. Deviation note goes in a doc comment.
- Every bug fix gets a failing regression test **before** the fix (`.rules`); table-driven preferred; tests live in `core/tests/port_*.rs`.
- Conventional Commits: `fix(core): …`, `feat(core): …`, `test(core): …`, `chore(core): …`, `docs(core): …`.
- Gates after EVERY task: `cd core && cargo fmt && cargo clippy -- -D warnings && cargo test`. After Tasks 2, 12, 13 additionally `cargo bench --hot_engine` if present else `cargo bench 2>/dev/null | tail -5` to eyeball `process_key` bench — no regression beyond noise.
- Conflict rule (spec §4.2): where ported behavior contradicts existing US1–US5 tests, prefer reference **only** when the reference test demonstrates a user-visible bug in goxviet's current behavior; otherwise keep goxviet behavior and record the deviation in `CHANGELOG.md [Unreleased] → Deviations`. Already-decided deviations: free-tone default stays `true` (GoxViet product decision); raw ring capacity stays 64.
- Reference anchors — locations in the reference implementation this plan cites (verify ranges with grep before editing; they are snapshot line numbers):
  `ref:engine/mod.rs` try_word_boundary_shortcut_with_char (:1497-1540), break-key handler (:931-965), DELETE/chained restore (:973-1131), revert-exactness/English-keep (:4898-5181), restore_to_raw (:8145-8198), telex_double captures (:1584-1603, :1667-1684), should_reset_pending_capitalize (:181-205), Result caps (:70-73), 3-vowel circumflex (:2465-2539), reverted_circumflex (:4775-4820), medial-W (:5333-5382), v-m-v-m (:5048-5073); `ref:engine/shortcut.rs` lowercase storage (:77-86), case-insensitive lookup (:257-272), chars-count (:313-336), tests (:898-965); `ref:data/telex_doubles.rs` (WORDS :4, contains :10028).

---

## Review Focus

Failure modes the spec implies that per-task tests must pin down (each line gets its test in the named task):

1. **Multi-byte triggers in shortcuts** — a trigger containing `đ/à/ơ` must backspace by *char* count, not UTF-8 bytes; expected: exactly the visible chars are deleted (Task 3).
2. **Max-length replacement boundary (255/256 chars)** — `count: u8` must never wrap to 0; expected: 256th char dropped, count = 255 (Task 2).
3. **Shift-typed symbols through restore paths** — `@ # %` (Shift+2/3/4) must survive ESC/break restores instead of reverting to `2 3 4`; expected: raw rebuild applies shift mapping (Task 8).
4. **Editing a restored word** — after backspace-restore, a *consonant* starts fresh, a *modifier* (tone/mark/stroke/remove) continues transforming the restored word; expected: `sow`+Sp+Bs+`w` → `sow`, `dd`+Sp+Bs+`d` → `đ` (Tasks 11, 12).
5. **Real English words that look like telex doubles** — `bass, poor, business, daddy, mass` stay unchanged in Telex mode; `buss, memee, hiss` revert to `bus, meme, his`; medial-`w` Vietnamese words like `banwfg` → `bằng` (Tasks 7, 10).
6. **Sentence-capitalize pending through neutral keys** — `.` then `"` then letter → capital expected; `.` then letter immediately → lowercase (Task 15).

---

### Task 1: Housekeeping — version 3.0.0, port checklist doc, `.rules` fixes

**Files:**
- Modify: `core/Cargo.toml` (`version = "2.0.0"` → `"3.0.0"`), `VERSION` (`2.0.15` → `3.0.0`), `.rules`, `CHANGELOG.md`
- Create:
- Delete (from working tree, already deleted): `.planning/*` tracked remnants, `.specify/*` (stage the deletions in this commit)

**Interfaces:**
- Produces: crate version 3.0.0 visible via `ime_get_version_v2`; the changelog checklist file other tasks cite.

- [ ] **Step 1: Restore the audited changelog into docs**

```bash
git show HEAD: \
  >
```
Prepend a note under the title: `> Trạng thái: PORT CHECKLIST cho Phase 1 (spec §4.1). Mỗi mục được gắn DONE/PORT/N-A trong plan .docs/plans/2026-10-04-phase1-engine-port.md.`

- [ ] **Step 2: Bump versions.** `core/Cargo.toml` → `3.0.0`. `VERSION` file → `3.0.0`. In `CHANGELOG.md`, ensure `## [Unreleased]` exists with sub-headings `### Ported from the reference implementation (Phase 1)` and `### Deviations` (empty bullets for now; tasks append entries).

- [ ] **Step 3: Fix stale `.rules`.** Replace `unified_engine.rs` / `presentation/ffi` module table row and `FFI/RustBridgeSafe` references with reality: core facade = `infrastructure/engine/mod.rs` (Phase 2 will split it); Swift FFI boundary = `Core/RustBridgeV2.swift` (still the ONLY raw-FFI place). Windows row: `C# Windows app (planned)` → `Windows TSF text service + Rust FFI core (planned — see .docs/features/platform/windows/, Phase 4)`.

- [ ] **Step 4: Verify build & no version-string tests break**

Run: `cd core && cargo test` — if any test asserts the version string (grep `2.0.0` in `core/tests`, `core/src/presentation/ffi`), update it to `3.0.0`. Also `grep -rn '"2\.0\.' core/src` and fix stale literals.

- [ ] **Step 5: Commit**

```bash
git add VERSION CHANGELOG.md .rules core/Cargo.toml core/Cargo.lock \
   .planning.specify
git commit -m "chore(core): align version to 3.0.0, restore port checklist, fix stale.rules"
```
(The `.planning`/`.specify` paths stage the user-approved deletions.)

---

### Task 2: Centralize u8 send-cap in `Result::send` / `Result::delete`

**Files:**
- Modify: `core/src/shared/types/types.rs` (`send` :120, `delete` :163 — cap at `u8::MAX`, matching ref:engine/mod.rs:70-73)
- Test: `core/tests/port_send_cap_test.rs` (create)

**Interfaces:**
- Produces: `Result::send(backspace: u8, chars: &[char])` guarantees `count <= 255`; all engine exit paths inherit the cap.

- [ ] **Step 1: Write the failing test**

```rust
//! reference: cap Result.send() count at u8::MAX.
use goxviet_core::shared::types::{Action, Result};

#[test]
fn send_caps_count_at_u8_max_not_wrapping_to_zero() {
    let chars = vec!['a'; 300];
    let r = Result::send(1, &chars);
    assert_eq!(r.action, Action::Send as u8);
    assert_eq!(r.count, u8::MAX, "count must clamp at 255, not truncate 256->0");
    assert_eq!(r.count as usize, 255);
    // safety: send() leaked a Vec of exactly `count` u32s — read then free via engine-free helper
    let slice = unsafe { std::slice::from_raw_parts(r.chars, r.count as usize) };
    assert!(slice.iter().all(|&c| c == 'a' as u32));
}
```
(`goxviet_core::shared::types::{Action, Result}` is the verified public path; `r.chars`/`r.count` fields are `pub`.)

- [ ] **Step 2: Run — expect FAIL** (`count == 44`, since 256-truncated path allocates min(MAX=256)→`256 as u8 == 0` — actually with 300 chars count = 256 → `256 as u8` wraps; assertion fails)

Run: `cd core && cargo test --test port_send_cap_test`

- [ ] **Step 3: Implement** — in `send` and `delete`: `let count = chars.len().min(u8::MAX as usize);` (send) and take-path clamps; add the same `.min(u8::MAX as usize)` to any `count as u8` conversion inside these two constructors. Leave existing call-site clamps (mod.rs ~:468/:489) — they become redundant but harmless; removing them is a Phase-2 cleanup.

- [ ] **Step 4: Run tests** `cargo test` — all green.
- [ ] **Step 5: Append CHANGELOG entry, commit**

```bash
git commit -am "fix(core): cap Result send/delete count at u8::MAX" -m "fix(core): cap result send count at u8::MAX"
```

---

### Task 3: Shortcut backspace by `chars().count()`, not byte length

**Files:**
- Modify: `core/src/features/shortcut.rs:335, :349` (`backspace_count: trigger.len()` → `trigger.chars().count() as u8`)
- Test: `core/tests/port_shortcut_case_test.rs` (create; extended in Task 4)

**Interfaces:**
- Produces: `ShortcutMatch.backspace_count` = display-char count; GV:features/shortcut.rs `try_match_for_method(&self, buffer: &str, key_char: Option<char>, is_word_boundary: bool, method: InputMethod) -> Option<ShortcutMatch>` unchanged in signature.

- [ ] **Step 1: Write the failing test**

```rust
//! Review focus: multi-byte triggers must backspace by chars, not bytes.
use goxviet_core::features::shortcut::{CaseMode, Shortcut, ShortcutTable, TriggerCondition};

#[test]
fn multibyte_trigger_backspaces_by_char_count() {
    let mut table = ShortcutTable::new();
    let mut s = Shortcut::new("dà", "X"); // "dà" = 3 bytes, 2 chars
    s.condition = TriggerCondition::OnWordBoundary;
    s.case_mode = CaseMode::Exact;
    assert!(table.add(s));
    let m = table
        .try_match("dà", Some(' '), true)
        .expect("boundary match");
    assert_eq!(m.backspace_count, 2, "must count chars, not bytes");
    assert_eq!(m.output, "X ");
}
```
(If struct fields are not `pub`, adapt using the existing builder methods in `core/src/features/shortcut.rs` — read lines 28–120 first and mirror how current tests in `core/tests/` construct shortcuts, e.g. grep `Shortcut::new` under `core/tests`.)

- [ ] **Step 2: Run — expect FAIL** (`backspace_count == 3`). `cd core && cargo test --test port_shortcut_case_test`
- [ ] **Step 3: Implement** the two-line fix.
- [ ] **Step 4: Run full suite green.**
- [ ] **Step 5: CHANGELOG + commit** `fix(core): count shortcut trigger backspaces in chars not bytes`

---

### Task 4: Case-insensitive trigger storage + MatchCase default + ext-FFI wiring

reference: triggers stored lowercase, lookup case-insensitive, `CaseMode::MatchCase` default transforms output. GV currently stores original case + matches case-sensitively (`GV:features/shortcut.rs:79, :82, :283`), and `ime_add_shortcut_ext_v2` accepts `case_mode` but never lowercases the trigger → MatchCase inert.

**Files:**
- Modify: `core/src/features/shortcut.rs` (`Shortcut::new` :77-86, `lookup`/`lookup_for_method` :269-300, `add` dedupe/sort keys), `core/src/presentation/ffi/api.rs:567-585` (lowercase trigger when building), flip existing assertion `:790-794` (in-file unit test expecting "VN" NOT to match)
- Test: `core/tests/port_shortcut_case_test.rs` (extend)

**Interfaces:**
- Produces: `Shortcut::new` stores `trigger.to_lowercase()`, default `case_mode: CaseMode::MatchCase`; lookup lowercases buffer (`let buffer_lower = buffer.to_lowercase();`). `apply_case(&str trigger, &str replacement, CaseMode) -> String` already exists (GV:361-386) — reused, unchanged.

- [ ] **Step 1: Write failing tests** (append to `port_shortcut_case_test.rs`)

```rust
#[test]
fn uppercase_input_matches_lowercase_trigger() {
    let mut table = ShortcutTable::new();
    let mut s = Shortcut::new("vn", "Việt Nam");
    s.condition = TriggerCondition::OnWordBoundary;
    s.case_mode = CaseMode::Exact; // isolate lookup behaviour from case transform
    table.add(s);
    assert!(table.try_match("VN", Some(' '), true).is_some());
    assert!(table.try_match("Vn", Some(' '), true).is_some());
}

#[test]
fn match_case_mode_transforms_output() {
    let mut table = ShortcutTable::new();
    table.add({
        let mut s = Shortcut::new("sig", "Trân trọng");
        s.condition = TriggerCondition::OnWordBoundary;
        s.case_mode = CaseMode::MatchCase;
        s
    });
    assert_eq!(table.try_match("SIG", Some(' '), true).unwrap().output, "TRÂN TRỌNG ");
    assert_eq!(table.try_match("Sig", Some(' '), true).unwrap().output, "Trân trọng ");
    assert_eq!(table.try_match("sig", Some(' '), true).unwrap().output, "Trân trọng ");
}
```

- [ ] **Step 2: Run — expect FAIL** (first lookup returns None).
- [ ] **Step 3: Implement** per `ref:engine/shortcut.rs` :77-86 + :257-272: lowercase on store; lowercased compare in both lookups; sorted trigger list stays lowercase; `add()` collision detection compares lowercase. Flip the in-file unit test at :790-794 to now assert the match (and update its doc comment). Fix `api.rs` ext path: `trigger: trigger_str.to_lowercase()`.
- [ ] **Step 4: Run full suite.** Any pre-existing goxviet test that *depends* on case-sensitivity failing → apply conflict rule: check if it models a GoxViet product decision (search its origin in CHANGELOG US-items); if not, update to reference semantics. Record each flipped test in the commit message.
- [ ] **Step 5: CHANGELOG + commit** `feat(core): case-insensitive shortcut triggers with MatchCase`

---

### Task 5: Port multi-line shortcut regression tests

Engine already preserves `\n` (audit: `GV:features/shortcut.rs` escape/unescape + roundtrip). This task ports reference's 5 multiline vectors as goxviet tests and fixes whatever they expose.

**Files:**
- Test: `core/tests/port_shortcut_multiline_test.rs` (create)
- Reference:

**Interfaces:**
- Consumes: Task 3 (char-count) + Task 4 (MatchCase) results. Produces: committed vectors (used again in Phase 2 golden corpus).

- [ ] **Step 1: Read**, then write the equivalent table:

```rust
//! reference multi-line shortcut replacement vectors.
use goxviet_core::features::shortcut::{CaseMode, Shortcut, ShortcutTable, TriggerCondition};

fn table(trigger: &str, replacement: &str) -> ShortcutTable {
    let mut t = ShortcutTable::new();
    let mut s = Shortcut::new(trigger, replacement);
    s.condition = TriggerCondition::OnWordBoundary;
    s.case_mode = CaseMode::MatchCase;
    t.add(s);
    t
}

#[test]
fn multiline_replacement() {
    let t = table("addr", "123 Nguyễn Huệ\nQuận 1\nTP.HCM");
    assert_eq!(t.try_match("addr", Some(' '), true).unwrap().output,
        "123 Nguyễn Huệ\nQuận 1\nTP.HCM ");
}
#[test]
fn multiline_preserves_newlines() {
    let s = Shortcut::new("sig2", "Dòng 1\nDòng 2\nDòng 3");
    assert!(s.replacement.contains('\n'));
}
#[test]
fn multiline_case_matching_upper() {
    let t = table("sig", "Trân trọng\nNguyễn Văn A");
    assert_eq!(t.try_match("SIG", Some(' '), true).unwrap().output,
        "TRÂN TRỌNG\nNGUYỄN VĂN A ");
}
#[test]
fn multiline_titlecase_leaves_later_lines() {
    let t = table("sig", "Trân trọng\nNguyễn Văn A");
    assert_eq!(t.try_match("Sig", Some(' '), true).unwrap().output,
        "Trân trọng\nNguyễn Văn A ");
}
#[test]
fn single_newline_replacement() {
    let t = table("br", "\n");
    assert_eq!(t.try_match("br", Some(' '), true).unwrap().output, "\n ");
}
```

- [ ] **Step 2: Run** `cargo test --test port_shortcut_multiline_test` — fix any failures within shortcut.rs ONLY if caused by Task 3/4 interaction (e.g. `\n`-upper invariance); if all pass, that is a valid outcome (test-only port).
- [ ] **Step 3: CHANGELOG note + commit** `test(core): port reference multiline shortcut vectors`

---

### Task 6: Word-boundary shortcuts fire on punctuation & Enter + break-key prefix

GV fires `try_word_boundary_shortcut` on SPACE only (`GV:infrastructure/engine/mod.rs:659`); reference fires on any break key incl. ENTER, appends the trigger char only for space.

**Files:**
- Modify: `core/src/infrastructure/engine/mod.rs` — refactor `try_word_boundary_shortcut` (:1897) into `try_word_boundary_shortcut_with_char(trigger_char: char) -> Result` (space → `Some(' ')`, punct/enter → `None`, per the reference's comment: platform types punctuation itself); call it from the break-key path (:766-835, incl. RETURN/ENTER keys:36/76) and keep SPACE path using it with `' '`; also accumulate break chars into `shortcut_prefix` on the break path (check `try_break_char_shortcut` :1867-1895 — likely already at parity, verify).
- Test: `core/tests/port_shortcut_boundary_test.rs` (create)

**Interfaces:**
- Produces: engine method `fn try_word_boundary_shortcut_with_char(&mut self, trigger_char: char) -> Result` (private). Consumes Task 3/4 lookup.

- [ ] **Step 1: Write failing test**

```rust
//! reference: word-boundary shortcuts fire on punctuation/Enter, not only Space.
use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;

fn engine_with_shortcut(trigger: &str, replacement: &str) -> Engine {
    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);
    // shortcuts_enabled defaults to true (mod.rs:138/309) — no extra call needed
    let s = Shortcut::new(trigger, replacement); // OnWordBoundary by default
    assert!(e.shortcuts_mut().add(s));
    e
}
```
(imports: `use goxviet_core::features::shortcut::Shortcut;`)

```rust
#[test]
fn boundary_shortcut_fires_on_period() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko."), "không.");
}
#[test]
fn boundary_shortcut_fires_on_enter() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko\n"), "không\n");
}
#[test]
fn space_trigger_still_appends_space() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko "), "không ");
}
```

- [ ] **Step 2: Run — expect FAIL** (`ko.` stays `ko.` — no match on period).
- [ ] **Step 3: Implement** — port semantics into GV: the function may fire from both `on_key` break branch and SPACE branch; guard `has_non_letter_prefix` and empty-buffer-without-prefix exactly as the reference (:1501-1512). Keep `word_history` push/clearing behavior of GV's existing space path (do NOT change commit flow — space path must keep its `check_and_restore_english_at_boundary` ordering at :641-659: English check BEFORE shortcut).
- [ ] **Step 4: Full suite green; bench peek.**
- [ ] **Step 5: CHANGELOG + commit** `feat(core): fire word-boundary shortcuts on punctuation and Enter`

---

### Task 7: Revert-exactness base — telex_double_raw capture + ESC semantics + English-keep at boundary

This is the big cluster: reference tracks the exact raw string before a telex revert (`telex_double_raw` + len, captures at :1584-1603 & :1667-1684), uses it in `restore_to_raw` (:8145-8198, incl. restore-after-revert even when no active transform), and gates auto-restore with: telex-doubles whitelist lookup (:4898-4919), keep-displayed if buffer valid-English/keep.dic (:4947-4969), ss/ff final check (:4974-5008), `had_mark_revert`/`had_circumflex_revert`/`ends_with_double_modifier` guards (:5128-5181). Go to tests first.

**Files:**
- Test: `core/tests/port_revert_keep_english_test.rs` (create)
- Modify (after seeing failures): `core/src/infrastructure/engine/mod.rs`, `state/restore.rs`, fields per equivalents

**Interfaces:**
- Produces (decided by outcomes): `had_mark_revert: bool`, `telex_double_raw: Option<String>`, `telex_double_raw_len: usize` fields on `Engine`; `restore_to_raw` prefers stored base. Consumes Task 2 caps.

- [ ] **Step 1: Write the battery** — one table test per reference vector, expected values verbatim from reference tests (open each reference before asserting):

```rust
//! reference revert-exactness cluster: /off-ESC, hiss,
//! dict-priority, business/lowpass, buss, memee.
//! References:,:5128-5181;
//! english_auto_restore_test.rs:763-767.
use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;

fn telex() -> Engine {
    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);
    e
}

#[test] fn off_esc_restore()      { assert_eq!(type_word(&mut { let mut e = telex(); e.set_esc_restore(true); e }, "off\x1b"), "off"); }
#[test] fn bass_esc_restore()     { assert_eq!(type_word(&mut { let mut e = telex(); e.set_esc_restore(true); e }, "bass\x1b"), "bass"); }
#[test] fn aww_esc_restore()      { assert_eq!(type_word(&mut { let mut e = telex(); e.set_esc_restore(true); e }, "aww\x1b"), "aww"); }
#[test] fn hiss_space_keeps_his() { assert_eq!(type_word(&mut telex(), "hiss "), "his "); }
#[test] fn buss_space_keeps_bus() { assert_eq!(type_word(&mut telex(), "buss "), "bus "); }
#[test] fn loss_space_keeps_los() { assert_eq!(type_word(&mut telex(), "loss "), "los "); }
#[test] fn memee_space_keeps_meme(){ assert_eq!(type_word(&mut telex(), "memee "), "meme "); }
#[test] fn mass_space_restores()  { assert_eq!(type_word(&mut telex(), "mass "), "mass "); }
#[test] fn business_stays()       { assert_eq!(type_word(&mut telex(), "business "), "business "); }
#[test] fn lowpass_stays()        { assert_eq!(type_word(&mut telex(), "lowpass "), "lowpass "); }
```

- [ ] **Step 2: Run.** Record pass/fail per vector — passes are DONE-evidence (note in CHANGELOG Deviations table), failures are the port targets. Expect most to fail.
- [ ] **Step 3: Implement in two commits.**
  (a) **telex-doubles data port**: copy → `core/src/data/telex_doubles.rs`; replace reference header comment; expose `pub fn contains(word_lower: &str) -> bool` (binary search, same algorithm); register `mod telex_doubles;` in `core/src/data/mod.rs`; unit tests: `contains("poor")`, `contains("daddy")`, `!contains("zzqq")`. Commit `feat(core): add telex-doubles English whitelist`.
  (b) **revert-state port**: add fields `had_mark_revert`, `telex_double_raw: Option<String>`, `telex_double_raw_len`, `had_any_transform` + capture sites (mirror :1584-1603 ww→w & :1667-1684 ddd→dd: capture BEFORE revert), `ends_with_double_modifier()`, `is_raw_input_valid_english()`; integrate into `check_and_restore_english_at_boundary` (GV:4470+) the decision ladder from :4898-5008 & :5128-5181: (i) if telex revert happened, build candidate from `telex_double_raw`+subsequent and check `telex_doubles::contains` + `english_dict` + `keep_english` → keep DISPLAYED buffer form, not raw; (ii) `had_mark_revert` + short raw (≤4) + last-two keys equal `r` → keep; (iii) `is_buffer_invalid_vietnamese` equivalent — goxviet uses phonotactic+dict scoring: reuse `language_decision` adapters, do NOT port reference's bespoke validator wholesale. `restore_to_raw`: use stored base + don't early-exit when transform already reverted. Commit `fix(core): keep displayed English after telex revert and restore exact raw on ESC`.
- [ ] **Step 4: Full suite green.** Any pre-existing GV test now failing (e.g. double-tone tests asserting raw restore): resolve per conflict rule with a *behavior-diff note* in commit body; reference wins on user-visible English-word bugs, GoxViet's explicit-Vietnamese-tone guard (GV:4590-4619) is RETAINED.
- [ ] **Step 5: CHANGELOG + bench peek + commit** (already two commits; final `git commit --amend`-free follow-up if docs changed).

---

### Task 8: Shift bit in `RawInputBuffer` — symbols survive restore

reference stores `(key, caps, shift)` (`key_to_char_ext`); GV ring stores `(u16, bool)` (`GV:shared/buffer/raw_input_buffer.rs:51, :90, :115`), so `@ # $` built via Shift re-restore as `2 3 4`.

**Files:**
- Modify: `core/src/shared/buffer/raw_input_buffer.rs` (entry → `(u16, bool, bool)`; `push(key, caps, shift)`, `pop() -> Option<(u16,bool,bool)>`, `as_slice`, iterator item), all call sites (`infrastructure/engine/mod.rs` push/pop/iter sites, `state/restore.rs`, `state/history.rs`), rebuild paths use `utils::key_to_char_ext(key, caps, shift)` (exists, GV:utils.rs:17)
- Test: `core/tests/port_raw_shift_test.rs` (create)

**Interfaces:**
- Produces: `RawInputBuffer::push(&mut self, key: u16, caps: bool, shift: bool)`; `pop() -> Option<(u16, bool, bool)>`; capacity unchanged (64 — record as documented deviation from reference unbounded Vec).

- [ ] **Step 1: Write failing test** — type `@` via `on_key_ext(KEY_2, false, false, true)`, then space-break + backspace-restore flow; expected screen keeps `@`. Also ESC after `a@` transform: assert `"a@"` restored not `"a2"`.

```rust
//! Review focus: shift-typed symbols survive restore/ESC paths.
use goxviet_core::data::keys;
use goxviet_core::engine::Engine;

#[test]
fn shift_symbol_survives_esc_restore() {
    let mut e = Engine::new();
    e.set_method(0); e.set_enabled(true); e.set_esc_restore(true);
    e.on_key_ext(keys::A, false, false, false);      // a → buffer 'a' (no transform alone → committed to screen as 'a')
    e.on_key_ext(keys::D, false, false, false);      // d
    e.on_key_ext(keys::D, false, false, false);      // dd → đ (transform happened)
    let r = e.on_key_ext(keys::N2, false, false, true); // shift+2 → '@' (N2 is the key const char_to_key maps '2' to)
    // ... apply r to a local screen string like utils::type_word does (copy the small helper or use on_key_ext + manual apply)
    // then ESC: expect screen "a@đ"→ ESC rebuild "add@" — pin exact expectation from reference behavior:
    // reference: raw rebuild with shift bit yields "add@" (dd raw preserved) — assert final rebuilt string equals "add@".
}
```
(Executor: open + `utils::key_to_char_ext` and pin the exact expected string; the invariant is: **no shift-symbol key ever re-materializes as its base digit**.)

- [ ] **Step 2: Run — expect FAIL** (restore emits `2`).
- [ ] **Step 3: Implement** the tuple change, compiler-guided through all call sites; when pushing from `on_key` (non-ext), pass `shift = caps` fallback consistent with reference (`on_key` treats `caps || shift` — see GV:587).
- [ ] **Step 4: Full suite green; clippy.**
- [ ] **Step 5: CHANGELOG + commit** `fix(core): preserve shift flag in raw input history so symbols survive restores`

---

### Task 9: Alternating v-m-v-m keep — `herere → here`, `therere → there`

**Files:**
- Modify: `core/src/infrastructure/engine/mod.rs` (inside boundary restore decision; logic: detected V-M-V-M + tone marks alternating → output DISPLAYED buffer (one mark reverted), not raw)
- Test: extend `core/tests/port_revert_keep_english_test.rs`

**Interfaces:** Consumes Task 7 revert flags. Produces: `fn is_alternating_mark_pattern(&self) -> bool` (private, on Engine).

- [ ] **Step 1: Failing test**

```rust
#[test] fn herere_keeps_here()   { assert_eq!(type_word(&mut telex(), "herere "), "here "); }
#[test] fn therere_keeps_there() { assert_eq!(type_word(&mut telex(), "therere "), "there "); }
```

- [ ] **Step 2: Run — expect FAIL.**
- [ ] **Step 3: Port** verbatim logic (V-M-V-M scan over buffer keys), hook at the same ladder position (before raw-restore fallback, after dict checks).
- [ ] **Step 4: Suite green.**
- [ ] **Step 5: commit** `fix(core): keep displayed form for alternating v-m-v-m revert words`

---

### Task 10: Medial-W Vietnamese skip — `banwfg → bằng`

**Files:**
- Modify: `core/src/infrastructure/engine/mod.rs` English-detection path (W after a vowel + consonant-coda pattern ⇒ treat as Vietnamese horn attempt, skip raw restore)
- Test: append to `core/tests/port_revert_keep_english_test.rs`:

```rust
#[test] fn banwfg_is_vietnamese() { assert_eq!(type_word(&mut telex(), "banwfg "), "bằng "); }
```
plus a regression guard copied verbatim from the existing passing vector in `core/tests/foreign_consonants_test.rs` (the `test_w_at_word_start_is_literal…` case — keep its exact input/expectation) so the port does not regress word-start literal-w behavior.

- [ ] **Step 1: Run new test — expect FAIL** (`banwfg ` restores to raw `banwfg `).
- [ ] **Step 2: Port** medial-W skip into the boundary/mid-word restore decision.
- [ ] **Step 3: Full suite green — `foreign_consonants_test.rs` MUST stay green.**
- [ ] **Step 4: CHANGELOG + commit** `fix(core): do not auto-restore Vietnamese words with medial w`

### Task 11: Edit-after-restore state machine ()

Add `restored_pending_clear: bool`, `restored_is_ascii: bool`, `auto_capitalize_used` re-pending + `re_detect_last_transform()` + `re_detect_pending_u_horn()` (:973-993, :1078-1131, :4590-4648) to GV restore-on-backspace path (`GV:mod.rs:848-879`), replacing GV's blunt `invalidate_last`-on-any-key at :925-928 where reference semantics apply.

**Files:** Modify `core/src/infrastructure/engine/mod.rs`; Test `core/tests/port_edit_after_restore_test.rs` (create)

- [ ] **Step 1: Failing tests**

```rust
//! reference stroke-after-restore, -chain prereq, horn, 'sow'.
use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;

#[test] fn stroke_after_space_backspace() {
    let mut e = telex();
    assert_eq!(type_word(&mut e, "dd d"), "đ"); // dd→đ Sp Bs d→đ again
}
#[test] fn repeated_modifier_after_restore_reverts() {
    assert_eq!(type_word(&mut telex(), "sow w"), "sow");  // sow→sơ Sp Bs restores 'sơ'; then w reverts to 'sow'
}
#[test] fn horn_reappears_after_restore() {
    assert_eq!(type_word(&mut telex(), "duow c"), "dươc");
}
```
(If `type_word` semantics differ for the space flow, mirror `word_history_test.rs` style: drive `keys::DELETE` manually — copy that file's helpers.)

- [ ] **Step 2: Run — expect FAILs.**
- [ ] **Step 3: Implement** per reference excerpts (restored_pending_clear armed on history-pop restore; cleared by next key; consonant→clear buffer first, modifier→keep restored buffer; ASCII-only restore clears on any letter; re_detect_* rebuild `last_transform`/`pending_u_horn` from restored buffer exactly as :4590-4648).
- [ ] **Step 4: Suite green — word_history_test.rs & backspace_spec_compliance_test.rs especially.**
- [ ] **Step 5: commit** `fix(core): restored words remain editable by modifiers`

### Task 12: Chained multi-word restore + break-key retention + restore-on-break (/131, dd.)

**Files:** Modify `core/src/infrastructure/engine/mod.rs` (DELETE path :848-880 re-arm per :1078-1099; break path :766-835 push history + `spaces_after_commit = 1` + punct-vs-navigation rule + `try_auto_restore_on_break` per :931-965, :8111-8143); Test `core/tests/port_break_and_chain_test.rs` (create)

- [ ] **Step 1: Failing tests**

```rust
#[test] fn break_then_backspace_then_tone() {
    assert_eq!(type_word(&mut telex(), "ddu. f"), "Đu.ù "); // EXACT expected (ref:bug_reports_test.rs:2143-2152): "ddu."+Bs+"f" ⇒ "đù"
}
#[test] fn chained_multiword_restore() {
    // "dươc vẫn " → 5×DELETE → "j" ⇒ "được"
    let mut e = telex();
    let _ = type_word(&mut e, "duocf vẫn ");
    // drive DELETE five times applying results to screen (mirror word_history_test helper), then "j"
    // assert screen ends with "được"
}
#[test] fn standalone_dont_break_to_dd() {
    assert_eq!(type_word(&mut telex(), "dd."), "Đ."); //: Đ stays, not DD.
}
```
(Pin exact expectations by RUNNING the same sequences against the reference: compile a tiny scratch — or read the reference tests' asserted strings at cited lines. Do not guess.)

- [ ] **Step 2: Run — expect FAIL.**
- [ ] **Step 3: Implement** both paths per reference anchors; navigation keys (TAB/RETURN/arrows) clear history; `;` `,` `.` increment the spaces counter.
- [ ] **Step 4: Suite green; bench peek (extra pop loops are O(1) ring ops).**
- [ ] **Step 5: commit** `fix(core): chained backspace restore across break keys`

### Task 13: Circumflex revert cluster (`oow→ôư`, `eee→phee→phê`, `totoo`-keep)

Add `had_circumflex_revert: bool`, `reverted_circumflex_key: Option<u16>`, `had_vowel_triggered_circumflex: bool` + extended-vowel-after-revert rules (:4775-4820) to GV transform path.

**Files:** Modify `core/src/infrastructure/engine/mod.rs` (+ `transform/` submodule as needed); Test `core/tests/port_circumflex_revert_test.rs`

- [ ] **Step 1: Failing tests** — vectors straight from ref:engine_test.rs:384-532 + release item: `oow` → `ôư`; `meee`+DELETE×5+`phee` → `phê`; `totoo`+space keeps `toto`; `eee`-delete-`phee` case; assert exact strings from reference test file citations.
- [ ] **Step 2: Run — expect FAIL.**
- [ ] **Step 3: Implement** — three fields, capture on circumflex-revert sites, and in mark/extended-vowel handlers allow the reverted vowel key to start a NEW circumflex pair. Also add `had_mark_revert`-driven `pending_mark_revert_pop` ONLY if the `totoo` case requires it (minimal port; note in commit).
- [ ] **Step 4: Suite green — telex_circumflex_vowel_tone_block_test.rs MUST stay green (it covers DONE tafoo guard).**
- [ ] **Step 5: commit** `fix(core): valid extended-vowel transforms after circumflex revert`

### Task 14: Three-vowel backward circumflex — `xuất/buồm/muốn` + `hojpow → hợp` + `dataad` guard + `booofng` verification

**Files:** Modify `core/src/infrastructure/engine/mod.rs` backward-circumflex region (:1561-1609) per exceptions; Test `core/tests/port_circumflex_3vowel_test.rs`

- [ ] **Step 1: Tests** — from reference: `xuata`→`xuất`, `buomfsm`/`muons` family (read comment block for exact vectors, incl. its cases), plus verification vectors `hojpow`→`hợp`, `dataad`→`data`-family, `booofng`→`boòng`. Run FIRST: hojpow/dataad/booofng may pass (DONE-UNCERTAIN); keep passing ones as regression tests regardless.
- [ ] **Step 2: Run — record failures; failing ones drive implementation.**
- [ ] **Step 3: Implement** only what fails: extend GV backward-circumflex to 3-vowel nucleus cases per reference exception table; do not port DelayedCircumflex Transform variant unless a test demands it (goxviet circumflex is immediate — likely DONE by existing paths; verify).
- [ ] **Step 4: Suite green.**
- [ ] **Step 5: commit** `fix(core): backward circumflex for three-vowel words xuất/buồm/muốn` (adjust subject to what actually got ported)

### Task 15: skip_w→ư at all positions + pending-capitalize neutral keys + shortcut-after-clear retype

Three small independent engine tweaks — one task, three commits.

- [ ] **15a skip_w:** change `GV:mod.rs:2007` `if self.skip_w_shortcut && self.buf.is_empty()` → unconditional skip when `skip_w_shortcut`, keeping horn path (`ow→ơ`, `uw→ư`) alive. Test `core/tests/port_skip_w_test.rs`: set `skip_w` true: `nhw`→`nhw` (no ư), `tfowr`→`tơ`? — mirror reference test file vectors; `ow→ơ`, `uw→ư` still work. Commit `fix(core): skip_w option blocks w→ư mid-word`.
- [ ] **15b capitalize neutral keys:** port `should_reset_pending_capitalize` into GV punct handler :626-629 — quotes/parens/brackets/tab do NOT cancel pending capitalization; add `auto_capitalize_used` re-pending on DELETE. Test: `."v` flow → `."V`? — pin from reference test; assert neutral keys keep pending, plain letters after non-punctuation still lowercase. Commit `fix(core): neutral keys preserve pending auto-capitalise`.
- [ ] **15c shortcut retype after clear:** reset `has_non_letter_prefix = false` when a letter starts typing into an empty buffer (:1133 — GV letter path ~:1050 lacks it; GV:902 already clears elsewhere — verify which path the reference fix guards, port minimally). Port the 3 reference vectors from `ref:core/tests/integration_test.rs:3598-3679`. Commit `fix(core): shortcuts fire again after clear-all and retype`.

### Task 16: Dictionary data — `đoòng`/`sơn đoòng` + verify `lwu`/`moef`/`nurses`

- [ ] **Step 1:** `./scripts/manage_dict.py add đoòng` and `add "sơn đoòng"` (compound → follow script's compound convention; check `manage_dict.py --help` + existing entries for multiword). `./scripts/manage_dict.py sync`.
- [ ] **Step 2: Failing/verification tests** in `core/tests/port_dict_data_test.rs`: `gooongf`-style: `ddoowfng` → `đoòng` (verify encoding from `dictionary_vietnamese_test.rs:1029-1031` conventions), `lwu`→`lưu` flow, `moef`→`moè`? (reference: says `moef` → "mè"? — the item says huyền on oe ⇒ read reference commit test at citation), `nurses ` stays `nurses ` in Telex (region + auto-restore). Run to classify DONE vs PORT; implement only real failures using reference anchors.
- [ ] **Step 3:** full suite green → commit `feat(core): extend VN dictionary with đoòng compounds; pin lwu/moef/nurses vectors`.

### Task 17: FFI correctness — `key_consumed` in basic process + deviation docs

Audit finding: `ime_process_key_v2` never writes `key_consumed` (hardcoded false, `GV:presentation/ffi/api.rs:186-190`, `conversions.rs:193/201`) while `_ext` does. reference exposes the flag on every call. Platforms using basic API can double-type a consumed trigger.

- [ ] **Step 1: Failing test** in `core/tests/port_ffi_result_test.rs` (Rust-side, call the extern fns through `goxviet_core::presentation::ffi::api::*` or existing test pattern in di_container_test.rs): process `'a'` after a transform-consuming sequence via `ime_process_key_v2` → out-param `key_consumed == true` where engine `flags & 0x01` set.
- [ ] **Step 2: FAIL.**
- [ ] **Step 3: Implement** — populate `key_consumed` in conversions for the basic path (engine already tracks `send_consumed` flag at GV:1097/1889). NO struct layout change. Swift side: `RustBridgeV2.swift` struct already mirrors 4 fields — verify field order unchanged (ABI size test passes).
- [ ] **Step 4: cargo test; ABI assertion test green.**
- [ ] **Step 5: commit** `fix(ffi): populate key_consumed in ime_process_key_v2 out-param` + add CHANGELOG Deviations lines: english_auto_restore≡instant_restore_enabled (no new FFI field), free_tone default stays true, raw ring capacity 64.

### Task 18: Golden corpus for Phase 2

- [ ] **Step 1: Create** `core/tests/golden_corpus_test.rs`: a `const SEQUENCES: &[&str]` (≥150 entries: all /212/167/ vectors from this plan + the vector tables in `double_tone_english_test.rs`, `esc_restore_test.rs`, `word_history_test.rs`, `dictionary_vietnamese_test.rs` sample 60 + `telex_circumflex_vowel_tone_block_test.rs` + `auto_capitalise_test.rs`), run through `type_word` with a fixed Engine (Telex, defaults identical to `Engine::default()` config snapshot), compare against `core/tests/data/golden_phase1.json`.
- [ ] **Step 2: Generate:** run test with env `GOLDEN_UPDATE=1` (test code: when env set, write file instead of assert) — commit the generated JSON as truth.
- [ ] **Step 3:** run normally → PASS. `cargo test` full suite green.
- [ ] **Step 4: commit** `test(core): capture phase-1 golden output corpus for phase-2 refactor`

### Task 19: Phase 1 close-out — checklist classification write-back

- [ ] **Step 1:** Open; annotate every →143 line as `- ✅ DONE (pre-existing)`, `- ✅ PORTED (Phase 1: <task>)`, `- ✅ PORTED (cluster: reference #NNN)`, `- ⏭ macOS (Phase 3)`, `- ⏭ N/A (reason)`. Use this plan's audit tables as source.
- [ ] **Step 2:** `cargo test` + `cargo bench` final gate; record bench numbers in commit body.
- [ ] **Step 3: commit** `docs(core): finalize port checklist classification (Phase 1 complete)`

---

## Self-Review Notes (completed at write time)

- Spec §4.1 clusters covered: multiline (T5), restore cluster (T7/9/10/11/12/13/14), dictionary (T16), send-cap (T2), shortcut subsystem (T3/4/6/15c), skip_w (T15a), FFI (T17); audit-discovered structural gaps beyond the changelog window included: smart-case, boundary, pending-cap, telex_doubles, shift-bit, edit-after-restore.
- Out of this plan by design (spec-allocated elsewhere): US-item regressions already DONE (30 items), `x-unikey` (reference-only), all macOS Phase 3 items, all Phase 2 refactor, Windows.
- Deviations requiring no code: free-tone default, ring capacity, instant_restore naming — documented in T17 Step 5.
