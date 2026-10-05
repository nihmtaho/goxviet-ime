//! reference stroke-after-restore, horn, toggle.

use goxviet_core::data::keys;
use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;

fn telex() -> Engine {
    let mut engine = Engine::new();
    engine.set_method(0);
    engine.set_enabled(true);
    engine.set_word_history_enabled(true);
    engine
}

#[test]
fn stroke_after_space_backspace() {
    assert_eq!(type_word(&mut telex(), "di <d"), "đi");
}

#[test]
fn repeated_modifier_after_restore_reverts() {
    assert_eq!(type_word(&mut telex(), "sow <w"), "sow");
}

#[test]
fn vietnamese_restore_followed_by_consonant_starts_new_composition() {
    let mut engine = telex();
    assert_eq!(type_word(&mut engine, "sow <n"), "sơn");
    assert_eq!(engine.get_buffer(), "n");
}

#[test]
fn horn_reappears_after_restore() {
    assert_eq!(type_word(&mut telex(), "duow <c"), "dươc");
}

#[test]
fn restored_deferred_u_horn_keeps_buffer_for_coda() {
    let mut engine = telex();
    engine.restore_word("muơ");
    engine.on_key(keys::SPACE, false, false);
    engine.on_key(keys::DELETE, false, false);

    assert_eq!(engine.get_buffer(), "muơ");
    engine.on_key(keys::C, false, false);
    assert_eq!(engine.get_buffer(), "mươc");
}

#[test]
fn horned_uo_word_is_preserved_in_history() {
    let mut engine = telex();
    assert_eq!(type_word(&mut engine, "duow "), "dươ ");

    type_word(&mut engine, "<");

    assert_eq!(engine.get_buffer(), "dươ");
}

#[test]
fn english_trailing_w_still_restores() {
    assert_eq!(type_word(&mut telex(), "below "), "below ");
}

#[test]
fn ascii_restore_starts_a_new_buffer_on_letter() {
    let mut engine = Engine::new();
    engine.set_method(1); // In VNI mode, 'a' is a letter rather than a modifier.
    engine.set_enabled(true);
    engine.set_word_history_enabled(true);
    type_word(&mut engine, "hello <");

    engine.on_key(keys::A, false, false);

    assert_eq!(engine.get_buffer(), "a");
}

#[test]
fn deleting_auto_capitalized_letter_rearms_capitalization() {
    let mut engine = telex();
    engine.set_auto_capitalise(true);

    assert_eq!(type_word(&mut engine, "a. b<b"), "a. B");
}
