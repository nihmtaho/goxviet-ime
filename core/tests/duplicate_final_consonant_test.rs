//! Task 7 — a duplicated final consonant is a keep signal, not an English trigger.
//!
//! `chucwsc` renders `chứcc`: the `w` horns the `u`, the `s` adds sắc and the final
//! `c` is a literal append. No Vietnamese syllable ends in two identical consonants,
//! so the buffer must be KEPT rather than rewritten back to the raw keystrokes.
mod common;

const WORDS: &[(&str, &str)] = &[("chucwsc ", "chứcc "), ("chucwsc", "chứcc")];

/// Vietnamese shapes close to the new condition. Every row passes BOTH before and
/// after the change, so the rule must never regress them.
const GUARDS: &[(&str, &str)] = &[
    // `dd` is a legitimate Vietnamese stroke, not a doubled letter to keep.
    ("dduwowcj ", "được "),
    ("ddi ", "đi "),
    // Doubled vowels (`ee`/`oo`) are valid strokes and end on a single consonant.
    ("tieesng ", "tiếng "),
    ("tieest ", "tiết "),
    ("thuoocs ", "thuốc "),
    // Real words with a final consonant.
    ("vieejt ", "việt "),
];

/// The veto's reach is deliberately BROAD: any doubled consonant appended after a
/// transform is kept, not only the `cc` case. Both rows changed from raw-restored
/// (`banfn`, `tinfn`) to kept as a direct result of the change — pinning the wide
/// reach so it stays intentional rather than incidental.
const REACH: &[(&str, &str)] = &[("banfn ", "bànn "), ("tinfn ", "tìnn ")];

#[test]
fn duplicate_final_consonant_is_not_restored() {
    common::telex_auto_restore(WORDS);
}

#[test]
fn duplicate_final_consonant_reach_is_broad() {
    common::telex_auto_restore(REACH);
}

#[test]
fn duplicate_final_consonant_keeps_vietnamese() {
    common::telex_auto_restore(GUARDS);
}
