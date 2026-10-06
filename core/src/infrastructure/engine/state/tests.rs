use crate::infrastructure::engine::Engine;
use crate::utils::type_word;

#[test]
fn test_backspace_trailing_consonant() {
    use crate::data::keys;

    // Test: DELETE after "hoáng" pops the trailing consonant and passes through.
    //
    // DELETE handling was deliberately simplified (commit 52fd06d: "Simplified
    // DELETE handling to fix Spotlight autocomplete bug"). The engine pops the
    // buffer char and returns `Result::none()` so the OS/app performs the actual
    // character deletion — it no longer emits its own backspace count. This also
    // matches the reference, whose simple-delete path returns
    // `Result::none()`.
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "hoan" → "hoán" (add tone after consonant to avoid rebuild)
    e.on_key_ext(keys::H, false, false, false);
    e.on_key_ext(keys::O, false, false, false);
    e.on_key_ext(keys::A, false, false, false);
    e.on_key_ext(keys::N, false, false, false);
    e.on_key_ext(keys::S, false, false, false); // Add tone → "hoán"

    // Add trailing consonant "g"
    let _result = e.on_key_ext(keys::G, false, false, false);
    // Buffer now: "hoáng" (5 chars)
    assert_eq!(e.state.buf.len(), 5, "Buffer should be 'hoáng' (5 chars)");

    // Delete 'g' - engine pops the trailing char and lets the OS delete it
    let delete_result = e.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(
        delete_result.action, 0,
        "DELETE should pass through (no IME replacement text)"
    );
    assert_eq!(
        delete_result.backspace, 0,
        "No IME backspaces — the OS handles the single-char deletion"
    );
    assert_eq!(
        e.state.buf.len(),
        4,
        "Buffer should pop 'g' → 'hoán' (4 chars)"
    );
}

#[test]
fn test_backspace_screen_char_accuracy() {
    use crate::data::keys;

    // Test: DELETE pops exactly one screen char from the internal buffer and
    // passes through, letting the OS perform the actual (single-grapheme) deletion.
    //
    // "hoá" has 3 screen graphemes; the engine's DELETE handler deliberately
    // returns `Result::none()` (no backspace count, no replacement text) — the OS
    // deletes the grapheme itself. See commit 52fd06d ("Simplified DELETE handling
    // to fix Spotlight autocomplete bug") and the reference
    // (engine/mod.rs:1101).
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "hoas" → "hoá" (buffer: h,o,a + sắc mark)
    e.on_key_ext(keys::H, false, false, false);
    e.on_key_ext(keys::O, false, false, false);
    e.on_key_ext(keys::A, false, false, false);
    e.on_key_ext(keys::S, false, false, false);
    assert_eq!(e.state.buf.len(), 3, "Buffer should be 'hoá' (3 chars)");

    // Delete - engine pops one char and passes through
    let delete_result = e.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(
        delete_result.action, 0,
        "DELETE should pass through (no IME replacement text)"
    );
    assert_eq!(
        delete_result.backspace, 0,
        "No IME backspaces — the OS deletes the single grapheme"
    );
    assert_eq!(delete_result.count, 0, "No replacement text from IME");
    assert_eq!(
        e.state.buf.len(),
        2,
        "Buffer should pop 'á' → 'ho' (2 chars)"
    );
}

#[test]
fn test_is_english_word_reset_on_empty_buffer() {
    use crate::data::keys;
    use crate::infrastructure::engine::buffer::Char;

    // BUG FIX VERIFICATION: is_english_word flag must be reset when buffer becomes empty
    // This test directly manipulates internal state to verify the fix

    let mut eng = Engine::new();
    eng.set_method(0); // Telex mode
    eng.set_enabled(true);

    // Simulate a buffer with characters (bypass normal input flow)
    eng.state.buf.push(Char::new('t' as u16, false));
    eng.state.buf.push(Char::new('e' as u16, false));
    eng.state.buf.push(Char::new('x' as u16, false));
    eng.state.buf.push(Char::new('t' as u16, false));

    // Simulate English word detection
    eng.state.is_english_word = true;

    // Verify initial state
    assert_eq!(eng.state.buf.len(), 4, "Buffer should have 4 characters");
    assert!(
        eng.state.is_english_word,
        "is_english_word should be true before deletion"
    );

    // Delete all 4 characters via backspace
    // This should trigger the flag reset when buffer becomes empty
    eng.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(
        eng.state.buf.len(),
        3,
        "Buffer should have 3 characters after 1st delete"
    );

    eng.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(
        eng.state.buf.len(),
        2,
        "Buffer should have 2 characters after 2nd delete"
    );

    eng.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(
        eng.state.buf.len(),
        1,
        "Buffer should have 1 character after 3rd delete"
    );

    eng.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(
        eng.state.buf.len(),
        0,
        "Buffer should be empty after 4th delete"
    );

    // BUGFIX VERIFICATION: After fix, is_english_word should be reset when buffer becomes empty
    // This is the core assertion that verifies the bug fix
    assert!(
        !eng.state.is_english_word,
        "BUG: is_english_word flag should be reset to false when buffer becomes empty. \
         This flag persisting causes Vietnamese transforms to be blocked on the next word."
    );
}

#[test]
fn test_backspace_consecutive() {
    use crate::data::keys;

    // Test: rapid consecutive DELETEs pop one buffer char each and pass through.
    // The engine no longer computes a "fast path" backspace count; it returns
    // `Result::none()` and the OS deletes each screen char (commit 52fd06d
    // "Simplified DELETE handling to fix Spotlight autocomplete bug", matching
    // the reference at engine/mod.rs:1101).
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "chao" then add trailing consonants
    e.on_key_ext(keys::C, false, false, false);
    e.on_key_ext(keys::H, false, false, false);
    e.on_key_ext(keys::A, false, false, false);
    e.on_key_ext(keys::O, false, false, false); // "chao"
    e.on_key_ext(keys::N, false, false, false); // "chaon"
    e.on_key_ext(keys::G, false, false, false); // "chaong"
    e.on_key_ext(keys::T, false, false, false); // "chaongt"
    assert_eq!(e.state.buf.len(), 7, "Buffer should be 'chaongt' (7 chars)");

    // Delete 't' - pass through, buffer pops to 6
    let r1 = e.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(r1.action, 0, "First delete should pass through");
    assert_eq!(r1.backspace, 0, "No IME backspaces");
    assert_eq!(e.state.buf.len(), 6, "Buffer should pop 't'");

    // Delete 'g' - pass through, buffer pops to 5
    let r2 = e.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(r2.action, 0, "Second delete should pass through");
    assert_eq!(r2.backspace, 0, "No IME backspaces");
    assert_eq!(e.state.buf.len(), 5, "Buffer should pop 'g'");

    // Delete 'n' - pass through, buffer pops to 4
    let r3 = e.on_key_ext(keys::DELETE, false, false, false);
    assert_eq!(r3.action, 0, "Third delete should pass through");
    assert_eq!(r3.backspace, 0, "No IME backspaces");
    assert_eq!(e.state.buf.len(), 4, "Buffer should pop 'n'");
}

#[test]
fn test_backspace_after_select_all_deletion() {
    use crate::data::keys;

    // Test: Fix bug where pressing backspace after select-all deletion
    // incorrectly restores content from word history
    // Scenario: Type "gõ " → Cmd+A → backspace → backspace again
    // Expected: Second backspace should do nothing (not restore "g")
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);

    // Type "gox " → produces "gõ " and commits to word history
    e.on_key_ext(keys::G, false, false, false); // g
    e.on_key_ext(keys::O, false, false, false); // go
    e.on_key_ext(keys::X, false, false, false); // gõ

    let space_result = e.on_key_ext(keys::SPACE, false, false, false); // gõ + space
    assert_eq!(space_result.action, 0, "Space should pass through");

    // At this point: buf is empty, word_history has "gõ", spaces_after_commit = 1
    assert!(
        e.state.buf.is_empty(),
        "Buffer should be cleared after space"
    );
    assert_eq!(
        e.state.spaces_after_commit, 1,
        "Should track one space after commit"
    );

    // Simulate: User does Cmd+A (selects "gõ ") and presses backspace
    // The native app deletes the selected text, but IME buffer is already empty
    // So when IME receives the backspace event, buf.is_empty() is true
    let _first_backspace = e.on_key_ext(keys::DELETE, false, false, false);

    // The first backspace should either:
    // - Delete a space and decrement spaces_after_commit, OR
    // - Pass through because buffer is empty
    // But it should NOT restore from word_history yet

    // Press backspace again (the problematic case)
    let second_backspace = e.on_key_ext(keys::DELETE, false, false, false);

    // BUGFIX VERIFICATION:
    // Before fix: second backspace would restore "gõ" from word_history,
    //             then return backspace=1, causing "g" to appear
    // After fix: second backspace should pass through (action=0)
    //            because word_history and spaces_after_commit are cleared
    assert_eq!(
        second_backspace.action, 0,
        "Second backspace should pass through, not restore from history"
    );
    assert_eq!(
        second_backspace.backspace, 0,
        "Should not send any backspace commands"
    );

    // Verify state is fully cleared
    assert!(e.state.buf.is_empty(), "Buffer should remain empty");
    assert!(e.state.raw_input.is_empty(), "Raw input should be cleared");
    assert_eq!(
        e.state.spaces_after_commit, 0,
        "Spaces counter should be reset"
    );
    assert_eq!(
        e.state.word_history.len(),
        0,
        "Word history should be cleared"
    );
}

#[test]
fn test_shift_backspace_deletes_word() {
    // Shift+Backspace should delete the entire word
    let mut e = Engine::new();

    // Type "việt" using Telex: v-i-e-e-j-t
    type_word(&mut e, "vieejt");

    // Now Shift+Backspace should clear the buffer
    let r = e.on_key_ext(crate::data::keys::DELETE, false, false, true); // shift=true
                                                                         // After shift+backspace, the word should be deleted
                                                                         // The engine returns backspace count = screen length of "việt" = 4
    assert!(
        r.backspace > 0,
        "Shift+Backspace should produce backspaces, got backspace={}",
        r.backspace
    );
    // Shift+Backspace should produce backspaces
    assert!(
        r.backspace > 0,
        "Shift+Backspace should produce backspaces, got backspace={}",
        r.backspace
    );
}
