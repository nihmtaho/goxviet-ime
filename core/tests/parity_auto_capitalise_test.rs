//! Auto-capitalise must not break a Telex transform or capitalise twice.
//!
//! Rule: with auto-capitalise on, the first letter after a sentence boundary is
//! sent through the normal transform pipeline, so `dd` still becomes `đ`; a
//! letter the user already typed in uppercase does not arm a second
//! capitalisation; and a known abbreviation (`v.v.`) does not start a sentence.
//!
//! Motivating case: `ok. ddi` must produce `ok. Đi`, not `ok. Ddi`.
//!
//! Only rows expressible through the shared `type_word` harness are pinned.
//! Triggers that need Shift (`!`, `?`, `(`) cannot be typed by that harness;
//! the engine already handles them when Shift is passed — they are noted in
//! the fix report, not pinned here.

mod common;
use common::telex_auto_capitalize;

const CASES: &[(&str, &str)] = &[
    // Capitalisation must not eat the first key of a `dd` transform.
    ("ok. ddi", "ok. Đi"),
    ("ok. ddis", "ok. Đí"),
    ("ok. dduwowcj", "ok. Được"),
    // The user typed the capital already; do not capitalise again.
    ("ok. Ban", "ok. Ban"),
    // Ruling: the abbreviation table deliberately outranks the reference row
    // here. `v.v.` is a documented improvement and is pinned by `engine_test`
    // (`v.v.`/`tp.` keep the next word lowercase), so the parity row
    // `v.v. tieeps` → `v.v. Tiếp` is withdrawn; the engine keeps `v.v. tiếp`.
    // After deleting a capitalised word the boundary must re-arm.
    ("ok. ban<<<di", "ok. Di"),
];

#[test]
fn capitalisation_preserves_transforms_and_does_not_double() {
    telex_auto_capitalize(CASES);
}
