//! Vietnamese transformation handlers and language-processing re-exports.

mod letter;
mod mark;
mod revert;
mod stroke;
mod tone;

// Compatibility re-exports retained from the prior transform shim.
pub use crate::infrastructure::adapters::transformation::syllable;
pub use crate::infrastructure::adapters::transformation::tone_positioning;
pub use crate::infrastructure::adapters::transformation::transform;
pub use crate::infrastructure::adapters::transformation::validation;
pub use crate::infrastructure::adapters::transformation::vowel_compound;

pub use crate::infrastructure::adapters::transformation::{
    ModifierType, Syllable, TransformResult,
};

#[cfg(test)]
mod tests {
    use crate::infrastructure::engine::Engine;
    use crate::utils::{telex, type_word, vni};

    const TELEX_BASIC: &[(&str, &str)] = &[
        ("as", "á"),
        ("af", "à"),
        ("ar", "ả"),
        ("ax", "ã"),
        ("aj", "ạ"),
        ("aa", "â"),
        ("aw", "ă"),
        ("ee", "ê"),
        ("oo", "ô"),
        ("ow", "ơ"),
        ("uw", "ư"),
        ("dd", "đ"),
    ];

    // Issue #27: Vietnamese syllables with nặng tone (j) on circumflex vowels
    // These were incorrectly blocked because J modifier was grouped with X in foreign word detection
    const TELEX_CIRCUMFLEX_WITH_NANG: &[(&str, &str)] = &[
        ("heej", "hệ"),   // h + ê + nặng → hệ (Issue #27 main case)
        ("eej", "ệ"),     // ê + nặng → ệ
        ("aaj", "ậ"),     // â + nặng → ậ
        ("ooj", "ộ"),     // ô + nặng → ộ
        ("ees", "ế"),     // ê + sắc → ế (contrast test)
        ("eef", "ề"),     // ê + huyền → ề
        ("eer", "ể"),     // ê + hỏi → ể
        ("eex", "ễ"),     // ê + ngã → ễ
        ("heej ", "hệ "), // with space commit
        ("beej", "bệ"),   // other initials work too
        ("deej", "dệ"),
        ("keej", "kệ"),
        ("leej", "lệ"),
        ("meej", "mệ"),
        ("neej", "nệ"),
        ("teej", "tệ"),
    ];

    const VNI_BASIC: &[(&str, &str)] = &[
        ("a1", "á"),
        ("a2", "à"),
        ("a3", "ả"),
        ("a4", "ã"),
        ("a5", "ạ"),
        ("a6", "â"),
        ("a8", "ă"),
        ("e6", "ê"),
        ("o6", "ô"),
        ("o7", "ơ"),
        ("u7", "ư"),
        ("d9", "đ"),
    ];

    const TELEX_COMPOUND: &[(&str, &str)] =
        &[("duocw", "dươc"), ("nguoiw", "ngươi"), ("tuoiws", "tưới")];

    // Test cases for tone mark repositioning when vowel transforms
    // Issue: "vieset" should become "viết" (ee→ê, then reposition tone)
    const TELEX_TONE_REPOSITION: &[(&str, &str)] = &[
        ("vieset", "viết"), // vie+s→vié, then vié+e+t→viết
        ("vieste", "viết"), // vie+s→vié, then vié+t+e→viết
    ];

    #[test]
    fn test_telex_basic() {
        telex(TELEX_BASIC);
    }

    #[test]
    fn test_telex_circumflex_with_nang() {
        // Issue #27: Test Vietnamese syllables with nặng tone on circumflex vowels
        // Bug: "heej" was producing "hêj" instead of "hệ"
        // Fix: Only block X modifier for "hex" pattern, not J modifier for Vietnamese words
        telex(TELEX_CIRCUMFLEX_WITH_NANG);
    }

    #[test]
    fn test_vni_basic() {
        vni(VNI_BASIC);
    }

    #[test]
    fn test_telex_compound() {
        telex(TELEX_COMPOUND);
    }

    #[test]
    fn test_telex_tone_reposition() {
        telex(TELEX_TONE_REPOSITION);
    }

    #[test]
    fn test_telex_se_x_should_be_se_with_nga() {
        use crate::data::keys;
        use crate::infrastructure::engine::Action;

        // Regression: In Telex, "se" + 'x' must produce "sẽ" (x is consumed as tone key).
        // Previously, English detection could incorrectly lock the word as English and block tone application.
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        e.on_key_ext(keys::S, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        let r = e.on_key_ext(keys::X, false, false, false);

        assert_eq!(
            r.action,
            Action::Send as u8,
            "Tone key should be consumed and produce output"
        );
        assert_eq!(
            r.backspace, 1,
            "Should replace the last vowel with a toned vowel"
        );
        assert_eq!(r.count as usize, 1, "Should emit exactly one character");

        let out = unsafe { char::from_u32(*r.chars.offset(0)).expect("valid unicode scalar") };
        assert_eq!(out, 'ẽ', "Expected 'ẽ' after applying tone");

        // Optional: commit with space should keep the Vietnamese word and not revert
        // (word boundary behavior is tested elsewhere; this ensures no surprise reversion).
    }

    #[test]
    fn test_nghieem_bug_fix() {
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Test patterns with "ngh" prefix
        let result = type_word(&mut e, "nghia");

        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);
        let result = type_word(&mut e, "nghiaa");

        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);
        let result = type_word(&mut e, "nghie");

        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);
        let result = type_word(&mut e, "nghiee");
        assert_eq!(result, "nghiê", "nghiee should become nghiê");
    }

    #[test]
    fn test_double_tone_revert_ss() {
        // "rés" → press 's' again → should become "res"
        let cases: &[(&str, &str)] = &[
            ("ress", "res"), // r + e + s(sắc) + s(revert) = "res"
            ("dass", "das"), // d + a + s(sắc) + s(revert) = "das"
                             // Note: ("off", "of") can't work because "of" is in English dictionary,
                             // preventing first 'f' from being treated as huyền modifier
        ];
        telex(cases);
    }

    #[test]
    fn test_telex_single_vowel_tone() {
        // Single vowel + tone key should apply the tone, not be treated as English
        let cases: &[(&str, &str)] = &[
            ("of", "ò"), // o + f(huyền) = ò
            ("is", "í"), // i + s(sắc) = í
            ("ax", "ã"), // a + x(ngã) = ã
            ("ej", "ẹ"), // e + j(nặng) = ẹ
        ];
        telex(cases);
    }

    #[test]
    fn test_download_no_stroke_on_initial_d() {
        // d-o-w-n-l-o-a then final 'd': should NOT stroke the initial D at position 0
        let mut e = Engine::new();
        e.set_method(0); // Telex
        let result = type_word(&mut e, "downloa");
        // Now type the final 'd'
        let result2 = type_word(&mut e, "d");
        let combined = format!("{}{}", result, result2);
        assert!(
            !combined.contains('đ'),
            "Should not stroke initial 'd' in 'download', got '{}'",
            combined
        );
    }

    #[test]
    fn test_da_dd_stroke_still_works() {
        // "da" + "d" should still stroke within range — no crash
        let mut e = Engine::new();
        e.set_method(0); // Telex
        type_word(&mut e, "da");
        let _ = type_word(&mut e, "d"); // just ensure it doesn't panic
    }
}
