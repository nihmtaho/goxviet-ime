use crate::infrastructure::engine::Engine;

#[test]
fn test_double_consonant_english_restore() {
    // After double-key revert (ss), subsequent letters should produce
    // the full English word with both consonants preserved.
    // e.g., "a-s-s-i-g-n" → "assign" (not "asign")
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "assign": a-s(sắc)-s(revert)-i-g-n
    for &k in &[keys::A, keys::S, keys::S, keys::I, keys::G, keys::N] {
        e.on_key_ext(k, false, false, false);
    }

    // After all keys, buf should have all 6 chars (synced with raw_input)
    let buf_word: String = e
        .state
        .buf
        .iter()
        .filter_map(|c| crate::utils::key_to_char(c.key, c.caps))
        .collect();

    assert_eq!(
        buf_word,
        "assign",
        "Expected 'assign' but got '{}' (buf.len={}, raw.len={})",
        buf_word,
        e.state.buf.len(),
        e.state.raw_input.len()
    );
}

#[test]
fn test_double_consonant_english_message() {
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);

    // Type "message": m-e-s-s-a-g-e
    for &k in &[
        keys::M,
        keys::E,
        keys::S,
        keys::S,
        keys::A,
        keys::G,
        keys::E,
    ] {
        e.on_key_ext(k, false, false, false);
    }

    let buf_word: String = e
        .state
        .buf
        .iter()
        .filter_map(|c| crate::utils::key_to_char(c.key, c.caps))
        .collect();

    assert_eq!(
        buf_word, "message",
        "Expected 'message' but got '{}'",
        buf_word
    );
}

#[test]
fn test_double_consonant_english_afford() {
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);

    // Type "afford": a-f-f-o-r-d
    for &k in &[keys::A, keys::F, keys::F, keys::O, keys::R, keys::D] {
        e.on_key_ext(k, false, false, false);
    }

    let buf_word: String = e
        .state
        .buf
        .iter()
        .filter_map(|c| crate::utils::key_to_char(c.key, c.caps))
        .collect();

    assert_eq!(
        buf_word, "afford",
        "Expected 'afford' but got '{}'",
        buf_word
    );
}

#[test]
fn test_auto_restore_cost() {
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Vietnamese-first (Sprint C): "cost" → 's' applies sắc to 'o' → "cốt" (valid Vietnamese)
    // "cốt" is a valid Vietnamese syllable, so it is KEPT as Vietnamese (not auto-restored).
    e.on_key_ext(keys::C, false, false, false);
    e.on_key_ext(keys::O, false, false, false);
    e.on_key_ext(keys::S, false, false, false);
    e.on_key_ext(keys::T, false, false, false);

    // The buffer should contain Vietnamese-transformed characters ("cốt")
    let has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
    assert!(
        has_transforms,
        "'cost' should keep Vietnamese transforms (cốt) with Vietnamese-first policy"
    );
}

#[test]
fn test_auto_restore_console() {
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    for key in [
        keys::C,
        keys::O,
        keys::N,
        keys::S,
        keys::O,
        keys::L,
        keys::E,
    ] {
        e.on_key_ext(key, false, false, false);
    }

    let has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
    assert!(
        !has_transforms,
        "'console' should have no Vietnamese transforms after auto-restore"
    );
}

#[test]
fn test_mark_not_restored_by_english_dict_vow() {
    use crate::data::keys;

    // Test: "v-o-w" should produce "vơ" (horn on o), NOT restore to "vow"
    // Even though "vow" is an English word, the horn modifier 'w' signals
    // explicit Vietnamese typing intent. The user wants vơ → vơi, với, etc.
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    e.on_key_ext(keys::V, false, false, false);
    e.on_key_ext(keys::O, false, false, false);
    let r = e.on_key_ext(keys::W, false, false, false);

    // 'w' should apply horn diacritical (stored in tone field), producing "vơ"
    let has_horn = e.state.buf.iter().any(|c| c.tone != 0);
    assert!(
        has_horn,
        "'vow' should keep Vietnamese horn (vơ), not restore to English 'vow'"
    );
    // Result should send the transformed text (action=Send)
    assert_eq!(r.action, 1, "Should send transformed text 'vơ'");

    // Continue typing 'i' → should produce "vơi"
    let _r2 = e.on_key_ext(keys::I, false, false, false);
    assert_eq!(e.state.buf.len(), 3, "Buffer should have 3 chars for 'vơi'");
    let has_horn = e.state.buf.iter().any(|c| c.tone != 0);
    assert!(has_horn, "'vơi' should retain horn after adding 'i'");
}

#[test]
fn test_mark_not_restored_by_english_dict_how() {
    use crate::data::keys;

    // Test: "h-o-w" should produce "hơ", NOT restore to "how"
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    e.on_key_ext(keys::H, false, false, false);
    e.on_key_ext(keys::O, false, false, false);
    e.on_key_ext(keys::W, false, false, false);

    let has_horn = e.state.buf.iter().any(|c| c.tone != 0);
    assert!(
        has_horn,
        "'how' should keep Vietnamese horn (hơ), not restore to English 'how'"
    );
}
