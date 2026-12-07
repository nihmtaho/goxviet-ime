//! The opt-in English preference must reach the engine through the FFI config.
//!
//! Mirrors the platform layer: one key at a time, applying backspaces and
//! inserted text, so the assertion is on what the user would see.

mod common;

use goxviet_core::{
    ime_create_engine_v2, ime_destroy_engine_v2, ime_free_string_v2, ime_process_key_v2,
    ime_set_config_v2, FfiConfig_v2, FfiProcessResult_v2, FfiStatusCode,
};
use std::ffi::{c_void, CStr};
use std::os::raw::c_char;

fn type_word(engine: *mut c_void, word: &str) -> String {
    let mut screen = String::new();
    for key in word.bytes().chain(std::iter::once(b' ')) {
        let mut out = FfiProcessResult_v2::default();
        let status = ime_process_key_v2(engine, key as c_char, &mut out);
        assert_eq!(status, FfiStatusCode::Success.to_c_int());
        if out.consumed {
            for _ in 0..out.backspace_count {
                screen.pop();
            }
            if !out.text.is_null() {
                screen.push_str(&unsafe { CStr::from_ptr(out.text) }.to_string_lossy());
            }
        } else {
            screen.push(key as char);
        }
        ime_free_string_v2(out.text);
    }
    screen
}

#[test]
fn english_priority_flag_reaches_the_engine_via_config() {
    let engine = ime_create_engine_v2(std::ptr::null());
    assert!(!engine.is_null());

    // Default: a valid Vietnamese render wins, so `bats` is `bát`.
    assert_eq!(type_word(engine, "bats"), "bát ");

    let config = FfiConfig_v2 {
        english_priority_enabled: true,
        ..Default::default()
    };
    let status = ime_set_config_v2(engine, &config);
    assert_eq!(status, FfiStatusCode::Success.to_c_int());

    assert_eq!(type_word(engine, "bats"), "bats ");
    assert_eq!(type_word(engine, "this"), "this ");

    ime_destroy_engine_v2(engine);
}
