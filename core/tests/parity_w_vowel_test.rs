//! Telex `w` must act as the vowel `ư` when it cannot modify a preceding vowel.
//!
//! Rule: `w` at the start of a syllable is `ư` (`w`→`ư`, `wf`→`ừ`,
//! `wng`→`ưng`, `wo`→`ươ`); a second `w` reverts it (`ww`→`w`); and `w` still
//! modifies a preceding `a`/`u` (`trwjc`→`trực`).
//!
//! Motivating case: `w` alone must produce `ư`, not the literal `w`.
//! Rows requiring `skip_w_shortcut` semantics or plain `uo` composition are
//! not part of this rule and are listed in the fix report.

mod common;
use common::telex;

const CASES: &[(&str, &str)] = &[
    // Standalone w, with and without tone/mark, both cases.
    ("w", "ư"),
    ("W", "Ư"),
    ("wf", "ừ"),
    ("Wf", "Ừ"),
    ("ws", "ứ"),
    ("wmf", "ừm"),
    ("wms", "ứm"),
    // w + vowel / final.
    ("wo", "ươ"),
    ("wong", "ương"),
    ("wng", "ưng"),
    ("was", "ứa"),
    // Revert: the second w cancels the first.
    ("ww", "w"),
    // w as a modifier inside a real word.
    ("trwjc", "trực"),
];

#[test]
fn w_acts_as_horned_u() {
    telex(CASES);
}
