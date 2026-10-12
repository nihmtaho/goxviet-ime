//! Live double-tone English correction — behavior contract (RED).
//!
//! Contract: while a word is still being typed (BEFORE the SPACE boundary),
//! a doubled tone-marker consonant (s/f/r/x/j) in an English-detected word is
//! corrected immediately, so the display shows the corrected word as soon as
//! the final letter lands. The existing suite only pins this correction at the
//! SPACE boundary; these tests pin the LIVE (pre-SPACE) display.
//!
//! Expected RED state: the `live_*` tests fail against the current engine
//! (display still shows the raw doubled consonants, e.g. `dissp`), while the
//! `negative_*` tests and the SPACE-boundary pin pass.

use goxviet_core::data::keys;
use goxviet_core::engine::Engine;
use goxviet_core::engine::Result as EngineResult;

fn char_to_key(c: char) -> u16 {
    match c.to_ascii_lowercase() {
        'a' => 0,
        's' => 1,
        'd' => 2,
        'f' => 3,
        'h' => 4,
        'g' => 5,
        'z' => 6,
        'x' => 7,
        'c' => 8,
        'v' => 9,
        'b' => 11,
        'q' => 12,
        'w' => 13,
        'e' => 14,
        'r' => 15,
        'y' => 16,
        't' => 17,
        '1' => 18,
        '2' => 19,
        '3' => 20,
        '4' => 21,
        '6' => 22,
        '5' => 23,
        '9' => 25,
        '7' => 26,
        '8' => 28,
        '0' => 29,
        'o' => 31,
        'u' => 32,
        'i' => 34,
        'p' => 35,
        'l' => 37,
        'j' => 38,
        'k' => 40,
        'n' => 45,
        'm' => 46,
        _ => 255,
    }
}

/// Apply a transform result (`action == 1`) to the tracked display:
/// pop `backspace` chars, then push `count` chars.
fn apply_result(display: &mut String, r: &EngineResult) {
    for _ in 0..(r.backspace as usize).min(display.len()) {
        display.pop();
    }
    for i in 0..r.count as usize {
        if let Some(c) = char::from_u32(r.as_slice()[i]) {
            display.push(c);
        }
    }
}

/// Press one printable character: a transform result updates the display,
/// otherwise the key passes through and the character appears literally.
fn press_char(engine: &mut Engine, display: &mut String, ch: char) {
    let r = engine.on_key_ext(char_to_key(ch), ch.is_ascii_uppercase(), false, false);
    if r.action == 1 {
        apply_result(display, &r);
    } else {
        display.push(ch);
    }
}

/// Type a sequence of keystrokes and return the display after EACH keystroke.
fn type_and_observe(keystrokes: &str) -> Vec<String> {
    let mut engine = Engine::new();
    engine.set_method(0); // Telex
    let mut display = String::new();
    let mut observed = Vec::with_capacity(keystrokes.len());
    for ch in keystrokes.chars() {
        press_char(&mut engine, &mut display, ch);
        observed.push(display.clone());
    }
    observed
}

/// Assert the display after the LAST keystroke of `keystrokes`, before any SPACE.
fn assert_display(keystrokes: &str, expected: &str) {
    let observed = type_and_observe(keystrokes);
    assert_eq!(
        observed.last().map(String::as_str),
        Some(expected),
        "typing '{keystrokes}': expected display '{expected}' after the last keystroke \
         (before SPACE); per-keystroke observed: {observed:?}"
    );
}

// =============================================================================
// Live correction contract (expected RED until live correction lands)
// =============================================================================

/// "dissp" must display "disp" already before SPACE.
#[test]
fn live_dissp_corrects_to_disp() {
    assert_display("dissp", "disp");
}

/// "inffer" must display "infer" already before SPACE.
#[test]
fn live_inffer_corrects_to_infer() {
    assert_display("inffer", "infer");
}

/// "dissplay" must display "display" already before SPACE.
#[test]
fn live_dissplay_corrects_to_display() {
    assert_display("dissplay", "display");
}

/// "offfer" must display "offer" already before SPACE.
#[test]
fn live_offfer_corrects_to_offer() {
    assert_display("offfer", "offer");
}

/// "corrrect" must display "correct" already before SPACE.
#[test]
fn live_corrrect_corrects_to_correct() {
    assert_display("corrrect", "correct");
}

/// "disspk": after the live correction fires at 'p' (dissp → disp), continuing
/// with a non-tone letter ('k') must keep the corrected word literal —
/// no bogus re-collapse, no tone artifacts.
#[test]
fn live_disspk_stays_literal_continuation() {
    assert_display("disspk", "dispk");
}

// =============================================================================
// Negatives (must keep passing — no bogus collapse of legitimate words)
// =============================================================================

/// Real double-f word "offer" must stay "offer".
#[test]
fn negative_offer_untouched() {
    assert_display("offer", "offer");
}

/// Real double-f word "differ" must stay "differ".
#[test]
fn negative_differ_untouched() {
    assert_display("differ", "differ");
}

// =============================================================================
// Revert coherence + SPACE boundary pin (expected PASS today)
// =============================================================================

/// After typing "dissp", BACKSPACE×1 then ESC must leave a coherent display —
/// the raw keystrokes minus the deleted character — never garbage.
#[test]
fn live_then_backspace_then_esc_coherent() {
    let mut engine = Engine::new();
    engine.set_method(0); // Telex
    let mut display = String::new();
    let mut observed = Vec::new();

    for ch in "dissp".chars() {
        press_char(&mut engine, &mut display, ch);
        observed.push(display.clone());
    }

    // BACKSPACE is `keys::DELETE` (macOS keycode 51). Mid-word the engine pops
    // its buffer and returns no transform, so the OS-side deletion pops one char.
    let r = engine.on_key_ext(keys::DELETE, false, false, false);
    if r.action == 1 {
        apply_result(&mut display, &r);
    } else {
        display.pop();
    }
    observed.push(display.clone());

    // ESC: restore-to-raw when enabled, otherwise pass-through (display unchanged).
    let r = engine.on_key_ext(keys::ESC, false, false, false);
    if r.action == 1 {
        apply_result(&mut display, &r);
    }
    observed.push(display.clone());

    assert_eq!(
        display, "diss",
        "'dissp' + BACKSPACE + ESC must revert coherently to 'diss'; \
         per-keystroke observed: {observed:?}"
    );
}

/// SPACE-boundary pin: correction at the word boundary still yields "disp ",
/// so live correction must not regress the boundary path.
#[test]
fn space_boundary_dissp_corrects_to_disp() {
    let mut engine = Engine::new();
    engine.set_method(0); // Telex
    let mut display = String::new();
    for ch in "dissp".chars() {
        press_char(&mut engine, &mut display, ch);
    }

    let r = engine.on_key_ext(keys::SPACE, false, false, false);
    if r.action == 1 {
        apply_result(&mut display, &r);
    } else {
        display.push(' ');
    }

    assert_eq!(
        display, "disp ",
        "'dissp' + SPACE must still yield 'disp ' (boundary regression)"
    );
}
