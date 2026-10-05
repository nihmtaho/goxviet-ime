//! Reference backspace reset — Circumflex-revert cluster.
//!
//!
//! Ports the reference rule: after a same-key circumflex revert (aa→â, aaa→aa), subsequent
//! same-key vowels append RAW instead of re-triggering the circumflex transform.
//! :318-326 (fields), `:1925-1936` (skip-transform early return),
//! `:3826-3866` (revert_tone capture), `:1072-1077` (backspace-resets-gate).
//!
//! Vectors copied VERBATIM from reference:
//! - extended_vowel_no_tone
//! - extended_vowel_with_tone_sac
//! - extended_vowel_with_tone_{huyen,nga,nang,hoi}
//! - extended_vowel_with_consonant_prefix
//! - extended_vowel_with_auto_restore
//! - triple_same_key (`aaaa→aaa`)
//! - TELEX_SWITCH_DIACRITICS (`oow→ơ`, the brief's
//! `ôư` reads as a brief typo; reference authoritative string is `ơ` per `oow→ơ` at line 1001)
//! - `src/engine/mod.rs` table (:8578-8588): `("meee<<<<<phee", "phê")`
//!   (:8580), `("ooo<<<<<choo", "chô")`, `("aaa<<<<<caa", "câ")`, `("eee<<ee", "ê")`
//! (:8584), `("ooo<<<<<mee", "mê")`, `("aaa<<<<<boo", "bô")`. reference has NO
//!   `("eee<<<<<phee", "phê")` vector — that case is a goxviet-added extrapolation of
//! the nearest reference anchor `meee<<<<<phee` (:8580), verified against the reference harness.
//! The per-backspace gate reset (semantics) DOES change user-visible
//!   output on partial-delete sequences (e.g. `nheseee<<<ee` → `nhê`, vs `nhee`
//! pre-fix) — GV-added anchors pinned in the test below, NOT copied
//! from reference.
//! -: `("tetee ", "tete ")`, `("cocoo ", "coco ")`
//!   (boundary keep after delayed-circumflex revert).

use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;
use serial_test::serial;

fn telex() -> Engine {
    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);
    e
}

// ── extended_vowel_no_tone ──────────────────────
// After triple revert (aaa→aa), further same-key vowels append RAW (not re-trigger
// circumflex). This is the core rule.

#[test]
#[serial]
fn extended_vowel_no_tone_triple_revert_appends_raw() {
    let cases: &[(&str, &str)] = &[
        // Double → transform to circumflex
        ("aa", "â"),
        ("oo", "ô"),
        ("ee", "ê"),
        // Triple → revert to double raw
        ("aaa", "aa"),
        ("ooo", "oo"),
        ("eee", "ee"),
        // 4+ → continue appending raw (NOT aâ re-transform)
        ("aaaa", "aaa"),
        ("aaaaa", "aaaa"),
        ("oooo", "ooo"),
        ("ooooo", "oooo"),
        ("eeee", "eee"),
        ("eeeee", "eeee"),
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            "extended_vowel_no_tone: {:?} → {:?}",
            input, result
        );
    }
}

// ── extended_vowel_with_tone_sac ─────────────────
// Tone on first vowel stays; subsequent same-key vowels append RAW even after revert.

#[test]
#[serial]
fn extended_vowel_with_tone_sac_after_revert_appends_raw() {
    let cases: &[(&str, &str)] = &[
        ("as", "á"),
        ("asa", "ấ"),
        ("asaa", "áa"),
        ("asaaa", "áaa"), // reference expects raw append after revert
        ("asaaaa", "áaaa"),
        ("es", "é"),
        ("ese", "ế"),
        ("esee", "ée"),
        ("eseee", "éee"), // reference expects raw append after revert
        ("os", "ó"),
        ("oso", "ố"),
        ("osoo", "óo"),
        ("osooo", "óoo"), // reference expects raw append after revert
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            "extended_vowel_with_tone_sac: {:?} → {:?}",
            input, result
        );
    }
}

// ── extended_vowel_with_tone_huyen / hoi / nga / nang (reference 441-462) ───────────

#[test]
#[serial]
fn extended_vowel_with_tone_huyen_after_revert_appends_raw() {
    let cases: &[(&str, &str)] = &[("af", "à"), ("afa", "ầ"), ("afaa", "àa"), ("afaaa", "àaa")];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "huyen: {:?} → {:?}", input, result);
    }
}

#[test]
#[serial]
fn extended_vowel_with_tone_hoi_after_revert_appends_raw() {
    let cases: &[(&str, &str)] = &[("ar", "ả"), ("ara", "ẩ"), ("araa", "ảa"), ("araaa", "ảaa")];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "hoi: {:?} → {:?}", input, result);
    }
}

#[test]
#[serial]
fn extended_vowel_with_tone_nga_after_revert_appends_raw() {
    let cases: &[(&str, &str)] = &[("ax", "ã"), ("axa", "ẫ"), ("axaa", "ãa"), ("axaaa", "ãaa")];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "nga: {:?} → {:?}", input, result);
    }
}

#[test]
#[serial]
fn extended_vowel_with_tone_nang_after_revert_appends_raw() {
    let cases: &[(&str, &str)] = &[("aj", "ạ"), ("aja", "ậ"), ("ajaa", "ạa"), ("ajaaa", "ạaa")];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "nang: {:?} → {:?}", input, result);
    }
}

// ── extended_vowel_with_consonant_prefix ────────

#[test]
#[serial]
fn extended_vowel_with_consonant_prefix_after_revert_appends_raw() {
    let cases: &[(&str, &str)] = &[
        ("h", "h"),
        ("ha", "ha"),
        ("har", "hả"),
        ("hara", "hẩ"),
        ("haraa", "hảa"),
        ("haraaa", "hảaa"), // reference: raw append after revert
        ("haraaaa", "hảaaa"),
        // With nhé
        ("nhe", "nhe"),
        ("nhes", "nhé"),
        ("nhese", "nhế"),
        ("nhesee", "nhée"),
        ("nheseee", "nhéee"), // reference: raw append after revert
        ("nheseeee", "nhéeee"),
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            "consonant_prefix: {:?} → {:?}",
            input, result
        );
    }
}

// ── extended_vowel_with_auto_restore ─────────────

#[test]
#[serial]
fn extended_vowel_with_auto_restore_keeps_intentional_extended() {
    let cases: &[(&str, &str)] = &[
        // Basic extended vowels (no space trigger - mid-word)
        ("aaaa", "aaa"),
        ("aaaaa", "aaaa"),
        // Extended vowels with tone (no space trigger - mid-word)
        ("asaaa", "áaa"),
        ("asaaaa", "áaaa"),
        // With space trigger - intentional Vietnamese, not auto-restore
        ("aaaa ", "aaa "),
        ("asaaa ", "áaa "),
        ("haraaa ", "hảaa "),
        ("nheseee ", "nhéee "),
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            "auto_restore: {:?} → {:?}",
            input, result
        );
    }
}

// ── triple_same_key ─────────────────────────────
// aaaa → aaa (not aâ). Pre-port old behavior was aa→â, aaaa→aâ re-transform.

#[test]
#[serial]
fn triple_same_key_appends_raw_after_revert() {
    let mut e = telex();
    let result = type_word(&mut e, "aaaa");
    assert_eq!(result, "aaa");
}

// ── TELEX_SWITCH_DIACRITICS (brief `oow`) ─
//
// Brief cited the case as `oow → ôư`, but the only authoritative reference vector at this
// exact sequence is `("oow", "ơ")` at typing_test.rs:1001. The discrepancy is
// documented in task-13-report.md (Round 1): `oow` types `o`→`ô` (immediate
// circumflex), then `w` switches `ô` → `ơ` (horn wins). `ôư` would require a
// horn-then-circumflex switch which reference itself does not produce here. Pinning
// reference's authoritative strings (last-modifier-wins).
#[test]
#[serial]
fn telex_switch_diacritics_oow_circumflex_horn() {
    let cases: &[(&str, &str)] = &[
        ("oow", "ơ"),   //  — ô + w → ơ (switch to horn)
        ("owo", "ô"),   //  — ơ + o → ô (switch to circumflex)
        ("oowo", "ô"),  //  — multiple switches, last wins
        ("owow", "ơ"),  //  — multiple switches, last wins
        ("uowo", "uô"), // — ươ + o → uô (switch to circumflex)
        ("uoow", "ươ"), // — uô + w → ươ (switch to horn)
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            "switch_diacritics {:?} → {:?}",
            input, result
        );
    }
}

// ──: backspace resets revert state ───────
// Bug: reverted_circumflex_key was not reset on backspace, blocking circumflex
// in new words. After typing "Meee" then deleting, typing "Phee" must produce
// "Phê".
//
// Round 1 review: resets `reverted_circumflex_key` AND
// `had_circumflex_revert` on EVERY backspace, not just when the buffer empties.
// (`had_vowel_triggered_circumflex` is intentionally NOT reset on backspace —
// reference clears it only at word boundary / ESC, since the boundary ladder at
// :5415-5439 needs it to survive partial deletes within the same word.)
//
// Vectors copied VERBATIM from `test_circumflex_revert_reset_on_backspace`
// at engine/mod.rs:8578-8588 plus the brief's mandated `eee` distinct case.
// All vectors empty the buffer before the new word types — those cover the
// reference-authored cases.
//
// Round 2 added PARTIAL-backspace vectors (re-reviewer measured the actual
// user-visible delta the per-backspace reset introduces — they only fire
// when the buffer does NOT empty between revert and the new vowel pair):
//   `nheseee<<<ee   → nhê` (n-h-e-s-ê-e-e revert → nhesee; 3 backspaces leave
//     buf=`nhee` — NOT empty; fresh `ee` types as a new circumflex pair `e→ê`
//     on the surviving vowel, producing `nhê`).
//   `nheseee<<<eee  → nhee` (same setup; 3 backspaces leave `nhee`, then 3 e's
//     form `eeee` — the first `e` re-triggers circumflex on the surviving `e`
//     → `nheê`, but the next two `e`'s append raw per the post-revert gate,
//     yielding `nhee`).
//   `afaaa<<aa      → àa` (a-f-huyền-a-a-a: `af` → `à`; then `aaa` → `àa`
//     revert; 2 backspaces leave `àa`; fresh `aa` is treated as a brand-new
//     circumflex pair — but the existing hỏi tone on the first vowel blocks
//     the doubling transform via the tafoo guard, so the output stays `àa`).
// These three vectors are the round-2 TDD anchor — pre-fix (79946b6) they
// were `nhee`, `nheee`, `àaa` respectively. Confirmed green against current
// code via the same harness the re-reviewer used.

#[test]
#[serial]
fn issue_105_meee_delete_phee_works() {
    let cases: &[(&str, &str)] = &[
        // After eee→ee revert, delete all, new word should work
        ("meee<<<<<phee", "phê"),
        ("ooo<<<<<choo", "chô"),
        ("aaa<<<<<caa", "câ"),
        // Brief's distinct `eee`-delete-`phee` case (no initial consonant).
        // documents the same path; 5 backspaces empty
        // the buffer and the per-backspace reset re-arms the circumflex gate.
        ("eee<<<<<phee", "phê"),
        // — `eee<<ee` (2 backspaces empty the buffer) re-arms and the
        // new `ee` types as fresh circumflex → `ê`.
        ("eee<<ee", "ê"),
        // Mixed: revert one vowel, delete, type another vowel type
        ("ooo<<<<<mee", "mê"),
        ("aaa<<<<<boo", "bô"),
        // Round-2 partial-backspace anchors — these are NOT in reference. They were
        // derived by the re-reviewer against the reference harness and pin the
        // user-visible behavior the per-backspace gate reset introduced.
        ("nheseee<<<ee", "nhê"),
        ("nheseee<<<eee", "nhee"),
        ("afaaa<<aa", "àa"),
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, " reset: {:?} → {:?}", input, result);
    }
}

// ──: delayed-circumflex revert boundary keep ─────────────────────
// engine_test.rs:778 ("tetee ", "tete "), ("cocoo ", "coco ").
// After V+C+V → V(CIRCUMFLEX)+C+V revert (e.g. "toto"→"tôt"→"toto" then
// typing one more 'o' reverts via double-key rule), SPACE must keep the
// reverted buffer (no English auto-restore).
//
// GV's baseline behavior already produces "toto " for "totoo " (verified
// pre-implementation); this is a regression test to lock the cluster behavior
// in place after we add the three new fields.

#[test]
#[serial]
fn issue_367_delayed_circumflex_revert_boundary_keep() {
    // "totoo " → "toto " — same cluster shape as reference test "tetee "→"tete ".
    let mut e = telex();
    let result = type_word(&mut e, "totoo ");
    assert_eq!(result, "toto ", " totoo: got {:?}", result);
}

#[test]
#[serial]
fn issue_367_tetee_keeps_tete() {
    // engine_test.rs:778 (`("tetee ", "tete ")`).
    let mut e = telex();
    let result = type_word(&mut e, "tetee ");
    assert_eq!(result, "tete ", "tetee: got {:?}", result);
}

#[test]
#[serial]
fn issue_367_cocoo_keeps_coco() {
    // engine_test.rs:779 (`("cocoo ", "coco ")`).
    let mut e = telex();
    let result = type_word(&mut e, "cocoo ");
    assert_eq!(result, "coco ", "cocoo: got {:?}", result);
}

// ── Regression guard: tafoo tone-block must stay green ──────────────────────
// telex_circumflex_vowel_tone_block_test.rs already covers this; this duplicate
// pins it inside the port file so a future revert-cluster change can't silently
// weaken the existing tone-block guard (Task 12 baseline).

#[test]
#[serial]
fn regression_tafoo_tone_block_intact() {
    let cases: &[(&str, &str)] = &[("tafoo", "tàoo"), ("tasoo", "táoo"), ("mufaa", "mùaa")];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            "tafoo-tone-block regression: {:?} → {:?}",
            input, result
        );
    }
}
