# Task 14 Report — Three-vowel backward circumflex + hojpow + dataad + booofng

**Commit:** `9d26e22` — `fix(core): backward circumflex exception table + retro triple-o mark `
**BASE:** `4c45f97` · **Branch:** `feat/the-next-goxviet-engine`

## Verification-first results (RED capture at BASE)

Full probe (41 vectors, step-by-step prefix traces) at BASE. **What passed at BASE** (kept as regression tests — "DONE-UNCERTAIN" resolved as DONE):

- **Core three-vowel nucleus** — ALL comment-block + data vectors already worked via GV's existing immediate backward path: `xuata→xuât`, `buomo→buôm`, `toto→tôt`, `totos→tốt`, `giama→giâm` (requirements 1-6 are structurally satisfied by GV's `is_backward_application` scan + `can_apply_diacritical` shortcut), `xuatas/xuaast/xuaats/xuatsa→xuất`, buồm family (5 orders), muốn/muống/mướn family (8 orders incl. `muoosn`, `muonsw`).
- ** `hojpow→hợp`** — GREEN at BASE (all 4: `hojpw`, `hojpow`, `hojpo`, `hopjw`). reference's delayed-circumflex-revert-skip fix is moot in GV: the circumflex applies immediately on the trigger vowel, and 'w' flows through the existing circumflex→horn *switching* path.
- ** `dataad→datad`, `dduotoj→đuột`** — GREEN at BASE. GV's `revert_tone` sets `is_english_word=true` → the subsequent-letters English bypass prevents the false stroke entirely (GV-architectural equivalent of reference's `had_circumflex_revert` skip in `try_stroke`).
- `dataa `, `dataas`, `booo→boo` revert, `booongf/booongs/mooocs/chooongf/gooongf/tooongf/dooongdf→…òng/…óng/…óc/…òng` — GREEN at BASE.
- **DelayedCircumflex Transform: NOT ported** (per brief) — no test demanded it; `totos→tốt` and the whole battery pass with GV's immediate application.

**What failed at BASE (RED, drove implementation)** — captured outputs:

| vector | got | expected (reference authority) |
|---|---|---|
| `afma` | `afma` (full raw instant-restore) | `ầm` — comment (`à + m + a → ầ + m`) |
| `coupo` | `côup` | `coupo` — test (`[O,U]` invalid diphthong → block) |
| `data ` | `dât ` | `data ` — (no-mark stop-final restore) |
| `toto ` | `tôt ` | `toto ` — |
| `noto ` / `hete ` | `nôt `/`hêt ` | restored — |
| `booofng` | `boofng` | `boòng` — (retro mark) |
| `booosng` | `boosng` | `boóng` — |
| `ddooongf` | `ddoòng` | `đoòng` — (stroke eaten by raw-sync) |
| `xuasat` | `xuáat` | `xuất` — reference 22k corpus:957 — **EXCLUDED** (see below) |

## Implementation (only what failed)

1. **Invalid adjacent-diphthong block** () — in `try_tone`'s backward scan: Telex same-vowel Circumflex trigger whose target is *immediately followed* by a vowel requires the pair in `constants::VALID_DIPHTHONGS`, else `continue` (key stays a raw letter). `[O,U]` blocks `coupo`; `[O,I]`/`[A,U]`/`[A,O]` keep `moi+o→môi`, `dau+a→dâu`, `cao+a→câo` working.
2. **Vowel-initial marked-target relax** () — the backward gate's C-V-C minimum relaxes from `len>=3` to `len>=2` **only** when the matching vowel carries an explicit tone MARK (marks can only come from explicit s/f/r/x/j = Vietnamese intent; mirrors reference's `allow_with_existing_mark`/`is_vowel_initial_with_mark`). `afma → ầm`; unmarked `[a,m]+a` stays gated (conservative vs reference — `gh "ama"→"âm"` is a comment-logic inference, no test pins it; noted below).
3. **No-mark boundary restore** (;) — consumes Task 13's `had_vowel_triggered_circumflex` flag (its intended-but-unwired consumer): restore to English when (active circumflex) ∧ (all diacritics ∈ {NONE, CIRCUMFLEX}) ∧ (zero tone marks) ∧ (no stroke) ∧ (final ∈ {T,C,P}). Placed in `check_and_restore_english_at_boundary` after the revert/extended-vowel keep branches, so `dataa `/`totoo `/`cocoo ` stays kept, `totos` (mark) stays `tốt`, doubling (`caam`) never fires (flag not set), nasals/opens (`giâm`, `buồm`, `dâu`, `mưa`) outside the stop-final pattern.
4. **Retroactive triple-o mark** () — at `G` keypress, top of `process`: when Telex + `had_circumflex_revert` + buffer `[B|C|M, O, O, F|S, N]`, drop the raw F/S, apply HUYEN/SAC to the second O, push `G`, `rebuild_from(o_pos)`. `booofng→boòng`, `booosng→boóng`. NOTE: it MUST sit at the top of `process` — the early English-detection branch's completing-digraph guard (`n`→`ng`) otherwise returns `handle_normal_letter` for 'g' before any later position (found via key-level debug traces). GV's raw-f intermediate state (`booof → boof`) already matched reference's documented buffer state `[B,O,O,F,N,G]`.
5. **`is_vietnamese_triple_o_word`** () — ported allocation-free (`triple_o_word_n(real_len, pending)`, index-scanned, no Vec — hot-path rule; reference's Vec/windows version re-expressed), incl. reference's CASE-1 `B|C|G|M|S|T|D`+OO@1 / CH+OO@2 / vowel-initial@0 and CASE-2 partial safe initials `B|D|G|T|S`+CH+vowel (C/M excluded — `coos`/`moos` collision, handled by retro #4). Exempted from FOUR GV restore paths (GV's NA-PAC/instant-restore subsystem has no reference analogue, so placement mirrors intent of + 1813/1879):
   - early-detection **instant restore** gate (`ddooon` case — equivalent `&& !is_triple_o_word`);
   - `check_coda_extension_validity` (bare || `pending(new_key)` — `[đ,o,o,n]`+`g` completes);
   - `check_first_coda_validity` (bare — `[đ,o,o]` partial CASE 2);
   - `handle_normal_letter` **raw-input sync** ("asign→assign" fix) via `triple_o_raw_sync_exempt` — this was the actual `đoo`+`n`→`ddoon` stroke killer (the legitimate stroke-vs-raw delta looked like a reverted-modifier mismatch). `ddooongf→đoòng` GREEN.

**Excluded vector:** `xuasat→xuất` (reference 22k variants:957). GV puts sắc on `u` for the open `ua` nucleus (`xúa`) before the trigger arrives; fixing needs tone-REPOSITIONING work orthogonal to the exception table. Documented in the test file + CHANGELOG as a follow-up candidate. No brief-listed vector was dropped.

## Gates (all after final state)

- `cargo test --lib`: **763 passed, 0 failed** (matches gate "763+").
- `cargo test --no-fail-fast` failing-name set: **74 names, byte-identical to `baseline-failures.txt`** — 0 new, 0 reductions (trans*/circumflex* eval-threshold names remain failing as at BASE; the boundary restore *behaviorally* improves `coco→côc`-family English cases recorded in `tests/failures/failures_english_telex.txt`, but the aggregate threshold tests don't flip).
- `cargo fmt`: clean; touched only my file during development (verified via git status each time).
- `cargo clippy --lib` multiset: **identical to BASE** (verified by stash-push/stash-pop diff of the warning/error multiset — same 74 warnings / 29 pre-existing FFI deny-lint errors; none introduced in edited regions).
- Task 11-13 batteries re-confirmed green: port_circumflex_revert 15/15, telex_circumflex_vowel_tone_block 13/13 (tafoo guard), port_edit_after_restore 9/9, port_break_and_chain 16/16, auto_restore_regression 18/18.
- New battery: `core/tests/port_circumflex_3vowel_test.rs` — 7 test functions, 46 vectors, **7/7 GREEN**. (TDD: RED showed 5/7 + the two first-failure assert outputs; GREEN after steps 1-5.)

## Files changed

- `core/src/infrastructure/engine/mod.rs` — retro block (top of `process`), diphthong block (try_tone backward scan), len≥2 marked relax (tone gate), boundary restore branch, `triple_o_word`/`triple_o_word_n`/`is_vietnamese_triple_o_word`/`triple_o_raw_sync_exempt` + 4 exemption sites.
- `core/tests/port_circumflex_3vowel_test.rs` — new (46 reference-pinned vectors + header authority map).
- `CHANGELOG.md` — bullet under `## [Unreleased] → ### Ported from the reference implementation (Phase 1)`.

## Self-review

- **Hot path:** retro runs on `G`-keypresses only under `had_circumflex_revert` (rare flag) + exact 5-char buffer shape; diphthong gate is a const-array `contains` on `[u16;2]` (O(1)-ish, same table the validator already uses per-key); triple-o scans are index-based, no allocations; boundary restore only on break/commit paths. No new allocations on the per-key path.
- **Conflict rule:** no GV-test flips. `data `/`toto ` restores were NOT pinned by any GV test (the old expectation lived only in `tests/failures/failures_english_telex.txt` — a recorded failure list, not an assert); reference authority: + mod.rs:2443-2444. GV's explicit-tone guard retained (marks/stroke/doubling all short-circuit the new restore branch). The len≥2 relax is mark-only (explicit-tone-intent consistent); reference's broader unmarked vowel-initial backward application (`ama→âm`, comment-logic only, no pinned test) was NOT adopted — deliberate conservative deviation, flagged below.
- **Correctness spot-checks:** `giama→giâm` (gi + nasal m → both unaffected: no vowel-between; boundary keeps nasals); `muoons/muoosn` unaffected (doubling path); `tôt ` restore vs `tốt ` keep verified live; `coupo` mid-word stays `coupo` (exact); retro does not fire for `boongf`-style (no raw F/S in buffer) nor for D-initial (BCM gate — dd flows through exemptions instead).

## Concerns (for reviewer)

1. **`xuasat` divergence** (documented exclusion) — tone placement on open `ua`; recommend a follow-up ticket rather than widening.
2. **Unmarked vowel-initial backward circumflex** — reference's conditions would apply `ama→âm`/`ada→âd…`-style immediately at len-2; GV keeps the C-V-C ≥3 gate for unmarked (only the marked `afma` shape relaxed). No pinned reference test demands more; if a later corpus vector demands it, extend the same relaxation without the `mark > 0` clause.
3. **Boundary restore is pattern-based (t/c/p, no-mark)** exactly per reference's comment; real Vietnamese *ngang-tone circumflex stop-final words typed backward-style* (rare — e.g. someone typing `cama` intending `cam`?) get restored — same user-visible behavior reference ships and its test table pins (`noto`, `hete` aren't dictionary-verified; pattern rule). Doubling typings (`caam`) are unaffected.
4. The retro at top-of-`process` runs even when `instant_restore_enabled` is OFF — it's a Vietnamese *application* (not a restore), and reference gates it the same way (method + revert flag only). Matches reference parity; call it out in case policy wants retro gated too.
5. Full-suite failing *names* unchanged (74↔74) but eval thresholds (`test_vietnamese_22k_pass_rate`, `eval_english_100k` names) were not re-scored — pass-rate deltas (expected: slight improvement on English side) unmeasured.
