//! Regression: Shift+digit punctuation must break the word, like other punctuation.
//!
//! `(` is Shift+9. Before the fix the engine buffered the digit, so the next
//! word ("gox") no longer parsed as Vietnamese and stayed ASCII.

use goxviet_core::data::keys;
use goxviet_core::engine::{Action, Engine};
use goxviet_core::utils::{engine_with_method, key_to_char_ext};

type KeyStroke = (u16, bool, bool);
type Case = (u8, &'static [KeyStroke], &'static str, &'static str);

fn type_keys(e: &mut Engine, keys_in: &[KeyStroke]) -> String {
    let mut screen = String::new();
    for &(key, caps, shift) in keys_in {
        let r = e.on_key_ext(key, caps, false, shift);
        if r.action == Action::Send as u8 {
            for _ in 0..r.backspace {
                screen.pop();
            }
            for i in 0..r.count as usize {
                unsafe {
                    if let Some(ch) = char::from_u32(*r.chars.add(i)) {
                        screen.push(ch);
                    }
                }
            }
        } else if let Some(ch) = key_to_char_ext(key, caps, shift) {
            screen.push(ch);
        }
    }
    screen
}

#[test]
fn shifted_symbol_before_word() {
    const LPAREN: KeyStroke = (keys::N9, false, true);
    const BANG: KeyStroke = (keys::N1, false, true);
    const COMMA: KeyStroke = (keys::COMMA, false, false);
    const G: KeyStroke = (keys::G, false, false);
    const O: KeyStroke = (keys::O, false, false);
    const X: KeyStroke = (keys::X, false, false);

    let cases: &[Case] = &[
        (0, &[G, O, X], "gox", "gõ"),
        (0, &[LPAREN, G, O, X], "(gox", "(gõ"),
        (
            0,
            &[LPAREN, G, O, X, (keys::N0, false, true)],
            "(gox)",
            "(gõ)",
        ),
        (0, &[BANG, G, O, X], "!gox", "!gõ"),
        (0, &[COMMA, G, O, X], ",gox", ",gõ"),
        (
            0,
            &[
                LPAREN,
                (keys::T, false, false),
                (keys::I, false, false),
                (keys::E, false, false),
                (keys::E, false, false),
                (keys::N, false, false),
                (keys::G, false, false),
                (keys::S, false, false),
            ],
            "(tieengs",
            "(tiếng",
        ),
        (1, &[LPAREN, G, O, (keys::N4, false, false)], "(go4", "(gõ"),
    ];

    for &(method, input, from, expected) in cases {
        let mut e = engine_with_method(method);
        let result = type_keys(&mut e, input);
        assert_eq!(
            result,
            expected,
            "[{}] '{}' → '{}'",
            if method == 0 { "Telex" } else { "VNI" },
            from,
            result
        );
    }
}
