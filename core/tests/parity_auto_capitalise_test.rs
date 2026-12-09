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
    // here. `v.v.` is a documented improvement and is pinned by
    // `engine_test::auto_capitalise` (`v.v. tieps` → `v.v. tiếp`, so the word
    // after the abbreviation stays lowercase), so the parity row
    // `v.v. tieeps` → `v.v. Tiếp` is withdrawn; the engine keeps `v.v. tiếp`.
    // After deleting a capitalised word the boundary must re-arm.
    ("ok. ban<<<di", "ok. Di"),
];

#[test]
fn capitalisation_preserves_transforms_and_does_not_double() {
    telex_auto_capitalize(CASES);
}

// ── Delete-to-empty paths ────────────────────────────────────────────────────
// Shift+Backspace and the bracket shortcuts clear the buffer without calling
// `clear()`, so they must reset the auto-capitalise bookkeeping themselves:
// either re-arming the boundary (Shift+Backspace puts the cursor back at the
// start of the sentence) or dropping it (the bracket key starts a new word).

use goxviet_core::data::keys;
use goxviet_core::infrastructure::engine::{Action, Engine, Result};

struct Screen {
    engine: Engine,
    text: String,
}

impl Screen {
    fn new() -> Self {
        let mut engine = goxviet_core::utils::engine_with_method(0);
        engine.set_auto_capitalise(true);
        Screen {
            engine,
            text: String::new(),
        }
    }

    fn press(&mut self, key: u16) {
        let r = self.engine.on_key_ext(key, false, false, false);
        self.apply(&r);
        if r.action != Action::Send as u8 {
            if key == keys::SPACE {
                self.text.push(' ');
            } else if key == keys::DELETE {
                // Result::none() means the OS performs the deletion.
                self.text.pop();
            } else if let Some(ch) = goxviet_core::utils::key_to_char_ext(key, false, false) {
                // Bracket shortcuts emit their own ơ/ư through the result.
                if key != keys::LBRACKET && key != keys::RBRACKET {
                    self.text.push(ch);
                }
            }
        }
    }

    fn type_str(&mut self, s: &str) {
        for c in s.chars() {
            self.press(match c {
                'a' => keys::A,
                'b' => keys::B,
                'd' => keys::D,
                'k' => keys::K,
                'n' => keys::N,
                'o' => keys::O,
                'x' => keys::X,
                '.' => keys::DOT,
                ' ' => keys::SPACE,
                '[' => keys::LBRACKET,
                other => panic!("no key for {other:?}"),
            });
        }
    }

    fn apply(&mut self, r: &Result) {
        if r.action == Action::Send as u8 {
            for _ in 0..r.backspace {
                self.text.pop();
            }
            for i in 0..r.count as usize {
                unsafe {
                    if let Some(ch) = char::from_u32(*r.chars.add(i)) {
                        self.text.push(ch);
                    }
                }
            }
        }
    }
}

#[test]
fn shift_backspace_rearms_the_boundary() {
    let mut s = Screen::new();
    s.type_str("ok. d");
    assert_eq!(s.text, "ok. D", "the boundary capitalises the first word");

    let r = s.engine.handle_shift_backspace();
    for _ in 0..r.backspace {
        s.text.pop();
    }
    assert_eq!(s.text, "ok. ");

    // The deleted word was the sentence's first: the cursor is back at the
    // boundary, so the replacement letter is capitalised again.
    s.type_str("d");
    assert_eq!(s.text, "ok. D");
}

#[test]
fn bracket_shortcut_drops_the_finished_word_capitalisation() {
    let mut s = Screen::new();
    s.engine.set_bracket_shortcuts(true);
    s.type_str("ok. ban[d");
    assert_eq!(s.text, "ok. Banơd");

    // `ơd` is not the auto-capitalised word: deleting it with plain Backspace
    // must not re-arm the sentence boundary that `Ban` already consumed.
    s.press(keys::DELETE);
    s.press(keys::DELETE);
    assert_eq!(s.text, "ok. Ban");
    s.press(keys::X);
    assert_eq!(s.text, "ok. Banx");
}

#[test]
fn space_commit_is_unchanged() {
    // A plain space mid-sentence does not re-arm the boundary …
    let mut s = Screen::new();
    s.type_str("ok. ban d");
    assert_eq!(s.text, "ok. Ban d");

    // … but the space after a sentence-ending dot does.
    let mut s = Screen::new();
    s.type_str("ok. ban. d");
    assert_eq!(s.text, "ok. Ban. D");
}
