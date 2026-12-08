//! The opt-in English preference must reach the engine through the FFI config.
//!
//! Mirrors the platform layer: one key at a time, applying backspaces and
//! inserted text, so the assertion is on what the user would see.

mod common;

use goxviet_core::{
    ime_create_engine_v2, ime_destroy_engine_v2, ime_free_string_v2, ime_process_key_v2,
    ime_restore_to_raw_v2, ime_set_config_v2, FfiConfig_v2, FfiProcessResult_v2, FfiStatusCode,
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

/// The output encoding is applied at the FFI boundary: the same keystrokes emit
/// TCVN3 bytes when the config asks for them. The app only offers Unicode today
/// (the legacy tables are incomplete), but the plumbing is what Windows will use.
#[test]
fn output_encoding_is_applied_at_the_ffi_boundary() {
    use goxviet_core::ime_get_config_v2;

    let engine = ime_create_engine_v2(std::ptr::null());
    assert!(!engine.is_null());

    let config = FfiConfig_v2 {
        output_encoding: 1, // TCVN3
        ..Default::default()
    };
    assert_eq!(
        ime_set_config_v2(engine, &config),
        FfiStatusCode::Success.to_c_int()
    );

    let mut got = Vec::new();
    // Stop before SPACE: `as` is a keep_english word and would restore there.
    for key in b"as".iter().copied() {
        let mut out = FfiProcessResult_v2::default();
        assert_eq!(
            ime_process_key_v2(engine, key as c_char, &mut out),
            FfiStatusCode::Success.to_c_int()
        );
        if out.consumed {
            for _ in 0..out.backspace_count {
                got.pop();
            }
            if !out.text.is_null() {
                got.extend_from_slice(unsafe { CStr::from_ptr(out.text) }.to_bytes());
            }
        } else {
            got.push(key);
        }
        ime_free_string_v2(out.text);
    }
    // `á` in TCVN3 is the single byte 0xB8, not the UTF-8 C3 A1.
    assert_eq!(got, vec![0xB8]);

    let mut cfg = FfiConfig_v2::default();
    assert_eq!(ime_get_config_v2(engine, &mut cfg), 0);
    assert_eq!(cfg.output_encoding, 1, "config must round-trip");

    ime_destroy_engine_v2(engine);
}

/// A single Vietnamese letter beats the keep-English list; the restore key is
/// the escape back to the raw keystrokes before the word is committed.
#[test]
fn single_letter_vietnamese_wins_until_restore() {
    let engine = ime_create_engine_v2(std::ptr::null());
    assert!(!engine.is_null());

    for (raw, expected) in [
        ("as", "á "),
        ("is", "í "),
        ("os", "ó "),
        ("us", "ú "),
        ("if", "ì "),
        ("aw", "ă "),
    ] {
        assert_eq!(
            type_word(engine, raw),
            expected,
            "'{raw} ' must stay Vietnamese"
        );
    }
    // Deliberately still English: `of`/`ox` were not in the decision.
    assert_eq!(type_word(engine, "of"), "of ");

    // Restore key before the boundary: `á` goes back to `as`.
    let engine2 = ime_create_engine_v2(std::ptr::null());
    assert!(!engine2.is_null());
    let mut screen = String::new();
    for key in b"as" {
        let mut out = FfiProcessResult_v2::default();
        assert_eq!(
            ime_process_key_v2(engine2, *key as c_char, &mut out),
            FfiStatusCode::Success.to_c_int()
        );
        if out.consumed {
            for _ in 0..out.backspace_count {
                screen.pop();
            }
            if !out.text.is_null() {
                screen.push_str(&unsafe { CStr::from_ptr(out.text) }.to_string_lossy());
            }
        } else {
            screen.push(*key as char);
        }
        ime_free_string_v2(out.text);
    }
    assert_eq!(screen, "á");

    let mut restored = FfiProcessResult_v2::default();
    assert_eq!(
        ime_restore_to_raw_v2(engine2, &mut restored),
        FfiStatusCode::Success.to_c_int()
    );
    let mut back = screen.clone();
    for _ in 0..restored.backspace_count {
        back.pop();
    }
    if !restored.text.is_null() {
        back.push_str(&unsafe { CStr::from_ptr(restored.text) }.to_string_lossy());
    }
    ime_free_string_v2(restored.text);
    assert_eq!(back, "as", "restore key must give the English keystrokes");

    ime_destroy_engine_v2(engine);
    ime_destroy_engine_v2(engine2);
}

/// A boundary restore replaces the displayed word but the break key itself is
/// left to the platform (`key_consumed == false`), which types it after the
/// payload. If the key were consumed, `dxc.com` would lose its dot.
#[test]
fn break_restore_leaves_the_punctuation_key_to_the_platform() {
    let engine = ime_create_engine_v2(std::ptr::null());
    assert!(!engine.is_null());

    for key in b"dxc" {
        let mut out = FfiProcessResult_v2::default();
        assert_eq!(
            ime_process_key_v2(engine, *key as c_char, &mut out),
            FfiStatusCode::Success.to_c_int()
        );
        ime_free_string_v2(out.text);
    }

    let mut out = FfiProcessResult_v2::default();
    assert_eq!(
        ime_process_key_v2(engine, b'.' as c_char, &mut out),
        FfiStatusCode::Success.to_c_int()
    );
    assert!(out.consumed, "the restore payload must be applied");
    assert!(
        !out.key_consumed,
        "the dot must still reach the app after the restored word"
    );
    assert_eq!(out.backspace_count, 3);
    assert_eq!(unsafe { CStr::from_ptr(out.text) }.to_str().unwrap(), "dxc");
    ime_free_string_v2(out.text);

    ime_destroy_engine_v2(engine);
}

/// Bracket shortcuts emit `ơ`/`ư` (or the literal bracket on double press) in
/// place of the key, so the platform must swallow the raw bracket.
#[test]
fn bracket_shortcuts_consume_their_key() {
    let engine = ime_create_engine_v2(std::ptr::null());
    assert!(!engine.is_null());

    let config = FfiConfig_v2 {
        bracket_shortcuts_enabled: true,
        ..Default::default()
    };
    assert_eq!(
        ime_set_config_v2(engine, &config),
        FfiStatusCode::Success.to_c_int()
    );

    let mut out = FfiProcessResult_v2::default();
    assert_eq!(
        ime_process_key_v2(engine, b'[' as c_char, &mut out),
        FfiStatusCode::Success.to_c_int()
    );
    assert!(out.consumed && out.key_consumed);
    assert_eq!(unsafe { CStr::from_ptr(out.text) }.to_str().unwrap(), "ơ");
    ime_free_string_v2(out.text);

    let mut out = FfiProcessResult_v2::default();
    assert_eq!(
        ime_process_key_v2(engine, b'[' as c_char, &mut out),
        FfiStatusCode::Success.to_c_int()
    );
    assert!(out.consumed && out.key_consumed);
    assert_eq!(unsafe { CStr::from_ptr(out.text) }.to_str().unwrap(), "[");
    ime_free_string_v2(out.text);

    ime_destroy_engine_v2(engine);
}
