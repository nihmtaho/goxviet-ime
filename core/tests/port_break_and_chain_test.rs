//! Task 12 — Chained multi-word restore + break-key retention + restore-on-break
//!
//!
//! Vector provenance (reference assertions read verbatim):
//! - — `"ddu.<f"` ⇒ `"đù"`
//! - — `"dduow.<c"` ⇒ `"đươc"`
//! - — `"duow;;<<c"` ⇒ `"dươc"`
//! - — `"dduowc;<<j"` ⇒ `"được"`
//! - — `"duowc vaaxn <<<<<j"` ⇒ `"dược"`
//! (the brief's "được" was a mis-quote; the reference assert at :2224 is "dược")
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
    // bug_reports_test.rs:2148-2157 ("ddu." + Bs + "f" ⇒ "đù")
    assert_eq!(type_word(&mut telex(), "ddu.<f"), "đù");
}

#[test]
fn break_then_backspace_then_final_consonant() {
    // bug_reports_test.rs:2166-2174 ("dduow." + Bs + "c" ⇒ "đươc")
    assert_eq!(type_word(&mut telex(), "dduow.<c"), "đươc");
}

#[test]
fn double_break_then_backspaces_then_horn() {
    // bug_reports_test.rs:2184-2192 ("duow" + ";;" + Bs×2 + "c" ⇒ "dươc"):
    // each visible punctuation char counts as one separator for the restore window.
    assert_eq!(type_word(&mut telex(), "duow;;<<c"), "dươc");
}

#[test]
fn space_then_break_then_backspaces_then_mark() {
    // bug_reports_test.rs:2201-2210 ("dduowc" + " " + ";" + Bs×2 + "j" ⇒ "được"):
    // a punctuation typed after a space commit must NOT clear the history.
    assert_eq!(type_word(&mut telex(), "dduowc ;<<j"), "được");
}

// ── Chained multi-word restore (re-arm) ─────────────────────────

#[test]
fn chained_multiword_restore() {
    // bug_reports_test.rs:2218-2227 ("duowc" + " " + "vaaxn" + " " + Bs×5 + "j" ⇒ "dược"):
    // fully deleting a restored word with continuous backspaces re-arms the
    // previous word in history; a modifier then edits the re-restored word.
    assert_eq!(type_word(&mut telex(), "duowc vaaxn <<<<<j"), "dược");
}

// ── Restore-on-break ──────────────────────────────────────────

#[test]
fn restore_on_break_trailing_w_word() {
    // engine/mod.rs:8123-8137 (try_auto_restore_on_break): the boundary ladder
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
    // integration_test.rs:3707-3761: "DD" + '.' keeps "Đ." (not restored to "DD.").
    assert_eq!(type_word(&mut telex(), "DD."), "Đ.");
}

// ── State-level checks ────────────────────────────────────────────────────────

#[test]
fn digits_after_punctuation_keep_restore_window() {
    // Task 12 review round 1: — UNSHIFTED digits are NOT break
    // keys; buffers them as ordinary content, so each digit costs
    // exactly one backspace before the separator window reaches the committed
    // word, and a digit never clears the window. GoxViet keeps its digit-as-break
    // routing (GV never buffers digits), so the reference-equivalent accounting is
    // "visible output extends the window": "ddu." + "123" + Bs×4 + "f" must
    // behave like the reference vector "ddu.<f" ⇒ "đù" with the digits undone.
    assert_eq!(type_word(&mut telex(), "ddu.123<<<<f"), "đù");
}

#[test]
fn digits_after_space_commit_keep_restore_window() {
    // reference net effect: "xin 123" (space commits "xin") + Bs×4 → the three digits
    // are undone one per backspace, then the window pops "xin" — digits are
    // undoable content, never a history-clearing key.
    let mut engine = telex();
    type_word(&mut engine, "xin 123");
    for _ in 0..4 {
        engine.on_key(keys::DELETE, false, false);
    }
    assert_eq!(
        engine.get_buffer(),
        "xin",
        "unshifted digits must not clear the backspace-restore window"
    );
}

#[test]
fn vni_digit_modifiers_unaffected_and_failed_digit_keeps_window() {
    // VNI digits stay tone/mark modifiers (they never reach the break-path
    // window logic while they apply): "a1" ⇒ "á". A VNI modifier digit that
    // FAILS to apply (no matching vowel context) falls through to the
    // break-commit path — with an armed window it must count as one undoable
    // visible char ("vin" + '6' + Bs ⇒ buffer restored to "vín"… here "vin"
    // with a failed circumflex attempt), not clear the history.
    let mut engine = Engine::new();
    engine.set_method(1); // VNI
    engine.set_enabled(true);
    engine.set_word_history_enabled(true);
    assert_eq!(type_word(&mut engine, "a1 "), "á ");

    // '6' = circumflex attempt on "vin" (no a/e/o vowel → fails) → digit acts
    // as a break commit; one backspace undoes it and re-opens "vin".
    let mut engine2 = Engine::new();
    engine2.set_method(1);
    engine2.set_enabled(true);
    engine2.set_word_history_enabled(true);
    let screen = type_word(&mut engine2, "vin6<");
    assert_eq!(screen, "vin");
    assert_eq!(engine2.get_buffer(), "vin");
}

#[test]
fn break_pushes_history_and_backspace_rearms_edit() {
    let mut engine = telex();
    type_word(&mut engine, "ddu.");
    engine.on_key(keys::DELETE, false, false);
    assert_eq!(engine.get_buffer(), "đu");
}

#[test]
fn navigation_key_clears_history() {
    // — TAB/RETURN/arrows indicate the user moved away: clear history.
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
    // — a visible punctuation char after a space commit extends the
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
    // — should_auto_restore gates on the user switch; the break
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
