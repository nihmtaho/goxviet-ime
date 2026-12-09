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
//!
//! A digit is only consumed when the buffer's structure survives validation;
//! the c/k distribution rule is the sole exception, so a K-initial proper name
//! (`Ka5n`, `Ko6ng`) still takes its tone. `abc1` keeps its digit because `abc`
//! is not a Vietnamese syllable. Two rows from the review do not come back:
//! `ue1` renders `ué` (the `ue` nucleus validates, and it already did before the
//! digit-before-completion change — measured `ué` at 8e43a8ef) and `Ka1` renders
//! `Ká`: `Ka` is the exact buffer `Ka5n` passes through on its way to `Kạn`, so
//! no rule that keeps the pinned proper names can tell the two apart. Both are
//! recorded in the fix report rather than pinned here.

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
    // The digit prints when the buffer is not a Vietnamese syllable, and when
    // the tone cannot sit on the coda.
    ("abc1", "abc1"),
    ("K5", "K5"),
    ("mat2", "mat2"),
];

#[test]
fn early_vni_tone_digit_is_applied_and_consumed() {
    vni(CASES);
}
