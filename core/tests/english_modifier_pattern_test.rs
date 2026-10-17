//! Task 6 — Telex tone key immediately followed by a consonant is an English signal.
//!
//! `text`/`next`/`context`/`sextant` are English words whose `s`/`x` would otherwise
//! be eaten as a tone mark on the preceding vowel ("tẽt"). The rule must not fire on
//! real Vietnamese shapes, which the guard table below pins.
mod common;

const WORDS: &[(&str, &str)] = &[
    ("text ", "text "),
    ("next ", "next "),
    ("sextant ", "sextant "),
    ("context ", "context "),
    ("tinhr ", "tỉnh "),
];

/// Vietnamese inputs whose shape the new rule could plausibly catch. Every row is a
/// real Vietnamese syllable typed with the tone key BEFORE its coda, exactly as
/// `tieest`/`bafn`/`barn` are shaped. Every row passes BOTH before and after the change,
/// so the rule must never regress them.
const GUARDS: &[(&str, &str)] = &[
    // `s`/`j` are always exempt (sắc/nặng are the only tones a checked syllable can take).
    ("vieejt ", "việt "),
    ("tieest ", "tiết "),
    ("vieejc ", "việc "),
    ("tieesc ", "tiếc "),
    ("toosp ", "tốp "),
    // `f`/`r`/`x` are exempt before a sonorant coda (m/n/ng/nh).
    ("bafn ", "bàn "),
    ("barn ", "bản "),
    ("tieesng ", "tiếng "),
    ("voxng ", "võng "),
    ("hafm ", "hàm "),
    ("barnh ", "bảnh "),
];

#[test]
fn modifier_plus_consonant_restores_english() {
    common::telex_auto_restore(WORDS);
}

#[test]
fn modifier_plus_consonant_keeps_vietnamese() {
    common::telex_auto_restore(GUARDS);
}
