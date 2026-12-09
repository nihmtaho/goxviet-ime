# CHANGELOG

## [Unreleased]

### Parity gaps closed (gap analysis 2026-10-17)

The engine now matches the reference implementation on every item of the gap analysis except the rows listed under *Deviations* below. Report: `.docs/features/core-engine/gap-analysis-vs-reference-ime.md`.

**English auto-restore (gap A)**

- New "tone key followed by a consonant" signal. `text`, `next`, `context`, `sextant` restore to English at the word boundary **and** live, so the display no longer shows `tẽt`/`nẽt` while typing. The signal is deliberately narrow — `s` and `j` are always exempt, and `f`/`r`/`x` are exempt before a sonorant — which is what keeps `vieejt`→`việt`, `tieest`→`tiết`, `tieesng`→`tiếng`, `bafn`→`bàn`, `barn`→`bản` Vietnamese.
- New "duplicated final consonant" **keep** signal. `chucwsc` → `chứcc`: the extra consonant is a literal the user typed, so the buffer is kept instead of being rewritten back to the raw keystrokes. The decision is made from English-dictionary evidence, not from key order, so `banfn`/`bafnn` and `chucwsc`/`chuwscc` give the same result however the user orders the tone key.
- That keep signal no longer vetoes a real English word's restore: `sextet`, `retest`, `detest`, `payroll`, `tubewell`, `quietest` restore again.
- Heavy absorption now outranks the valid-Vietnamese guard when three or more modifier keys were absorbed and the raw keystrokes are a known English word: `theses` → `theses` (was `thế`).
- The redundant-modifier absorb branch no longer eats Telex **letter** keys — it was swallowing any tone/mark letter typed into a buffer whose vowels already carried that mark. Fixed: `choose`, `cheese`, `goose`, `loose`, `referee`, `therefore`, `banana`, `rococo`, `catatonic`.
- Four corpus abbreviations (`burtt`, `distt`, `engrg`, `epsp`) added to the runtime English dictionary, so an acronym or surname typed in a Vietnamese IME comes back as typed instead of `épp`.

**VNI redundant modifiers (gap B)**

- A modifier with no target left is absorbed instead of leaking as a digit: `u7o7`→`ươ`, `u7o7c`→`ươc`, `u7o72`→`ườ`, `thu7o7ng`→`thương`.
- A VNI modifier typed over a single-nucleus run no longer triggers the raw-sync, which used to overwrite the buffer with literal keys: `a8a8`→`ăă` (was `a8a8`), `o7o`→`ơo` (was `o7o`). The exemption is scoped to VNI; the same shape in Telex regressed 21 English words when it was unscoped.
- A redundant VNI stroke is now undone and the digit emitted: `d99`→`d9` (was `đ9`). `d9` still gives `đ`.

**Digits as word content (gap C)**

- Digits are ordinary buffer content, not word terminators. Numeric shortcut triggers work (`f1 ` → `formula one `), `abc1` stays one word, and Backspace over a digit costs exactly one character.
- Digit-bearing words no longer lose a letter to the word-level tone correctors: `across1`, `effort1`, `terrible1`.

**Spelling gate (gap D)**

- `c/k`, `g/gh`, `ng/ngh` are now enforced before their required vowels (previously only `c/k` was checked); a syllable must contain a vowel; foreign vowel clusters `io`/`ya`/`yu` are rejected; the minority `kr` initial and the `uêu` triphthong are accepted (`krong`, `ngueu`).
- `[O,O]` stays valid on purpose: it is a live mid-typing buffer for `ô` (`ôi`, `cô`), so rejecting it would change behaviour mid-word.

**Runtime state (gap E)**

- `restore_word` now arms the restored buffer, so the next consonant starts a new composition instead of appending to the restored word.
- `clear()` resets the shortcut prefix (`clear_all` was the only path that did).
- `enable_shortcuts` from the config now reaches the engine; the field existed but was dropped.
- `ime_set_config_v2` applies the config **in place** instead of rebuilding the engine, so the typing buffer and every shortcut added through the FFI survive a config update.
- Symbol-only shortcut triggers are immediate; digit-only triggers keep the word-boundary path, so the terminating space is no longer swallowed.

**Test suite**

- The whole `core/tests/**` integration suite was deleted (17 files plus a `failures/` directory) and rebuilt as 12 table-driven files, including the first FFI-level integration tests and two corpus gates — 6427 Vietnamese and 97592 English words — that fail below pinned floors. Current: Vietnamese 99.04% (floor 99.0), English 96.93% (floor 96.5). `core/tests/data/` was never touched.
- 13 stale doctests that no longer compiled were repaired, so `cargo test` is green including doctests.

### Parity gaps closed (sweep 2026-10-20)

A second pass replayed the reference implementation's own test vectors through this engine — 3.389 rows, of which 312 diverged across 21 mechanisms. Seven mechanisms were selected as real defects; the rest are recorded as reference quirks not worth copying (see `.docs/features/core-engine/gap-sweep-2026-10-20.md`).

- **Traditional tone placement now honours a tone key typed early.** With `modern_tone = false`, `hosa` gives `hóa` as it does for `hoas`; it used to give `hoá` because the reposition path hard-coded modern placement. Modern mode is unchanged.
- **A checked tone is rejected on a stop-final coda.** A syllable ending in `p`, `t`, `c`, `ch` or `k` can only carry sắc or nặng, so `otr`, `otf`, `otx`, `achr` and `matf` now stay as typed instead of producing `ỏt`, `òt`, `õt`, `ảch`, `màt`; `ots`/`otj` still apply.
- **`w` is usable as the Telex vowel `ư` again.** `w`→`ư`, `wf`→`ừ`, `wng`→`ưng`, `wo`→`ươ`, `trwjc`→`trực`, `ww`→`w`. The `W` arm of the "F/J/W/Z words are always English" gate was pre-empting it, so the shortcut was dead even with `skip_w_shortcut` off. English words starting with `w` (`what`, `where`, `when`, `window`, `west`, `water`, `word`, `work`) still restore.
- **A VNI tone digit typed before the syllable completes is applied, not leaked.** `Ba81c Ka5n` → `Bắc Kạn`, `Ho62ng Ko6ng` → `Hồng Kông`, `o6a2` → `ồa`. Previously the digit fell through the break-key path, committed the partial syllable and printed the digit.
- **Auto-restore no longer destroys a valid Vietnamese render.** `cunxg` → `cũng`, `chafso` → `cháo`, `banwfg` → `bằng`, `ddinrh` → `đỉnh`, `twong` → `tương`, `trwjc` → `trực`. `cunxg` and `cungx` now agree — the tone-before-coda spelling used to be restored to raw while the tone-at-end spelling was not.
- **The stroke survives when no vowel follows `dd`.** `ddc` → `đc`, `ddt` → `đt`, `ddf` → `đf` — the texting abbreviations. The coda-extension check treated the lone `đ` as a coda; it is an initial.
- **Auto-capitalise runs through the transform pipeline.** `ok. ddi` → `ok. Đi` (capitalisation used to eat the first `d`, so `dd`→`đ` could never fire) and `ok. Ban` → `ok. Ban` (no more double capitalisation). Off by default, unchanged when off.
- **The golden corpus is back.** `core/tests/data/golden_phase1.json` (339 pairs, three profiles) had no reader after the suite rebuild — and one of its entries was exactly the `banwfg` regression above. It is replayed again, and six of its `default`-profile entries were re-baselined to the shipped config (the snapshot was captured with the test-only `Engine::new` defaults).
- Corpus after this pass: Vietnamese **99.05%** (floor 99.0), English **97.02%** (floor 96.5).

### Sweep remediation (independent review follow-up)

An independent review of the four fix groups found two blocking defects and four cheap follow-ups. All are closed:

- **The restore ladder is allocation-free again.** The mid-word checks had started building a `String` and up to three `Vec`s on every keystroke of a transformed Vietnamese word, against `.rules`' "no heap allocation in `process_key`". The render is now folded into a fixed stack buffer (case-folded during the copy, so the dictionary lookup keeps its borrowed fast path) and the validator takes stack key/tone arrays.
- **Seven English `w` words restored.** `wars`, `worms`, `woo`, `woof`, `wow`, `wanderer`, `wwii`. The boundary ladder already computed membership in the `telex_doubles` whitelist but only used the 17,662-word dictionary as evidence; whitelist membership now counts too — **scoped to a raw run that starts with `w`**, because a `w` after a vowel is the horn modifier and `sown` must keep rendering `sơn`.
- **A VNI tone digit no longer swallows a digit that must break.** `abc1`, `K5` and `mat2` print the digit again; previously any buffer with a vowel consumed it (`abc1` → `ábc`). Only the `c/k` distribution rule may forgive a mid-syllable tone digit, which is what the pinned proper names (`Ba81c Ka5n` → `Bắc Kạn`) need.
- **Auto-capitalise state resets on every path that empties the buffer.** Shift+Backspace and the bracket-shortcut path cleared `buf` directly, so `auto_capitalise_used` survived and the next word could be capitalised mid-sentence. One helper now covers all five clearing paths.
- **The abbreviation table has a real pin.** The ruling that `v.v.`/`tp.` outrank the withdrawn `v.v. tieeps` parity row cited a test that never typed a word after the abbreviation; `("v.v. tieps", "v.v. tiếp")` now asserts it.
- **The lone-marked-vowel keep now honours its own comment.** The comment said "neither is English unless the raw keystrokes are an English word", but the one-character marked-vowel arm never tested that. It does now. No measured behaviour change: `w` must keep rendering `ư` (that is the `w`-as-vowel contract), and `wr`/`ws`/`wx` are held by another keep above it — recorded here so the next reader does not assume the arm is dead work.
- **Regression coverage for the whole pass.** Eight `parity_*_test.rs` files pin the mechanisms above, the golden corpus (339 pairs across three profiles) is replayed again, and the suite runs 23 targets / 907 tests with doctests included.
- Corpus after remediation: Vietnamese **99.05%**, English **97.04%**.

### Ported from the reference implementation (Phase 1)

- **Vietnamese dictionary extensions**: added `đoòng` (single word) and `sơn đoòng` (compound) to TuDien.dic/TuDienTuGhep.dic; verified `ddooongf → đoòng`, `soon ddooongf → sơn đoòng`, `lwu → lưu`, `moef → moè`, `nurses` auto-restore. Vectors in `core/tests/port_dict_data_test.rs` (5 DONE).
- Backward-circumflex exception table + retroactive triple-o mark: the three-vowel nucleus cluster is verification-first — `xuata→xuât`, `buomo→buôm`, `toto→tôt`, `totos→tốt`, `giama→giâm`, the xuất/buồm/muốn typing-order families, the horn-switch (`hojpw`/`hojpow`/`hojpo`/`hopjw`) and the false-stroke guard (`dataad→datad`, `dduotoj→đuột`) ALL PASS at BASE via GV's existing immediate backward path and `revert_tone`'s English bypass — kept as regression vectors, no `DelayedCircumflex` Transform ported (GV applies circumflex immediately; reference's "skip delayed-revert check for tone keys" fix is moot in GV's architecture). Newly ported per the exception table: (1) **invalid adjacent-diphthong block** — a Telex same-vowel circumflex trigger whose target is immediately followed by a vowel requires that pair in `VALID_DIPHTHONGS`: `[O,U]` blocks `coupo` while `[O,I]`/`[A,U]`/`[A,O]` keep `moi`+o→`môi`, `dau`+a→`dâu`, `cao`+a→`câo`; (2) **vowel-initial marked-target** — the backward gate's C-V-C minimum relaxes from len≥3 to len≥2 when the sole vowel carries an explicit tone MARK (`afma` → à+m+a → `ầm`; marks only come from explicit s/f/r/x/j = Vietnamese intent, same rationale as reference's `allow_with_existing_mark`/`is_vowel_initial_with_mark`); (3) **no-mark boundary restore = reference Check 4 full mirror** (`mod.rs:5415-5439`; the same rule Task 13 deferred) — consumes Task 13's `had_vowel_triggered_circumflex` flag (its intended consumer): restore to English at the boundary ONLY when the flag is set, the buffer has no stroke and no tone marks, the RAW keystrokes are English-qualified (`is_raw_input_valid_english`, ported verbatim — every key a letter plus ≥1 vowel, so a VNI `6` or any non-letter in the raw NEVER restores: `cat6 `→`cât ` is kept) AND the rendered buffer ends with one of reference's nine circumflex+stop endings {ât,êt,ôt,âc,êc,ôc,âp,êp,ôp} (— re-expressed O(1) structurally, no string alloc), giving `data `/`toto `/`noto `/`hete ` → English (;); explicit tones (`totos `→`tốt `), reverts (`dataa `/`totoo `/`cocoo ` kept by the upstream keep branches), doubling circumflex (`caam` — flag never set, not backward) and nasal/open/other endings (`giâm`, `buồm`, `hôm`, `sân`, comparison) are untouched — this also flips the recorded English-corpus failures `coco→côc`/`cocoa→côca` behavior at boundaries.: `booofng→boòng`/`booosng→boóng` — after the `booo→boo` revert GV's bypass adds f/s RAW (matching reference's own buffer state [B,O,O,F,N]), so a retroactive mark handler at `G` (top of `process` before the early-English digraph branch can claim the key) drops the raw mark char, applies HUYEN/SAC to the second O and rebuilds. reference's `is_vietnamese_triple_o_word` (`mod.rs:5999-6059`, allocation-free AND O(1) re-expression `triple_o_word_n` — reference's three matchers pin the OO pair to fixed positions 0/1/2, so fixed-position checks reproduce its `windows(2).position` first-occurrence exactly) with its CASE-2 partial safe-initials list (B/D/G/T/S + CH + vowel-initial; C/M excluded for the `coos`/`moos` collision → retro covers them) plus a `pending`-consonant form is exempted from FOUR GV restore paths: the early-detection instant restore (equivalent), both NA-PAC coda checks, and `handle_normal_letter`'s raw-input sync (the `asign→assign` fix — it was reverting the legitimate stroke-vs-raw delta, `đoo`+`n` → `ddoon`, killing `ddooongf→đoòng`). Excluded: `xuasat→xuất` (reference corpus variant) — its GV failure is tone-PLACEMENT on the open `ua` nucleus (`s` targets `u`), orthogonal; follow-up candidate. Vectors in `core/tests/port_circumflex_3vowel_test.rs` (8 test functions, 50 vectors). Review round 1: the boundary restore initially lacked reference's `raw_input_valid_en` qualification and used a general t/c/p final instead of the nine endings — a vowel-triggered pattern with non-English-qualifying raw (e.g. VNI `cat6 `) was wrongly rewritten to raw; completed per (regression vectors `cat6 `/`toc6 `/`lap6 `/`vet6 `).
- **Shortcuts fire again after clear-all and retype**: in the letter-handling path, when the buffer is empty AND a letter is typed AND `has_non_letter_prefix` is true, reset the flag to false. Without this, the DELETE-emptied-buffer path's `has_non_letter_prefix = true` setting at mod.rs:991 sticks across the next typed letter — `try_word_boundary_shortcut_with_char` (mod.rs:2116) sees the flag and bails, so a shortcut that fired once cannot fire again after a `clear → retype` round-trip. reference flow: `"ko" + SPACE → "không " + Backspace×6 → "ko" + SPACE → must trigger "không " again`. GV mirrors via `e.shortcuts_mut().add(Shortcut::new("ko", "không"))` (the default `Engine::new()` table also has it, but the test adds it explicitly so the reference intent is unmistakable). Single one-line guard at mod.rs:1073, O(1) hot path, no allocation. Vectors in `core/tests/port_shortcut_retype_test.rs` (3 tests): `shortcut_fires_after_delete_all_and_retype`, `shortcut_fires_after_partial_delete_and_retype`, `shortcut_fires_through_multiple_delete_retype_cycles`.
- **Neutral keys preserve pending auto-capitalise**: when `auto_capitalise` is enabled, the sentence-boundary flag (`at_sentence_boundary` in GV = `pending_capitalize` in reference) is now preserved across NEUTRAL break keys — `'`/`"` (QUOTE), `(`/`)` (Shift+9/0), `[`/`]` (LBRACKET/RBRACKET), arrows (LEFT/RIGHT/UP/DOWN), TAB, and ESC. Previously GV's `else if` at mod.rs:678 cleared the boundary on ANY non-letter, non-space key, so `ok. "v"` / `ok. (v)` / `ok. [v]` / `ok. <arrows> v` did NOT auto-capitalise the `v` — reference's `should_reset_pending_capitalize` (engine/mod.rs:181-202) explicitly excludes the neutral keys from the reset set. The non-neutral break keys (comma, semicolon, etc.) still reset, preserving the regression in `tests/auto_capitalise_test.rs` for the `v.v. <non-neutral>` case. New `fn is_neutral_key(key, shift) -> bool` (mod.rs:253) returns true for the neutral set; the `else if` condition now also checks `!is_neutral_key(key, shift)` so the boundary survives until a true word-breaking character arrives. The DELETE-re-arm of `pending_capitalize` is structurally already present at GV:950-953 (sets `at_sentence_boundary = true` when buffer empties via DELETE after `auto_capitalise_used` was set), so that side of needed no change. Vectors in `core/tests/port_capitalize_neutral_test.rs` (7 tests): `quote_after_dot_preserves_pending_capitalize`, `parenthesis_after_dot_preserves_pending_capitalize`, `bracket_after_dot_preserves_pending_capitalize`, `arrows_after_dot_preserve_pending_capitalize`, `tab_after_dot_preserves_pending_capitalize`, `delete_clearing_capitalised_letter_restores_pending`, plus the regression `comma_after_dot_still_resets_pending_capitalize`.
- **skip_w blocks w→ư mid-word**: when `skip_w_shortcut` is enabled, the standalone `w → ư` Telex shortcut (`try_w_as_vowel`) is now suppressed UNCONDITIONALLY — not just at word start. The previous GV gate `if self.skip_w_shortcut && self.buf.is_empty()` let mid-word `nhw` (and `hw`, `tw`, `HW`) become `như`/`hư`/`tư`/`HƯ` because by the time `w` arrived the buffer already held the preceding letters. Removing the `buf.is_empty()` conjunct mirrors. The horn modifier path (`uw → ư`, `ow → ơ`, full chain `moojt → một`) is a SEPARATE call (`try_tone`/`find_horn_target_with_switch` in GV) and is intentionally NOT gated by `skip_w_shortcut` (comment), so horn transforms continue to work under the flag. Vectors in `core/tests/port_skip_w_test.rs`. Note: the reference skip-ENABLED vectors `:1563 skip_w_shortcut_standalone_w_stays_w` and `:1657 skip_w_shortcut_uppercase_w_stays_w` (both call `set_skip_w_shortcut(true)`; reference's skip-disabled counterpart is `:1598 skip_w_shortcut_disabled_w_converts`, asserting `w → ư`) are REDUNDANT against GV's existing behavior — the `process` early-English-detection rule at mod.rs:1353-1362 ("LAYER 0: words starting with F, J, W, Z are ALWAYS English — W is never a Vietnamese initial consonant") hardcodes standalone `W` as English and falls through to `handle_normal_letter` regardless of `skip_w_shortcut`. Probe confirms: with `skip_w_shortcut=false`, standalone `w` yields literal `w` in the buffer, exactly what the reference skip-enabled `:1563` asserts — so pinning the reference skip-enabled vector separately would only verify a pre-existing invariant, not the Task 15a behavior change. The mid-word vectors (`hw`, `nhw`, `tw`) ARE the behavior change and are tested explicitly. The standalone `w → ư` fast-path at mod.rs:2314-2316 (`is_fast_path = buf_len == 0 ||...`) IS reachable in principle, yet the LAYER-0 rule short-circuits earlier in GV's path layout; this is a pre-existing GV architectural choice, not a Task 15a deviation.

- Result send/delete count capped at u8::MAX
- Shortcut trigger backspace count uses `chars().count()` instead of byte `len()` — multi-byte triggers (e.g. `dà`) now backspace the correct number of display characters, not UTF-8 bytes
- Case-insensitive shortcut triggers with MatchCase default: triggers stored lowercase, lookup lowercases the buffer, `Shortcut::new/immediate/telex/vni` default to `CaseMode::MatchCase` (VN→VIỆT NAM, Vn→Việt Nam, vn→Việt Nam); `ime_add_shortcut_ext_v2` lowercases the trigger when building
- Multiline shortcut replacement regression tests: `\n` in shortcut replacements survives word-boundary matching, MatchCase transforms, and trigger-key append; vectors in `core/tests/port_shortcut_multiline_test.rs`
- Word-boundary shortcuts fire on punctuation and Enter, not only Space: refactored `try_word_boundary_shortcut` into `try_word_boundary_shortcut_with_char(trigger_char)`; SPACE appends the space in-engine, punctuation/Enter leave the break character to the platform; break characters continue to accumulate in `shortcut_prefix` for immediate-shortcut prefixes
- Revert-exactness base: added `telex_double_raw`/`telex_double_raw_len`/`had_mark_revert`/`had_circumflex_revert`/`had_any_transform` capture before Telex double reverts (`ww→w`, mark/tone revert, stroke revert); ESC restore uses the captured base so `off\x1b`/`bass\x1b`/`aww\x1b` restore exactly; wired the full keep-English decision ladder from the reference (whitelist lookup for `daddy`/`between`/`teen`, ss/ff dictionary check, clean-buffer keep, double-modifier + valid-VN keep, circumflex-revert keep, short-r keep); ported reference `data/telex_doubles.rs` whitelist.
- Shift bit in `RawInputBuffer`: raw entries are now `(key, caps, shift)` triples (was pairs); `push(key, caps, shift)` / `pop() -> Option<(u16, bool, bool)>`; all restore paths (`restore::build_raw_output*`, `restore_to_raw`, ESC, English auto/instant restores, telex-double candidates) rebuild via `utils::key_to_char_ext(key, caps, shift)`, and `PhonotacticEngine::analyze` / `LanguageDecisionEngine::{decide, decide_with_validation, identify_early}` take triples — so Shift-typed symbols restore as `@`/`#`/`$`, never as their base digits (`dd`+Shift+A+ESC → `ddA`); `on_key` (non-ext) passes `shift = caps`; capacity stays 64 (documented deviation from the reference's unbounded Vec); vectors in `core/tests/port_raw_shift_test.rs`.
- Alternating V-M-V-M keep: at SPACE boundary, when `raw_input` ends with an alternating vowel-modifier tail (V-M-V-M-V like `herere` or V-M-V-M like `herer`) and the raw string is NOT in the English dictionary, emit the clean English form with the alternating marks reverted (`herere` → `here`, `therere` → `there`). Round-1 review fixes: (1) the branch is gated inside `instant_restore_enabled` (Task 7 round-2 no-bypass ruling, `herere ` with auto-restore OFF → dirty buf commit); (2) no-diacritic safety adapted — only fire when the explicit-tone guard at GV:5246 wouldn't have applied anyway (buf has marks AND last raw is a tone modifier → defer); (3a) prefix from `self.buf` is preserved as-displayed so earlier doubled vowels / transforms / auto-restore restorection survive (`ooherere` → `oohere `); (3b) tail walker emits via `key_to_char_ext(key, caps, shift)` so Shift-typed keys round-trip (`Herere` → `Here `). Helpers are `fn is_alternating_mark_pattern(&self) -> bool`, `fn last_alternating_pattern_is_vmvmv(&self) -> bool`, `fn reconstruct_alternating_tail(&self, tail_keys: &[(u16, bool, bool)]) -> Vec<(u16, bool, bool, u8, u8)>`; emit = `prefix_buf[0..tail_start]` (chars via `chars::to_char` then `key_to_char` fallback for consonants) + `tail` (shift-aware) + space, with `backspace = self.buf.len()`. Vectors in `core/tests/port_revert_keep_english_test.rs`: `herere_keeps_here`, `therere_keeps_there`, `herere_keeps_dirty_buf_when_instant_restore_disabled`, `ooherere_preserves_oo_prefix_in_alternating_tail`, `herere_capital_h_preserved_through_tail_rebuild`.
- Medial-W Vietnamese skip: in Telex, `w` typed AFTER a vowel and BEFORE consonants is a horn/breve attempt (w → ư/ă), not an English letter. New `fn is_medial_w_vietnamese_skip(&self) -> bool` ports reference's five-condition check — buffer structurally valid Vietnamese, VN-specific vowel shape circumflex/horn (breve shares `tone::HORN`), `w` not the last raw key (`law`/`saw` still restore), a consonant after `w` excluding tone modifiers s/f/r/x/j, and a vowel before `w` (`west`/`water` still restore) — and hooks it into `check_and_restore_english_at_boundary` after the dictionary check, before the phonotactic raw-restore fallbacks, so `banwfg ` commits as `bằng ` instead of restoring to raw. Previously only dictionary words survived (e.g. `bằng` via the TuDien keep); non-dictionary syllables were wrongly restored — `canwfg ` → `canwfg` (final phonotactic ≥60), `manwfg ` → `manwfg`, `banwrg ` → `banwrg` (fallback non-modifier ≥80). Stroke buffers and VNI mode are excluded (gate; `w` is a literal in VNI). Telex-only, boundary-only path; raw-buffer snapshot allocation carries a Phase-2 perf note. Vectors in `core/tests/port_revert_keep_english_test.rs`: `banwfg_is_vietnamese`, `medial_w_vowel_modifier_vectors`, `word_start_w_still_restores_after_medial_w_port`, plus the verbatim `test_w_at_word_start_is_literal_when_foreign_consonants_enabled` regression guard from `foreign_consonants_test.rs`.

- Edit-after-restore state machine: history-pop restore reconstructs modifier toggles and deferred u-horn state; modifiers keep editing the restored buffer, while nonmodifier letters start a fresh composition (ASCII restores clear on any nonmodifier letter). Backspace after the immediately auto-capitalized letter re-arms sentence capitalization. Structurally valid, unaccented horned Vietnamese output now survives the trailing-W non-dictionary boundary fallback, while invalid English candidates still restore. The boundary keep is in the path Task 12 will restructure and must be retained/re-expressed there. Vectors in `core/tests/port_edit_after_restore_test.rs`.
- Break-key retention + restore-on-break: the break path (`commit_and_break_sequence`) now RETAINS the committed word — a non-empty buffer is pushed to `word_history` and the break char counts as one separator in the unified restore window (`spaces_after_commit = 1`), so `word.` + Backspace re-opens the word for edit-after-restore ("ddu." + Bs + "f" → "đù",; "dduow." + Bs + "c" → "đươc"; "duow;;" + Bs×2 + "c" → "dươc"). With an empty buffer, any key with VISIBLE output extends the window — punctuation bursts after a space-commit no longer destroy it ("dduowc;" + Bs×2 + "j" → "được") — while navigation keys (TAB/RETURN/arrows, no visible output) CLEAR it. Digits are NOT break keys in reference — they are buffered as ordinary content there and cost exactly one backspace each before the window is reached; GoxViet routes digits through this break path instead (GV never buffers them), so visible digits count 1:1 in the same window — "word." + "123" + Bs×4 restores "word" in both engines, and a digit NEVER clears the history (review round 1 fix). The GV-only `break_after_commit` counter was removed in favour of reference's single counter (DELETE restore, Shift+Backspace and the auto-capitalise reset now read `spaces_after_commit`; backspace-across-punctuation restores return `send(1, &)` like the space case). Fired word-boundary shortcuts clear history + window. The keep/restore ladder also runs on break keys via new `try_auto_restore_on_break`: `check_and_restore_english_at_boundary` takes `commit_char` — SPACE `Some(' ')` unchanged bit-for-bit, break `None` emits the raw word WITHOUT the break char (it passes through) and its "display already correct" branches fall through to the normal history push; the wrapper gates on `instant_restore_enabled` + non-empty buffer exactly like reference's `should_auto_restore` entry (no bypass), and Task 11's horned-buffer boundary keep now also protects break commits ("below." → "below.", invalid buffer restores; "dươ" stays). The former GV decimal-dot special case (`break_after_commit > 0`) was dropped: digits already clear `sentence_punct_pending` in the same block, matching reference's number reset; "3.14 t" stays uncapitalised. reference doc vector "text" → "tẽt" is not restored at ANY GV boundary (pre-existing English-scoring divergence, out of scope), so the restore-on-break vector uses the trailing-W case. VNI tone/mark digits are modifiers and never reach the window logic while they apply; a FAILED VNI modifier digit commits through the same path and counts as one undoable visible char. Vectors in `core/tests/port_break_and_chain_test.rs`.
- Chained multi-word restore: when a history-restored buffer is fully deleted inside a CONTINUOUS backspace run and the word history still holds the previous word, the DELETE path re-arms `spaces_after_commit = 1` so the next Backspace pops that word too — "dươc vẫn " → Bs restores "vẫn" → Bs×3 deletes it → Bs restores "dươc" → "j" applies nặng → "dược". `restored_pending_clear` is cleared when the buffer empties; typing any letter during the run clears it first, so the chain only survives pure backspace sequences. Because the GV FR-009 invalidation marks the older entry non-restorable when the newer word was typed, the re-arm calls new O(1) `WordHistory::revive_last()` — the run just undid the input that triggered the invalidation, mirroring reference's plain-stack history where the entry was never invalidated; the FR-009 vector (`word` + letter + Bs×2 → no restore) is untouched since it never reaches the re-arm gate. Vectors in `core/tests/port_break_and_chain_test.rs` (`chained_multiword_restore`).

- Valid extended-vowel transforms after circumflex revert: added two new fields to `Engine` mirroring the reference — `reverted_circumflex_key: Option<u16>` (set by `revert_tone`, cleared on EVERY backspace per the reference :1072-1077, review-round-1 correction from the empty-buffer-only initial port) and `had_vowel_triggered_circumflex: bool` (set in `try_tone` when the V+C+V delayed-circumflex path applies via `is_backward_application`); the existing `had_circumflex_revert: bool` is retained. The rule now skips the Circumflex transform in `try_tone` when `reverted_circumflex_key == Some(key)` — subsequent same-key vowels after `aaa→aa` revert append raw (`aaaa→aaa`, `asaaa→áaa`, `nheseee→nhéee`, `haraaa→hảaa`). The matching `reposition_tone_if_needed` and `check_and_restore_english` calls in `handle_normal_letter` are gated on `reverted_circumflex_key != Some(key)` so the sắc/huyền etc. don't hop mid-extension. The boundary keep — when `reverted_circumflex_key.is_some()` AND every vowel in the buffer is the same key, skip the boundary auto-restore — keeps `haraaa `→`hảaa ` and `asaaa `→`áaa ` instead of restoring to raw. (`meee` + Backspace×5 + `phee` → `phê`) is covered because the per-backspace reset on `reverted_circumflex_key` re-arms circumflex for the new word. Bug fix: `revert_and_rebuild` was using `utils::key_to_char` (strips all diacritics) — now uses `chars::to_char(key, caps, tone, mark)` so the sắc/huyền etc. survive the circumflex revert (mirrors :3800-3823). All four extended-vowel cases now pass: bare vowel (`aaa→aa`, `aaaa→aaa`, `oooo→ooo`), tone-vowel (`asaa→áa`, `asaaa→áaa`, `nheseee→nhéee`), boundary (`totee `, `coco `, `totoo `, `haraaa `, `nheseee `), and the backspace-reset path. `telex_circumflex_vowel_tone_block_test.rs` (the DONE tafoo guard) stays green. Round-1 added TELEX_SWITCH_DIACRITICS (`oow→ơ`, the brief's `ôư` reads as a brief typo; reference's authoritative string is `ơ` — `o`→`ô` then `w` switches `ô`→`ơ`, horn wins, last-modifier-wins). Vectors in `core/tests/port_circumflex_revert_test.rs` (15 test functions, 80+ vectors).

- **FFI correctness: `key_consumed` in `ime_process_key_v2` (Task 17 audit)**: the basic process API never wrote the `key_consumed` out-field (`to_ffi_process_result_v2` hardcoded it false and `ime_process_key_v2` never assigned `out->key_consumed` — GV:presentation/ffi/api.rs:186-190, conversions.rs:193/201), while `ime_process_key_ext_v2` / `ime_key_with_char_v2` populate it from the engine's `FLAG_KEY_CONSUMED` (`flags & 0x01`, set by `try_break_char_shortcut` / the `on_key_with_char` immediate-shortcut paths). A platform on the basic API could therefore re-insert (double-type) a trigger key the engine already consumed by an immediate shortcut. `ime_process_key_v2` now routes through `ProcessorService::process_key_ext` — the same engine entry point `process_key` already called — and writes all four out-fields, mirroring the `_ext` path exactly. NO ABI change: `FfiProcessResult_v2` keeps its frozen layout (`text`@0, `backspace_count`@8, `consumed`@9, `key_consumed`@10, size 16, align 8), matching the Swift mirror in `RustBridgeV2.swift` (same four fields, same order); the existing size guard is extended with an offset/align assertion. Engine logic untouched. Vectors in `core/tests/port_ffi_result_test.rs`.

### Added

- **Special-char break prefixes gate word-boundary shortcuts end-to-end (Phase 2, Task 12)**: the letter path used to clear `shortcut_prefix` whenever a letter arrived with an empty buffer, so a break-prefixed shortcut (`#fne`, `(`-prefixed, Shift/CapsLock-prefixed) lost its prefix at the first typed letter and never matched. The clear is removed (reference parity): break chars accumulate into `shortcut_prefix` at word start and across letters; only `clear()`, boundary/break keys, Backspace/ESC/ctrl reset it (still capped at 64). Vectors: `core/tests/port_shortcut_boundary_test.rs` 8/8 (incl. the reference `#fne → "for next episode "` case, backspace 4).

### Fixed

- **Tone adapter backspace counts clamped to u8 (Phase 2, final-review follow-up to Task 9)**: `VietnameseToneAdapter`'s two syllable-rebuild paths (`transform_syllable` / `clear_tone`) derived backspaces from `original_text.chars().count() as u8` — char-based but UNCLAMPED, so a 256-char syllable WRAPPED to 0 backspaces (stale text on screen), 257 to 1. The counts now clamp at `u8::MAX`, the identical treatment Task 9 gave the mark-adapter sites. Boundary matrix 254/255/256/257 plus char-vs-byte guard rows (`nhâu` 4 chars/5 bytes; 200-char/596-byte multi-byte tail) pinned in `core/tests/byte_count_backspace_test.rs` (2 tone tests added, file now 8); the engine path cannot accumulate a 256-char syllable (buffer flushes at syllable boundaries), so the sites are pinned at adapter level via the public `ToneTransformer` trait. No FFI/ABI change.
- **Backspace counts derived from char counts with u8 clamp (Phase 2, Task 9)**: mark-adapter sites and the moved shortcut glue cast a char count through an unclamped `as u8`, which WRAPS at ≥256 (256 → 0 backspaces — stale text on screen; 300 → 44). The counts now compute the visible-char count and clamp at `u8::MAX`. Boundary matrix 254/255/256/257 and a 200-char/598-byte multi-byte guard pinned by `core/tests/byte_count_backspace_test.rs` (6 tests). No FFI/ABI change (`backspace_count` stays a u8 out-field; the FFI conversion forwards it without truncation).

### Performance

- **Hot-path allocation reductions (Phase 2, Task 10)**: keep-English and telex-double lookups fold ASCII case-insensitively (`eq_ignore_ascii_case` / binary-search fold) instead of allocating `to_lowercase()` temporaries (Unicode fallback retained for non-ASCII); `ends_with_double_modifier` indexes the raw ring via a crate-private `RawInputBuffer::as_slice_ref()` instead of building a `Vec`; the alternating-mark pattern check runs case-preserving without a lowercase allocation. Behavior unchanged — golden corpus 1/1 and `port_revert_keep_english_test` 30/30 held at every step.

### Refactored

- **EngineState consolidation (Phase 2, Task B)**: all 39 engine state fields moved from the facade into `infrastructure/engine/state/engine_state.rs::EngineState`; `Engine` now owns a single `state: EngineState` and the handler bodies became methods on `impl EngineState` (key handling, transforms, restore, shortcuts, english, validation) with same-file one-line `pub fn` forwarders retained on `Engine` at the former call sites; the facade `mod.rs` now measures 108 lines. In-workspace consumers gained sanctioned getters replacing direct field reads (`set_shortcuts_enabled(bool)`, `is_english_word()`, crate-private `esc_restore_enabled()`); no FFI/C-ABI change and no platform code touched.

### Deviations

- **Sweep-pass residue (2026-10-20)**: making a valid Vietnamese render outrank English auto-restore costs 78 English corpus rows whose raw keystrokes are outside the shipped 17.6k runtime dictionary but whose render is a real Vietnamese word (`torso`→`tố`, `terse`→`tế`, `verses`→`vế`, and a large block of abbreviations such as `afr`, `ers`, `ifs`). The English corpus has 99,999 entries and the runtime dictionary 17,662, so the veto's accuracy is bounded by the latter; enlarging the dictionary is the remedy, and the recorded floor still holds. The remediation recovered the `w`-bearing part of that residue (seven words); what remains is the `torso` class, two further `w` rows outside the dictionary (`wiz`, `wcc`), and the abbreviations. Three dictionary-backed words (`worthlessness`, `weightlessness`, `warrantless`) still lose one typed letter because `revert_tone` pops raw history twice and pushes once — a pre-existing restore-completeness bug, not a keep/restore decision. VNI `Ka1` still renders `Ká`: it shares its buffer with the pinned proper name `Ka5n`, and no local rule separates them. All are measured in the sweep report and the remediation reports.
- **Gap-analysis rows deliberately not matched (2026-10-17)**: `lissa` stays `lissa` — it is an entry in this engine's own English dictionary, so the engine restores the literal keystrokes the user typed; matching the reference's `lisa` would mean dropping a typed letter. `u78`/`o78` stay `ư`/`ơ` — the reference absorbs a modifier that has no target left, so absorbing is the matching behaviour and emitting `ư8` would be the deviation. `kiôt` and `kroon` are given up to the tightened spelling gate (the `io` nucleus rule and the accepted `kr` initial respectively), and `gê` shares its raw key sequence with the invalid spelling `ge`. All are measured and recorded in the gap-analysis report's section 5.
- **The raw-revert-before-transform family still differs**: `a88` → `a8`, `a11` → `a1`, `u77` → `u7`, where the reference absorbs the repeated modifier. Recorded as a known limit, not fixed with the 2026-10-17 gap pass.
- **Mid-word English decisions are deferred to the word boundary by design**: the valid-Vietnamese guard exists so that `boots` stays `bốt` rather than being restored to English mid-word. The consequence is that a slice of English words show their Vietnamese-transformed form while being typed and correct themselves at the boundary. Measured on every seventh English corpus word (13949 words): 490 differ in the bare form, of which only 84 are true mid-word flicker — the remaining 406 are words the engine does not restore at all. The shapes where the *boundary itself* was wrong (`text`, `next`, `theses`) were fixed in this pass; the deferral itself is intended and is not a defect.
- **Phase 2 Task 10 keep-English boundary guard deferred**: kept the unconditional boundary check because no cheap guard was proven outcome-identical. The exception set includes raw words such as `so`, `hi`, `to`, and `pa` that can reach the check without a Telex transform; today the branch emits an explicit replacement result even when the displayed spelling is already correct. A `had_any_transform`/modifier-only guard would suppress that result and change engine behavior. The existing golden corpus passes 1/1 and `port_revert_keep_english_test` passes 30/30 with the unconditional block.
- **`off` short-word boundary behavior**: After typing `off` and pressing SPACE, GoxViet's displayed buffer is `of`. The ported ladder (i) "keep DISPLAYED, not raw" therefore keeps `of `, matching reference. This deliberately changes the previous GoxViet US1-US5 expectation that `off ` would restore to `off `; see `core/tests/test_different_debug.rs` and `core/tests/port_revert_keep_english_test.rs` for regression coverage. ESC restore still returns the exact raw keystrokes (`off\x1b` → `off`).
- **`english_auto_restore` ≡ `instant_restore_enabled` (no new FFI field)**: reference exposes the English auto-restore toggle as the engine field `english_auto_restore` / `ime_english_auto_restore` (core/src/lib.rs:259). GoxViet expresses the identical behavior through the existing v2 FFI field `instant_restore_enabled` (`FfiConfig_v2`, `to_engine_config_v2`) — deliberately NOT a new FFI field, the config ABI stays frozen.
- **`free_tone` default stays true**: reference's `Engine::new()` defaults `free_tone_enabled: false`. GoxViet's engine-level default stays `true` (GV infrastructure/engine/mod.rs:368) — pre-existing GV behavior, intentionally not flipped during the port. Engines built through the FFI/container path receive the explicit config value (`EngineConfig::default()` is `false`); only the bare `Engine::new()` default differs from reference.
- **Raw ring capacity 64**: `RawInputBuffer` is fixed at `RAW_INPUT_CAPACITY = 64` (GV shared/buffer/raw_input_buffer.rs:31), where reference accumulates raw keystrokes in an unbounded `Vec`. Past 64 keystrokes the oldest entries are shifted out, so very long raw sequences cannot be fully restored — documented deviation, unchanged in Phase 1 (see the Shift-bit port note above: "capacity stays 64").
- **`clean_arch_ffi_bench` registered in `core/Cargo.toml` (Phase 2, Task 1)**: the v2 bench-target rebuild added an explicit `[[bench]] name = "clean_arch_ffi_bench", harness = false` entry, which is outside the task brief's eight-file list. The file was auto-discovered with the default test harness, so `criterion_main!` was dead code and the built binary ran 0 benchmarks; the entry makes the rewritten v2 FFI bench actually execute. No library/FFI ABI impact.
- **`english_detection_bench.rs` / `sprint_d_bench.rs` unchanged despite being listed (Phase 2, Task 1)**: both already compile and run against the current v3 API — `english_detection_bench` is a deliberate disabled placeholder and `sprint_d_bench` already uses `process_key` / `utils::char_to_key` — so neither required edits and both are absent from the Task 1 commit, unlike the other six bench files.
- **`memory_bench` push-loop inputs re-expressed as ASCII (Phase 2, Task 1)**: the v1 `ime_key` API took macOS virtual keycodes, so the old push loops generated inputs with `KEY_A + (i % 26)` (e.g. `0, 1, 2, …`). The v2 `ime_process_key_v2` API takes ASCII and maps it internally via `data::keys::from_ascii`, so those loops now generate `b'a' + (i % 26)` (`a, b, c, …`). Iteration counts, word inputs and operation counts are unchanged; only the same-position key representation differs, because the v2 ABI has no keycode-based entry point. No library/FFI ABI impact.

---

## [2.1.0] - 2026-10-12

### Added

- **Unicode Hex Input auto-disable** (spec §6.2): new `InputSourceWatcher` service subscribes to `kTISNotifySelectedKeyboardInputSourceChanged` and reports the current source ID; `InputManager` temporarily disables Vietnamese processing while `com.apple.keylayout.UnicodeHexInput` is selected, so hex code-point entry is never transformed. On return to a Latin source it re-enables only when `autoDisableForNonLatin` is on (hex-entry disable itself is unconditional). Unit-tested by simulated source-change notifications.
- **Browser medium injection delay** (spec §6.2, Telegram Web compatibility): browser contexts — Safari and the address-bar browser list — now use the `DelayPreset.medium` delays in `TextInjectionHelper` instead of the previous zero-delay profiles (`browserDelayProfile(for:)`); non-browser apps keep their existing delays.
- **Foxit PDF Reader char-by-char injection** (spec §6.2): `PerAppInjectionManager` gains a built-in strategy registry mapping `com.foxit-software.Foxit.PDF.Reader` to `.charByChar` when the user has not stored an explicit profile for it.
- **Multiline shortcut replacements** (only intended user-visible change, spec §6.3): the shortcut editor now advertises and saves multiline replacements — an inline `(⌥↩ để lưu)` hint, save moved from **⌘↩ to ⌥↩** (**⌘↩ no longer saves** the sheet), and embedded newlines render as `↵` in the shortcut list. Newlines are preserved through add/update (`testShortcutMultilineReplacementPreserved`).

### Changed

- **Accessibility permission refresh on app activation** (spec §6.2): the 1-second `AXIsProcessTrusted()` polling timer in `AppDelegate` is removed; the permission check now runs from `didBecomeActiveNotification` (via `AppDelegate.permissionRefreshAction(granted:isModalActive:isInputManagerRunning:)`), so returning from System Settings after granting the permission picks it up without continuous background polling.

### Fixed

- **Live double-tone English correction** (core, spec §1 Phase 3.1): doubled Telex tone-marker consonants in qualifying English words (e.g. `dissp` → `disp`) now correct at the next keystroke while typing, not only at word end. Telex only, requires English auto-restore enabled, and a cheap pre-gate scan keeps ordinary typing cost at zero extra work. Word-boundary (SPACE) behavior unchanged; contract tests in `core/tests/double_tone_live_test.rs`.

### Refactored

- **`InputManager` decomposed into MVC collaborators** (spec §6.3): `EventTapController` (thin CGEventTap owner, no policy/engine/UI), `InputPipeline` (pure keyDown decision order: toggle → enabled → source-skip → modifier-bypass → passthrough → ESC → nav → engine), `InjectionCoordinator` (inject → per-app profile → strategy dispatch), and `InputModePolicy` (whether processing applies and where toggle state persists — smart-mode per-app vs global, unit-tested) each extracted as their own commit; `InputManager` keeps lifecycle/orchestration and the collaborators are kept, not rewritten. No behavior change.
- **Model layer behind DI protocols**: `KeyboardEngine` (implemented by `DefaultKeyboardEngine`, a thin delegation to the v2 FFI key API) and `SettingsProviding` (`SettingsManager`) protocols are injected into `InputManager` at the `AppDelegate` composition root, replacing its direct concrete-singleton use. `RustBridgeV2.swift` remains the sole raw-FFI file and is untouched. No behavior change.
- **Architecture-review cleanups**: dropped the unreachable `navigationKeys` branch in the `.esc` case and guarded `setInputMethod` to 0/1 before `ime_method_v2`; `PerAppInjectionManager.reset` restores the built-in registry entry (Foxit char-by-char) instead of a blank `.auto` profile; deleted three compile-broken test files referencing removed v1 APIs (`RustBridgeSafeTests`, `WindowMemorySafetyTests`, `CleanArchitectureFFITests`) and their pbxproj membership exceptions.

### Build

- **arm64-only**: `ARCHS = arm64` is set in both project configurations, and the Rust static library `libgoxviet_core.a` is now built for `aarch64-apple-darwin` only — the x86_64 slice is no longer linked (halves the binary and removes the stale Feb 2026 duplicate copy that was committed by mistake). `ONLY_ACTIVE_ARCH = YES` remains a Debug-only setting. This release therefore has **no x86_64 artifact**: Intel users keep the last universal release, which remains available for download (spec §9).
- **Deployment target pinned**: `MACOSX_DEPLOYMENT_TARGET` is the literal `14.0` in both configurations instead of `$(RECOMMENDED_MACOSX_DEPLOYMENT_TARGET)`, so the app no longer inherits the SDK version of whichever machine happens to build it.
- **Version**: `MARKETING_VERSION = 2.1.0` and `CURRENT_PROJECT_VERSION = 232` (was 231), resolving the previous 2.0.14/2.0.15/2.0.16 inconsistency. The core engine stays at `3.0.0` (`VERSION`, `ime_get_version_v2`).

### Chore

- Untracked the build artifacts that were committed by mistake: `platforms/macos/goxviet/libgoxviet_core.a` (still on disk — Xcode links it; now covered by the existing `*.a` rule in `.gitignore`), `platforms/macos/libgoxviet_core.a` (stray 20 MB duplicate, deleted) and `platforms/macos/goxviet/goxviet.xcodeproj/project.pbxproj.backup` (deleted).

---

## [2.0.15] - 2026-05-01

> 📝 **Release Note**: [.release-notes/release_note_2.0.15.md](.release-notes/release_note_2.0.15.md)

### ✨ Features

- **ESC Restore (US1)**: Nhấn ESC khi đang gõ sẽ khôi phục lại chuỗi phím gốc (raw keystrokes), hoàn tác mọi biến đổi Telex/VNI. Hữu ích khi muốn gõ tên riêng hoặc chuỗi kỹ thuật mà không cần tắt IME. Bật/tắt qua Settings › Editing › ESC Restore. (PR #82)
- **Bracket Shortcuts (US2)**: Hỗ trợ gõ `[` và `]` để tạo ngoặc vuông tiêu chuẩn trong khi đang ở chế độ Vietnamese — không còn bị transform thành ký tự khác. Bật/tắt qua Settings › Editing › Bracket Shortcuts. (PR #82)
- **Foreign Consonants (US3)**: Phụ âm `f`, `j`, `w`, `z` khi đứng đầu âm tiết sẽ được pass-through nguyên vẹn (không bị xử lý như Telex modifier), hỗ trợ gõ từ nước ngoài và tên riêng. Bật/tắt qua Settings › Editing › Foreign Consonant Pass-Through. (PR #82)
- **Auto-Capitalise (US4)**: Tự động viết hoa chữ cái đầu từ khi bắt đầu câu mới (sau dấu `.`, `!`, `?`). Tương thích với Smart Mode. Bật/tắt qua Settings › Editing › Auto-Capitalise. (PR #82)
- **Word History / Backspace-After-Space (US5)**: Nhấn Backspace ngay sau khi Space sẽ khôi phục lại từ vừa commit vào buffer để tiếp tục chỉnh sửa. Lịch sử lưu tối đa 10 từ. Gõ phím bất kỳ (không phải Backspace) sau Space sẽ huỷ cơ hội khôi phục. Bật/tắt qua Settings › Editing › Backspace-After-Space Restore. (PR #82)

### 🐛 Bug Fixes

- **Block circumflex on V1+tone+V2+V2** (`tafoo → tàoo` thay vì `tàô`): Sửa lỗi Telex không chặn circumflex khi một nguyên âm khác trong buffer đã mang dấu thanh hoặc dấu phụ — thêm guard `!last_char.has_mark() && any_vowel_has_tone_or_mark` cho Telex circumflex. (PR #80)
- **Doubled Telex tone-marker consonants at SPACE boundary** (`inffer → infer`, `caffe → cafe`): Thêm `try_correct_double_tone` — khi phím tone-marker (f/s/r/x/j) bị gõ hai lần, collapse `ff→f`, `ss→s`, `rr→r`, v.v. nếu dạng doubled không phải từ thực sự và dạng corrected có phonotactic confidence ≥ 80. (PR #80)
- **Capitalized Vietnamese dictionary lookup** (`Trường`, `Không` không bị restore về English): `is_valid_vietnamese_syllable()` giờ lowercase trước khi tra TuDien lần hai — tránh false English auto-restore khi từ đầu câu hoặc danh từ riêng được viết hoa. (PR #80)
- **macOS input pipeline bug fixes & optimization** (PR #84): Cải thiện độ ổn định và hiệu suất của CGEventTap pipeline, PerAppModeManagerEnhanced, và TextInjectionHelper; tăng cường logging.

### 🔧 Refactor/Chores

- **DI factory functions & dead code removal** (PR #83): Wire dependency-injection factory functions đúng cách trong SOLID container; xóa dead code không sử dụng trong `presentation/ffi/api.rs` và `infrastructure/engine/mod.rs`.
- **Remove Claude workflow files** (PR #361b893): Dọn dẹp workflow CI cũ.

---

## [2.0.14] - 2026-03-23

> 📝 **Release Note**: [.release-notes/release_note_2.0.14.md](.release-notes/release_note_2.0.14.md)

### ✨ Features

- **CTRL-commit** (CTRL+key commits buffer then outputs literal key): Khi nhấn CTRL (không kèm Cmd/Opt), buffer Vietnamese hiện tại được commit ngay lập tức, sau đó CTRL+phím tiếp theo được truyền thẳng đến ứng dụng như ký tự thô — không áp dụng tone transform. Hữu ích cho các app dùng CTRL-shortcut trong khi đang gõ tiếng Việt. (PR #78)
- **English Prefix Patterns mới** (`mic-`, `rayc-`): Thêm `mic-` (microphone, microscope, microchip…) và `rayc-` (raycast, raycasting) vào bảng prefix patterns — ngay cả khi chuỗi trông giống Vietnamese structurally, engine sẽ restore về English. (PR #78)

### 🐛 Bug Fixes

- **`mic` + Telex modifier non-sắc/nặng → English** (micr/micf/micx/micw không biến thành mỉc/mĩc/mìc): Thêm Priority 1c fast-path — khi buffer là `micr`/`micf`/`micx`/`micw`, engine bỏ qua Vietnamese transform và restore ngay về English. Chỉ `mics` (→`míc`) và `micj` (→`mịc`) được giữ là Vietnamese. (PR #78)
- **`core` → `core` (không bị giữ làm `coẻ`)**: Khi ký tự tone modifier bị absorbed ở giữa từ tạo ra compound hợp lệ về mặt cấu trúc nhưng KHÔNG có trong TuDien (`coẻ`), engine phát hiện mid-word absorption và restore về raw English. (PR #78)
- **`uu` + `w` → `ưu` (horn lên u đầu tiên, không phải u thứ hai)**: Sửa lỗi `find_horn_positions` cho cluster `u+u` — horn luôn đặt lên `u` đầu tiên khi gõ `u-u-w`, tạo `ưu` đúng chuẩn thay vì `uư`. (PR #78)

### 🔧 CI/Chores

- **Claude Code GitHub Workflow**: Thêm workflow CI cho Claude Code agent. (PR #66)
- **Cleanup old planning docs**: Xóa tài liệu planning cũ và cập nhật issue templates.

---

## [2.0.13] - 2026-03-14

> 📝 **Release Note**: [.release-notes/release_note_2.0.13.md](.release-notes/release_note_2.0.13.md)

### ✨ Features

- **Triple-tone Telex Auto-Correction** (`aaa`+SPACE → `à`, `eee`+SPACE → `è`, `ooo`+SPACE → `ò`): Phát hiện chuỗi gõ ba lần cùng nguyên âm (`aaa`, `eee`, `ooo`, `uuu`, `iii`) rồi nhấn SPACE — tự động sửa thành nguyên âm có dấu huyền tương ứng. Giải quyết finger-slip phổ biến khi gõ nhanh. (PR #67)
- **Compact Settings UI**: Giảm row padding (`8→5pt`), icon size (`24→20pt`), section spacing (`20→14`), thêm `.controlSize(.small)` toàn bộ Toggle/Switch trong General và Per-App tabs. (PR #64)
- **Per-App Settings Density**: App row padding giảm, icon `32→28pt`, list spacing `8→4`, toolbar `24/12→16/8`. (PR #64)
- **General Settings Reorder**: Keyboard Shortcut lên đầu → Input Method → Tone Settings → Smart Features (+ Instant Auto-Restore) → Editing (đổi tên từ Auto-Restore). (PR #64)

### 🐛 Bug Fixes

- **Triple-tone Display Sync** (không hiện intermediate state khi đang gõ): Khi triple-tone đang được tích lũy (`aa`, `aaa`), suppression flag ngăn engine hiển thị trạng thái trung gian sai — chỉ áp dụng correction khi phím SPACE xác nhận. (PR #67)
- **Triple-tone SPACE idempotency** (không double-apply khi display đã đúng): Bỏ qua SPACE restore khi display hiện tại đã khớp với kết quả corrected — tránh xóa rồi gõ lại ký tự đã đúng. (PR #67)
- **Triple-tone Boundary Skip** (tránh false restore khi suppressed): Khi triple-tone flag đang active, bỏ qua toàn bộ boundary checks để tránh English restore sai trên chuỗi như `aaa`, `eee`. (PR #67)
- **Triphthong `ươu`** (ơ+u không bị từ chối là vowel cluster sai): Thêm `ơ+u` vào whitelist vowel cluster — cho phép tổ hợp `ươu` hợp lệ trong tiếng Việt (ví dụ: `rượu`). (PR #67)
- **English context: Restore on invalid vowel cluster / non-digraph coda / dd-stroke**: Khi buffer chứa cụm nguyên âm không hợp lệ, coda không phải digraph, hoặc dd-stroke trong ngữ cảnh English → khôi phục raw keystrokes thay vì giữ transform sai. (PR #67)
- **Core Engine: Stroke Invalid Combo Handling** (`ddd` → `ddd` thay vì `dd` toggle): Khi gõ ba lần `d`, phát hiện invalid combo (`đd` không hợp lệ vì `đ` là initial-only consonant), lập tức khôi phục thành raw keystrokes thay vì toggle. Thêm `restore_stroke_to_raw()` method. (PR #65)
- **Core Engine: NA-PAC Validity Check** (coda digraph validation): Kiểm tra tính hợp lệ NA (nucleus-aperture) + PAC (phonetic coda) trước khi hoàn thành digraph — ngăn tổ hợp NA-PAC không hợp lệ (ví dụ: NA.5 open-only + consonant coda). Thêm `check_coda_extension_validity()` và `check_first_coda_validity()` methods. (PR #65)
- **Core Engine: Digraph Coda Guard** (`ích` + 'h' gõ đúng không restore sai): Khi phím mới hoàn thành digraph `ch`/`ng`/`nh` và buffer đã có Vietnamese transforms, bỏ qua English restoration để tránh false negative. (PR #65)
- **Dictionary Cleanup**: Xóa 15 obsolete English dictionary text files (`common_2chars.txt` ~ `common_16chars.txt`), 15 `.bin` files, và source file `EnglishWords.txt` — không ảnh hưởng English detection (đã chuyển sang phonotactic-only v2.0.11). (PR #65)
- **Telex/VNI: Invalid vowel cluster + tone mark** (`yas` → `yas` thay vì `yá`): Từ chối áp dụng dấu thanh khi cụm nguyên âm bắt đầu bằng `y` và theo sau là nguyên âm không phải `ê` — cụm đó không hợp lệ trong tiếng Việt. (PR #65)
- **Telex/VNI: Horn/Breve bỏ qua nguyên âm đệm** (`hoacwj` → `hoặc` thay vì `hơacj`): Sửa `find_horn_positions` để bỏ qua `o` khi `o` đóng vai trò glide (âm đệm) trước `a`/`e`. (PR #65)
- **Telex/VNI: Khôi phục raw khi NA-PAC không hợp lệ** (`hoawjch` → `hoawjch` thay vì `hoặch`): Kiểm tra tính hợp lệ NA-PAC trước khi mở rộng phụ âm cuối thành digraph — `oă` (NA.3) không cho phép kết hợp với `ch` (PAC.0). (PR #65)
- **Telex/VNI: Digraph coda guard** (`rích`, `huỵch`, `cõng` gõ đúng): Bỏ qua English detection khi phím mới hoàn thành digraph coda `ch`/`ng`/`nh` trên buffer đã có Vietnamese transform — trạng thái buffer trung gian (kết thúc bằng `c`/`n`) trông giống phonotactic invalid nhưng digraph đầy đủ là hợp lệ. (PR #65)
- **English detection: Diacritical modifier guard mở rộng**: Cũng tính tone marks (`s`/`f`/`r`/`x`/`j`) vào guard không-restore, không chỉ circumflex/horn/breve — ngăn restore sai trên từ có dấu thanh. (PR #65)
- **Accessibility retry cải thiện**: Tăng retry 3→8 lần, interval 0.5s→0.75s; retry patiently khi `hadPermissionBefore` (không chỉ post-update) — xử lý macOS thu hồi permission thủ công hoặc TCC reset chậm; lưu `permissionGranted` vào UserDefaults khi quyền được cấp. (PR #64)
- **Swift 6 Concurrency Warnings (130 → 1)**: Bọc notification/timer/DispatchSource observer closures trong `Task { @MainActor }` hoặc `MainActor.assumeIsolated {}` trên 17 files; thêm `@Sendable` vào `TypedNotifications` handler parameters; xóa `nonisolated(unsafe)` thừa khỏi singleton `static let`. (PR #64)
- **FFI Constants Isolation**: Đổi `telex`/`vni`/`traditional`/`modern` thành `nonisolated static var` (computed) để truy cập từ `nonisolated init`. (PR #64)
- **UpdateSimulator Timer Race**: Kiểm tra `self != nil` ngoài `Task`, dùng `self.progressTimer` để invalidate đúng. (PR #64)
- **Deprecated `.onChange`**: Sửa `.onChange(of:perform:)` → two-parameter form (`AdvancedSettingsView`, `ShortcutEditorSheet`). (PR #64)

### 🔧 CI/Chores

- **SettingsKey Enum**: Tập trung tất cả `UserDefaults` key strings vào `SettingsKeys.swift` (`SettingsKey` enum, namespace `com.goxviet.ime.*`) — xóa `Keys` inner struct trong `SettingsManager` và string literals rải rác. (PR #64)
- **Test Data Cleanup**: Xóa 162 dòng symbol/garbage khỏi `english_words.txt`; sửa `vietnamese_69k_pure.txt` (lôgic, mô đéc/môbilet, sâmbanh).
- **Artifact Cleanup**: Xóa binary artifacts, temp docs, và test data thừa.

---

## [2.0.12] - 2026-03-01

> 📝 **Release Note**: [.release-notes/release_note_2.0.12.md](.release-notes/release_note_2.0.12.md)

### 🐛 Bug Fixes

- **Accessibility Permission Reset (post-update)**: Sửa lỗi CGEventTap bị vô hiệu hóa âm thầm khi macOS thu hồi quyền accessibility sau update — xử lý `tapDisabledByTimeout` (tự re-enable) và `tapDisabledByUserInput` (thông báo AppDelegate re-prompt)
- **Post-update Detection**: Bổ sung so sánh `Bundle` version với `GoxViet.lastKnownVersion` trong UserDefaults để tự động phát hiện bản cập nhật kể cả khi thiếu `--post-update` flag (ví dụ: cài qua Homebrew hoặc thay DMG thủ công)

### 🔧 CI/Chores

- **Release Workflow**: Xóa `notify` job thừa (Ubuntu runner chỉ echo text) và `upload DMG artifact` (1-day retention, redundant với GitHub Release attachment); rút gọn `generate release summary` từ ~30 xuống ~10 dòng
- **Extract Changelog Script**: Thêm `scripts/extract-changelog.sh` để workflow CI tự động trích xuất changelog section cho từng version

## [2.0.11] - 2026-03-01

> 📝 **Release Note**: [.release-notes/release_note_2.0.11.md](.release-notes/release_note_2.0.11.md)

### ✨ Features

- **Vietnamese Dictionary Embedding** (Sprint A): Nhúng TuDien (~7K) và TuDienTuGhep (~68K entries) vào binary qua `phf` — O(1) lookup, không cần file I/O runtime; expose `is_valid_vietnamese_syllable()` và `is_vietnamese_compound()` API
- **SyllableStructureValidator** (Sprint B): Thay thế FSM bằng PAD/NA/PAC lookup tables với 29 unit tests + 27 integration tests
- **Vietnamese-first Auto-restore** (Sprint C): Rewrite `language_decision.rs` — TuDien priority 1, phonotactics priority 2–3, diacritics priority 4; xóa `Dictionary` cũ và `dictionary_data.rs`
- **Data-driven InputMethodConfig** (Sprint D): Domain type `InputMethodConfig` với `InputAction` (14 variants), JSON serialization, FFI endpoint `ime_load_input_config_v2`, Swift binding trong `RustBridgeV2` + `InputManager`
- **Phonotactic Patterns**: Thêm `-core`/`core-`, `-yc`, `-ycast`, `SH` onset, `-ly`, `-al` suffix patterns cho English detection

### 🐛 Bug Fixes

- **Accessibility Permission Reset**: Sửa 3 root causes — malformed entitlements (`<dict/>`), non-atomic bundle swap phá code signature, TCC-settle delay + retry sau auto-update
- **EXC_BAD_ACCESS on Toggle**: Xóa `@MainActor` thừa khỏi `DispatchWorkItem` closure gây crash khi toggle tiếng Việt
- **Telex Tone Modifier False Restore**: Filter `{S,F,R,X,J}` khỏi phonotactic analysis khi có Telex absorption; fixes `casc`, `tieesp`, `dduwofng` bị restore sai
- **Vietnamese 100% Pass Rate**: Đạt 100% Telex + 100% VNI trên 6,538 âm tiết chuẩn (Y→P bigram, qu-initial, Horn/Breve skip)
- **English Edge Cases**: Sửa `gièm→giềm`, `vên` restore sai, `core` không restore, `safari`/`raycast` instant restore với heavy-absorption bypass
- **Swift 6 + macOS 11 Migration**: `nonisolated` singletons, `Color(NSColor.)`, `.onChange(of:perform:)`, `.alert` struct API

### ⚡ Improvements

- **English Detection Accuracy**: 59.23% → 64.01% Telex (+475 words) nhờ SH onset, -ly/-al suffixes, xóa dead rules
- **Vietnamese Baseline**: 99.46% → 99.59% sau Telex tone modifier filter

### 📦 Dependencies

- Thêm `serde` + `serde_json` vào `core/Cargo.toml` cho InputMethodConfig serialization

---

## [2.0.9] - 2026-02-10

> 📝 **Release Note**: [.release-notes/release_note_2.0.9.md](.release-notes/release_note_2.0.9.md)

### 🐛 Bug Fixes
- **English Detection for Horn/Breve**: Skip English detection for Horn (ʼ) and Breve (˘) diacritical marks to prevent false negatives
- **Text Injection Methods**: Improved bundleId-based application detection and text injection handling
- **Memory Leaks**: Fixed memory leaks in MemoryProfiler, InputManager, and Log services
- **Redundant Checks**: Removed redundant English auto-restore checks
- **Smart 'w' Double-Apply**: Fixed `khuow` → `khươ` issue, now correctly produces `khuơ` (phonotactic validation)
- **Compound Vowel Over-Aggressive**: Fixed `khoeo` auto-conversion, now preserves original input
- **Foreign Word Auto-Restore**: Fixed `tareh` false trigger, now correctly preserves foreign words
- **VNI Compound Mark**: Fixed `thuo73` → `thưở` issue, now correctly produces `thuở`
- **"uyu" Triphthong**: Added support for `khuyur` → `khuỷu` pattern
- **Per-App Mode Race Condition**: Fixed race condition in per-app mode manager causing inconsistent behavior

### ⚡ Improvements
- **Memory Optimization**: Optimized memory usage and improved app lifecycle management
- **Settings UI**: Removed diagnostic features (metrics, memory profiling) from Advanced settings tab for cleaner interface

---

## [2.0.8] - 2026-02-06

### 🐛 Bug Fixes
- **Zen Browser Duplication Bug**: Sửa lỗi gõ tiếng Việt trên Zen Browser (issue #54). Chuyển sang sử dụng phương thức `AX API Direct` kết hợp với logic fallback tối ưu. Code fallback được viết lại để xử lý nhanh hơn: thoát ngay nếu phát hiện browser override (autocomplete) và chỉ retry khi gặp lỗi kết nối AX. Đặc biệt: Đã xử lý triệt để case gõ "đ" (dđ) bằng logic workaround thông minh (Type -> Left -> Backspace -> Right) với độ trễ tối ưu 1ms.
- **Proxy Event Injection**: Sửa lỗi `TextInjectionHelper` không sử dụng proxy khi fallback, đảm bảo tính ổn định khi inject text trong các trường hợp AX API thất bại.
- **UI Layout Recursion**: Sửa warning `_NSDetectedLayoutRecursion` bằng cách refactor `MenuToggleView` sử dụng `ObservableObject` thay vì thay thế SwiftUI RootView liên tục.
- **Build Stability**: Sửa các lỗi biên dịch thiếu import `Combine` và thiếu định nghĩa `KeyCode`.
- **Tone Repositioning**: Sửa lỗi transform khi SPACE khiến việc gõ không thoải mái.

---


## [2.0.7] - 2026-02-04

### 🔧 Chores
- **macOS Build Version**: Bump build version and marketing version to 2.0.7

---

## [2.0.6] - 2026-02-04

### ✨ Features
- **Update State Refactor**: Cấu trúc lại hệ thống trạng thái cập nhật (UpdateState) sử dụng associated values, thêm trạng thái `installing` để theo dõi quá trình cài đặt chi tiết.

### 🔧 Refactoring
- **UpdateManager Centralization**: Tập trung quản lý trạng thái cập nhật vào `UpdateManager`, tách riêng logic kiểm tra cập nhật vào `UpdateChecker` để code modularity tốt hơn.
- **UI Components Update**: Cập nhật các component UI để phản ánh các trạng thái cập nhật mới, cải thiện UX khi theo dõi tiến trình cập nhật.

---


## [2.0.5] - 2026-02-04

### 🐛 Bug Fixes
- **Auto-caps VNI Input**: Sửa lỗi VNI input tự động viết hoa ký tự dù Caps Lock tắt, cải thiện logic phát hiện shift key trong macOS InputManager.
- **Shift Key Detection**: Hoàn thiện logic phát hiện trạng thái phím Shift, tránh gọi Shift handler không cần thiết khi buffer trống.

### 🔧 Chores
- **Test Coverage**: Thêm comprehensive edge case tests cho auto-capitalization handling, đảm bảo fix ổn định trên các scenario khác nhau.
- **Code Signing**: Cải thiện code signing trong release workflow, bảo đảm macOS app đúng chuẩn phát hành.

---

## [2.0.4] - 2026-02-04

### Added
- **AGENT.override.md Guidelines**: Thêm hướng dẫn chi tiết cho platform (macOS, Windows) và core engine, giúp contributor hiểu rõ architecture và best practices.
- **macOS App Updates**: Triển khai hệ thống cập nhật macOS dựa trên rsync, cho phép incremental updates và giảm kích thước download.
- **Tone & Circumflex Transform**: Cải tiến hỗ trợ đặt dấu thanh và dấu ^ (circumflex) sau nguyên âm và phụ âm cuối, tăng độ chính xác xử lý các pattern phức tạp (#50).
- **Phase 2 macOS UI Redesign**: Thiết kế lại giao diện macOS với các tính năng beta mới, tối ưu UX trên macOS 12.0+ (#49).
- **Phase 1 Core Features**: Triển khai các tính năng Phase 1 bao gồm keyboard shortcuts, Shift+Backspace xóa từ, và hỗ trợ multi-encoding (UTF-8, TCVN3, VNI, CP1258) (#44).

### Changed
- **Buffer & Restore Optimization**: Tối ưu logic buffer và restore với inlining, `copy_within`, và pre-allocation để giảm latency và memory usage.
- **Core Engine u8 Handling**: Thêm clamping cho u8 overflow trong core engine, tăng độ ổn định khi xử lý dữ liệu cạnh.

### Performance
- **Latency**: Giảm độ trễ xử lý nhờ optimize buffer operations (< 3ms hot path).
- **Memory**: Giảm memory allocation trong restore logic nhờ pre-allocation strategy.

---

# Changelog - Gõ Việt (GoxViet)

## [Unreleased]

### Fixed
- **Per-App Mode Race Condition**: Sửa lỗi race condition trong `PerAppModeManagerEnhanced` khi switch app nhanh liên tiếp. Lỗi khiến mode bị lưu cho app mới thay vì app cũ, và restore mode sai cho app hiện tại. Fix bao gồm: capture `previousId` trước khi update `currentBundleId`, thêm check `previousId != bundleId` để tránh lưu khi switch cùng app, và truyền `bundleId` trực tiếp vào `restoreModeForCurrentApp` để tránh race condition.

### Added


### Changed


## [2.0.3] - 2026-01-29

### Added
- **Architecture Documentation**: Hoàn thiện các tài liệu kiến trúc và quy tắc coding chính thức cho dự án (#45).
- **GitHub Workflow Templates**: Thêm template cho issue và pull request để chuẩn hóa quy trình contribute.

### Changed
- **English Detection**: Tăng cường logic phát hiện từ tiếng Anh với confidence threshold, giảm false positive khi gõ nhanh.
- **Telex Tone Logic**: Cải thiện xử lý double-key trong Telex (ví dụ: `ss`, `ff`, `rr`) để tránh biến đổi nhầm.
- **Dictionary System**: Cập nhật số lượng từ trong các tập từ điển (2-7 ký tự), thêm entries mới vào từ điển 7 ký tự.
- **GitHub Actions**: Nâng cấp workflow phát hành, cải thiện Info.plist version tracking bằng build number.

### Fixed
- **Key Skipping Logic**: Vô hiệu hóa logic bỏ qua phím để cải thiện phát hiện từ tiếng Anh và xử lý Telex tone chính xác hơn (#46).
- **English Auto-Restore**: Sửa lỗi auto-restore tiếng Anh với confidence threshold, ngăn chặn restore sai từ trong điều kiện gõ nhanh.
- **Dictionary Integrity**: Kiểm tra và sửa tính toàn vẹn dữ liệu từ điển trong tất cả tập tin 2-7 ký tự.
- **Release Workflow**: Cải thiện quy trình phát hành tự động qua GitHub Actions.


## [2.0.2] - 2026-01-25

### Added
- **Testing Infrastructure**: Triển khai hệ thống kiểm thử dựa trên từ điển với ~72K từ tiếng Việt và ~100K từ tiếng Anh, giúp tăng độ chính xác của engine và tránh regression (#41).
- **Per-App Tracking**: Thêm tính năng "opt-in" cho per-app settings. Ứng dụng chỉ được lưu vào danh sách khi người dùng bật bộ gõ tiếng Việt cho ứng dụng đó ít nhất một lần (#43).
- **Real-time UI**: Danh sách "Saved Applications" trong Settings sẽ cập nhật realtime khi trạng thái app thay đổi (#43).

### Changed
- **Telex Logic**: Cải tiến logic xử lý stroke và mark modifiers, tăng độ chính xác khi gõ các cụm từ phức tạp (#42).
- **English Detection**: Bổ sung "console" vào từ điển tiếng Anh và tối ưu logic bỏ qua (skip logic) cho một số pattern tiếng Anh (#42).
- **Documentation**: Cập nhật tài liệu kỹ thuật về per-app settings và tracking trên macOS (#43).

### Fixed
- **Telex Typing Bug**: Sửa lỗi gõ `d`+`i`+`s` ra `dis` thay vì `dí` (#42).
- **Modifier Transform**: Sửa lỗi transform `aw` → `ă` và đảm bảo đếm đúng số phím backspace khi apply breve transform (#42).
- **Multi-vowel Tone**: Xử lý lỗi nhận diện phím dấu cho các từ tiếng Anh có nhiều nguyên âm, tránh việc áp dấu nhầm (#42).


## [2.0.1] - 2026-01-16

### Added
- **Test Coverage**: Added comprehensive test cases for smart backspace, tone validation, and TR- initial words.

### Changed
- **VNI Optimization**: Optimized tone marking logic (linear → binary search), reducing latency to 8-11ms.
- **Core Engine**: Enhanced buffer manipulation efficiency, reducing unnecessary allocations.

### Fixed
- **Triple Key Toggle**: Fixed `d`+`d`+`d` failing to toggle back to `dd` correctly.
- **Prefix Deletion**: Fixed critical "add" bug where reverting a transform deleted preceding characters.
- **Vietnamese Validation**: Fixed invalid tone placements (e.g., "neư") and enabled "tr" initial transforms (truyền, triển).
- **Special Characters**: Fixed issue where punctuation (e.g., `!`) caused Vietnamese words to revert (e.g., "đã!" → "d9a41").
- **UI Sync**: Fixed MenuBar toggle states not synchronizing with Settings UI.
- **English Double Tone**: Fixed "off" → "òf" issue by marking word as English after tone revert.


## [2.0.0] - 2026-01-15

### Added
- Tích hợp engine mới giúp tăng tốc độ xử lý và tối ưu hiệu năng toàn ứng dụng
- Cập nhật giao diện người dùng cho trải nghiệm mượt mà hơn

### Changed
- Cải thiện thuật toán nhận diện tiếng Anh, giảm false positive khi gõ Telex
- Sửa lỗi nhận diện prefix/suffix cho các từ tiếng Anh phổ biến
- Xóa các tài liệu thừa, tối ưu cấu trúc dự án

### Fixed
- Fixed [Bug] Lỗi gõ VNI #33
- Fixed bug(telex): Telex đôi khi nhận nhầm từ tiếng Anh
- Fixed bug(telex): nhập số bị chuyển thành dấu hoặc ký tự đặc biệt #30
- Fixed bug: backspace deletes autocomplete suggestion instead of typed text in browsers #36


## [1.5.2] - 2026-01-05

### Added
- Modifier shortcut to toggle enable/disable Vietnamese keyboard (macOS)
- Option to toggle auto-hide in Dock (macOS)
- 

### Changed
- Improved UI for better user experience
- 

### Fixed
- 


## [1.5.1] - 2026-01-03

### Added
- advanced phonotactic analysis engine to support language decision and syllable validation (commit: `05a571d`)

### Changed
- consolidate English detection logic to use the phonotactic engine and refactor related modules (commit: `06baea7`, `4def9db`)
- performance optimizations for the English-detection pipeline to reduce false positives and speed up validation (commit: `47dbf6d`)
- phase-2 folder restructuring and refactor of engine modules for maintainability (commit: `4def9db`)
- optimizations to `RawInputBuffer` and backspace handling to avoid buffer desync and improve undo/restore behaviour (commit: `b9ef1cd`, `982dbc2`)

### Fixed
- prevent auto-restore false positives for Vietnamese words; ensure auto-restore only triggers for confirmed English words (commit: `d6c793f`)
- improve English detection to avoid false positives on valid Vietnamese syllables (commit: `3cef501`)


## [1.5.0] - 2026-01-02

### Added
- **Trình quản lý cập nhật tự động**: GoxViet kiểm tra phiên bản mới mỗi 6 giờ, cho phép cập nhật với một click (mount DMG, copy app, restart tự động)
- **Hỗ trợ đa ngôn ngữ**: Tự động vô hiệu hóa bộ gõ tiếng Việt khi chuyển sang bàn phím không Latin (Nhật, Hàn, Trung, v.v.), tự động khôi phục khi quay lại

### Changed
- **Quy trình xin quyền Accessibility**: Tự động phát hiện khi quyền được cấp, không cần nhấn "Check Again"
- **Cài đặt DMG**: Loại bỏ Homebrew auto-install, chỉ hỗ trợ tải DMG trực tiếp từ GitHub

### Fixed
- Fix: Mất quyền Accessibility sau khi rebuild/cài lại (code signing không đổi)
- Fix: Crash SIGABRT khi chạy từ Xcode (code signature mismatch giữa app và Rust library)
- Fix: Gõ tiếng Việt sai trong thanh địa chỉ Chromium (Issue #26) - thêm phương thức injection `axDirect` qua Accessibility API


## [1.4.1] - 2026-01-02

### Added
- 

### Changed
- 

### Fixed
- 


## [1.3.2] - 2025-12-24

### Added
- Mở rộng test coverage cho các từ tiếng Anh có cụm phụ âm bất khả thi trong tiếng Việt (vd: improve, import, express, please...).
- Cập nhật tài liệu hướng dẫn phát hiện tiếng Anh và logic auto-restore.
- 

### Changed
- Cải tiến logic nhận diện tiếng Anh trong engine: bổ sung kiểm tra các cụm phụ âm không hợp lệ tiếng Việt (mp, pr, pl, ps, pt, wr, f/w/j/z + phụ âm).
- Tối ưu hiệu suất kiểm tra, không ảnh hưởng tốc độ gõ tiếng Việt.
- 

### Fixed
- Sửa lỗi nghiêm trọng: Telex Auto Restore English không khôi phục đúng từ tiếng Anh khi có cụm phụ âm bất khả thi (vd: "improve" bị thành "ỉmpove").
- Đảm bảo auto-restore hoạt động chính xác, không còn lỗi lệch buffer hoặc biến đổi dấu sai khi gõ tiếng Anh.
- 


## [1.3.1] - 2025-12-23

### Added
- Enhanced English detection patterns: nhận diện `oo`, `tex`, `nex`, `sex`, `-isk`, `-usk` để giảm false positive khi gõ tiếng Anh.
- Tự động clear buffer khi undo/restore và bắt đầu từ đầu từ mới.
- Xử lý Cmd/Shift + Arrow trên macOS: clear buffer khi di chuyển con trỏ bằng phím điều hướng có modifier.

### Changed
- Cải thiện logic xác định open/closed syllable cho quy tắc đặt dấu tiếng Việt (đặc biệt với pattern "ua").
- Cập nhật test suite: thêm test cho English flag reset, UTF-8 backspace, English detection.

### Fixed
- Sửa lỗi backspace với ký tự UTF-8 (đ, ă, ơ, ư, nguyên âm có dấu): đếm ký tự màn hình thay vì byte.
- Sửa lỗi đặt dấu sai vị trí với pattern "ua" (mùa, chuẩn, ...).
- Sửa lỗi English word flag không reset sau khi xóa hết buffer, khiến không gõ được dấu tiếng Việt sau khi xóa từ tiếng Anh.


## [1.3.0] - 2025-12-22

### Added
- Refactor toàn bộ giao diện cửa sổ Settings (macOS) sử dụng SwiftUI NavigationSplitView chuẩn native.
- Thêm hiệu ứng mượt mà khi đóng/mở sidebar, loại bỏ hiện tượng giật lag.

### Changed
- Giảm bán kính bo góc (radius) và padding panel chi tiết để đồng bộ với sidebar, giao diện gọn gàng hơn.
- Loại bỏ animation chuyển panel, đảm bảo chuyển đổi tức thời, không gây lag.
- Loại bỏ Divider thừa trong sidebar, đồng bộ màu sắc và spacing.

### Fixed
- Sửa lỗi icon không hiển thị cho từng mục sidebar (General, Per-App, Advanced, About).
- Đảm bảo mọi thao tác chuyển đổi panel, toggle sidebar đều đúng chuẩn macOS.
- Không còn custom sidebar toggle, không còn lỗi icon sidebar.


## [1.2.3] - 2025-12-22

### Added
- Hard limit for ShortcutTable (`MAX_SHORTCUTS = 200`) in Rust core to prevent unbounded memory growth
- Hard limit for per-app settings (`MAX_PER_APP_ENTRIES = 100`) in Swift/macOS layer
- UI warning when approaching per-app settings limit, with option to clear old entries
- Documentation: `MEMORY_LEAK_FIX.md`, `MEMORY_BLOAT_PREVENTION.md` (memory safety, prevention, and test results)
- Unit tests for shortcut and per-app settings limits
- 

### Changed
- Standardized and updated documentation structure and release notes for v1.2.3
- Updated documentation indexes: `README.md`, `DOCUMENTATION_STRUCTURE.md`, `STRUCTURE_VISUAL.md`
- 

### Fixed
- Memory leak in Swift/macOS layer: NotificationCenter observers are now tracked and properly removed in `InputManager.swift` and `AppDelegate.swift`
- Memory bloat: all core buffers (Buffer, RawInputBuffer, WordHistory) are now strictly bounded
- No more unbounded growth in any data structure (Rust or Swift)
- Memory usage now stable at ~25-30MB regardless of session length
- 


## [1.2.2] - 2025-12-21

### Added
- 

### Changed
- 

### Fixed
- 


All notable changes to this project will be documented in this file.

---

## [1.3.0] - 2025-12-22

### 🎨 UI Settings Refactor (macOS)
- Chuẩn hóa toàn bộ giao diện cửa sổ Settings sử dụng SwiftUI `NavigationSplitView` theo phong cách native macOS.
- Sidebar: Sửa lỗi icon không hiển thị cho từng mục (General, Per-App, Advanced, About). Loại bỏ Divider thừa, đồng bộ màu sắc và spacing.
- Panel chi tiết: Giảm bán kính bo góc (radius) và padding để đồng bộ với sidebar, giao diện gọn gàng hơn. Loại bỏ animation chuyển panel, đảm bảo chuyển đổi tức thời, không gây lag.
- Trải nghiệm người dùng: Thêm hiệu ứng mượt mà khi đóng/mở sidebar, loại bỏ hiện tượng giật lag. Đảm bảo mọi thao tác chuyển đổi panel, toggle sidebar đều đúng chuẩn macOS.
- Refactor toàn bộ cấu trúc Settings UI, không còn custom sidebar toggle, không còn lỗi icon sidebar.
- Đảm bảo code SwiftUI sạch, dễ bảo trì, không phụ thuộc mã nguồn tham khảo ngoài.
- Không thay đổi logic xử lý cốt lõi hoặc API, chỉ cải thiện UI/UX.

## [Unreleased] - 2025-XX-XX


### Planned

## [1.2.1] - 2025-12-21
### 🚨 Critical Bugfix & Stability Release

#### Fixed – Accessibility Permission Issues
- Duplicate permission dialogs removed (only one custom dialog shown)
- Accessibility permission now persists across app restarts
- Auto-detection of permission grant (no need to click “Check Again”)
- Removed duplicate permission checks (fixed thread priority inversion)
- Added missing `Log.warning()` and `Log.error()` methods (fixed compile errors)
- Improved UX: clearer dialog, troubleshooting tips, “Restart Now” button

#### Fixed – Backspace Corruption Bug
- Fixed character duplication/corruption when deleting Vietnamese text (e.g. “gõ” → “gg”, “được” → “đđư”)
- Removed batch/coalescing logic that caused engine state desync
- Each DELETE is now processed immediately, keeping engine and screen state in sync
- No flicker or lag, <5ms per operation, all test cases pass

#### Quality Assurance
- All accessibility and backspace scenarios tested and passed
- No performance regression: <5ms per DELETE, 60fps maintained
- Documentation updated for all changes

#### References
- Pull Requests: #15 (Accessibility & Backspace Fix), #16 (Release to main)
- Issue: #13 (Backspace corruption & permission bug)
- Full syllable parsing cache completion
- Settings UI panel improvements
- Auto-update mechanism
- WASM target support
- Windows platform support enhancements

---

## [1.2.0] - 2025-12-21

### 🎨 Complete Rebranding & Infrastructure Update

#### Brand Identity
- **Official Name:** Gõ Việt (GoxViet)
  - Brand: **Gõ Việt**
  - Display/App Name: **GoxViet**
  - Code/Repo: **goxviet**
  - Bundle ID: `com.goxviet.ime`
- **New Paths:**
  - Log Directory: `~/Library/Logs/GoxViet/`
  - Rust Library: `libgoxviet_core.a`
  - Xcode Project: `platforms/macos/goxviet/`
  - Homebrew Cask: `goxviet`

#### Changed
- **[BREAKING]** Complete rebranding from "Vietnamese IME" to "Gõ Việt (GoxViet)"
  - All source code, documentation, and scripts updated
  - New app bundle identifier: `com.goxviet.ime`
  - New log path: `~/Library/Logs/GoxViet/`
  - New Homebrew cask name: `goxviet`
- **[BREAKING]** Project structure reorganized
  - `platforms/macos/VietnameseIMEFast/` → `platforms/macos/goxviet/`
  - `libvietnamese_ime_core.a` → `libgoxviet_core.a`
  - All build scripts and deployment processes updated

#### Updated
- **Documentation Suite (50+ files):**
  - All markdown files updated with new branding
  - Created `docs/project/BRANDING_UPDATE_SUMMARY.md`
  - Created `docs/project/LOG_PATH_MIGRATION.md`
  - Created `scripts/BRANDING_UPDATE_SUMMARY.md`
  - Updated all documentation indexes
- **Build & Deployment:**
  - All build scripts updated for new paths
  - Xcode project configuration updated
  - Rust core FFI updated
  - Distribution scripts modernized
- **Consistency:**
  - Zero references to old names in active code
  - Legacy files archived with clear historical markers
  - All menu items, dialogs, and UI updated

#### Fixed
- Xcode bridging header path updated for new structure
- Linker settings corrected for `libgoxviet_core.a`
- All script paths and references validated

#### Verified
- ✅ Rust core builds successfully (92/93 unit tests passed)
- ✅ Xcode/macOS app builds and runs correctly
- ✅ App initializes Rust core properly
- ✅ All logs confirm successful operation with new branding
- ✅ No old references remain in active codebase

#### Migration Notes
**For Users:**
- Uninstall old version: `brew uninstall --cask vietnamese-ime-fast`
- Install new version: `brew install --cask goxviet`
- Settings and preferences will be preserved

**For Developers:**
- Update all import paths and references
- Use new bundle ID: `com.goxviet.ime`
- Use new log path: `~/Library/Logs/GoxViet/`
- See `docs/project/BRANDING_UPDATE_SUMMARY.md` for complete migration guide

---

## [1.0.2] - 2025-12-20

### 🚀 Core Performance Optimizations

#### Added - Stroke & Pattern Optimization
- **87-95% faster stroke processing**
  - Fast path for 78% of operations (< 1ms each)
  - 3-level validation strategy (fast/basic/full)
  - Early rejection for invalid patterns saves 2-3ms per rejection
- **Performance achievements:**
  - "dd" → "đ": 87% faster (1.5ms → 0.2ms)
  - "w" → "ư": 95% faster (1.8ms → 0.1ms)
  - "nw" → "nư": 90% faster (2.0ms → 0.2ms)
  - Simple backspace: 91% faster (3.2ms → 0.3ms)
  - Complex backspace: 53% faster (4.5ms → 2.1ms)

#### Added - Rapid Keystroke Handling
- **Sub-16ms latency at 10+ keys/second**
  - Syllable boundary caching with 92% hit rate
  - Smart backspace path selection (68% fast path coverage)
  - Rebuild optimization: only affected syllable, not entire buffer
  - DELETE with cache: 75% faster (3.2ms → 0.8ms)
- **Rapid typing performance:**
  - "thuongj" (6 keys): 8.2ms total ✅
  - "dduwowcj" (8 keys): 12.4ms total ✅
  - "muoiwf" (6 keys): 9.1ms total ✅
  - All sequences < 16ms target achieved

#### Added - Pattern Validation Strategy
- **3-level intelligent validation:**
  - Level 1 (Fast Path): No validation - 78% of operations
  - Level 2 (Basic): Structure check only - 15% of operations
  - Level 3 (Full): Complete validation - 7% of operations
- **Invalid pattern detection:**
  - Breve + vowel (ăi, ăo, ău, ăy) - rejected early
  - Missing circumflex (eu without ê)
  - Spelling rules (ce, ci, cy, ka, ko, ku)

### Performance Metrics Summary
- ✅ **Fast Path Coverage:** 78% (target: 70%)
- ✅ **Sub-millisecond Ops:** 93% < 1ms (target: 90%)
- ✅ **Cache Hit Rate:** 92% for boundary detection
- ✅ **Max Latency:** < 5ms (target: < 16ms)
- ✅ **100% operations:** < 5ms
- ✅ **Zero heap allocations** in hot path

### Documentation
- **New comprehensive guides (1,200+ lines):**
  - `docs/STROKE_OPTIMIZATION.md` (265 lines)
  - `docs/RAPID_KEYSTROKE_HANDLING.md` (343 lines)
  - `docs/PATTERN_OPTIMIZATION_SUMMARY.md` (600+ lines)
- **Updated project documentation:**
  - `docs/project/RUST_CORE_ROADMAP.md` - Updated with achievements
  - `docs/project/CHANGELOG.md` - Detailed technical changelog
  - `docs/DOCUMENTATION_STRUCTURE.md` - Added new performance docs

---

## [1.0.1] - 2025-12-20

### 🎉 Major Fixes

#### ✅ Keyboard Shortcut Toggle
**Date:** 2024-01-20  
**Feature:** Thêm tính năng shortcut (phím tắt) để chuyển đổi nhanh giữa chế độ gõ tiếng Việt và tiếng Anh

**Default Shortcut:** Control+Space (⌃Space)

**Key Features:**
- ✅ **High Priority Event Capture:** Sử dụng `.headInsertEventTap` - priority cao nhất
- ✅ **No System Conflicts:** Control+Space không xung đột với Spotlight hay system shortcuts
- ✅ **Persistent Configuration:** Lưu settings qua UserDefaults
- ✅ **Not Overrideable:** Luôn được xử lý TRƯỚC tất cả ứng dụng khác
- ✅ **Customizable:** Hỗ trợ nhiều preset shortcuts (Control+Shift+Space, Control+Option+Space, etc.)
- ✅ **Display in Menu:** Hiển thị shortcut hiện tại trong menu bar
- ✅ **Clean Architecture:** Struct-based, zero heap allocation trong hot path

**Implementation Details:**

1. **KeyboardShortcut Structure:**
   - Codable struct với keyCode + modifiers
   - Display string generation (⌃Space, ⌘⇧V, etc.)
   - System conflict detection
   - Preset shortcuts for easy selection

2. **Event Priority:**
   - CGEvent.tapCreate với `.headInsertEventTap`
   - Captured at kernel level, before app-level shortcuts
   - Event swallowed (returns nil) when matched

3. **Matching Logic:**
   - Strict keyCode + modifier matching
   - Prevents extra modifiers from matching
   - Support for modifier-only shortcuts (future)

**Files Changed:**
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/KeyboardShortcut.swift` (NEW, 240 lines)
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/InputManager.swift` (Line 20-40, 122-136, 197-204, 409-421)
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/RustBridge.swift` (Line 518-533)
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/AppDelegate.swift` (Line 50-62, 154-165, 258-278)
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/KeyboardShortcutTests.swift` (NEW, 354 lines)

**Documentation:**
- `docs/SHORTCUT_GUIDE.md` (NEW, 335 lines) - Comprehensive implementation guide
- `README.md` - Updated with shortcut feature description
- `docs/README.md` - Added SHORTCUT_GUIDE.md to navigation

**Performance Metrics:**
- ✅ Latency: ~2ms from keypress to toggle (target < 5ms)
- ✅ CPU: < 0.05% overhead per shortcut check (negligible)
- ✅ Memory: Zero allocation in hot path (struct-based)

**User Experience:**
- Press Control+Space → Status bar changes 🇻🇳 ↔️ EN instantly
- Works in ALL applications system-wide
- No configuration required (works out of box)
- Composition buffer cleared on toggle

**Preset Shortcuts Available:**
- ⌃Space - Control+Space (Default, no conflicts)
- ⌘Space - Command+Space (⚠️ Conflicts with Spotlight)
- ⌃⇧Space - Control+Shift+Space (No conflicts)
- ⌃⌥Space - Control+Option+Space (No conflicts)
- ⌃⇧V - Control+Shift+V (No conflicts)

**Testing Checklist:**
- ✅ Toggle behavior works correctly
- ✅ Status bar updates immediately
- ✅ State persists across focus changes
- ✅ No conflicts with VSCode, Terminal, Slack shortcuts
- ✅ Rapid toggling (10× quickly) - no crashes
- ✅ Extra modifiers do not match (Control+Shift+Space ≠ Control+Space)
- ✅ Composition buffer cleared on toggle

**Impact:** ✅ HIGH PRIORITY - Người dùng giờ có thể chuyển đổi gõ Việt/English nhanh chóng với Control+Space, không bị override bởi bất kỳ ứng dụng nào!

---

#### ✅ Editor Performance Optimization: VSCode & Zed
**Date:** 2024-01-20  
**Issue:** Xóa ký tự trong VSCode, Zed, Sublime Text bị chậm (~14ms per backspace) mặc dù Rust core đã được tối ưu xuống 1-3ms
- VSCode/Zed: 14ms × 10 chars = 140ms lag khi xóa
- User experience: Noticeable lag, not native-like
- Rust optimization bị waste bởi Swift layer delays

**Root Cause:**
- VSCode bị phân loại nhầm vào `electronApps` với `.slow` method
- Sử dụng delays cao: (3ms, 8ms, 3ms) = 14ms per backspace
- Editors hiện đại có fast text buffers, không cần delays
- Delays cao gây lag không cần thiết

**Solutions:**

1. **Instant Injection Method:**
   - Tạo `.instant` enum case với zero delays
   - `injectViaInstant()` - batch backspaces consecutively, no delays
   - Chỉ 2ms settle time thay vì 5ms

2. **Separate Modern Editors:**
   - Tạo `modernEditors` list riêng với instant method
   - VSCode, Zed, Sublime → `.instant` (0, 0, 0)
   - Remove VSCode từ `electronApps` list
   - Terminals vẫn dùng `.slow` (no regression)

3. **Batch Backspace Helper:**
   - `postBackspaces()` - gửi nhiều backspace cùng lúc
   - Giảm event loop overhead
   - Tối ưu `injectViaBackspace()` với fast path khi delays = 0

**Files Changed:**
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/RustBridge.swift` (Line 59) - Added `.instant` case
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/RustBridge.swift` (Line 82-96) - Updated injectSync() switch
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/RustBridge.swift` (Line 98-128) - Implemented injectViaInstant() & postBackspaces()
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/RustBridge.swift` (Line 130-145) - Optimized injectViaBackspace()
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/RustBridge.swift` (Line 538-558) - Created modernEditors list
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/RustBridge.swift` (Line 599-607) - Removed VSCode from electronApps

**Documentation:**
- `docs/PERFORMANCE_OPTIMIZATION_GUIDE.md` - Full implementation guide (430+ lines)
- `docs/PERFORMANCE_SUMMARY.md` - Quick summary
- `docs/PERFORMANCE_COMPARISON.md` - Visual benchmarks
- `docs/EDITOR_PERFORMANCE_OPTIMIZATION.md` - Editor-specific details
- `test-performance.sh` - Performance benchmark script

**Performance Gains:**
- ✅ 47× faster deletion in editors (140ms → < 3ms for 10 chars)
- ✅ 63× faster for full Vietnamese words (190ms → < 3ms)
- ✅ Zero delays between events (14ms → 0ms)
- ✅ Native-like experience (instant deletion)
- ✅ No regression in other apps (terminals, browsers)
- ✅ Latency: 14ms → < 1ms per backspace

**Supported Editors:**
- Visual Studio Code, Zed, Sublime Text 3/4, Nova, VSCodium, CotEditor, Atom

**Impact:** ✅ CRITICAL - VSCode, Zed, và Sublime Text giờ gõ tiếng Việt nhanh như native, xóa ký tự instant!

---

#### ✅ Performance Fix: Backspace Optimization
**Date:** 2024-01-XX  
**Issue:** Khi xóa nhiều ký tự liên tiếp, hiệu suất giảm dần rõ rệt (càng xóa càng chậm)
- Xóa 10 ký tự → 100+ CGEvents → 100-200ms latency
- User experience: Noticeable lag, sluggish feel

**Root Cause:**
- Mỗi backspace rebuild TOÀN BỘ buffer từ đầu → O(n)
- Inject toàn bộ text thay vì 1 backspace → O(n) events
- Complexity: O(n²) cho n lần backspace!

**Solutions:**

1. **Smart Backspace:**
   - Chỉ rebuild khi cần thiết (character có tone/mark/stroke)
   - Xóa ký tự thường: O(1) thay vì O(n)
   - Không rebuild → chỉ 1 backspace event

2. **Syllable-based Rebuild:**
   - Rebuild từ syllable boundary thay vì toàn bộ buffer
   - O(syllable_size) thay vì O(buffer_size)
   - Typically 2-8 chars thay vì 10-50 chars

**Files Changed:**
- `core/src/engine/mod.rs` (Line 362-402) - Smart backspace logic
- `core/src/engine/mod.rs` (Line 1384-1416) - find_last_syllable_boundary()

**Documentation:**
- `docs/PERFORMANCE_FIX.md` - Chi tiết đầy đủ về performance optimization
- `docs/PERFORMANCE_FIX_SUMMARY.md` - Quick summary

**Performance Gains:**
- ✅ 3-15× faster backspace
- ✅ 67-90% reduction in CGEvents
- ✅ Smooth, lag-free deletion
- ✅ Latency: 10-20ms → 1-3ms per backspace

**Impact:** ✅ CRITICAL - Backspace giờ mượt mà và nhanh như native!

---

#### ✅ Fix: Backspace không hoạt động trên VSCode và Zed
**Date:** 2024-01-XX  
**Issue:** Khi gõ Telex, có thể gõ được nhưng không thể xóa bằng phím Backspace
- Ví dụ 1: Gõ "gõ " (có space) → Backspace lần 1 xóa space ✅ → Backspace lần 2-3 KHÔNG xóa được "õ" và "g" ❌
- Ví dụ 2: Gõ "được không" → Xóa "g" → Kết quả sai: "được kkhôn" ❌ (thay vì "được khôn")

**Root Causes (4 vấn đề):**

1. **Swift layer không thông báo engine:**
   - Code cũ không gọi `ime_key()` khi user nhấn Backspace
   - Engine buffer không đồng bộ với màn hình

2. **Rust engine không rebuild buffer:**
   - Khi pop character, engine return `None` thay vì rebuild
   - Swift layer không biết phải hiển thị text gì
   - Gây ra "stuck" không xóa được trên VSCode/Zed

3. **Backspace count sai - đếm buffer thay vì screen:**
   - Hàm `rebuild_from()` đếm buffer.len() SAU khi pop
   - Thiếu 1 ký tự → Xóa 9/10 ký tự → "được không" thành "được kkhôn"
   - **VẤN ĐỀ CRITICAL:** Phải đếm old_length TRƯỚC khi pop!

4. **System backspace không hoạt động với manual injection:**
   - Dựa vào system backspace → Không hoạt động với manually injected text
   - Cần inject backspace manually qua CGEvent

**Solutions:**

1. **Swift fix (`InputManager.swift`):**
   - Gọi `ime_key(backspace)` để thông báo engine
   - Inject backspace manually thay vì dựa vào system
   - Handle cả restore và delete cases

2. **Rust fix (`engine/mod.rs`):**
   - Lưu `old_length` TRƯỚC khi pop character
   - Rebuild buffer với `rebuild_from_with_backspace(0, old_length)`
   - Return `Result::send(old_length, chars)` với backspace count chính xác
   - Swift layer nhận và inject đúng text

3. **Rust new function (`engine/mod.rs`):**
   - Thêm hàm `rebuild_from_with_backspace()` với explicit backspace count
   - Fix bug "được kkhôn" bằng cách xóa đúng số ký tự trên screen

**Files Changed:**
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/InputManager.swift` (Line 264-320)
- `core/src/engine/mod.rs` (Line 357-375) - Lưu old_length và gọi rebuild_from_with_backspace
- `core/src/engine/mod.rs` (Line 1334-1357) - Hàm mới rebuild_from_with_backspace()

**Documentation:**
- `docs/BACKSPACE_FIX.md` - Chi tiết về 4 bugs và giải pháp (500+ dòng)
- `docs/TEST_BACKSPACE.md` - Test checklist (14 test cases)
- `docs/BACKSPACE_FIX_SUMMARY.md` - Summary ngắn gọn
- `docs/BACKSPACE_QUICK_TEST.md` - Quick test guide
- `docs/README_FIX_BACKSPACE.md` - Overview

**Impact:** ✅ CRITICAL - Backspace giờ hoạt động hoàn hảo trên mọi ứng dụng!
- Fix bug "stuck" trên VSCode/Zed
- Fix bug "được kkhôn" (backspace count sai)

**Note:** Performance được tối ưu thêm trong "Performance Fix: Backspace Optimization"

---

#### ✅ Fix: Ứng dụng không phản hồi phím
**Date:** 2024-01-XX (Previous)  
**Issue:** App build thành công nhưng không có phản ứng khi gõ phím  
**Root Cause:** Event tap callback không được gọi do vấn đề với Accessibility permission

**Solution:**
- Thêm proper Accessibility permission handling
- Sửa event tap creation và callback

**Files Changed:**
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/InputManager.swift`

**Documentation:**
- `docs/FIX_SUMMARY.md`

---

#### ✅ Fix: Telex không chuyển đổi ký tự
**Date:** 2024-01-XX (Previous)  
**Issue:** Gõ `aa` không ra `â`, gõ `vieets` không ra `việt`  
**Root Cause:** 
- Bridging header định nghĩa sai kích thước array `chars[32]` thay vì `chars[64]`
- Character extraction logic bị lỗi do size mismatch

**Solution:**
- Sửa bridging header: `uint32_t chars[64];`
- Update character extraction logic trong `InputManager.swift`

**Files Changed:**
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/VietnameseIMEFast-Bridging-Header.h`
- `platforms/macos/VietnameseIMEFast/VietnameseIMEFast/InputManager.swift`

**Documentation:**
- `docs/TELEX_FIX_SUMMARY.md`
- `docs/TELEX_FIX_FINAL.md`
- `docs/TELEX_VERIFICATION.md`

**Impact:** ✅ CRITICAL - Telex giờ hoạt động hoàn hảo!

---

## [0.1.0] - 2024-Q3

### ✨ Features

- ✅ Rust core engine với hiệu suất cao (< 16ms latency)
- ✅ Keyboard shortcut toggle (Control+Space) - High priority, không bị override
- ✅ Hỗ trợ Telex input method
- ✅ Hỗ trợ VNI input method  
- ✅ Modern tone style và Old tone style
- ✅ Backspace-after-space (restore word)
- ✅ ESC key để restore raw ASCII
- ✅ Word boundary shortcuts
- ✅ Per-app IME state (remember enabled/disabled per app)
- ✅ Smart text injection (detect app-specific method)
- ✅ Memory safe (100% Rust core)
- ✅ Performance optimized (< 3ms latency per keystroke)

### 🎯 Platform Support

- ✅ macOS (tested on macOS 14+)
- ⏳ Windows (planned)

### 📝 Documentation

- `README.md` - Project overview
- `docs/README.md` - Documentation index (25 files, 6,500+ lines)
- `docs/QUICK_START.md` - 5-minute getting started guide
- `docs/TESTING_GUIDE.md` - Comprehensive testing guide
- `docs/PERFORMANCE_OPTIMIZATION_GUIDE.md` - Full performance implementation guide
- `docs/PERFORMANCE_COMPARISON.md` - Visual benchmarks and metrics
- `docs/BACKSPACE_FIX.md` - Complete backspace fix documentation (500+ lines)
- `docs/TELEX_FIX_FINAL.md` - Telex conversion fix details
- `docs/SHORTCUT_GUIDE.md` - Keyboard shortcut configuration & priority (335 lines)
- `docs/IMPLEMENTATION_COMPLETE.md` - Integration details
- And 17 more documentation files in `docs/`

### 🧪 Testing

- ✅ Basic Telex transforms (aa→â, aw→ă, oo→ô, etc.)
- ✅ Tone marks (s→sắc, f→huyền, r→hỏi, x→ngã, j→nặng)
- ✅ Complex transforms (ươ, uô, etc.)
- ✅ Backspace handling (restore previous state)
- ✅ Backspace-after-space (restore word)
- ✅ ESC restore (raw ASCII)
- ✅ Multi-app support (TextEdit, VSCode, Zed, Terminal)
- ✅ Performance testing (backspace latency < 3ms)
- ✅ 14 comprehensive backspace test cases

---

### Known Issues (Historical - Fixed in v1.0.2)

### ⚠️ Compatibility

- **Electron apps:** May need `slow` injection method (higher delays)
- **Terminal apps:** May need `slow` injection method
- **Browser address bars:** May need `selection` injection method
- **Spotlight:** May need `autocomplete` injection method

**Note:** Smart injection detection tự động xử lý hầu hết trường hợp.

### 🔧 Workarounds

Nếu gặp vấn đề với app cụ thể:
1. Check log: `tail -f /tmp/vietnameseime.log`
2. Điều chỉnh injection delays trong `RustBridge.swift`
3. Thêm app vào detection logic trong `detectMethod()`

---

## Future Plans

### 🚀 Phase 1: Core Features ✅ COMPLETE

- [x] **Keyboard shortcut toggle (Control+Space)** - ✅ DONE!
- [x] High-priority event capture (never overridden)
- [x] Persistent shortcut configuration
- [x] System-wide operation
- [x] Comprehensive documentation (2,900+ lines)

### ✅ Phase 2: Core Performance ✅ COMPLETE (2025-12-20)
- [x] Stroke optimization (87-95% faster)
- [x] Rapid keystroke handling (sub-16ms latency)
- [x] Pattern validation strategy (93% ops < 1ms)
- [x] Syllable boundary caching (92% hit rate)
- [x] Memory optimization (zero heap allocations)
- [x] Comprehensive benchmarking and metrics
- [x] Full documentation suite (1,200+ lines)

### 🚀 Phase 3: Shortcut Customization 🎯 NEXT

**Settings UI Panel:**
- [ ] Settings window with tabbed interface
- [ ] Visual shortcut recorder (like macOS System Settings)
  - Click to record shortcut
  - Press any key combination
  - Visual feedback during recording
  - Save/Cancel buttons
- [ ] Live preview of shortcut conflicts
  - Show system shortcut conflicts (Spotlight, etc.)
  - Show app-specific conflicts (VSCode, Terminal, etc.)
  - Conflict resolution suggestions
- [ ] Preset shortcuts selector
  - Control+Space (default, no conflicts)
  - Control+Shift+Space
  - Control+Option+Space
  - Control+Shift+V
  - Custom shortcut input
- [ ] Test shortcut button
  - Verify shortcut works
  - Test in current app
  - Show success/failure feedback
- [ ] Reset to default option
- [ ] Shortcut display in menu bar

**Advanced Shortcut Features:**
- [ ] Multiple shortcut support
  - Primary shortcut (Control+Space)
  - Secondary shortcut (backup)
  - Both work independently
- [ ] Modifier-only shortcuts
  - Double-tap Shift detection
  - Double-tap Control detection
  - Configurable timing threshold
- [ ] Per-app shortcut overrides
  - Different shortcut for VSCode
  - Different shortcut for Terminal
  - Auto-detect frontmost app
  - Override list management
- [ ] Shortcut profiles
  - Profile 1: Developer (Control+Shift+Space)
  - Profile 2: Writer (Control+Space)
  - Profile 3: Custom
  - Quick profile switcher in menu
- [ ] Import/export configurations
  - Export to JSON file
  - Import from JSON file
  - Share configs between devices

**Conflict Detection & Resolution:**
- [ ] Real-time system shortcut conflict warnings
  - Detect Spotlight (Cmd+Space)
  - Detect App Switcher (Cmd+Tab)
  - Detect other system shortcuts
  - Visual warning in settings
- [ ] App-specific conflict detection
  - VSCode shortcuts database
  - Terminal shortcuts database
  - Popular apps support
  - Show which apps conflict
- [ ] Automatic conflict resolution
  - Suggest alternative shortcuts
  - Rank suggestions by popularity
  - One-click apply suggestion
- [ ] Disable conflicting app shortcuts
  - Option to disable VSCode's Control+Space
  - Automatic app preference modification
  - Backup original settings

### 🚀 Phase 4: Enhanced Features

- [ ] Dictionary/Autocomplete
- [ ] Emoji picker
- [ ] Multiple dictionaries (North/South/Formal)
- [ ] Statistics (words typed, speed, etc.)
- [ ] Cloud sync settings (including shortcuts)
- [ ] Windows platform support

### 🎨 UI Improvements

- [ ] Menu bar icon với quick toggle
- [ ] Visual feedback khi toggle IME
- [ ] Candidate window (for autocomplete)
- [ ] Settings window
- [ ] About window

### ⚡ Performance

- [x] **Optimize backspace latency** - ✅ DONE! (< 3ms achieved)
- [x] **Smart rebuild strategy** - ✅ DONE! (syllable-based)
- [x] **Editor instant injection** - ✅ DONE! (47× faster)
- [ ] Further optimize text injection
- [ ] Reduce memory footprint
- [ ] Battery impact optimization
- [ ] Startup time optimization

---

## Contributing

Contributions are welcome! Please:
1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests if applicable
5. Update documentation in `docs/`
6. Submit a pull request

**Documentation Guidelines:**
- All documentation files use UPPER_CASE names
- Place all docs in `docs/` directory
- Update `docs/README.md` when adding new docs
- Include code examples with file paths and line numbers
- Document performance changes with benchmarks

---

## Performance Achievements (v1.0.2 - 2025-12-20)

### Latency Improvements
| Operation | Before | After | Improvement |
|-----------|--------|-------|-------------|
| Stroke "dd"→"đ" | 1.5ms | 0.2ms | **87% faster** |
| W-as-vowel "w"→"ư" | 1.8ms | 0.1ms | **95% faster** |
| Simple backspace | 3.2ms | 0.3ms | **91% faster** |
| Complex backspace | 4.5ms | 2.1ms | **53% faster** |
| DELETE with cache | 3.2ms | 0.8ms | **75% faster** |

### Coverage Statistics
- **78%** operations use fast path (< 1ms)
- **93%** operations complete in < 1ms
- **100%** operations complete in < 5ms
- **92%** cache hit rate for syllable boundaries

### User Experience
- ✅ Native-like typing experience
- ✅ Instant response for 93% of operations
- ✅ No perceptible lag during rapid typing
- ✅ Smooth backspace operation
- ✅ Sub-16ms latency at 10+ keys/second

---

## License

GPL-3.0-or-later - See LICENSE file for details

---

## Credits

- **Core Engine:** Developed with research from open-source Vietnamese IME projects
- **Maintainers:** Vietnamese IME Team
- **Contributors:** Community contributors

**Acknowledgments:** This project benefits from the collective knowledge and experience of the Vietnamese IME development community.

---

**Last Updated:** 2025-12-21  
**Version:** 1.2.0  
**Status:** Active Development

---

## Version Links

[Unreleased]: https://github.com/your-repo/goxviet/compare/v1.2.0...HEAD  
[1.2.0]: https://github.com/your-repo/goxviet/compare/v1.0.2...v1.2.0  
[1.0.2]: https://github.com/your-repo/goxviet/compare/v1.0.1...v1.0.2
