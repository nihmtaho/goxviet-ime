//! reference Phase-1 port — Task 15c: shortcuts fire again after clear-all and retype.
//!
//! reference authority: —
//!
//! ```text
//! //: Reset has_non_letter_prefix when user starts typing letter into empty buffer
//! // This allows shortcuts to work after: expand → delete all → retype
//! // e.g., "ko" → "không " → backspace×6 → "ko" → should expand again
//! if self.buf.is_empty() && keys::is_letter(key) && self.has_non_letter_prefix {
//!     self.has_non_letter_prefix = false;
//! }
//! ```
//!
//! reference test vectors (integration_test.rs:3605-3705):
//! - `:3605` `shortcut_works_after_delete_all_and_retype` — `ko` + SPACE → "không ", then
//!   DELETE × 6 → `ko`, then SPACE → should trigger "không " again.
//! - `:3648` `shortcut_works_after_partial_delete_and_retype` — same with DELETE × 3, SPACE,
//!   then `ko` + SPACE — should trigger.
//! - `:3682` `shortcut_works_multiple_delete_retype_cycles` — same cycle 3× in succession.
//!
//! GV mirror: GV's `has_non_letter_prefix` blocks `try_word_boundary_shortcut_with_char`
//! (mod.rs:2116). The bug is that after `BACKSPACE × ...` empties the buffer, GV's DELETE
//! path at mod.rs:985-991 sets `has_non_letter_prefix = true` because the previous word
//! was deleted; when the user retype `ko`, the prefix flag stays true and the second
//! SPACE doesn't match the `ko` shortcut.
//!
//! The fix is a single one-line guard at the start of the letter-handling path
//! (mod.rs:1047+): when buf is empty AND `has_non_letter_prefix` is true AND the new key
//! is a letter, reset the prefix flag. Per-keystroke cost: one boolean check + one branch.

use goxviet_core::engine::{Action, Engine};
use goxviet_core::features::Shortcut;
use serial_test::serial;

fn engine_with_ko_shortcut() -> Engine {
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);
    e.shortcuts_mut().add(Shortcut::new("ko", "không"));
    e
}

/// shortcut_works_after_delete_all_and_retype.
/// Type `ko` + SPACE → expands to `không `; DELETE × 6 (deletes "không "); type
/// `ko` again + SPACE → must expand to `không ` a second time.
#[test]
#[serial]
fn shortcut_fires_after_delete_all_and_retype() {
    let mut e = engine_with_ko_shortcut();
    // First expansion: "ko" + SPACE → "không "
    let r1 = e.on_key_ext(goxviet_core::data::keys::K, false, false, false);
    assert_eq!(r1.action, Action::None as u8);
    let r2 = e.on_key_ext(goxviet_core::data::keys::O, false, false, false);
    assert_eq!(r2.action, Action::None as u8);
    let r3 = e.on_key_ext(goxviet_core::data::keys::SPACE, false, false, false);
    assert_eq!(
        r3.action,
        Action::Send as u8,
        "first 'ko' + SPACE must trigger shortcut"
    );
    let chars1: String = (0..r3.count as usize)
        .map(|i| unsafe { char::from_u32(*r3.chars.offset(i as isize)).unwrap_or('?') })
        .collect();
    assert_eq!(chars1, "không ", "first expansion: 'không '");

    // Delete all 6 chars of "không "
    for _ in 0..6 {
        e.on_key_ext(goxviet_core::data::keys::DELETE, false, false, false);
    }

    // Retype "ko" + SPACE → should expand again
    let r4 = e.on_key_ext(goxviet_core::data::keys::K, false, false, false);
    let r5 = e.on_key_ext(goxviet_core::data::keys::O, false, false, false);
    let r6 = e.on_key_ext(goxviet_core::data::keys::SPACE, false, false, false);
    assert_eq!(
        r6.action,
        Action::Send as u8,
        "second 'ko' + SPACE must ALSO trigger shortcut — reference (Issue fix)"
    );
    let chars2: String = (0..r6.count as usize)
        .map(|i| unsafe { char::from_u32(*r6.chars.offset(i as isize)).unwrap_or('?') })
        .collect();
    assert_eq!(chars2, "không ", "second expansion: 'không '");
    let _ = (r4, r5); // silence unused
}

/// shortcut_works_after_partial_delete_and_retype.
/// "ko" → "không " → DELETE × 3 (partial) → SPACE → "ko" → SPACE.
#[test]
#[serial]
fn shortcut_fires_after_partial_delete_and_retype() {
    let mut e = engine_with_ko_shortcut();

    // First expansion
    e.on_key_ext(goxviet_core::data::keys::K, false, false, false);
    e.on_key_ext(goxviet_core::data::keys::O, false, false, false);
    let r1 = e.on_key_ext(goxviet_core::data::keys::SPACE, false, false, false);
    assert_eq!(r1.action, Action::Send as u8);

    // Partial delete: 3 backspaces
    for _ in 0..3 {
        e.on_key_ext(goxviet_core::data::keys::DELETE, false, false, false);
    }

    // SPACE to commit whatever is left
    let _ = e.on_key_ext(goxviet_core::data::keys::SPACE, false, false, false);

    // Type "ko" + SPACE — must fire shortcut again
    e.on_key_ext(goxviet_core::data::keys::K, false, false, false);
    e.on_key_ext(goxviet_core::data::keys::O, false, false, false);
    let r2 = e.on_key_ext(goxviet_core::data::keys::SPACE, false, false, false);

    assert_eq!(
        r2.action,
        Action::Send as u8,
        "shortcut must fire after partial delete + retype — reference variant"
    );
}

/// shortcut_works_multiple_delete_retype_cycles.
/// 3 successive cycles of expand → delete all → retype → expand.
#[test]
#[serial]
fn shortcut_fires_through_multiple_delete_retype_cycles() {
    let mut e = engine_with_ko_shortcut();

    for cycle in 1..=3 {
        // Expand
        e.on_key_ext(goxviet_core::data::keys::K, false, false, false);
        e.on_key_ext(goxviet_core::data::keys::O, false, false, false);
        let r = e.on_key_ext(goxviet_core::data::keys::SPACE, false, false, false);
        assert_eq!(
            r.action,
            Action::Send as u8,
            "cycle {}: expand must trigger",
            cycle
        );

        // Delete all 6 chars
        for _ in 0..6 {
            e.on_key_ext(goxviet_core::data::keys::DELETE, false, false, false);
        }
    }
}
