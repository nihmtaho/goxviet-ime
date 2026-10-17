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

/// Class-2 regression: the keep signal is decided by whether the raw keystrokes
/// are an English word, not by the modifier order the user happened to type.
///
/// The first block must yield to the English restore; the second block is the
/// same Vietnamese word in tone-last and tone-first order and must keep in both.
/// `banfn`/`bafnn` and `chucwsc`/`chuwscc` render identical buffer shapes, so a
/// rule that reads keystroke order instead of English evidence breaks one of
/// each pair (the hole the previous fix left).
const RAW_ENGLISH_WORD_DECIDES: &[(&str, &str)] = &[
    // English: restore.
    ("sextet", "sextet"),
    ("sextet ", "sextet "),
    ("retest ", "retest "),
    ("detest ", "detest "),
    ("payroll", "payroll"),
    ("payroll ", "payroll "),
    ("tubewell ", "tubewell "),
    ("quietest ", "quietest "),
    ("banana ", "banana "),
    ("rococo ", "rococo "),
    ("catatonic ", "catatonic "),
    // Vietnamese: keep, in both key orders.
    ("chucwsc ", "chứcc "),
    ("chuwscc ", "chứcc "), // `chuw`→ư, `s`→sắc, then literal `cc`
    ("banfn ", "bànn "),
    ("bafnn ", "bànn "), // tone-first twin
    ("tinfn ", "tìnn "),
    ("tifnn ", "tìnn "), // tone-first twin
];

#[test]
fn duplicate_final_consonant_does_not_veto_english_restore() {
    common::telex_auto_restore(RAW_ENGLISH_WORD_DECIDES);
}

/// The keep yields to the English dictionary. These four are a surname and three
/// abbreviations that the project's own English corpus lists; the runtime dictionary
/// now carries them so a user typing them gets their literal keystrokes back instead
/// of `bủtt`/`dítt`/`ẻngg`/`épp`. `burtt`/`burtt ` already restored via the live
/// modifier-plus-consonant rule and are pinned here only as companions — they are
/// not evidence for the dictionary change. `distt`/`engrg`/`epsp` are.
const CORPUS_WORDS_IN_DICTIONARY: &[(&str, &str)] = &[
    ("burtt", "burtt"),
    ("burtt ", "burtt "),
    ("distt", "distt"),
    ("distt ", "distt "),
    ("engrg", "engrg"),
    ("engrg ", "engrg "),
    ("epsp", "epsp"),
    ("epsp ", "epsp "),
];

#[test]
fn corpus_words_in_dictionary_restore() {
    common::telex_auto_restore(CORPUS_WORDS_IN_DICTIONARY);
}
