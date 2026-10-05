//! reference backspace reset,,,
//!,, — Circumflex-revert cluster.
//!
//! Ports the reference rule: after a same-key circumflex revert (aa→â, aaa→aa), subsequent
//! same-key vowels append RAW instead of re-triggering the circumflex transform.
//! (fields), `:1925-1936` (skip-transform early return),
//! `:3826-3866` (revert_tone capture).
//!
//! Vectors copied VERBATIM from reference:
//! - extended_vowel_no_tone
//! - extended_vowel_with_tone_sac
//! - extended_vowel_with_tone_{huyen,nga,nang,hoi}
//! - extended_vowel_with_consonant_prefix
//! - extended_vowel_with_auto_restore
//! - triple_same_key (`aaaa→aaa`)
//! - `src/engine/mod.rs:8580`: `("meee<<<<<phee", "phê")`,
//!   `("eee<<<<<phee", "phê")` (Test → from 8578-8588)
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

// ──: backspace resets revert state ───────
// Bug: reverted_circumflex_key was not reset on backspace, blocking circumflex
// in new words. After typing "Meee" then deleting, typing "Phee" must produce
// "Phê".

#[test]
#[serial]
fn issue_105_meee_delete_phee_works() {
    let cases: &[(&str, &str)] = &[
        // After eee→ee revert, delete all, new word should work
        ("meee<<<<<phee", "phê"),
        ("ooo<<<<<choo", "chô"),
        ("aaa<<<<<caa", "câ"),
        // After revert but only partial delete, new 'e' in same buffer should also work
        ("eee<<ee", "ê"),
        // Mixed: revert one vowel, delete, type another vowel type
        ("ooo<<<<<mee", "mê"),
        ("aaa<<<<<boo", "bô"),
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            " reset: {:?} → {:?}",
            input, result
        );
    }
}

// ──: delayed-circumflex revert boundary keep ─────────────────────
//  ("tetee ", "tete "), ("cocoo ", "coco ").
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
    //  "totoo " → "toto " — same cluster shape as reference test "tetee "→"tete ".
    let mut e = telex();
    let result = type_word(&mut e, "totoo ");
    assert_eq!(result, "toto ", " totoo: got {:?}", result);
}

#[test]
#[serial]
fn issue_367_tetee_keeps_tete() {
    //  (`("tetee ", "tete ")`).
    let mut e = telex();
    let result = type_word(&mut e, "tetee ");
    assert_eq!(result, "tete ", "tetee: got {:?}", result);
}

#[test]
#[serial]
fn issue_367_cocoo_keeps_coco() {
    //  (`("cocoo ", "coco ")`).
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
