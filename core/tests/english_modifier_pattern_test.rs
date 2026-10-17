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

/// The same signal on the live path: the word must be clean on the keystroke that
/// completes the pattern, not only once SPACE arrives (without this the display
/// showed `tẽt`/`nẽt` until the boundary).
const LIVE_WORDS: &[(&str, &str)] = &[
    ("text", "text"),
    ("next", "next"),
    ("sextant", "sextant"),
    ("context", "context"),
];

/// Dictionary-backed heavy absorption: `theses` absorbs three modifier keys and
/// renders the valid syllable `thế`, so the valid-Vietnamese guard used to keep it.
/// Its raw keystrokes are a known English word, which restores instead.
const HEAVY_ABSORPTION: &[(&str, &str)] = &[("theses", "theses"), ("theses ", "theses ")];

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
    // Tone-before-coda vs tone-at-end must agree: `boost`/`roost` are the
    // tone-before-coda spellings of `bốt`/`rốt` and both spellings are English
    // dictionary words. A word may not change because the tone key moved.
    ("boost", "bốt"),
    ("boost ", "bốt "),
    ("roost", "rốt"),
    ("roost ", "rốt "),
    ("boots", "bốt"),
    ("boots ", "bốt "),
    ("roots", "rốt"),
    ("roots ", "rốt "),
];

#[test]
fn modifier_plus_consonant_restores_english() {
    common::telex_auto_restore(WORDS);
}

#[test]
fn modifier_plus_consonant_restores_english_live() {
    common::telex_auto_restore(LIVE_WORDS);
}

#[test]
fn dictionary_backed_heavy_absorption_restores_english() {
    common::telex_auto_restore(HEAVY_ABSORPTION);
}

#[test]
fn modifier_plus_consonant_keeps_vietnamese() {
    common::telex_auto_restore(GUARDS);
}
