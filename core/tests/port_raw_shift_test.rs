//! Review focus: shift-typed keys survive restore/ESC paths.
//!
//! `RawInputBuffer` stores `(key, caps, shift)` triples.
//! The shift bit preserves symbol identity: without it, a Shift+2 (`@`)
//! re-materializes as its base digit (`2`) on every raw rebuild
//! (`restore::build_raw_output`, `restore_to_raw`, ESC, English restores).
//!
//! Note on Telex architecture: digit/symbol keys are word-breaking commits,
//! so a symbol can never sit inside an OPEN Telex word. Symbol-in-raw arises
//! in VNI mode (digits are tone modifiers there) and via history round-trip.
//! The in-word Telex shift case is Shift+letter (`dd` + Shift+A + ESC).
use goxviet_core::data::keys;
use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word_ext;

fn telex_esc() -> Engine {
    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);
    e.set_esc_restore(true);
    e
}

fn vni_esc() -> Engine {
    let mut e = Engine::new();
    e.set_method(1);
    e.set_enabled(true);
    e.set_esc_restore(true);
    e
}

fn esc_restore(e: &mut Engine) -> (u8, String) {
    let r = e.on_key_ext(keys::ESC, false, false, false);
    let s: String = (0..r.count as usize)
        .filter_map(|i| unsafe { char::from_u32(*r.chars.offset(i as isize)) })
        .collect();
    (r.action, s)
}

#[test]
fn shifted_letter_survives_esc_restore() {
    // dd → đ (transform), Shift+A stays in-word (letters never break).
    // ESC must rebuild raw "ddA", not "dda" (shift bit lost).
    let mut e = telex_esc();
    e.on_key_ext(keys::D, false, false, false);
    e.on_key_ext(keys::D, false, false, false);
    e.on_key_ext(keys::A, false, false, true); // Shift+A
    let (action, restored) = esc_restore(&mut e);
    assert_eq!(action, 1, "ESC should send a restore result");
    assert_eq!(restored, "ddA", "shift must survive ESC rebuild");
}

#[test]
fn shift_symbol_survives_vni_esc_restore() {
    // VNI: digits are tone modifiers, so Shift+2 stays in raw_input.
    // (VNI break dispatch for shifted digits is a separate, pre-existing
    // quirk — out of scope; this pins restore fidelity of recorded raw.)
    // ESC must rebuild "a@", not "a2".
    let mut e = vni_esc();
    e.on_key_ext(keys::A, false, false, false);
    e.on_key_ext(keys::N2, false, false, true); // Shift+2 -> '@'
    let (action, restored) = esc_restore(&mut e);
    assert_eq!(action, 1, "ESC should send a restore result");
    assert_eq!(restored, "a@", "shift symbol must restore as '@', not '2'");
}

#[test]
fn shift_symbol_survives_space_backspace_flow() {
    // Type "a@", commit with space, backspace deletes the space.
    // The '@' must survive the round-trip through word history.
    assert_eq!(type_word_ext(&mut telex_esc(), "a@ <"), "a@");
}

#[test]
fn shift_symbol_alone_esc_restore() {
    // '@' alone is not a Vietnamese transform, so ESC has nothing to restore.
    // Screen should simply stay as "@".
    assert_eq!(type_word_ext(&mut telex_esc(), "@\x1b"), "@");
}
