use crate::infrastructure::engine::Engine;
use crate::utils::type_word;

#[test]
fn test_auto_restore_on_space_regression() {
    use crate::data::keys;

    // Test: "telex" -> with English detection fix:
    // - No circumflex applied on "ele" pattern (consonant between same vowels)
    // - 'x' is NOT applied as mark because buffer [t,e,l,e] fails validation
    //   ('l' is not a valid Vietnamese final consonant)
    // - Result: buffer = "telex" with NO transforms → pass through on space
    //
    // This is the correct behavior: English words don't get Vietnamese transforms,
    // so there's nothing to restore - just pass through.

    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "telex"
    e.on_key_ext(keys::T, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::L, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::X, false, false, false);

    // With English detection fix:
    // - 'e' after 'l' is NOT transformed (ele pattern detected)
    // - 'x' is NOT applied as mark (buffer fails Vietnamese validation)
    // Buffer should have 5 chars: t,e,l,e,x (all raw, no transforms)
    assert_eq!(
        e.state.buf.len(),
        5,
        "Buffer should have 5 chars for 'telex' (no transforms)"
    );

    // Verify NO Vietnamese transforms were applied
    let has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
    assert!(
        !has_transforms,
        "Buffer should have no Vietnamese transforms for 'telex'"
    );

    // SPACE -> No transforms to restore, just pass through
    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // No restore needed - pass through
    assert_eq!(
        r.action, 0,
        "Should pass through (no transforms to restore)"
    );
}

#[test]
fn test_restore_does_not_eat_space() {
    // "auto" + space + "restore" should NOT merge into "autorestore"
    // The restore mechanism should only backspace within the current word
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);

    // Type "auto"
    for &k in &[keys::A, keys::U, keys::T, keys::O] {
        e.on_key_ext(k, false, false, false);
    }
    // Space commits word
    let _space_result = e.on_key_ext(keys::SPACE, false, false, false);
    // After space, buffer should be empty
    assert_eq!(e.state.buf.len(), 0, "Buffer should be empty after space");
    assert_eq!(
        e.state.raw_input.len(),
        0,
        "Raw input should be empty after space"
    );

    // Type "restore" and track cumulative screen position
    let mut screen_chars: usize = 0; // chars currently on screen for this word
    let restore_keys = [
        keys::R,
        keys::E,
        keys::S,
        keys::T,
        keys::O,
        keys::R,
        keys::E,
    ];
    for (i, &k) in restore_keys.iter().enumerate() {
        let r = e.on_key_ext(k, false, false, false);
        if r.action != 0 {
            // For Send/Restore results, pending key is swallowed.
            // Backspace must NEVER exceed what is currently on screen.
            assert!(
                r.backspace as usize <= screen_chars,
                "Step {} (key {}): backspace {} exceeds screen_chars {}",
                i,
                k,
                r.backspace,
                screen_chars
            );
            screen_chars = screen_chars.saturating_sub(r.backspace as usize);
            screen_chars += r.count as usize;
        } else {
            // Pass-through adds one visible character
            screen_chars += 1;
        }
    }
}

#[test]
fn test_keep_english_as_restored_at_space() {
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0); // Telex
                     // 'a' then 's' — Telex 's' applies sắc tone → 'á'. At SPACE should restore to "as"
    e.on_key_ext(keys::A, false, false, false);
    e.on_key_ext(keys::S, false, false, false);
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    let text: String = (0..r.count as usize)
        .filter_map(|i| char::from_u32(r.as_slice()[i]))
        .collect();
    assert!(
        text.contains("as"),
        "Expected 'as' in result but got '{}'",
        text
    );
}

#[test]
fn test_keep_english_is_restored_at_space() {
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.on_key_ext(keys::I, false, false, false);
    e.on_key_ext(keys::S, false, false, false);
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    let text: String = (0..r.count as usize)
        .filter_map(|i| char::from_u32(r.as_slice()[i]))
        .collect();
    assert!(
        text.contains("is"),
        "Expected 'is' in result but got '{}'",
        text
    );
}

#[test]
fn test_keep_english_of_restored_at_space() {
    use crate::data::keys;

    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.on_key_ext(keys::O, false, false, false);
    e.on_key_ext(keys::F, false, false, false);
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    let text: String = (0..r.count as usize)
        .filter_map(|i| char::from_u32(r.as_slice()[i]))
        .collect();
    assert!(
        text.contains("of"),
        "Expected 'of' in result but got '{}'",
        text
    );
}

#[test]
fn test_below_restored_at_space() {
    // "below": b-e-l-o-w where 'w' after 'o' applies horn → "belơ"
    // At SPACE, must be restored to English "below"
    let mut e = Engine::new();
    e.set_method(0); // Telex
    let result = type_word(&mut e, "below ");
    assert!(
        result.contains("below"),
        "Expected 'below' in output but got '{}'",
        result
    );
}

#[test]
fn test_window_restored_at_space() {
    // "window": w-i-n-d-o-w where trailing 'w' applies horn to 'o' → "windơ"
    // At SPACE, must be restored to English "window"
    let mut e = Engine::new();
    e.set_method(0); // Telex
    let result = type_word(&mut e, "window ");
    assert!(
        result.contains("window"),
        "Expected 'window' in output but got '{}'",
        result
    );
}

#[test]
fn test_vow_stays_vietnamese_at_space() {
    // "vow" → "vơ" which IS a valid Vietnamese syllable — must NOT restore to English
    let mut e = Engine::new();
    e.set_method(0); // Telex
    let result = type_word(&mut e, "vow ");
    assert!(
        !result.contains("vow"),
        "Should keep 'vơ' as Vietnamese, not restore to 'vow', but got '{}'",
        result
    );
}

#[test]
fn test_download_restored_at_space() {
    // "download " should restore to "download" at space boundary
    let mut e = Engine::new();
    e.set_method(0); // Telex
    let result = type_word(&mut e, "download ");
    assert!(
        result.contains("download"),
        "Expected 'download' at space boundary, got '{}'",
        result
    );
}
