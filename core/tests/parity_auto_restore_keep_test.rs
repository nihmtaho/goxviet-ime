//! Auto-restore must not revert a buffer that is already valid Vietnamese.
//!
//! Rule: with English auto-restore on, a sequence the engine has correctly
//! transformed into Vietnamese must keep the Vietnamese form. The English
//! verdict is only allowed to fire on the raw keystrokes.
//!
//! Motivating case: `cunxg ` must produce `cũng `, exactly like `cungx `.
//! The two sequences differ only in where the tone key sits, so any answer
//! where one survives and the other restores is order-dependent, not a
//! linguistic decision.
//!
//! Rows whose expected value is an internal artefact (doubled-letter collapse,
//! place-name overrides) are deliberately absent; see the fix report.

mod common;
use common::{engine_with_method, telex_auto_restore, type_word};

const CASES: &[(&str, &str)] = &[
    // Tone key rewritten after an earlier tone was accepted.
    ("chafso ", "cháo "),
    ("chafro ", "chảo "),
    ("charso ", "cháo "),
    ("charfo ", "chào "),
    ("chaxro ", "chảo "),
    ("chaxfo ", "chào "),
    // `w` as a modifier inside an otherwise valid word.
    ("twong ", "tương "),
    ("trwjc ", "trực "),
    ("banwfg ", "bằng "),
    ("thanwfg ", "thằng "),
    // The motivating order-dependence pair.
    ("cunxg ", "cũng "),
    // Stroke and interjection forms.
    ("ddawks ", "đắk "),
    ("ddinrh ", "đỉnh "),
    ("didnrh ", "đỉnh "),
    ("ere ", "ể "),
];

#[test]
fn valid_vietnamese_survives_auto_restore() {
    telex_auto_restore(CASES);
}

/// Controls: these already pass, and pin the claim that the table above is a
/// difference in typing order rather than a difference in the final word.
#[test]
fn tone_key_position_does_not_change_the_outcome() {
    telex_auto_restore(&[("cungx ", "cũng "), ("cuxng ", "cũng ")]);
}

/// `cunxg ` with auto-restore explicitly off yields `cũng `, which is the
/// evidence that the transform itself is correct and only the English gate
/// is wrong. Pinned as a control so a fix cannot claim the transform broke.
#[test]
fn transform_is_correct_without_auto_restore() {
    for (input, expected) in CASES {
        let mut e = engine_with_method(0);
        e.set_english_auto_restore(false);
        let actual = type_word(&mut e, input);
        assert_eq!(
            actual, *expected,
            "[AutoRestore off] '{}' → '{}'",
            input, actual
        );
    }
}
