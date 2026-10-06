//! Task 18 — Phase-1 Golden Corpus (Pin current behavior for the Phase-2 refactor).
//!
//! This test runs a fixed set of `type_word`-style input sequences through
//! `Engine::default()` (Telex, all defaults — no setters touched) and compares
//! the rendered screen output against a captured snapshot in
//! `tests/data/golden_phase1.json`. Two additional profiles pin behavior that
//! only emerges when specific optional flags are enabled — those behaviors are
//! not in `Engine::default()` itself, so they live in separate profiles to
//! keep the default snapshot a true pin of "what the default engine does".
//!
//! **Why this exists.** Phase 2 will refactor the Rust engine into a Clean
//! Architecture layout. The refactor MUST preserve observable behavior. This
//! corpus freezes what "observable" looks like at the Phase-1 baseline so any
//! drift during the rewrite shows up as a red test instead of a silent regression.
//!
//! ## Profiles
//!
//! The snapshot is a JSON object with three top-level keys, one per profile:
//! - `default` — every entry uses `Engine::new()` with NO further setters.
//!   This is exactly `Engine::default()` as defined at
//!   `core/src/infrastructure/engine/mod.rs:355-397` and re-exported via
//!   `goxviet_core::engine::Engine`. Concretely:
//!
//!   | Field                       | Value      | Source                                   |
//!   |-----------------------------|------------|------------------------------------------|
//!   | `method`                    | `0` (Telex)| `Engine::new` → `self.method = 0`        |
//!   | `enabled`                   | `true`     | `self.enabled = true`                    |
//!   | `shortcuts`                 | default 5  | `ShortcutTable::with_all_defaults()` — `vn`, `hcm`, `hn`, `dc`, `ko` |
//!   | `shortcuts_enabled`         | `true`     | `self.shortcuts_enabled = true`          |
//!   | `skip_w_shortcut`           | `true`     | `self.skip_w_shortcut = true`            |
//!   | `esc_restore_enabled`       | `false`    | `self.esc_restore_enabled = false`       |
//!   | `free_tone_enabled`         | `true`     | `self.free_tone_enabled = true`          |
//!   | `modern_tone`               | `true`     | `self.modern_tone = true`                |
//!   | `instant_restore_enabled`   | `true`     | `self.instant_restore_enabled = true`    |
//!   | `bracket_shortcuts_enabled` | `false`    | `self.bracket_shortcuts_enabled = false` |
//!   | `foreign_consonants_enabled`| `false`    | `self.foreign_consonants_enabled = false`|
//!   | `auto_capitalise_enabled`   | `false`    | `self.auto_capitalise_enabled = false`   |
//!   | `word_history_enabled`      | `false`    | `self.word_history_enabled = false`      |
//!
//!   If you change ANY of these defaults in `Engine::new`, regenerate the
//!   `default` profile (other profiles are unaffected by `Engine::new` defaults).
//!
//! - `history_enabled` — same as `default` PLUS `set_word_history_enabled(true)`.
//! Used for the Task 11 edit-after-restore vectors whose behavior
//!   only emerges when word-history is enabled. Mirror the `port_edit_after_restore_test.rs`
//!   battery's `telex()` helper (`core/tests/port_edit_after_restore_test.rs:7-12`).
//!
//! - `shortcut343` — same as `default` PLUS three custom shortcuts added via
//!   `shortcuts_mut().add(...)`: `addr` → multiline address, `br` → `\n`,
//! `sig` → multiline signature. Used for the Task 5 multiline
//! regression vectors. Note: reference also uses a `sig2` trigger, but with the
//!   digit `2` it does NOT match word-boundary shortcuts in the engine path
//!   (the digit is non-alphabetic and accumulates in `shortcut_prefix` for
//!   immediate-shortcut matching only); the `sig` (3-letter) trigger is the
//!   actually-fireable type_word equivalent.
//!
//! ## Harness
//!
//! `type_word` (re-exported at `goxviet_core::utils::type_word`, defined at
//! `core/src/utils.rs:265-364`) drives the engine with the same mapping used
//! across the port batteries:
//! - `'<'` → `keys::DELETE` (backspace)
//! - `'\x1b'` → `keys::ESC`
//! - `' '` → `keys::SPACE`
//! - `'\n'` → `keys::RETURN`
//! - Other punctuation passes through as the literal char (utils.rs:347-357).
//!
//! Each entry is the raw INPUT string; the test feeds it through a FRESH engine
//! per entry (per profile) — no chaining, no shared buffer state between
//! sequences.
//!
//! ## Sources
//!
//! Each entry's second tuple field is a `source` tag naming the test file it
//! was harvested from. Counts per source are reported in
//! `.superpowers/sdd/2026-10-04-phase1-engine-port/task-18-report.md`.

use goxviet_core::engine::Engine;
use goxviet_core::features::shortcut::Shortcut;
use goxviet_core::utils::type_word;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

/// (input, source-tag). Order in the table is preserved on write (per profile);
/// lookup is by input string. Duplicates are de-duplicated (first occurrence
/// wins) so the corpus content is unambiguous.
type Seq = (&'static str, &'static str);

// ── DEFAULT profile ─────────────────────────────────────────────────────────
const SEQUENCES_DEFAULT: &[Seq] = &[
    // ── port_break_and_chain_test.rs (Task 12 — break/chain + restore) ────────
    ("ddu.<f", "port_break_and_chain"),
    ("dduow.<c", "port_break_and_chain"),
    ("duow;;<<c", "port_break_and_chain"),
    ("dduowc ;<<j", "port_break_and_chain"),
    ("duowc vaaxn <<<<<j", "port_break_and_chain"),
    ("below.", "port_break_and_chain"),
    ("expect,", "port_break_and_chain"),
    ("DD.", "port_break_and_chain"),
    ("ddu.123<<<<f", "port_break_and_chain"),
    // ── port_skip_w_test.rs (Task 15a — `set_skip_w_shortcut(true)` is the
    //    same as `Engine::default()` since skip_w defaults true; we keep these
    //    vectors as a regression anchor for the mid-word path)
    ("hw", "port_skip_w"),
    ("nhw", "port_skip_w"),
    ("tw", "port_skip_w"),
    ("HW", "port_skip_w"),
    ("uw", "port_skip_w"),
    ("ow", "port_skip_w"),
    ("moojt", "port_skip_w"),
    // ── port_circumflex_3vowel_test.rs (Task 14) ──────────────────────────────
    ("xuata", "port_circumflex_3vowel"),
    ("buomo", "port_circumflex_3vowel"),
    ("toto", "port_circumflex_3vowel"),
    ("totos", "port_circumflex_3vowel"),
    ("giama", "port_circumflex_3vowel"),
    ("afma", "port_circumflex_3vowel"),
    ("coupo", "port_circumflex_3vowel"),
    ("data ", "port_circumflex_3vowel"),
    ("toto ", "port_circumflex_3vowel"),
    ("noto ", "port_circumflex_3vowel"),
    ("hete ", "port_circumflex_3vowel"),
    ("dataa ", "port_circumflex_3vowel"),
    ("dataas", "port_circumflex_3vowel"),
    ("xuatas", "port_circumflex_3vowel"),
    ("xuaast", "port_circumflex_3vowel"),
    ("xuaats", "port_circumflex_3vowel"),
    ("xuatsa", "port_circumflex_3vowel"),
    ("buomfo", "port_circumflex_3vowel"),
    ("buofom", "port_circumflex_3vowel"),
    ("buomof", "port_circumflex_3vowel"),
    ("buoofm", "port_circumflex_3vowel"),
    ("buoomf", "port_circumflex_3vowel"),
    ("muonso", "port_circumflex_3vowel"),
    ("muonos", "port_circumflex_3vowel"),
    ("muoons", "port_circumflex_3vowel"),
    ("muoosn", "port_circumflex_3vowel"),
    ("muoson", "port_circumflex_3vowel"),
    ("muonsgo", "port_circumflex_3vowel"),
    ("muonsog", "port_circumflex_3vowel"),
    ("muonsw", "port_circumflex_3vowel"),
    ("hojpw", "port_circumflex_3vowel"),
    ("hojpow", "port_circumflex_3vowel"),
    ("hojpo", "port_circumflex_3vowel"),
    ("hopjw", "port_circumflex_3vowel"),
    ("dataad", "port_circumflex_3vowel"),
    ("dduotoj", "port_circumflex_3vowel"),
    ("booofng", "port_circumflex_3vowel"),
    ("booosng", "port_circumflex_3vowel"),
    ("booongf", "port_circumflex_3vowel"),
    ("booongs", "port_circumflex_3vowel"),
    ("mooocs", "port_circumflex_3vowel"),
    ("chooongf", "port_circumflex_3vowel"),
    ("gooongf", "port_circumflex_3vowel"),
    ("tooongf", "port_circumflex_3vowel"),
    ("ddooongf", "port_circumflex_3vowel"),
    // ── port_circumflex_revert_test.rs (Task 13 — same-key revert cluster) ───
    ("aa", "port_circumflex_revert"),
    ("oo", "port_circumflex_revert"),
    ("ee", "port_circumflex_revert"),
    ("aaa", "port_circumflex_revert"),
    ("ooo", "port_circumflex_revert"),
    ("eee", "port_circumflex_revert"),
    ("aaaa", "port_circumflex_revert"),
    ("aaaaa", "port_circumflex_revert"),
    ("oooo", "port_circumflex_revert"),
    ("ooooo", "port_circumflex_revert"),
    ("eeee", "port_circumflex_revert"),
    ("eeeee", "port_circumflex_revert"),
    ("as", "port_circumflex_revert"),
    ("asa", "port_circumflex_revert"),
    ("asaa", "port_circumflex_revert"),
    ("asaaa", "port_circumflex_revert"),
    ("asaaaa", "port_circumflex_revert"),
    ("es", "port_circumflex_revert"),
    ("ese", "port_circumflex_revert"),
    ("esee", "port_circumflex_revert"),
    ("eseee", "port_circumflex_revert"),
    ("os", "port_circumflex_revert"),
    ("oso", "port_circumflex_revert"),
    ("osoo", "port_circumflex_revert"),
    ("osooo", "port_circumflex_revert"),
    ("af", "port_circumflex_revert"),
    ("afa", "port_circumflex_revert"),
    ("afaa", "port_circumflex_revert"),
    ("afaaa", "port_circumflex_revert"),
    ("ar", "port_circumflex_revert"),
    ("ara", "port_circumflex_revert"),
    ("araa", "port_circumflex_revert"),
    ("araaa", "port_circumflex_revert"),
    ("ax", "port_circumflex_revert"),
    ("axa", "port_circumflex_revert"),
    ("axaa", "port_circumflex_revert"),
    ("axaaa", "port_circumflex_revert"),
    ("aj", "port_circumflex_revert"),
    ("aja", "port_circumflex_revert"),
    ("ajaa", "port_circumflex_revert"),
    ("ajaaa", "port_circumflex_revert"),
    ("haraaa", "port_circumflex_revert"),
    ("haraaaa", "port_circumflex_revert"),
    ("nheseee", "port_circumflex_revert"),
    ("nheseeee", "port_circumflex_revert"),
    ("aaaa ", "port_circumflex_revert"),
    ("asaaa ", "port_circumflex_revert"),
    ("haraaa ", "port_circumflex_revert"),
    ("nheseee ", "port_circumflex_revert"),
    ("oow", "port_circumflex_revert"),
    ("owo", "port_circumflex_revert"),
    ("oowo", "port_circumflex_revert"),
    ("owow", "port_circumflex_revert"),
    ("uowo", "port_circumflex_revert"),
    ("uoow", "port_circumflex_revert"),
    ("meee<<<<<phee", "port_circumflex_revert"),
    ("ooo<<<<<choo", "port_circumflex_revert"),
    ("aaa<<<<<caa", "port_circumflex_revert"),
    ("eee<<<<<phee", "port_circumflex_revert"),
    ("eee<<ee", "port_circumflex_revert"),
    ("ooo<<<<<mee", "port_circumflex_revert"),
    ("aaa<<<<<boo", "port_circumflex_revert"),
    ("nheseee<<<ee", "port_circumflex_revert"),
    ("nheseee<<<eee", "port_circumflex_revert"),
    ("afaaa<<aa", "port_circumflex_revert"),
    ("totoo ", "port_circumflex_revert"),
    ("tetee ", "port_circumflex_revert"),
    ("cocoo ", "port_circumflex_revert"),
    ("tafoo", "port_circumflex_revert"),
    ("tasoo", "port_circumflex_revert"),
    ("mufaa", "port_circumflex_revert"),
    // ── port_revert_keep_english_test.rs (Task 7 + Task 10 + Task 13 — keeps) ─
    //    These use `Engine::default()` directly (no setter calls beyond method/enabled).
    ("hiss ", "port_revert_keep_english"),
    ("buss ", "port_revert_keep_english"),
    ("loss ", "port_revert_keep_english"),
    ("memee ", "port_revert_keep_english"),
    ("mass ", "port_revert_keep_english"),
    ("business ", "port_revert_keep_english"),
    ("lowpass ", "port_revert_keep_english"),
    ("daddy ", "port_revert_keep_english"),
    ("between ", "port_revert_keep_english"),
    ("deeper ", "port_revert_keep_english"),
    ("teen ", "port_revert_keep_english"),
    ("off ", "port_revert_keep_english"),
    ("iff ", "port_revert_keep_english"),
    ("eff ", "port_revert_keep_english"),
    ("aff ", "port_revert_keep_english"),
    ("err ", "port_revert_keep_english"),
    ("herere ", "port_revert_keep_english"),
    ("therere ", "port_revert_keep_english"),
    ("ooherere ", "port_revert_keep_english"),
    ("banwfg ", "port_revert_keep_english"),
    ("thanwfg ", "port_revert_keep_english"),
    ("canwfg ", "port_revert_keep_english"),
    ("manwfg ", "port_revert_keep_english"),
    ("bawngf ", "port_revert_keep_english"),
    ("thawngf ", "port_revert_keep_english"),
    ("banwsg ", "port_revert_keep_english"),
    ("banwrg ", "port_revert_keep_english"),
    ("banwxg ", "port_revert_keep_english"),
    ("banwjg ", "port_revert_keep_english"),
    ("west ", "port_revert_keep_english"),
    ("bass ", "port_revert_keep_english"),
    ("poor ", "port_revert_keep_english"),
    ("nurses ", "port_revert_keep_english"),
    ("ddooongf ", "port_revert_keep_english"),
    ("moef ", "port_revert_keep_english"),
    ("sown ", "port_revert_keep_english"),
    ("dduowngf ", "port_revert_keep_english"),
    ("lwu ", "port_revert_keep_english"),
    // ── telex_circumflex_vowel_tone_block_test.rs (Task 13 regression) ───────
    ("tafoo", "telex_circumflex_vowel_tone_block"),
    ("tasoo", "telex_circumflex_vowel_tone_block"),
    ("chaofo", "telex_circumflex_vowel_tone_block"),
    ("trafoo", "telex_circumflex_vowel_tone_block"),
    ("ngaofo", "telex_circumflex_vowel_tone_block"),
    ("mufaa", "telex_circumflex_vowel_tone_block"),
    ("taa", "telex_circumflex_vowel_tone_block"),
    ("oo", "telex_circumflex_vowel_tone_block"),
    ("ee", "telex_circumflex_vowel_tone_block"),
    ("daua", "telex_circumflex_vowel_tone_block"),
    ("cama", "telex_circumflex_vowel_tone_block"),
    ("vieets", "telex_circumflex_vowel_tone_block"),
    ("hoa", "telex_circumflex_vowel_tone_block"),
    // ── double_tone_english_test.rs (double-tone english prefix vectors) ─────
    ("inffer ", "double_tone_english"),
    ("caffe ", "double_tone_english"),
    ("conffer ", "double_tone_english"),
    ("deffer ", "double_tone_english"),
    ("preffer ", "double_tone_english"),
    ("perrfect ", "double_tone_english"),
    ("perrform ", "double_tone_english"),
    ("barrn ", "double_tone_english"),
    ("barrk ", "double_tone_english"),
    ("dissplay ", "double_tone_english"),
    ("bassket ", "double_tone_english"),
    ("misstake ", "double_tone_english"),
    ("bassic ", "double_tone_english"),
    ("disscount ", "double_tone_english"),
    ("dissturb ", "double_tone_english"),
    ("missuse ", "double_tone_english"),
    ("reffer ", "double_tone_english"),
    ("perrfume ", "double_tone_english"),
    ("perrmit ", "double_tone_english"),
    ("dissable ", "double_tone_english"),
    ("infer ", "double_tone_english"),
    ("confer ", "double_tone_english"),
    ("prefer ", "double_tone_english"),
    ("offfer ", "double_tone_english"),
    ("difffer ", "double_tone_english"),
    ("corrrect ", "double_tone_english"),
    ("canhs", "double_tone_english"),
    ("vieets", "double_tone_english"),
    // ── esc_restore_test.rs (esc_restore is OFF by default; vectors exercise
    //    default behavior where ESC is consumed silently without restore)
    ("aa\x1b", "esc_restore"),
    ("dd\x1b", "esc_restore"),
    ("vieejt\x1b", "esc_restore"),
    // ── word_history_test.rs (word_history is OFF by default; backspace just
    //    deletes without restoring)
    ("xin ", "word_history"),
    ("hello ", "word_history"),
    ("test ", "word_history"),
    // ── dictionary_vietnamese_test.rs sample (≥60 unique). The 30-row
    //    `test_telex_specific_cases` table at `dictionary_vietnamese_test.rs:1000-1032`
    //    is the dense source; supplemented with hand-picked compounds.
    ("hoaf ", "dictionary_vietnamese"),
    ("hoas ", "dictionary_vietnamese"),
    ("hoar ", "dictionary_vietnamese"),
    ("hoax ", "dictionary_vietnamese"),
    ("hoaj ", "dictionary_vietnamese"),
    ("quees ", "dictionary_vietnamese"),
    ("quyenr ", "dictionary_vietnamese"),
    ("tuyets ", "dictionary_vietnamese"),
    ("nghiax ", "dictionary_vietnamese"),
    ("giuwax ", "dictionary_vietnamese"),
    ("chuyenj ", "dictionary_vietnamese"),
    ("thuyeenf ", "dictionary_vietnamese"),
    ("myx ", "dictionary_vietnamese"),
    ("thuowr ", "dictionary_vietnamese"),
    ("cheof ", "dictionary_vietnamese"),
    ("toaf ", "dictionary_vietnamese"),
    ("toof ", "dictionary_vietnamese"),
    ("suyts ", "dictionary_vietnamese"),
    ("kix ", "dictionary_vietnamese"),
    ("suwax ", "dictionary_vietnamese"),
    ("nguyenx ", "dictionary_vietnamese"),
    ("nhaanx ", "dictionary_vietnamese"),
    ("sacws ", "dictionary_vietnamese"),
    ("dungx ", "dictionary_vietnamese"),
    ("dduwngs ", "dictionary_vietnamese"),
    ("mienx ", "dictionary_vietnamese"),
    ("booong ", "dictionary_vietnamese"),
    ("xooong ", "dictionary_vietnamese"),
    ("gooongf ", "dictionary_vietnamese"),
    ("vieeng ", "dictionary_vietnamese"),
    ("tieeng ", "dictionary_vietnamese"),
    ("kieeng ", "dictionary_vietnamese"),
    ("tiees ", "dictionary_vietnamese"),
    ("kiees ", "dictionary_vietnamese"),
    ("kieesm ", "dictionary_vietnamese"),
    ("vieesj ", "dictionary_vietnamese"),
    ("kieesng ", "dictionary_vietnamese"),
    ("tieesng ", "dictionary_vietnamese"),
    ("nghieej ", "dictionary_vietnamese"),
    ("nghieef ", "dictionary_vietnamese"),
    ("muoons ", "dictionary_vietnamese"),
    ("ngoacws ", "dictionary_vietnamese"),
    ("tieefng ", "dictionary_vietnamese"),
    ("nguyeenx ", "dictionary_vietnamese"),
    ("vieejt ", "dictionary_vietnamese"),
    ("thanwsg ", "dictionary_vietnamese"),
    ("thanwrg ", "dictionary_vietnamese"),
    ("thanwxg ", "dictionary_vietnamese"),
    ("thanwjg ", "dictionary_vietnamese"),
    ("thanwfg ", "dictionary_vietnamese"),
    ("manwfxg ", "dictionary_vietnamese"),
    ("banwj ", "dictionary_vietnamese"),
    ("afma", "dictionary_vietnamese"),
    ("giama", "dictionary_vietnamese"),
    ("coupo", "dictionary_vietnamese"),
    ("tuyeets ", "dictionary_vietnamese"),
    ("nghieej ", "dictionary_vietnamese"),
    ("kieems ", "dictionary_vietnamese"),
    ("baof ", "dictionary_vietnamese"),
    ("laof ", "dictionary_vietnamese"),
    ("dde ", "dictionary_vietnamese"),
    ("ddee ", "dictionary_vietnamese"),
    ("ddeej ", "dictionary_vietnamese"),
    ("ddef ", "dictionary_vietnamese"),
    ("muons ", "dictionary_vietnamese"),
    ("muonsj ", "dictionary_vietnamese"),
    ("muonsr ", "dictionary_vietnamese"),
    ("muonsf ", "dictionary_vietnamese"),
    ("toan ", "dictionary_vietnamese"),
    ("toanf ", "dictionary_vietnamese"),
    ("toans ", "dictionary_vietnamese"),
    ("hoanf ", "dictionary_vietnamese"),
    ("hoans ", "dictionary_vietnamese"),
    ("loanf ", "dictionary_vietnamese"),
    ("luw ", "dictionary_vietnamese"),
    ("luwj ", "dictionary_vietnamese"),
    ("luwr ", "dictionary_vietnamese"),
    ("huw ", "dictionary_vietnamese"),
    ("huwj ", "dictionary_vietnamese"),
    ("duowcj ", "dictionary_vietnamese"),
    ("duong ", "dictionary_vietnamese"),
    ("duongr ", "dictionary_vietnamese"),
    ("duongf ", "dictionary_vietnamese"),
    ("muoon ", "dictionary_vietnamese"),
    ("muoonj ", "dictionary_vietnamese"),
    ("vieej ", "dictionary_vietnamese"),
    ("vieen ", "dictionary_vietnamese"),
    ("haa ", "dictionary_vietnamese"),
    ("maa ", "dictionary_vietnamese"),
    ("taa ", "dictionary_vietnamese"),
    ("hee ", "dictionary_vietnamese"),
    ("mee ", "dictionary_vietnamese"),
    ("see ", "dictionary_vietnamese"),
    ("hoo ", "dictionary_vietnamese"),
    ("moo ", "dictionary_vietnamese"),
    ("boo ", "dictionary_vietnamese"),
    ("goo ", "dictionary_vietnamese"),
    // ── auto_capitalise_test.rs (auto_capitalise is OFF by default — vectors
    //    show pass-through behavior, NOT capitalisation)
    ("a. b", "auto_capitalise"),
    ("a. bc", "auto_capitalise"),
    ("3.14 t", "auto_capitalise"),
    ("v.v. t", "auto_capitalise"),
    ("tr. t", "auto_capitalise"),
    ("tp. t", "auto_capitalise"),
    // ── Default engine shortcuts (vn / hcm / hn / dc / ko from
    //    `ShortcutTable::with_all_defaults`)
    ("vn ", "default_shortcuts"),
    ("hcm ", "default_shortcuts"),
    ("hn ", "default_shortcuts"),
    ("dc ", "default_shortcuts"),
    ("ko ", "default_shortcuts"),
    // ── Edit-after-restore vectors (default profile; word_history OFF so
    //    backspace-after-break does NOT trigger restore — captures the default-
    //    engine behavior, not the ported Task 11 behavior; for that see the
    //    `history_enabled` profile below).
    ("di <d", "port_edit_after_restore_default"),
    ("sow <w", "port_edit_after_restore_default"),
    ("sow <n", "port_edit_after_restore_default"),
    ("duow <c", "port_edit_after_restore_default"),
    ("duow ", "port_edit_after_restore_default"),
    ("below ", "port_edit_after_restore_default"),
    // ── buss / memee / hiss (Task 13 plain strings)
    ("buss", "task13_revert"),
    ("memee", "task13_revert"),
    ("hiss", "task13_revert"),
    // ── boundary — `ko` is already a DEFAULT shortcut, no custom
    //    shortcut add required. These exercise the boundary-trigger path
    //    (period and Enter as commit characters).
    ("ko.", "task6_boundary"),
    ("ko\n", "task6_boundary"),
    ("ko ", "task6_boundary"),
    // ── retype — exercises the full delete-and-retype cycle on the
    //    default `ko` shortcut. All inputs use plain keys/spaces/backspaces
    //    expressible in `type_word`'s input language.
    ("ko <<<<<<<ko ", "task15c_retype"),
    ("ko <<< ko ", "task15c_retype_partial"),
    ("ko <<<<<<<ko <<<<<<<ko ", "task15c_retype_three_cycles"),
];

// ── HISTORY-ENABLED profile ─────────────────────────────────────────────────
// Same as default PLUS `set_word_history_enabled(true)`. This is the EXACT
// configuration used by the Task 11 (`port_edit_after_restore_test.rs:7-12`)
// `telex()` helper. Vectors here pin the Task 11 edit-after-restore
// behavior the brief mandates.
const SEQUENCES_HISTORY_ENABLED: &[Seq] = &[
    ("di <d", "task11_stroke_after_space_backspace"),
    ("sow <w", "task11_repeated_modifier_after_restore_reverts"),
    (
        "sow <n",
        "task11_vietnamese_restore_followed_by_consonant_starts_new_composition",
    ),
    ("duow <c", "task11_horn_reappears_after_restore"),
    ("duow ", "task11_horned_uo_word_is_preserved_in_history"),
    ("below ", "task11_english_trailing_w_still_restores"),
];

// ── SHORTCUT343 profile ─────────────────────────────────────────────────────
// Same as DEFAULT PLUS three custom shortcuts added via `shortcuts_mut().add(...)`.
// Mirrors the multiline regression vectors in `port_shortcut_multiline_test.rs`.
// Note: reference uses `sig2` as a trigger, but in the engine path `2` is non-
// alphabetic and does not fire word-boundary shortcuts; the `sig` (3-letter)
// trigger is the fireable type_word equivalent. The `sig` (3-letter) trigger
// is the fireable type_word equivalent and exercises the MatchCase mode path
// for both lowercase and uppercase typed triggers.
const SEQUENCES_SHORTCUT343: &[Seq] = &[
    ("addr ", "task5_addr_multiline"),
    ("br ", "task5_br_newline"),
    ("sig ", "task5_sig_matchcase_lowercase"),
    ("SIG ", "task5_sig_matchcase_uppercase"),
    ("Sig ", "task5_sig_matchcase_titlecase"),
];

// ── Helpers ────────────────────────────────────────────────────────────────

fn dedup(seqs: &[Seq]) -> Vec<&'static str> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out: Vec<&'static str> = Vec::new();
    for (input, _src) in seqs {
        if seen.insert(*input) {
            out.push(*input);
        }
    }
    out
}

/// Drive each input through a fresh engine and collect (input, output).
/// Sorts inputs alphabetically so the snapshot is byte-stable across runs.
fn drive_profile<F>(seqs: &[Seq], mut build_engine: F) -> BTreeMap<String, String>
where
    F: FnMut() -> Engine,
{
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for input in dedup(seqs) {
        let mut engine = build_engine();
        let output = type_word(&mut engine, input);
        map.insert(input.to_string(), output);
    }
    map
}

fn engine_default() -> Engine {
    Engine::new()
}

fn engine_history_enabled() -> Engine {
    let mut e = Engine::new();
    e.set_word_history_enabled(true);
    e
}

fn engine_shortcut343() -> Engine {
    let mut e = Engine::new();
    let _ = e
        .shortcuts_mut()
        .add(Shortcut::new("addr", "123 Nguyễn Huệ\nQuận 1\nTP.HCM"));
    let _ = e.shortcuts_mut().add(Shortcut::new("br", "\n"));
    let _ = e
        .shortcuts_mut()
        .add(Shortcut::new("sig", "Trân trọng\nNguyễn Văn A"));
    e
}

#[test]
fn golden_corpus_phase1_matches_snapshot() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("data")
        .join("golden_phase1.json");

    if let Ok(val) = std::env::var("GOLDEN_UPDATE") {
        if val == "1" {
            // WRITE MODE: regenerate JSON from current behavior across all
            // three profiles. The default profile is regenerated first so any
            // accidental change to the default-engine outputs is visible.
            let snapshot: BTreeMap<String, BTreeMap<String, String>> = [
                (
                    "default".to_string(),
                    drive_profile(SEQUENCES_DEFAULT, engine_default),
                ),
                (
                    "history_enabled".to_string(),
                    drive_profile(SEQUENCES_HISTORY_ENABLED, engine_history_enabled),
                ),
                (
                    "shortcut343".to_string(),
                    drive_profile(SEQUENCES_SHORTCUT343, engine_shortcut343),
                ),
            ]
            .into_iter()
            .collect();

            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create tests/data dir");
            }
            let json = serde_json::to_string_pretty(&snapshot).expect("serialize profile snapshot");
            std::fs::write(&path, json).expect("write golden snapshot");
            eprintln!(
                "[golden_corpus] GOLDEN_UPDATE=1 — wrote {} profile(s) to {}",
                snapshot.len(),
                path.display()
            );
            for (name, map) in &snapshot {
                eprintln!("  {}: {} entries", name, map.len());
            }
            return;
        }
    }

    // ASSERT MODE: read snapshot, compare every entry per profile.
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "missing golden snapshot {}: {} — set GOLDEN_UPDATE=1 and re-run to (re)generate",
            path.display(),
            e
        )
    });
    let parsed: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {}", path.display(), e));
    let root = parsed
        .as_object()
        .unwrap_or_else(|| panic!("golden JSON must be an object: {}", path.display()));

    // Root profile-set pin: the snapshot's top-level keys must match exactly.
    // A stale/renamed/extra top-level profile object fails loudly here before
    // any per-profile entry comparison runs.
    assert_eq!(
        root.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        ["default", "history_enabled", "shortcut343"]
            .into_iter()
            .collect::<BTreeSet<_>>(),
        "root profile set must match exactly"
    );

    let mut mismatches: Vec<(String, String, String, String)> = Vec::new(); // (profile, input, expected, actual)
    let mut key_diffs: Vec<(String, Vec<String>, Vec<String>)> = Vec::new(); // (profile, missing_from_snap, extra_in_snap)

    let profile_inputs: Vec<(&str, &[Seq])> = vec![
        ("default", SEQUENCES_DEFAULT),
        ("history_enabled", SEQUENCES_HISTORY_ENABLED),
        ("shortcut343", SEQUENCES_SHORTCUT343),
    ];

    for (name, seqs) in &profile_inputs {
        let inputs: BTreeSet<String> = dedup(seqs).iter().map(|s| s.to_string()).collect();
        let snap_obj = root
            .get(*name)
            .unwrap_or_else(|| panic!("snapshot missing profile {:?}: {}", name, path.display()))
            .as_object()
            .unwrap_or_else(|| {
                panic!(
                    "snapshot profile {:?} must be an object: {}",
                    name,
                    path.display()
                )
            });

        // Exact key-set check: snapshot keys must equal corpus inputs.
        let snap_keys: BTreeSet<String> = snap_obj.keys().cloned().collect();
        let missing_from_snap: Vec<String> =
            inputs.difference(&snap_keys).cloned().collect::<Vec<_>>();
        let extra_in_snap: Vec<String> = snap_keys.difference(&inputs).cloned().collect::<Vec<_>>();
        if !missing_from_snap.is_empty() || !extra_in_snap.is_empty() {
            key_diffs.push((name.to_string(), missing_from_snap, extra_in_snap));
            continue; // skip value comparison when key-sets differ
        }

        // Drive each input through a FRESH engine per entry — no state leak.
        // We use a closure that constructs a fresh engine each iteration,
        // matching the write-mode `drive_profile` exactly.
        let build: Box<dyn Fn() -> Engine> = match *name {
            "default" => Box::new(engine_default),
            "history_enabled" => Box::new(engine_history_enabled),
            "shortcut343" => Box::new(engine_shortcut343),
            _ => unreachable!("profile name checked above"),
        };

        for input in &inputs {
            let mut engine = build();
            let actual = type_word(&mut engine, input);
            let expected = snap_obj
                .get(input)
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| {
                    panic!("non-string snapshot value for {}: {:?}", input, snap_obj)
                })
                .to_owned();
            if expected != actual {
                mismatches.push((name.to_string(), input.clone(), expected, actual));
            }
        }
    }

    assert!(
        key_diffs.is_empty(),
        "{} profile(s) have key-set mismatch:\n{}",
        key_diffs.len(),
        key_diffs
            .iter()
            .map(|(p, miss, extra)| {
                format!(
                    "  profile {:?}: missing-from-snapshot={:?}, extra-in-snapshot={:?}",
                    p, miss, extra
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    );

    assert!(
        mismatches.is_empty(),
        "{} / total entries differ from snapshot {}:\n{}",
        mismatches.len(),
        path.display(),
        mismatches
            .iter()
            .map(|(p, i, e, c)| format!(
                "  profile={:?} input={:?}: expected {:?}, got {:?}",
                p, i, e, c
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );
}
