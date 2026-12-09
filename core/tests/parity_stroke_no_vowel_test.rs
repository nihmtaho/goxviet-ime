//! `dd` must produce `đ` even when no vowel follows.
//!
//! Rule: the stroke is a property of the consonant, not of the syllable's
//! nucleus. `ddc`, `ddt`, `ddf` and `ddead` all contain `đ`, including the
//! common texting abbreviations `đc` (được) and `đt` (điện thoại).
//!
//! Motivating case: `ddc ` must produce `đc `.
//! Rows using VNI `d9` inside a Telex table are rejected as misplaced and are
//! listed in the fix report.

mod common;
use common::telex;

const CASES: &[(&str, &str)] = &[
    ("ddc ", "đc "),
    ("ddcs ", "đcs "),
    ("ddt ", "đt "),
    ("ddf", "đf"),
    ("ddead", "đead"),
];

#[test]
fn stroke_applies_without_a_vowel() {
    telex(CASES);
}
