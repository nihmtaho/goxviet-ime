//! Task 12 — Chained multi-word restore + break-key retention + restore-on-break
//!.
//!
//! Vector provenance (reference assertions read verbatim):
//! - — `"ddu.<f"` ⇒ `"đù"`
//! - — `"dduow.<c"` ⇒ `"đươc"`
//! - — `"duow;;<<c"` ⇒ `"dươc"`
//! - — `"dduowc;<<j"` ⇒ `"được"`
//! - — `"duowc vaaxn <<<<<j"` ⇒ `"dược"`
//! (the brief's "được" was a mis-quote; the reference assert at:2224 is "dược")
//! - (/) —
//!   standalone "Đ" is NOT restored to "DD" on break keys
//! - — "ễpct" + comma → "expect" + comma
//!   (restore-on-break; the break char passes through)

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

// ── Break-key retention: backspace across a committed break restores the word ──

#[test]
fn break_then_backspace_then_tone() {
    //  ("ddu." + Bs + "f" ⇒ "đù")
    assert_eq!(type_word(&mut telex(), "ddu.<f"), "đù");
}

#[test]
fn break_then_backspace_then_final_consonant() {
    //  ("dduow." + Bs + "c" ⇒ "đươc")
    assert_eq!(type_word(&mut telex(), "dduow.<c"), "đươc");
}

#[test]
fn double_break_then_backspaces_then_horn() {
    //  ("duow" + ";;" + Bs×2 + "c" ⇒ "dươc"):
    // each visible punctuation char counts as one separator for the restore window.
    assert_eq!(type_word(&mut telex(), "duow;;<<c"), "dươc");
}

#[test]
fn space_then_break_then_backspaces_then_mark() {
    //  ("dduowc" + " " + ";" + Bs×2 + "j" ⇒ "được"):
    // a punctuation typed after a space commit must NOT clear the history.
    assert_eq!(type_word(&mut telex(), "dduowc ;<<j"), "được");
}

// ── Chained multi-word restore (re-arm) ─────────────────────────

#[test]
fn chained_multiword_restore() {
    //  ("duowc" + " " + "vaaxn" + " " + Bs×5 + "j" ⇒ "dược"):
    // fully deleting a restored word with continuous backspaces re-arms the
    // previous word in history; a modifier then edits the re-restored word.
    assert_eq!(type_word(&mut telex(), "duowc vaaxn <<<<<j"), "dược");
}

// ── Restore-on-break ──────────────────────────────────────────

#[test]
fn restore_on_break_trailing_w_word() {
    //  (try_auto_restore_on_break): the boundary ladder
    // must run when a break key commits a word, not only on SPACE.
    // "below" composes to "belơ" (structurally INVALID Vietnamese — the Task 11
    // horned-buffer keep must not swallow it); the '.' triggers the trailing-W
    // restore → "below." with the dot passing through. At base the break path ran
    // NO ladder at all, so this RED as "belơ." (the space-boundary twin vector is
    // english_trailing_w_still_restores in port_edit_after_restore_test).
    // NOTE: reference's doc example "text"→"tẽt " does not restore in GoxViet at ANY
    // boundary (pre-existing English-scoring divergence; ladder rules forbid
    // changing scoring here) — hence this vector instead.
    assert_eq!(type_word(&mut telex(), "below."), "below.");
}

#[test]
fn instant_restored_word_passes_through_break_unchanged() {
    // "expect" is already restored to plain ASCII mid-word by instant restore;
    // the break path must commit it unchanged (and keep it restorable).
    assert_eq!(type_word(&mut telex(), "expect,"), "expect,");
}

// ── / guard: standalone stroke must survive break restore ───────

#[test]
fn standalone_dont_break_to_dd() {
    //: "DD" + '.' keeps "Đ." (not restored to "DD.").
    assert_eq!(type_word(&mut telex(), "DD."), "Đ.");
}

// ── State-level checks ────────────────────────────────────────────────────────

#[test]
fn break_pushes_history_and_backspace_rearms_edit() {
    let mut engine = telex();
    type_word(&mut engine, "ddu.");
    engine.on_key(keys::DELETE, false, false);
    assert_eq!(engine.get_buffer(), "đu");
}

#[test]
fn navigation_key_clears_history() {
    //  — TAB/RETURN/arrows indicate the user moved away: clear history.
    let mut engine = telex();
    type_word(&mut engine, "xin ");
    engine.on_key(keys::TAB, false, false);
    assert_eq!(
        engine.word_history_len(),
        0,
        "TAB must clear the word history"
    );
    engine.on_key(keys::DELETE, false, false);
    assert_eq!(
        engine.get_buffer(),
        "",
        "TAB must close the backspace-restore window"
    );
}

#[test]
fn punctuation_after_space_keeps_restore_window() {
    //  — a visible punctuation char after a space commit extends the
    // restore window instead of clearing history.
    let mut engine = telex();
    type_word(&mut engine, "xin ;");
    assert_eq!(
        engine.word_history_len(),
        1,
        "punctuation must not clear the word history"
    );
    engine.on_key(keys::DELETE, false, false); // undo ';'
    engine.on_key(keys::DELETE, false, false); // undo ' ' → restore "xin"
    assert_eq!(engine.get_buffer(), "xin");
}

#[test]
fn word_history_disabled_no_restore_across_break() {
    let mut engine = Engine::new();
    engine.set_method(0);
    engine.set_enabled(true);
    // word_history_enabled defaults to false — ladder gate must be respected.
    type_word(&mut engine, "ddu.<");
    assert_eq!(
        engine.get_buffer(),
        "",
        "history-disabled engines must not restore across break keys"
    );
}

#[test]
fn break_restore_respects_instant_restore_gate() {
    //  — should_auto_restore gates on the user switch; the break
    // boundary must not bypass it ("no bypass" ladder rule). With auto-restore
    // OFF, the transformed display is committed as-is.
    let mut engine = Engine::new();
    engine.set_method(0);
    engine.set_enabled(true);
    engine.set_word_history_enabled(true);
    engine.set_english_auto_restore(false);
    assert_eq!(type_word(&mut engine, "below."), "belơ.");
    // But backspace across the break still re-opens the committed word (the
    // history window is independent of the instant-restore switch).
    engine.on_key(keys::DELETE, false, false);
    assert_eq!(engine.get_buffer(), "belơ");
}
