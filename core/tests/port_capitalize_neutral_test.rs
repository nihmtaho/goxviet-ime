//! reference Phase-1 port — Task 15b: neutral keys preserve pending auto-capitalize.
//!
//! reference authority:
//! - — `should_reset_pending_capitalize`
//!   classifies quotes/parens/brackets/arrows/TAB/ESC as NEUTRAL (preserve `pending_capitalize`);
//!   comma/semicolon/etc still reset.
//! - — `auto_capitalize_used` re-pends `pending_capitalize`
//!   on DELETE so the user can re-type a capital after deleting the auto-capitalized letter.
//! - reference test vectors from `auto_capitalize_test.rs`:248-251 `quote_after_dot`,
//!   254-256 `parenthesis_after_dot`, 345-369 `arrow_keys_preserve_pending`,
//!   372-388 `tab_preserves_pending`, 426-446 `delete_past_buffer_keeps_pending`.
//!
//! GV mirror: GV's `at_sentence_boundary` plays the role of reference's `pending_capitalize`.
//! After `.` + SPACE, GV sets `at_sentence_boundary = true`. Line 678 currently clears it
//! on ANY non-letter, non-space key — reference's neutral keys (quote/parens/brackets/arrows/TAB)
//! would CLEAR the flag here under GV's existing code, so the next letter is no longer
//! auto-capitalised.
//!
//! GV already has the `auto_capitalise_used` re-arm on DELETE (mod.rs:950-953 sets
//! `at_sentence_boundary = true` when the buffer is empty and `auto_capitalise_used` was
//! set), which is structurally equivalent to the reference (:1094-1099). The Task 15b addition is the
//! DELETE-re-arm extension when the buffer had the letter and gets popped to empty (:1094-1099
//! is unconditional; GV's empty-buffer gate at mod.rs:980 also covers this for fully-deleted
//! words, but a mid-buffer delete that ends with the last capitalised letter being popped needs
//! to re-pend too — see `delete_clearing_capitalised_letter_restores_pending`).

use goxviet_core::data::keys;
use goxviet_core::engine::{Action, Engine};
use goxviet_core::utils::type_word;
use serial_test::serial;

fn telex_cap() -> Engine {
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);
    e.set_auto_capitalise(true);
    e
}

// quote_after_dot — quote doesn't reset, next letter capitalizes.
// Sequence: 'ok', '.', ' ', '"', 'b', 'a', 'n', '"' → 'ok. "Ban"'.
// On GV this needs type_word to track the screen via the engine's Send actions.

#[test]
#[serial]
fn quote_after_dot_preserves_pending_capitalize() {
    // — ok. "ban" → ok. "Ban".
    // reference authority: should_reset_pending_capitalize keys::QUOTE returns false (line 188-198),
    // preserving pending_capitalize. Then 'b' arrives at the active boundary and capitalises.
    //
    // GV mirror uses on_key_ext so we can pass `shift` for the QUOTE (Shift+QUOTE → '"').
    // type_word_ext treats '"' as a special raw-mode char, so we drive the engine directly.
    let mut e = telex_cap();
    let mut screen = String::new();
    let mut push = |s: &mut String, r: &goxviet_core::engine::Result| {
        for _ in 0..r.backspace {
            s.pop();
        }
        for i in 0..r.count as usize {
            unsafe {
                if let Some(ch) = char::from_u32(*r.chars.offset(i as isize)) {
                    s.push(ch);
                }
            }
        }
    };
    let toks: &[(u16, bool, bool, char)] = &[
        (keys::O, false, false, 'o'),
        (keys::K, false, false, 'k'),
        (keys::DOT, false, false, '.'),
        (keys::SPACE, false, false, ' '),
        (keys::QUOTE, false, true, '"'), // Shift+QUOTE = '"'
        (keys::B, false, false, 'b'),    // input lowercase, GV may uppercase if pending
        (keys::A, false, false, 'a'),
        (keys::N, false, false, 'n'),
        (keys::QUOTE, false, true, '"'),
    ];
    for &(key, caps, shift, expected_char) in toks {
        let r = e.on_key_ext(key, caps, false, shift);
        if r.action == Action::Send as u8 {
            push(&mut screen, &r);
        } else if !r.key_consumed() && key != keys::LBRACKET && key != keys::RBRACKET {
            screen.push(expected_char);
        }
    }
    assert_eq!(screen, "ok. \"Ban\"", " quote_after_dot — got {:?}", screen);
}

#[test]
#[serial]
fn parenthesis_after_dot_preserves_pending_capitalize() {
    // — ok. (di) → ok. (Di).
    // Parens (Shift+9, Shift+0) are also in should_reset_pending_capitalize's neutral list.
    let mut e = telex_cap();
    let mut screen = String::new();
    let toks: &[(u16, bool, bool, char)] = &[
        (keys::O, false, false, 'o'),
        (keys::K, false, false, 'k'),
        (keys::DOT, false, false, '.'),
        (keys::SPACE, false, false, ' '),
        (keys::N9, false, true, '('), // Shift+9 = '('
        (keys::D, false, false, 'd'), // input lowercase, GV may uppercase if pending
        (keys::I, false, false, 'i'),
        (keys::N0, false, true, ')'), // Shift+0 = ')'
    ];
    for &(key, caps, shift, expected_char) in toks {
        let r = e.on_key_ext(key, caps, false, shift);
        if r.action == Action::Send as u8 {
            for _ in 0..r.backspace {
                screen.pop();
            }
            for i in 0..r.count as usize {
                unsafe {
                    if let Some(ch) = char::from_u32(*r.chars.offset(i as isize)) {
                        screen.push(ch);
                    }
                }
            }
        } else if !r.key_consumed() {
            screen.push(expected_char);
        }
    }
    assert_eq!(
        screen, "ok. (Di)",
        " parenthesis_after_dot — got {:?}",
        screen
    );
}

#[test]
#[serial]
fn bracket_after_dot_preserves_pending_capitalize() {
    // — LBRACKET and RBRACKET are neutral, too.
    // Drive 'ok. [d]' → 'ok. [D]' to exercise the bracket pair.
    let mut e = telex_cap();
    // GV's bracket_shortcut is OFF by default; quotes/brackets in engine-without-shortcut
    // mode should preserve the boundary the same way reference's neutral list does.
    let mut screen = String::new();
    let toks: &[(u16, bool, bool, char)] = &[
        (keys::O, false, false, 'o'),
        (keys::K, false, false, 'k'),
        (keys::DOT, false, false, '.'),
        (keys::SPACE, false, false, ' '),
        (keys::LBRACKET, false, false, '['),
        (keys::D, false, false, 'd'), // input lowercase, GV may uppercase if pending
        (keys::RBRACKET, false, false, ']'),
    ];
    for &(key, caps, _sh, real_q) in toks {
        let r = e.on_key_ext(key, caps, false, false);
        if r.action == Action::Send as u8 {
            for _ in 0..r.backspace {
                screen.pop();
            }
            for i in 0..r.count as usize {
                unsafe {
                    if let Some(ch) = char::from_u32(*r.chars.offset(i as isize)) {
                        screen.push(ch);
                    }
                }
            }
        } else if !r.key_consumed() {
            screen.push(real_q);
        }
    }
    assert_eq!(
        screen, "ok. [D]",
        "LBRACKET/RBRACKET after `. ` should preserve pending_capitalize — got {:?}",
        screen
    );
}

#[test]
#[serial]
fn arrows_after_dot_preserve_pending_capitalize() {
    // arrow_keys_preserve_pending — LEFT/RIGHT/UP/DOWN
    // after `ok. ` should not reset pending_capitalize.
    let mut e = telex_cap();
    // Type 'ok. '
    for &k in &[keys::O, keys::K, keys::DOT, keys::SPACE] {
        e.on_key(k, false, false);
    }
    // Press arrows — should not affect at_sentence_boundary.
    for &k in &[keys::LEFT, keys::RIGHT, keys::UP, keys::DOWN] {
        let r = e.on_key(k, false, false);
        assert_eq!(
            r.action,
            Action::None as u8,
            "Arrow key {:?} should be neutral, got action={}",
            k,
            r.action
        );
    }
    // Type 'v' — should capitalise to 'V' since boundary still active.
    let r = e.on_key(keys::V, false, false);
    assert_eq!(
        r.action,
        Action::Send as u8,
        "'v' after arrow keys should capitalise (pending preserved)"
    );
    let first_char = unsafe { char::from_u32(*r.chars) };
    assert_eq!(
        first_char,
        Some('V'),
        "Arrow keys should preserve pending_capitalize; 'v' → 'V'"
    );
}

#[test]
#[serial]
fn tab_after_dot_preserves_pending_capitalize() {
    // tab_preserves_pending — TAB after `. ` should
    // not reset pending.
    let mut e = telex_cap();
    for &k in &[keys::O, keys::K, keys::DOT, keys::SPACE] {
        e.on_key(k, false, false);
    }
    let r_tab = e.on_key(keys::TAB, false, false);
    assert_eq!(
        r_tab.action,
        Action::None as u8,
        "TAB after `. ` should be neutral"
    );
    let r_v = e.on_key(keys::V, false, false);
    assert_eq!(
        r_v.action,
        Action::Send as u8,
        "'v' after TAB should capitalise"
    );
    let first_char = unsafe { char::from_u32(*r_v.chars) };
    assert_eq!(
        first_char,
        Some('V'),
        "TAB should preserve pending_capitalize; 'v' → 'V'"
    );
}

// ── — `auto_capitalize_used` re-pending on DELETE ──────────────

#[test]
#[serial]
fn delete_clearing_capitalised_letter_restores_pending() {
    // when user deletes the auto-capitalised letter,
    // re-pend `pending_capitalize` so the next typed letter is again capitalised.
    //
    // reference flow: 'ok' + '.' + ' ' + 'b' (auto-cap → 'B') + DELETE + 'c' → 'ok. C'.
    //
    // GV mirror uses `auto_capitalise_used`; on DELETE the existing code at mod.rs:950-953
    // sets at_sentence_boundary=true when the buffer empties (and auto_capitalise_used was
    // set), re-arming the boundary for the next letter.
    let mut e = telex_cap();
    let toks: &[(u16, bool, bool, char)] = &[
        (keys::O, false, false, 'o'),
        (keys::K, false, false, 'k'),
        (keys::DOT, false, false, '.'),
        (keys::SPACE, false, false, ' '),
        (keys::B, false, false, 'b'), // input lowercase, GV may uppercase
        (keys::DELETE, false, false, '\0'),
        (keys::C, false, false, 'c'), // input lowercase, GV may uppercase if re-armed
    ];
    let mut screen = String::new();
    for &(key, caps, _shift, expected_char) in toks {
        let r = e.on_key(key, caps, false);
        if key == keys::DELETE {
            // DELETE: pop screen, no Send output expected
            if r.action == Action::Send as u8 {
                for _ in 0..r.backspace {
                    screen.pop();
                }
                for i in 0..r.count as usize {
                    unsafe {
                        if let Some(ch) = char::from_u32(*r.chars.offset(i as isize)) {
                            screen.push(ch);
                        }
                    }
                }
            } else {
                screen.pop();
            }
        } else if r.action == Action::Send as u8 {
            for _ in 0..r.backspace {
                screen.pop();
            }
            for i in 0..r.count as usize {
                unsafe {
                    if let Some(ch) = char::from_u32(*r.chars.offset(i as isize)) {
                        screen.push(ch);
                    }
                }
            }
        } else {
            screen.push(expected_char);
        }
    }
    assert_eq!(
        screen, "ok. C",
        " deleting the auto-capitalised letter should re-arm pending; got {:?}",
        screen
    );
}

// ── Regression: comma/semicolon still reset pending ──────────────────────────

#[test]
#[serial]
fn comma_after_dot_still_resets_pending_capitalize() {
    // should_reset_pending_capitalize — comma/semicolon are NOT
    // neutral, so they DO reset pending_capitalize. After `ok. ,` typing 'v' must remain
    // lowercase (regression: the neutral-key fix must not silence legitimate resets).
    let mut e = telex_cap();
    for &k in &[keys::O, keys::K, keys::DOT, keys::SPACE] {
        e.on_key(k, false, false);
    }
    let _ = e.on_key(keys::COMMA, false, false); // comma = non-neutral reset
    let r_v = e.on_key(keys::V, false, false);
    // 'v' should NOT be capitalised because comma reset the pending flag.
    // The action is None and the buffer holds 'v' (lowercase).
    assert_eq!(
        e.get_buffer(),
        "v",
        "comma after `. ` should reset pending_capitalize; 'v' stays lowercase"
    );
}
