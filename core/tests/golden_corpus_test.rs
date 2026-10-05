//! Task 18 — Phase-1 Golden Corpus (Pin current behavior for the Phase-2 refactor).
//!
//! This test runs a fixed set of `type_word`-style input sequences through
//! `Engine::default()` (Telex, all defaults — no setters touched) and compares
//! the rendered screen output against a captured snapshot in
//! `tests/data/golden_phase1.json`.
//!
//! **Why this exists.** Phase 2 will refactor the Rust engine into a Clean
//! Architecture layout. The refactor MUST preserve observable behavior. This
//! corpus freezes what "observable" looks like at the Phase-1 baseline so any
//! drift during the rewrite shows up as a red test instead of a silent regression.
//!
//! ## Engine config snapshot (PINNED — DO NOT CHANGE without re-capturing)
//!
//! The engine used for every entry is `Engine::new()` with NO further setters
//! invoked. That is exactly `Engine::default()` as defined at
//! `core/src/infrastructure/engine/mod.rs:355-397` and re-exported via
//! `goxviet_core::engine::Engine`. Concretely:
//!
//! | Field                       | Value      | Source                                  |
//! |-----------------------------|------------|-----------------------------------------|
//! | `method`                    | `0` (Telex)| `Engine::new` → `self.method = 0`       |
//! | `enabled`                   | `true`     | `self.enabled = true`                   |
//! | `shortcuts`                 | default 5  | `ShortcutTable::with_all_defaults()` — `vn`, `hcm`, `hn`, `dc`, `ko` |
//! | `shortcuts_enabled`         | `true`     | `self.shortcuts_enabled = true`         |
//! | `skip_w_shortcut`           | `true`     | `self.skip_w_shortcut = true`           |
//! | `esc_restore_enabled`       | `false`    | `self.esc_restore_enabled = false`      |
//! | `free_tone_enabled`         | `true`     | `self.free_tone_enabled = true`         |
//! | `modern_tone`               | `true`     | `self.modern_tone = true`               |
//! | `instant_restore_enabled`   | `true`     | `self.instant_restore_enabled = true`   |
//! | `bracket_shortcuts_enabled` | `false`    | `self.bracket_shortcuts_enabled = false`|
//! | `foreign_consonants_enabled`| `false`    | `self.foreign_consonants_enabled = false`|
//! | `auto_capitalise_enabled`   | `false`    | `self.auto_capitalise_enabled = false`  |
//! | `word_history_enabled`      | `false`    | `self.word_history_enabled = false`     |
//!
//! If you change ANY of these defaults in `Engine::new`, regenerate the snapshot.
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
//! per entry (`Engine::new()`) — no chaining, no shared buffer state between
//! sequences.
//!
//! ## Sources
//!
//! Each entry's second tuple field is a `source` tag naming the test file it
//! was harvested from. Counts per source are reported in
//! `.superpowers/sdd/2026-10-04-phase1-engine-port/task-18-report.md`.

use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// (input, source-tag). Order in the table is preserved on write; lookup is by
/// input string. Duplicates are de-duplicated (first occurrence wins) so the
/// corpus content is unambiguous.
const SEQUENCES: &[(&str, &str)] = &[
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
    // ── dictionary_vietnamese_test.rs sample (60+ telex_specific_cases + a
    //    hand-picked sample of dict-specific words). Telex input → expected
    //    output; the corpus captures what the engine produces.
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
    // ── auto_capitalise_test.rs (auto_capitalise is OFF by default — vectors
    //    show pass-through behavior, NOT capitalisation)
    ("a. b", "auto_capitalise"),
    ("a. bc", "auto_capitalise"),
    ("3.14 t", "auto_capitalise"),
    ("v.v. t", "auto_capitalise"),
    ("tr. t", "auto_capitalise"),
    ("tp. t", "auto_capitalise"),
    ("3.14 t", "auto_capitalise"),
    // ── Default engine shortcuts (vn / hcm / hn / dc / ko from
    //    `ShortcutTable::with_all_defaults`)
    ("vn ", "default_shortcuts"),
    ("hcm ", "default_shortcuts"),
    ("hn ", "default_shortcuts"),
    ("dc ", "default_shortcuts"),
    ("ko ", "default_shortcuts"),
    // ── Edit-after-restore vectors — exercised on Engine::default() (word_history
    //    OFF). They will NOT restore across break keys, so the screen shows the
    //    per-keystroke transform instead of the word-history restore. Captures
    //    the default-engine behavior.
    ("di <d", "port_edit_after_restore"),
    ("sow <w", "port_edit_after_restore"),
    ("sow <n", "port_edit_after_restore"),
    ("duow <c", "port_edit_after_restore"),
    ("duow ", "port_edit_after_restore"),
    ("below ", "port_edit_after_restore"),
    // ── buss / memee / hiss (Task 13 plain strings)
    ("buss", "task13_revert"),
    ("memee", "task13_revert"),
    ("hiss", "task13_revert"),
    // ── retype (skip — requires custom `ko` shortcut add)
    // ── boundary (skip — requires custom shortcut add)
    // ── multiline (skip — requires custom shortcut add; the
    //    multiline vectors in port_shortcut_multiline_test.rs are
    //    ShortcutTable::try_match-level tests, not engine type_word tests)
];

#[test]
fn golden_corpus_phase1_matches_snapshot() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("data")
        .join("golden_phase1.json");

    // Deduplicate SEQUENCES by input (first occurrence wins).
    let mut seen: HashSet<&str> = HashSet::new();
    let mut ordered: Vec<(&str, &str)> = Vec::new();
    for entry in SEQUENCES.iter() {
        if seen.insert(entry.0) {
            ordered.push(*entry);
        }
    }

    if let Ok(val) = std::env::var("GOLDEN_UPDATE") {
        if val == "1" {
            // WRITE MODE: regenerate JSON from current behavior.
            write_snapshot(&path, &ordered);
            eprintln!(
                "[golden_corpus] GOLDEN_UPDATE=1 — wrote {} entries to {}",
                ordered.len(),
                path.display()
            );
            return;
        }
    }

    // ASSERT MODE: read snapshot, compare every entry.
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "missing golden snapshot {}: {} — set GOLDEN_UPDATE=1 and re-run to (re)generate",
            path.display(),
            e
        )
    });
    let parsed: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {}", path.display(), e));

    let snapshot: BTreeMap<String, String> = parsed
        .as_object()
        .unwrap_or_else(|| panic!("golden JSON must be an object: {}", path.display()))
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                v.as_str()
                    .unwrap_or_else(|| panic!("non-string value for key {}: {}", k, v))
                    .to_owned(),
            )
        })
        .collect();

    let total = ordered.len();
    let mut mismatches: Vec<(String, String, String)> = Vec::new(); // (input, expected, actual)
    let mut missing_in_snapshot: Vec<String> = Vec::new();

    for (input, _source) in ordered.iter().copied() {
        let mut engine = Engine::new();
        let actual = type_word(&mut engine, input);
        match snapshot.get(input) {
            Some(expected) => {
                if expected != &actual {
                    mismatches.push((input.to_string(), expected.clone(), actual));
                }
            }
            None => missing_in_snapshot.push(input.to_string()),
        }
    }

    assert!(
        missing_in_snapshot.is_empty(),
        "{} entries missing from snapshot {}: {:?}",
        missing_in_snapshot.len(),
        path.display(),
        missing_in_snapshot
    );
    assert!(
        mismatches.is_empty(),
        "{} / {} entries differ from snapshot {}:\n{}",
        mismatches.len(),
        total,
        path.display(),
        mismatches
            .iter()
            .map(|(i, e, c)| format!("  {:?}: expected {:?}, got {:?}", i, e, c))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// (Re)generate the snapshot file from the current `Engine::default()` outputs.
/// Keys are sorted alphabetically (BTreeMap) for byte-stable output across runs.
fn write_snapshot(path: &Path, ordered: &[(&str, &str)]) {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (input, _source) in ordered.iter().copied() {
        let mut engine = Engine::new();
        let output = type_word(&mut engine, input);
        // Defensive: dedupe → last wins (we already dedup upstream).
        map.insert(input.to_string(), output);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create tests/data dir");
    }
    let json = serde_json::to_string_pretty(&map).expect("serialize BTreeMap");
    std::fs::write(path, json).expect("write golden snapshot");
}
