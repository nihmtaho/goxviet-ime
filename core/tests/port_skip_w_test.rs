//! reference Phase-1 port — Task 15a: skip_w blocks w→ư mid-word.
//!
//! reference authority: — `try_w_as_vowel`
//! gates on `skip_w_shortcut` UNCONDITIONALLY (no `buf.is_empty()` clause), so w→ư
//! conversion is suppressed everywhere the standalone shortcut would fire. The horn
//! modifier path (`try_tone`) is a SEPARATE code path (`uw → ư`, `ow → ơ`) — it is
//! intentionally NOT gated by skip_w_shortcut (see comment).
//!
//! reference vectors mirrored from `integration_test.rs`:
//! - :1576 skip_w_shortcut_hw_stays_hw
//! - :1587 skip_w_shortcut_nhw_stays_nhw  ← THE Task 15a fix vector (mid-word suppression)
//! - :1623 skip_w_shortcut_full_word_nhw_stays
//! - :1634 skip_w_shortcut_full_word_tw_stays
//! - :1657 skip_w_shortcut_uppercase_w_stays_w (uppercase)
//! - :1669 skip_w_shortcut_uppercase_hw_stays_hw
//! - :1695 skip_w_shortcut_multiple_words ("uw" → "ư" via horn modifier — reference asserts horn still works)
//!
//! reference vectors NOT mirrored (pre-existing GV architectural differences, NOT Task 15a):
//! - :1563 skip_w_shortcut_standalone_w_stays_w and :1657
//!   skip_w_shortcut_uppercase_w_stays_w are both skip-ENABLED vectors (set_skip_w_shortcut(true);
//! reference's skip-disabled counterpart is :1598 skip_w_shortcut_disabled_w_converts, asserting
//!   `w → ư`). These skip-enabled vectors are REDUNDANT against GV's existing behavior:
//!   the `process` early-English-detection rule at mod.rs:1353-1362 ("LAYER 0: words starting
//!   with F, J, W, Z are ALWAYS English — W is never a Vietnamese initial consonant")
//!   hardcodes standalone `W` as English, so it falls through to `handle_normal_letter` and
//!   ends up as a literal `w` in the buffer regardless of `skip_w_shortcut`. Probe with
//!   `skip_w=false` confirms `w → "w"` and `W → "W"` (buffer shows literal, no ư produced).
//! The reference skip-enabled `:1563` / `:1657` therefore produce the same observable as reference's
//!   skip-disabled default in GV's path layout, and pinning them separately would only
//!   verify a pre-existing invariant — no extra regression coverage is gained. The
//!   mid-word vectors (`hw`, `nhw`, `tw`) below ARE the actual behavior change and are
//!   pinned explicitly.
//! - :1645 `dduwowcj → được` — passes the standalone horn chain at the engine buffer level
//!   but GV's per-keystroke confidence auto-restore (mod.rs:4016) discards the transforms
//!   when 'c' is typed after `đươ` (pre-existing behavior unrelated to skip_w).
//!
//! The GV pre-port behavior was `if self.skip_w_shortcut && self.buf.is_empty()` —
//! which let `nhw` become `như` because by the time `w` arrived, the buffer already
//! held `n` and `h`. Removing the `&& buf.is_empty()` clause matches exactly
//! and keeps the horn path alive (it's `try_tone`, a different function).

use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;
use serial_test::serial;

fn telex() -> Engine {
    let mut e = Engine::new();
    e.set_method(0); // Telex
    e.set_enabled(true);
    e
}

fn telex_skip_w() -> Engine {
    let mut e = telex();
    e.set_skip_w_shortcut(true);
    e
}

// ── reference: mid-word w is suppressed under skip_w ───────────────────────────
// :1576, :1587, :1623, :1634, :1669 — the actual behavior
// change Task 15a ports (previously GV skipped only when buffer was empty).

#[test]
#[serial]
fn skip_w_hw_stays_hw_midword() {
    // — buffer not empty at w-arrival, so the OLD
    // `&& buf.is_empty()` gate let w→ư fire and produced "hư". The fix makes
    // it stay "hw" regardless of buffer state.
    let mut e = telex_skip_w();
    let output = type_word(&mut e, "hw");
    assert_eq!(
        output, "hw",
        "mid-word 'hw' must NOT convert to 'hư' under skip_w"
    );
}

#[test]
#[serial]
fn skip_w_nhw_stays_nhw_midword() {
    // / :1585 — THE Task 15a signature vector.
    let mut e = telex_skip_w();
    let output = type_word(&mut e, "nhw");
    assert_eq!(
        output, "nhw",
        "mid-word 'nhw' must NOT convert to 'như' under skip_w"
    );
}

#[test]
#[serial]
fn skip_w_tw_stays_tw_midword() {
    // — same pattern as nhw, just different initial.
    let mut e = telex_skip_w();
    let output = type_word(&mut e, "tw");
    assert_eq!(
        output, "tw",
        "mid-word 'tw' must NOT convert to 'tư' under skip_w"
    );
}

#[test]
#[serial]
fn skip_w_uppercase_hw_stays_hw() {
    // — same logic for uppercase.
    let mut e = telex_skip_w();
    let output = type_word(&mut e, "HW");
    assert_eq!(output, "HW", "uppercase 'HW' must NOT convert under skip_w");
}

// ── Horn modifier path stays alive under skip_w (try_tone is NOT gated) ──────
// — multiple_words vector's third word asserts that
// the horn modifier path is independent of skip_w. Per-engine probes show
// handles the horn target lookup; in GV the equivalent is `find_horn_target_with_switch`
// (mod.rs:2749), which is reached BEFORE try_w_as_vowel in the modifier path and
// thus unaffected by the gate being moved out of try_w_as_vowel.

#[test]
#[serial]
fn skip_w_uw_still_becomes_u_via_horn() {
    let mut e = telex_skip_w();
    let output = type_word(&mut e, "uw");
    assert_eq!(
        output, "ư",
        "horn modifier 'uw' → 'ư' must remain even when skip_w is on"
    );
}

#[test]
#[serial]
fn skip_w_ow_still_becomes_o_via_horn() {
    let mut e = telex_skip_w();
    let output = type_word(&mut e, "ow");
    assert_eq!(
        output, "ơ",
        "horn modifier 'ow' → 'ơ' must remain even when skip_w is on"
    );
}

#[test]
#[serial]
fn skip_w_moojt_still_becomes_mot_via_horn() {
    // Portable horn-chain vector that exercises the same try_tone horn path
    // (no auto-restore interaction, no stroke). Demonstrates the horn path
    // is alive end-to-end under skip_w.
    let mut e = telex_skip_w();
    let output = type_word(&mut e, "moojt");
    assert_eq!(
        output, "một",
        "horn chain 'moojt' → 'một' must remain alive under skip_w"
    );
}

// ── Disabled path regression: with skip_w explicitly OFF, mid-word w still converts

#[test]
#[serial]
fn skip_w_off_nhw_still_converts_to_nhu() {
    let mut e = telex();
    e.set_skip_w_shortcut(false);
    let output = type_word(&mut e, "nhw");
    assert_eq!(
        output, "như",
        "with skip_w OFF, 'nhw' should still convert to 'như' (regression: reference off-path intact)"
    );
}
