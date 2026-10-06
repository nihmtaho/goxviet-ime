//! Task 17: FFI correctness — `ime_process_key_v2` must populate `key_consumed`.
//!
//! Audit finding: the basic process API never wrote `out.key_consumed`
//! (hardcoded false in `to_ffi_process_result_v2`, never written in
//! `ime_process_key_v2`), while `ime_process_key_ext_v2` and
//! `ime_key_with_char_v2` do. Platforms on the basic API would re-insert
//! (double-type) a trigger key the engine already consumed.
//!
//! These tests call the `extern "C"` functions exactly as a C/Swift
//! platform would, mirroring the pattern in `api.rs`'s `api_tests`.

use goxviet_core::presentation::ffi::api::*;
use goxviet_core::presentation::ffi::types::{
    FfiConfig_v2, FfiProcessResult_v2, FfiShortcutExt_v2, FfiStatusCode,
};
use std::ffi::{c_void, CString};
use std::os::raw::c_char;

/// Create an engine with the default v2 config (engine enabled, shortcuts on).
unsafe fn make_engine() -> *mut c_void {
    let config = FfiConfig_v2::default();
    let engine = ime_create_engine_v2(&config);
    assert!(!engine.is_null(), "engine creation failed");
    engine
}

/// Register an Immediate shortcut `..` → `XX` (Exact case) through the FFI.
///
/// Immediate shortcuts whose trigger consists of non-alphanumeric break
/// chars fire in `try_break_char_shortcut` (engine/mod.rs), which sets
/// `FLAG_KEY_CONSUMED` (flags & 0x01) on the result: the second `.` is
/// consumed by the shortcut and must NOT be re-inserted by the platform.
unsafe fn add_dots_immediate_shortcut(engine: *mut c_void) {
    let trigger = CString::new("..").unwrap();
    let replacement = CString::new("XX").unwrap();
    let ext = FfiShortcutExt_v2 {
        trigger: trigger.as_ptr(),
        replacement: replacement.as_ptr(),
        trigger_condition: 1, // Immediate
        case_mode: 1,         // Exact
        enabled: true,
        input_method: 0, // All
    };
    let status = ime_add_shortcut_ext_v2(engine, &ext);
    assert!(status.is_success(), "failed to add shortcut: {status:?}");
}

/// Type a key through the basic API. Caller must free `out.text` when done.
unsafe fn process_basic(engine: *mut c_void, ch: u8) -> FfiProcessResult_v2 {
    let mut out = FfiProcessResult_v2::default();
    let status = ime_process_key_v2(engine, ch as c_char, &mut out);
    assert_eq!(status, FfiStatusCode::Success.to_c_int());
    out
}

/// Type a key through the extended API. Caller must free `out.text` when done.
unsafe fn process_ext(engine: *mut c_void, ch: u8) -> FfiProcessResult_v2 {
    let mut out = FfiProcessResult_v2::default();
    let status = ime_process_key_ext_v2(engine, ch as c_char, false, false, false, &mut out);
    assert_eq!(status, FfiStatusCode::Success.to_c_int());
    out
}

/// The engine signals consumption by replacing the accumulated trigger with
/// the expansion: backspace 1 (the first `.`), insert `XX`, consume the
/// second `.`. Assert that shape holds on the basic path.
fn assert_dots_fired(out: &FfiProcessResult_v2) {
    assert!(out.consumed, "shortcut should have consumed the input");
    assert_eq!(out.backspace_count, 1, "first '.' must be backspaced");
    assert!(!out.text.is_null(), "expansion text must be present");
    unsafe {
        let text = std::ffi::CStr::from_ptr(out.text)
            .to_str()
            .unwrap()
            .to_owned();
        assert_eq!(text, "XX", "immediate shortcut expansion mismatch");
    }
}

/// RED test: `ime_process_key_v2` must write `key_consumed = true` when the
/// engine fires an immediate shortcut (engine `flags & 0x01` set).
#[test]
fn basic_process_key_v2_reports_key_consumed() {
    unsafe {
        let engine = make_engine();
        add_dots_immediate_shortcut(engine);

        // First '.': shortcut prefix accumulates, key passes through.
        let first = process_basic(engine, b'.');
        assert!(
            !first.key_consumed,
            "first '.' of an immediate shortcut must pass through"
        );
        if !first.text.is_null() {
            ime_free_string_v2(first.text);
        }

        // Second '.': fires `..` → `XX` and consumes the trigger key.
        let second = process_basic(engine, b'.');
        assert_dots_fired(&second);
        assert!(
            second.key_consumed,
            "ime_process_key_v2 must report key_consumed when the engine fires an immediate shortcut"
        );
        ime_free_string_v2(second.text);

        ime_destroy_engine_v2(engine);
    }
}

/// Same sequence via `ime_process_key_ext_v2` — documents the correct
/// behavior the basic API must mirror (already green pre-fix).
#[test]
fn ext_process_key_v2_reports_key_consumed() {
    unsafe {
        let engine = make_engine();
        add_dots_immediate_shortcut(engine);

        let first = process_ext(engine, b'.');
        assert!(!first.key_consumed, "first '.' must pass through");
        if !first.text.is_null() {
            ime_free_string_v2(first.text);
        }

        let second = process_ext(engine, b'.');
        assert_dots_fired(&second);
        assert!(
            second.key_consumed,
            "ext path already populates key_consumed"
        );
        ime_free_string_v2(second.text);

        ime_destroy_engine_v2(engine);
    }
}

/// Guard against over-eager consumption: ordinary letters on the basic path
/// must keep `key_consumed = false`.
#[test]
fn basic_process_key_v2_key_consumed_false_for_plain_letter() {
    unsafe {
        let engine = make_engine();
        add_dots_immediate_shortcut(engine);

        let out = process_basic(engine, b'a');
        assert!(
            !out.key_consumed,
            "plain letter must not be reported as consumed"
        );
        if !out.text.is_null() {
            ime_free_string_v2(out.text);
        }

        ime_destroy_engine_v2(engine);
    }
}

/// Task 3: `ime_restore_to_raw_v2` must write `key_consumed = false`
/// unconditionally.
///
/// Audit finding: the restore path never wrote `(*out).key_consumed`, so a
/// caller that pre-initialized the out-param with `key_consumed = true`
/// (e.g. stale state from a previous shortcut-fired key) kept seeing `true`
/// even though restore-to-raw never consumes the key.
///
/// Documented contract (see `ime_restore_to_raw_v2`): on a transformed buffer
/// the call returns the raw ASCII text plus a backspace count to replace the
/// current display. Typing Telex `text` renders `tẽt` (3 displayed chars);
/// restoring gives backspace = 3 (buffer length), text = "text",
/// consumed = true (a replace is emitted), key_consumed = false.
#[test]
fn restore_to_raw_v2_writes_key_consumed_false() {
    unsafe {
        let engine = make_engine();

        // Build a transformed buffer: Telex "text" renders as "tẽt".
        for &ch in b"text" {
            let out = process_basic(engine, ch);
            if !out.text.is_null() {
                ime_free_string_v2(out.text);
            }
        }

        // Simulate a caller whose out-param carries stale garbage:
        // key_consumed = true plus 0xAA-style sentinels in the other fields.
        // The fixed contract is that restore overwrites ALL FOUR fields.
        let mut out = FfiProcessResult_v2 {
            text: 0xDEAD_BEEF_DEAD_BEEFusize as *mut c_char,
            backspace_count: 0xAA,
            consumed: true,
            key_consumed: true,
        };

        let status = ime_restore_to_raw_v2(engine, &mut out);
        assert_eq!(status, FfiStatusCode::Success.to_c_int());

        assert!(
            !out.key_consumed,
            "ime_restore_to_raw_v2 must unconditionally write key_consumed = false; the restore path never consumes the key"
        );

        // The other three fields must be overwritten as documented.
        assert_eq!(
            out.backspace_count, 3,
            "backspace count must equal the displayed buffer length (\"tẽt\")"
        );
        assert!(
            out.consumed,
            "a restore emits a replace, so consumed = true"
        );
        assert!(
            !out.text.is_null(),
            "garbage text pointer must be replaced with the raw ASCII text"
        );
        let text = std::ffi::CStr::from_ptr(out.text)
            .to_str()
            .unwrap()
            .to_owned();
        assert_eq!(text, "text", "restore must emit the original keystrokes");
        ime_free_string_v2(out.text);

        ime_destroy_engine_v2(engine);
    }
}
