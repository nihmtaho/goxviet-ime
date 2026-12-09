//! Runtime state: config and restore-word paths (Task 10).

mod common;

use common::engine_with_method;
use goxviet_core::data::keys;

/// Restoring a word must arm the buffer, so the next consonant starts a new
/// composition instead of appending to the restored text.
#[test]
fn restored_word_starts_a_new_composition_on_a_consonant() {
    let mut e = engine_with_method(0);
    e.restore_word("xin");
    let _ = e.on_key_ext(keys::B, false, false, false);
    assert_eq!(e.get_buffer(), "b");
}

/// A DELETE inside a restored word must keep the composed buffer aligned with
/// the equivalent typed path. The expectation is built by running that
/// non-restore path with the same keystrokes, not hand-written.
#[test]
fn backspace_inside_restored_word_keeps_display_and_raw_together() {
    // Non-restore path: type the same keys into a fresh engine.
    let mut typed = engine_with_method(0);
    for &key in &[keys::X, keys::I, keys::N, keys::DELETE, keys::S] {
        let _ = typed.on_key_ext(key, false, false, false);
    }
    let expected = typed.get_buffer();

    // Restore path: restore "xin", delete one char, then the same tone key.
    let mut restored = engine_with_method(0);
    restored.restore_word("xin");
    let _ = restored.on_key_ext(keys::DELETE, false, false, false);
    let _ = restored.on_key_ext(keys::S, false, false, false);

    assert_eq!(restored.get_buffer(), expected);
}
