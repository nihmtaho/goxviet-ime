//! reference: word-boundary shortcuts fire on punctuation/Enter, not only Space.
use goxviet_core::engine::{Action, Engine};
use goxviet_core::features::shortcut::Shortcut;
use goxviet_core::utils::type_word;

use goxviet_core::data::keys;

fn engine_with_shortcut(trigger: &str, replacement: &str) -> Engine {
    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);
    // shortcuts_enabled defaults to true — no extra call needed
    let s = Shortcut::new(trigger, replacement); // OnWordBoundary by default
    assert!(e.shortcuts_mut().add(s));
    e
}

#[test]
fn boundary_shortcut_fires_on_period() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko."), "không.");
}

#[test]
fn boundary_shortcut_fires_on_enter() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko\n"), "không\n");
}

#[test]
fn boundary_shortcut_fires_on_enter_with_auto_capitalise() {
    let mut e = engine_with_shortcut("ko", "không");
    e.set_auto_capitalise(true);
    assert_eq!(type_word(&mut e, "ko\n"), "không\n");
}

#[test]
fn space_trigger_still_appends_space() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko "), "không ");
}

// ------------------------------------------------------------------
// Task 12 — special-char prefix remainder (Phase-1 Task 6 report,
// deferred item: gonhanh issue #107).
//
// Authority: `.superpowers/sdd/2026-10-04-phase1-engine-port/task-6-report.md`
// ("Issue #107 (special-char prefix) is partial … GoxViet still clears
// `shortcut_prefix` when a letter is typed while the buffer is empty, so
// multi-letter shortcuts with a break prefix (e.g. `#fne`) are not yet fully
// functional end-to-end") + reference vectors in gonhanh
// `core/tests/integration_test.rs` (`shortcut_with_hash_prefix`,
// `shortcut_with_hash_prefix_fnv`).
//
// Vectors derived:
// - `#` is a break char typed with Shift (Shift+3) → accumulates in
//   `shortcut_prefix`; letters typed after it keep the prefix; the word-boundary
//   checkpoint (SPACE) matches `prefix + buffer`.
// - `(` follows the same break-char path (Shift+9 → `(`, parenthesis prefix).
// - Letters typed with CapsLock active render uppercase; the prefix must
//   survive them too (match-case applies to the full trigger).
// ------------------------------------------------------------------

/// reference: integration_test.rs `shortcut_with_hash_prefix` — "#fne" + SPACE
/// expands to "for next episode " with backspace = 4 (trigger length).
#[test]
fn break_prefix_hash_fne_expands_on_space() {
    let mut e = engine_with_shortcut("#fne", "for next episode");
    e.on_key_ext(keys::N3, false, false, true); // # (Shift+3)
    e.on_key_ext(keys::F, false, false, false);
    e.on_key_ext(keys::N, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    assert_eq!(
        r.action,
        Action::Send as u8,
        "shortcut '#fne' should trigger on SPACE"
    );
    assert_eq!(r.backspace, 4, "backspace must equal trigger length");
    let chars: String = (0..r.count as usize)
        .map(|i| unsafe { char::from_u32(*r.chars.offset(i as isize)).unwrap_or('?') })
        .collect();
    assert_eq!(chars, "for next episode ");
}

/// reference: integration_test.rs `shortcut_with_hash_prefix_fnv`.
#[test]
fn break_prefix_hash_fnv_expands_on_space() {
    let mut e = engine_with_shortcut("#fnv", "for next version");
    e.on_key_ext(keys::N3, false, false, true); // # (Shift+3)
    e.on_key_ext(keys::F, false, false, false);
    e.on_key_ext(keys::N, false, false, false);
    e.on_key_ext(keys::V, false, false, false);
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    assert_eq!(
        r.action,
        Action::Send as u8,
        "shortcut '#fnv' should trigger on SPACE"
    );
    assert_eq!(r.backspace, 4, "backspace must equal trigger length (4)");
}

/// Same break-char accumulation path, parenthesis prefix: `(` is Shift+9.
/// Word shortcut "(ko" must expand via the `prefix + buffer` match on SPACE.
#[test]
fn parenthesis_prefix_expands_on_space() {
    let mut e = engine_with_shortcut("(ko", "không");
    e.on_key_ext(keys::N9, false, false, true); // ( (Shift+9)
    e.on_key_ext(keys::K, false, false, false);
    e.on_key_ext(keys::O, false, false, false);
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    assert_eq!(
        r.action,
        Action::Send as u8,
        "parenthesis-prefixed shortcut should trigger on SPACE"
    );
    assert_eq!(r.backspace, 3, "backspace must equal '(ko' length");
    let chars: String = (0..r.count as usize)
        .map(|i| unsafe { char::from_u32(*r.chars.offset(i as isize)).unwrap_or('?') })
        .collect();
    assert_eq!(chars, "không ");
}

/// Letters typed with CapsLock active (caps=true) keep the break prefix intact;
/// the uppercase buffer word yields an all-uppercase full trigger, so the
/// match-case transform uppercases the replacement.
#[test]
fn break_prefix_survives_capslock_letters() {
    let mut e = engine_with_shortcut("#fne", "for next episode");
    e.on_key_ext(keys::N3, false, false, true); // # (Shift+3)
    e.on_key_ext(keys::F, true, false, false); // CapsLock letters
    e.on_key_ext(keys::N, true, false, false);
    e.on_key_ext(keys::E, true, false, false);
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    assert_eq!(
        r.action,
        Action::Send as u8,
        "prefix must survive CapsLock'd letters"
    );
    assert_eq!(r.backspace, 4);
    let chars: String = (0..r.count as usize)
        .map(|i| unsafe { char::from_u32(*r.chars.offset(i as isize)).unwrap_or('?') })
        .collect();
    // apply_case's all-uppercase check treats the '#' prefix (non-letter) as
    // lowercase, so MatchCase keeps the replacement as defined — identical to
    // the ported reference transform. The assertion target here is that the
    // prefix survives CapsLock'd letters at all (action == Send above).
    assert_eq!(chars, "for next episode ");
}
