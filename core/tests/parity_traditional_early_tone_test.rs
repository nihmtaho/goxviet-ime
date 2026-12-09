//! Traditional tone placement must be honoured when the tone key is typed
//! before the second vowel.
//!
//! Rule: with `modern_tone = false`, `oa`/`oe`/`uy` take the mark on the first
//! vowel whether the tone key arrives before the second vowel or after it.
//! Delayed typing already agrees; only the early-key reposition path is wrong.
//!
//! Motivating case: `hosa` must produce `hóa`, matching `hoas`.
//! Rejected rows (bare `ỏa`, `õa`, `ọa`, `ủy`, `ề`-style fragments with no word
//! value) are listed in the fix report.

mod common;
use common::{telex_traditional, vni_traditional};

const TELEX_CASES: &[(&str, &str)] = &[
    // oa
    ("hosa", "hóa"),
    ("hofa", "hòa"),
    ("xosa", "xóa"),
    ("losa", "lóa"),
    ("osa", "óa"),
    // oe
    ("khose", "khóe"),
    ("xose", "xóe"),
    // uy
    ("usy", "úy"),
    ("tusy", "túy"),
    ("tufy", "tùy"),
    ("husy", "húy"),
    ("thusy", "thúy"),
];

const VNI_CASES: &[(&str, &str)] = &[
    ("ho1a", "hóa"),
    ("ho2a", "hòa"),
    ("xo1a", "xóa"),
    ("kho1e", "khóe"),
    ("tu1y", "túy"),
    ("tu2y", "tùy"),
];

#[test]
fn early_tone_key_follows_traditional_placement() {
    telex_traditional(TELEX_CASES);
}

#[test]
fn early_tone_digit_follows_traditional_placement() {
    vni_traditional(VNI_CASES);
}
