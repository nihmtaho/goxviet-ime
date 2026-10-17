# Phase 3.1 — Live Double-Tone English Correction Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** When a user types an English word containing a doubled Telex tone-marker consonant (`ss`/`ff`/`rr`/`xx`/`jj`), the engine corrects it **live at the next keystroke** instead of only at the word boundary (SPACE).

**Architecture:** The correction logic already exists and is qualified by dictionaries/phonotactic (`core/src/infrastructure/engine/restore/english.rs`). Today it is only *triggered* at word boundary (`restore/boundary.rs:94`). This phase adds a live trigger in the key-handling path: after each keystroke, when the raw input contains a doubled tone-marker consonant, attempt the same double-tone correction immediately and rewrite buffer + raw input consistently so backspace/ESC/restore stay coherent. Core-only — no Swift, no FFI surface change.

**Observed behavior contract** (both engines driven keystroke-by-keystroke via `on_key_ext` on this machine):

| Input (no space) | After final keystroke | At SPACE |
|---|---|---|
| `dissp` | ✅ `disp` (currently ❌ `dissp`) | `disp ` (already correct today) |
| `inffer` | ✅ `infer` (currently ❌ `inffer`) | `infer ` (already correct today) |

**Tech Stack:** Rust (core engine, Clean Architecture layers unchanged).

**Spec:** `.docs/specs/2026-10-04-the-next-goxviet-engine-design.md` §2 (goals/non-goals), §3 (constraints), §5 (core). Phase 3.1 is inserted between Phase 3 and Phase 4 in the spec roadmap (Task 3 of this plan updates the roadmap).

## Global Constraints

- Hot path: <3 ms/key, **no heap allocations in `process_key`'s common path** — the live check must be pre-gated by a cheap scan (contains `ss|ff|rr|xx|jj`) so single-letter typing allocates nothing.
- Golden corpus (`core/tests/golden_corpus_test.rs`) stays byte-identical; full `cd core && cargo test` green after every commit; `cargo fmt` + `cargo clippy` clean.
- FFI v2 ABI untouched (`ime_*_v2` surface stable); no Swift changes; no panic across any boundary.
- **No mention of the reference implementation** (directory names, project names, or the word "reference" as provenance) in any new or modified line, test name, comment, commit message, or doc. This is a hard user requirement for this phase.
- Conventional Commits, scope `core`/`docs`. Branch: continue `feat/the-next-goxviet-engine`.
- Scope = doubled **tone-marker consonants in Telex only** (s/f/r/x/j). VNI (digit tones), double-vowel marks (`oo`/`ee`/`aa`), stroke `dd`, and the broader English-typing audit are explicitly out of scope.

## Review Focus

1. **False live-corrections on Vietnamese-intended words** — a real double-consonant English word (`offer`, `differ`) or a valid Vietnamese syllable must never be collapsed mid-word; the golden corpus + existing `double_tone_english_test.rs` are the regression net, plus the explicit negative cases in Task 1.
2. **Post-correction state coherence** — after a live correction rewrites buffer+raw, subsequent backspace, ESC-restore, soft-backspace, and SPACE must not desync display from buffer (Task 1 pins `dissp` → live `disp` → backspace → ESC).
3. **Hot-path cost** — the live attempt must not run (and must not allocate) for ordinary typing; only when a doubled tone-marker pattern is present in raw input (Task 2 step: verify with a per-keystroke allocation-free path by construction; clippy + existing latency benches stay green).
4. **Correction timing shift** — live firing changes how many backspaces the result carries vs the old boundary-only path; the macOS layer applies backspaces from the same `Result`, so Task 2 must keep boundary behavior byte-identical for every case the boundary path already corrects (existing boundary tests must not change).
5. **Interaction with English auto-restore** — a live-corrected word that the user keeps typing (`dispx`) must behave sanely (stays literal; pinned in Task 1).

---

### Task 1: Behavior-contract tests (RED)

**Files:**
- Create: `core/tests/double_tone_live_test.rs`
- Test helper: reuse the per-keystroke observation pattern from `core/tests/double_tone_english_test.rs` (`char_to_key` + display accumulation; add a `type_and_observe(keystrokes: &str) -> Vec<String>` helper returning the display after each keystroke instead of only after SPACE).

**Interfaces:**
- Consumes: `goxviet_core::engine::Engine::on_key_ext(key, caps, ctrl, shift)`, `goxviet_core::data::keys::SPACE` (same as existing test).
- Produces: nothing (tests only) — but defines the contract Task 2's implementation must satisfy.

- [ ] **Step 1: Write `type_and_observe` helper + the failing contract tests**

Tests (Telex, `engine.set_method(0)`; assert the display string after typing the FULL word, before any SPACE):

| Test name | Keystrokes | Expected display after last keystroke |
|---|---|---|
| `live_dissp_corrects_to_disp` | `dissp` | `disp` |
| `live_inffer_corrects_to_infer` | `inffer` | `infer` |
| `live_dissplay_corrects_to_display` | `dissplay` | `display` |
| `live_offfer_corrects_to_offer` | `offfer` | `offer` |
| `live_corrrect_corrects_to_correct` | `corrrect` | `correct` |
| `negative_offer_untouched` | `offer` | `offer` |
| `negative_differ_untouched` | `differ` | `differ` |
| `negative_dispx_stays_literal` | `dispx` | `dispx` (English continuation, no bogus collapse) |
| `live_then_backspace_then_esc_coherent` | `dissp`, then BACKSPACE×1, then ESC | display returns to raw keystrokes `diss` (coherent revert, no garbage) |

Then SPACE after `dissp` still yields `disp ` (already true today — keep one such test to pin no boundary regression).

- [ ] **Step 2: Run to verify RED**

Run: `cd core && cargo test --test double_tone_live_test 2>&1 | tail -20`
Expected: the `live_*` tests FAIL with the observed current display (`dissp`, `inffer`, …); negatives PASS.

- [ ] **Step 3: Commit (RED state)**

```bash
git add core/tests/double_tone_live_test.rs
git commit -m "test(core): pin live double-tone english correction contract"
```

### Task 2: Live trigger in the key-handling path (GREEN)

**Files:**
- Modify: `core/src/infrastructure/engine/restore/english.rs` (add the live-attempt orchestration next to the existing `try_correct_double_tone` / `try_correct_triple_consonant` — same module owns English double-tone qualification)
- Modify: `core/src/infrastructure/engine/key_handling/mod.rs` (invoke the live attempt at the single point where a keystroke's transform result is finalized, before returning)
- Possibly `core/src/infrastructure/engine/state/engine_state.rs` (only if buffer+raw sync helpers need to be exposed; no new state fields unless required)

**Interfaces:**
- Consumes: existing `try_correct_double_tone(word: &str) -> Option<String>` (`restore/english.rs:59`) and `try_correct_triple_consonant` (same file); the engine's raw-input accessor and buffer sync helper already used by the boundary path.
- Produces: behavior satisfying Task 1's contract. Internal function name of the orchestrator is the implementer's call per house naming; it must live in `restore/english.rs` and be reachable from `key_handling/mod.rs` (module visibility follows the existing `pub(in crate::infrastructure::engine)` pattern).

- [ ] **Step 1: Add the cheap pre-gate**

In the key-handling finalization point: only when Telex method is active **and** the raw input contains a doubled tone-marker consonant (`ss`/`ff`/`rr`/`xx`/`jj` as consecutive raw keys) does the engine attempt the live correction; otherwise zero additional work (no allocation, no dictionary lookup). A byte-scan over the existing raw-input buffer satisfies this — no new data structures.

- [ ] **Step 2: Attempt correction + rewrite coherently**

When the pre-gate fires: build the raw word (same construction the boundary path uses), run the existing double-tone correction, and on a hit rewrite the engine buffer + raw input to the corrected word in one `Result` (backspace count = current displayed buffer length, chars = corrected word) so the macOS layer's backspaces+insert path applies it. Keep the existing `is_english_word`/restore state consistent (mirror what the boundary path sets on correction).

- [ ] **Step 3: Run Task 1 contract tests → GREEN**

Run: `cd core && cargo test --test double_tone_live_test 2>&1 | tail -5`
Expected: all pass.

- [ ] **Step 4: Full gate**

Run: `cd core && cargo fmt && cargo clippy --all-targets 2>&1 | tail -5 && cargo test 2>&1 | tail -8`
Expected: fmt/clippy clean; every suite green including `golden_corpus_test`, `double_tone_english_test`, `backspace_spec_compliance_test`, benches build.

- [ ] **Step 5: Commit**

```bash
git add core/src/infrastructure/engine/
git commit -m "fix(core): apply double-tone english correction live at next keystroke"
```

### Task 3: Roadmap + release notes

**Files:**
- Modify: `.docs/specs/2026-10-04-the-next-goxviet-engine-design.md` (§1 roadmap list — insert Phase 3.1 between items 3 and 4; §11 sequencing block — one line for the phase's PR)
- Modify: `CHANGELOG.md` (`[2.1.0]` section — one `Fixed` entry: live double-tone English correction)

**Interfaces:**
- Consumes: commits from Tasks 1-2.
- Produces: nothing code-wise.

- [ ] **Step 1: Update spec roadmap + §11**

Insert into the §1 numbered roadmap between Phase 3 and Phase 4:
`3.5 **Phase 3.1 – Live double-tone fix:** English words with doubled Telex tone-marker consonants (ss/ff/rr/xx/jj) correct at the next keystroke, not only at word boundary. Core-only.` — and one matching line in the §11 sequencing block (`Phase 3.1: fix(core): live double-tone correction (1 PR)`).

- [ ] **Step 2: CHANGELOG entry (true at HEAD)**

One line under `[2.1.0]` Fixed: e.g. `- Core: doubled Telex tone consonants in English words (e.g. "dissp") now correct live while typing, not just at word end`.

- [ ] **Step 3: Grep gate — zero reference mentions in changed files**

Run: `rg -in 'reference|bản tham chiếu|uvasx' core/tests/double_tone_live_test.rs core/src/infrastructure/engine/restore/english.rs core/src/infrastructure/engine/key_handling/mod.rs .docs/specs/2026-10-04-the-next-goxviet-engine-design.md CHANGELOG.md | rg -v 'Reference to|reference implementation$|port source|reference sources|x-unikey'`
Expected: no hits that attribute this phase's logic to an external codebase (pre-existing spec §1 mentions stay — historical record, out of scope).

- [ ] **Step 4: Commit**

```bash
git add .docs/specs/2026-10-04-the-next-goxviet-engine-design.md CHANGELOG.md
git commit -m "docs: insert phase 3.1 into roadmap and changelog"
```
