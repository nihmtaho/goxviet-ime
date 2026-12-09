//! English `w` words must restore even when their render is a real Vietnamese
//! syllable.
//!
//! `w` is the Telex vowel `ư` (see `parity_w_vowel_test`), so an English word
//! containing `w` renders as Vietnamese: `wars` → `ứa`, `woof` → `uồ`,
//! `wanderer` → `vởnder`-family debris. Before that rule a raw run containing
//! `w` could not be Vietnamese by construction, so two pieces of evidence
//! recover the word:
//!
//! - the raw run is a `telex_doubles` whitelist member containing `w` — the
//!   `restore/boundary.rs` doubles ladder uses that membership as English
//!   evidence even when the raw sits outside the 17,662-word runtime dictionary
//!   (`worms`, `woo`, `wwii`);
//! - the raw run is a runtime-dictionary word (`wars`, `woof`).
//!
//! The Vietnamese rows below are the counter-evidence: each contains `w` and
//! must stay Vietnamese, which is why the restore is scoped rather than
//! unconditional.
mod common;

use common::telex_auto_restore;

const ENGLISH_W_RESTORES: &[(&str, &str)] = &[
    // `w` + vowel renders a real Vietnamese syllable; the whitelist recovers it.
    ("wars ", "wars "),
    ("worms ", "worms "),
    ("woo ", "woo "),
    ("wwii ", "wwii "),
    // Runtime-dictionary raw: the dictionary is the evidence.
    ("woof ", "woof "),
    ("wow ", "wow "),
    // No dictionary hit and no doubled key: recovered by the `<buf == raw>`
    // guard in the boundary ladder.
    ("wanderer ", "wanderer "),
];

/// Vietnamese rows containing `w` — the restore must not reach these.
const VIETNAMESE_W_KEEPS: &[(&str, &str)] = &[
    ("hw ", "hư "),
    ("nhw ", "như "),
    ("tw ", "tư "),
    ("lwu ", "lưu "),
    ("wng ", "ưng "),
    ("trwjc ", "trực "),
];

#[test]
fn english_w_words_restore() {
    telex_auto_restore(ENGLISH_W_RESTORES);
}

#[test]
fn vietnamese_w_words_are_kept() {
    telex_auto_restore(VIETNAMESE_W_KEEPS);
}
