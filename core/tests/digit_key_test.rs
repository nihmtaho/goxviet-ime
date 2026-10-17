mod common;

use goxviet_core::features::shortcut::Shortcut;
use goxviet_core::utils::{engine_with_method, type_word};

/// Telex digit cases. `<` is the harness's Backspace token
/// (`utils::char_to_key('<') == keys::DELETE`), so `abc1<` types `abc1` then Backspace.
const TELEX_DIGITS: &[(&str, &str)] = &[
    // A digit neither commits the word nor is dropped.
    ("abc1", "abc1"),
    // Backspace over a buffered digit costs exactly one character.
    ("abc1<", "abc"),
    // SPACE after a digit word must not duplicate or drop it: the boundary ladder
    // emitted a doubled "ff1 " once digits left the break route.
    ("abc1 ", "abc1 "),
    // A prior letter sets `is_english_word` ("the") and a digit no longer clears it,
    // but the boundary restore replays `raw_input` ("the1") unchanged — neutral output.
    ("the1 ", "the1 "),
];

const VNI_DIGITS: &[(&str, &str)] = &[("a1", "á")];

#[test]
fn telex_digit_cases() {
    common::telex(TELEX_DIGITS);
}

#[test]
fn vni_digits_still_apply_marks() {
    common::vni(VNI_DIGITS);
}

// Needs a real engine handle to register the shortcut, so it is a per-case function
// rather than a table row.
#[test]
fn numeric_trigger_shortcut_expands() {
    let mut e = engine_with_method(0);
    e.shortcuts_mut().add(Shortcut::new("f1", "formula one"));
    assert_eq!(type_word(&mut e, "f1 "), "formula one ");
}
