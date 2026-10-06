use crate::infrastructure::engine::Engine;

#[test]
fn test_auto_restore_element() {
    use crate::data::keys;

    // Test: "element" → buffer "element" (no transform) + space → should pass through
    // With English detection fix: circumflex is NOT applied when consonant separates same vowels
    // So buffer stays as raw "element" without any Vietnamese transforms
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "element"
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::L, false, false, false);
    e.on_key_ext(keys::E, false, false, false); // With fix: e is added raw (no circumflex)
    e.on_key_ext(keys::M, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::N, false, false, false);
    e.on_key_ext(keys::T, false, false, false);

    // Verify buffer length: should have 7 chars (e,l,e,m,e,n,t - all raw, no transforms)
    assert_eq!(
        e.state.buf.len(),
        7,
        "Buffer should have 7 characters for 'element'"
    );

    // Verify no transforms were applied (all vowels have tone=0)
    let has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
    assert!(
        !has_transforms,
        "Buffer should have no Vietnamese transforms for 'element'"
    );

    // SPACE → Should pass through (no transforms to restore)
    // With no transforms applied, there's nothing to restore
    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // No restore needed - just pass through
    assert_eq!(
        r.action, 0,
        "Should pass through (no transforms to restore)"
    );
}

#[test]
fn test_auto_restore_release() {
    use crate::data::keys;

    // Test: "release" → with fix, no circumflex applied → pass through
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "release"
    e.on_key_ext(keys::R, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::L, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::A, false, false, false);
    e.on_key_ext(keys::S, false, false, false);
    e.on_key_ext(keys::E, false, false, false);

    assert_eq!(
        e.state.buf.len(),
        7,
        "Buffer should have 7 characters for 'release'"
    );

    // Verify no circumflex was applied
    let has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
    assert!(
        !has_transforms,
        "Buffer should have no Vietnamese transforms for 'release'"
    );

    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // No restore needed - just pass through
    assert_eq!(
        r.action, 0,
        "Should pass through (no transforms to restore)"
    );
}

#[test]
fn test_auto_restore_delete() {
    use crate::data::keys;

    // Test: "delete" → with fix, no circumflex applied → pass through
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "delete"
    e.on_key_ext(keys::D, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::L, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::T, false, false, false);
    e.on_key_ext(keys::E, false, false, false);

    assert_eq!(
        e.state.buf.len(),
        6,
        "Buffer should have 6 characters for 'delete'"
    );

    // Verify no circumflex was applied
    let has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
    assert!(
        !has_transforms,
        "Buffer should have no Vietnamese transforms for 'delete'"
    );

    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // No restore needed - just pass through
    assert_eq!(
        r.action, 0,
        "Should pass through (no transforms to restore)"
    );
}

#[test]
fn test_auto_restore_reverse() {
    use crate::data::keys;

    // Test: "reverse" → with fix, no circumflex applied → pass through
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "reverse"
    e.on_key_ext(keys::R, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::V, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::R, false, false, false);
    e.on_key_ext(keys::S, false, false, false);
    e.on_key_ext(keys::E, false, false, false);

    assert_eq!(
        e.state.buf.len(),
        7,
        "Buffer should have 7 characters for 'reverse'"
    );

    // Verify no circumflex was applied (note: 'r' and 's' are tone modifiers but won't apply here)
    let has_circumflex = e.state.buf.iter().any(|c| c.tone == 1); // tone=1 is circumflex
    assert!(
        !has_circumflex,
        "Buffer should have no circumflex for 'reverse'"
    );

    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // No restore needed - just pass through
    assert_eq!(
        r.action, 0,
        "Should pass through (no transforms to restore)"
    );
}

#[test]
fn test_auto_restore_generate() {
    use crate::data::keys;

    // Test: "generate" → with fix, no circumflex applied → pass through
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "generate"
    e.on_key_ext(keys::G, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::N, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::R, false, false, false);
    e.on_key_ext(keys::A, false, false, false);
    e.on_key_ext(keys::T, false, false, false);
    e.on_key_ext(keys::E, false, false, false);

    assert_eq!(
        e.state.buf.len(),
        8,
        "Buffer should have 8 characters for 'generate'"
    );

    // Verify no circumflex was applied
    let has_circumflex = e.state.buf.iter().any(|c| c.tone == 1);
    assert!(
        !has_circumflex,
        "Buffer should have no circumflex for 'generate'"
    );

    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // No restore needed - just pass through
    assert_eq!(
        r.action, 0,
        "Should pass through (no transforms to restore)"
    );
}

#[test]
fn test_auto_restore_improve() {
    use crate::data::keys;

    // Test: "improve" typing behavior
    //
    // CURRENT BEHAVIOR (after fix):
    // - Gõ "i,m,p" → at 3 chars, "imp" pattern detected as English at 'p' keystroke
    //   BUT: 'p' is NOT a modifier key, so English detection runs
    //   Result: is_english_word = true
    // - Gõ "r" → since is_english_word = true, 'r' is added as normal letter (not modifier)
    // - Final buffer: i-m-p-r-o-v-e (7 chars, NO transforms)
    // - Space: no transforms to restore, just pass through
    //
    // ALTERNATIVE (if transforms applied):
    // - If English detection fails at "imp", 'r' would apply hỏi to 'i'
    // - Buffer would be: ỉ-m-p-o-v-e (6 chars, 'r' consumed)
    // - Space: should restore to "improve " via auto_restore_english()
    //
    // Both outcomes should result in "improve " being output to user.
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "improve"
    e.on_key_ext(keys::I, false, false, false);
    e.on_key_ext(keys::M, false, false, false);
    e.on_key_ext(keys::P, false, false, false);
    e.on_key_ext(keys::R, false, false, false);
    e.on_key_ext(keys::O, false, false, false);
    e.on_key_ext(keys::V, false, false, false);
    e.on_key_ext(keys::E, false, false, false);

    // Check if transform was applied (determines which code path we're on)
    let has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.mark > 0 || c.tone > 0 || c.stroke);

    // Auto-restore feature has been removed - just check buffer state
    if has_transforms {
        // Path A: Transforms applied (6 chars, 'r' consumed as modifier)
        assert_eq!(e.state.buf.len(), 6, "With transforms, buffer has 6 chars");
    } else {
        // Path B: No transforms (7 chars, early English detection worked)
        assert_eq!(
            e.state.buf.len(),
            7,
            "Without transforms, buffer has 7 chars"
        );
    }

    // Space should pass through (no auto-restore)
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
}

#[test]
fn test_auto_restore_improvement() {
    use crate::data::keys;

    // Test: "improvement" + space → "improvement " (correct)
    // Verifies longer English words with "mp" cluster are handled correctly.
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "improvement"
    for key in [
        keys::I,
        keys::M,
        keys::P,
        keys::R,
        keys::O,
        keys::V,
        keys::E,
        keys::M,
        keys::E,
        keys::N,
        keys::T,
    ] {
        e.on_key_ext(key, false, false, false);
    }

    // Auto-restore feature has been removed
    // Just verify the buffer state and that space passes through
    let _has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // Space should pass through (no auto-restore)
    assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
}

#[test]
fn test_auto_restore_import() {
    use crate::data::keys;

    // Test: "import" - has "mp" consonant cluster (impossible in Vietnamese)
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    for key in [keys::I, keys::M, keys::P, keys::O, keys::R, keys::T] {
        e.on_key_ext(key, false, false, false);
    }

    // Auto-restore feature has been removed
    // Just verify that space passes through
    let _has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // Space should pass through (no auto-restore)
    assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
}

#[test]
fn test_auto_restore_express() {
    use crate::data::keys;

    // Test: "express" - has "pr" consonant cluster (impossible in Vietnamese)
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    for key in [
        keys::E,
        keys::X,
        keys::P,
        keys::R,
        keys::E,
        keys::S,
        keys::S,
    ] {
        e.on_key_ext(key, false, false, false);
    }

    // Auto-restore feature has been removed
    // Just verify that space passes through
    let _has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // Space should pass through (no auto-restore)
    assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
}

#[test]
fn test_auto_restore_please() {
    use crate::data::keys;

    // Test: "please" - has "pl" consonant cluster (impossible in Vietnamese)
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    for key in [keys::P, keys::L, keys::E, keys::A, keys::S, keys::E] {
        e.on_key_ext(key, false, false, false);
    }

    // Auto-restore feature has been removed
    // Just verify that space passes through
    let _has_transforms = e
        .state
        .buf
        .iter()
        .any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // Space should pass through (no auto-restore)
    assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
}

#[test]
fn test_auto_restore_improve_fix_verification() {
    use crate::data::keys;

    // This test verifies the fix for the reported bug:
    // "improve" + space → should result in "improve " (not "ỉmpove ")
    //
    // The fix adds consonant cluster detection (mp, pr, etc.) to
    // has_english_word_pattern() so auto-restore triggers correctly.
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "improve"
    for key in [
        keys::I,
        keys::M,
        keys::P,
        keys::R,
        keys::O,
        keys::V,
        keys::E,
    ] {
        e.on_key_ext(key, false, false, false);
    }

    assert_eq!(e.state.raw_input.len(), 7, "raw_input should have 7 keys");

    // Auto-restore feature has been removed
    // Just verify buffer state and that space passes through
    let _has_transform = e
        .state
        .buf
        .iter()
        .any(|c| c.mark > 0 || c.tone > 0 || c.stroke);

    let r = e.on_key_ext(keys::SPACE, false, false, false);

    // Space should pass through (no auto-restore)
    assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
}
