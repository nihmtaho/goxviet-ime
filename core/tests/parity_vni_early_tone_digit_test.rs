//! A VNI tone digit typed before the syllable completes must still be consumed
//! and placed on the syllable, not left visible in the text.
//!
//! Rule: `1`–`5` apply a tone whenever the syllable's vowel is present, even if
//! more vowel or final-consonant keys follow. `Ba81c` is `Bắc`, not `Ba81c`;
//! `Ka5n` is `Kạn`, not `Ka5n`.
//!
//! Motivating case: `Ba81c Ka5n` must produce `Bắc Kạn`.
//! Rows whose expected output is a non-word (`àa`, `òo`) are rejected and
//! listed in the fix report.

mod common;
use common::vni;

const CASES: &[(&str, &str)] = &[
    // Tone digit before the final consonant.
    ("Ba81c Ka5n", "Bắc Kạn"),
    ("Ba8c1 Kan5", "Bắc Kạn"),
    ("Ho62ng Ko6ng", "Hồng Kông"),
    ("Ho6ng2 Kong6", "Hồng Kông"),
    ("ba81c ka5n", "bắc kạn"),
    ("ba8c1 kan5", "bắc kạn"),
    ("ho62ng ko6ng", "hồng kông"),
    ("ho6ng2 kong6", "hồng kông"),
    // Tone digit between the two vowels of a nucleus.
    ("o6a2", "ồa"),
];

#[test]
fn early_vni_tone_digit_is_applied_and_consumed() {
    vni(CASES);
}
