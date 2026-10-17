//! Runtime state: FFI shortcut config and prefix handling (Task 10).
//!
//! The create/add/destroy and out-parameter boilerplate is recovered from the
//! deleted `shortcut_extended_test.rs` (commit 1d6c7f1^).

mod common;

use goxviet_core::features::shortcut::MAX_REPLACEMENT_LEN;
use goxviet_core::{
    ime_add_shortcut_v2, ime_create_engine_v2, ime_destroy_engine_v2, ime_free_string_v2,
    ime_process_key_v2, ime_set_config_v2, ime_shortcuts_count_v2, FfiConfig_v2,
    FfiProcessResult_v2, FfiStatusCode,
};
use std::ffi::{c_void, CStr, CString};
use std::os::raw::c_char;

/// Process one ASCII key through the FFI and apply its result to `screen`,
/// mirroring what the platform layer does (backspace, insert, or pass through).
fn press(engine: *mut c_void, key: u8, screen: &mut String) {
    let mut out = FfiProcessResult_v2::default();
    let status = ime_process_key_v2(engine, key as c_char, &mut out);
    assert_eq!(
        status,
        FfiStatusCode::Success.to_c_int(),
        "ime_process_key_v2 failed for {:?}",
        key as char
    );

    if out.consumed {
        for _ in 0..out.backspace_count {
            screen.pop();
        }
        if !out.text.is_null() {
            let text = unsafe { CStr::from_ptr(out.text) }
                .to_string_lossy()
                .into_owned();
            screen.push_str(&text);
        }
    } else {
        // Not handled by the engine: the platform types the key itself.
        screen.push(key as char);
    }

    ime_free_string_v2(out.text);
}

fn engine_with_symbol_shortcut(replacement: &str) -> *mut c_void {
    let engine = ime_create_engine_v2(std::ptr::null());
    assert!(!engine.is_null());

    let trigger = CString::new("--").unwrap();
    let expansion = CString::new(replacement).unwrap();
    let status = ime_add_shortcut_v2(engine, trigger.as_ptr(), expansion.as_ptr());
    assert_eq!(status, FfiStatusCode::Success);
    engine
}

#[test]
fn symbol_trigger_added_via_ffi_is_immediate() {
    let engine = engine_with_symbol_shortcut("—");

    let mut screen = String::new();
    press(engine, b'-', &mut screen);
    press(engine, b'-', &mut screen);

    assert_eq!(screen, "—");

    ime_destroy_engine_v2(engine);
}

#[test]
fn shortcut_prefix_does_not_survive_a_space() {
    let engine = engine_with_symbol_shortcut("—");

    // A lone `-` before the space must not become the first half of a trigger
    // for a later `-`; the fresh `--` after the space still expands.
    let mut screen = String::new();
    press(engine, b'-', &mut screen);
    press(engine, b' ', &mut screen);
    press(engine, b'-', &mut screen);
    press(engine, b'-', &mut screen);

    assert_eq!(screen, "- —");

    ime_destroy_engine_v2(engine);
}

#[test]
fn long_replacement_is_capped_not_dropped() {
    let engine = engine_with_symbol_shortcut(&"a".repeat(300));

    let mut screen = String::new();
    press(engine, b'-', &mut screen);
    press(engine, b'-', &mut screen);

    assert_eq!(screen.chars().count(), MAX_REPLACEMENT_LEN);
    assert!(screen.chars().all(|c| c == 'a'));

    ime_destroy_engine_v2(engine);
}

/// A digit-only trigger is ordinary buffer content, not a symbol: it must stay
/// on the word-boundary path so its terminating space survives.
#[test]
fn digit_trigger_keeps_terminating_space() {
    let engine = ime_create_engine_v2(std::ptr::null());
    assert!(!engine.is_null());

    let trigger = CString::new("123").unwrap();
    let expansion = CString::new("abc").unwrap();
    assert_eq!(
        ime_add_shortcut_v2(engine, trigger.as_ptr(), expansion.as_ptr()),
        FfiStatusCode::Success
    );

    let mut screen = String::new();
    for key in b"123 " {
        press(engine, *key, &mut screen);
    }
    // Measured through the FFI: replacement plus the surviving space.
    assert_eq!(screen, "abc ");

    ime_destroy_engine_v2(engine);
}

/// Fixes 3 and 4 together: `ime_set_config_v2` must reach the existing engine
/// and must not rebuild it (which would drop FFI-registered shortcuts).
#[test]
fn config_applies_in_place_without_dropping_shortcuts() {
    let engine = engine_with_symbol_shortcut("—");

    // Sanity: the shortcut is live before the config change.
    let mut screen = String::new();
    press(engine, b'-', &mut screen);
    press(engine, b'-', &mut screen);
    assert_eq!(screen, "—");

    let count_with_shortcut = ime_shortcuts_count_v2(engine);
    assert!(
        count_with_shortcut > 0,
        "guard: the shortcut count must be non-zero before the equality check"
    );

    // Disable shortcuts through the config. The same engine must stop expanding.
    let config = FfiConfig_v2 {
        enable_shortcuts: false,
        ..Default::default()
    };
    let status = ime_set_config_v2(engine, &config);
    assert_eq!(status, FfiStatusCode::Success.to_c_int());

    let mut screen = String::new();
    press(engine, b'-', &mut screen);
    press(engine, b'-', &mut screen);
    assert_eq!(
        screen, "--",
        "enable_shortcuts = false must reach the existing engine"
    );

    // The shortcut survived the config update: no rebuild, no lost state.
    assert_eq!(
        ime_shortcuts_count_v2(engine),
        count_with_shortcut,
        "ime_set_config_v2 must not drop FFI-registered shortcuts"
    );

    ime_destroy_engine_v2(engine);
}
