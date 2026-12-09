//! FFI Type Conversions
//!
//! Safe conversions between Rust types and C FFI types.

use super::types::*;
use crate::application::dto::EngineConfig;
use crate::domain::ports::input::InputMethodId;
use crate::domain::value_objects::transformation::TransformResult;
use std::ffi::CString;

/// Convert Rust string to FFI string (UTF-8, null-terminated)
///
/// # Safety
/// Caller must free the returned pointer using `ime_free_string_v2()`
pub fn to_ffi_string(s: &str) -> FfiString {
    to_ffi_bytes(s.as_bytes())
}

/// C string from raw bytes. Legacy encodings are not UTF-8, so the caller owns
/// the charset and must decode accordingly.
pub fn to_ffi_bytes(bytes: &[u8]) -> FfiString {
    match CString::new(bytes) {
        Ok(c_str) => c_str.into_raw(),
        Err(_) => std::ptr::null_mut(), // contains a null byte
    }
}

/// Convert FfiInputMethod to InputMethodId
pub fn to_input_method_id(method: FfiInputMethod) -> InputMethodId {
    match method {
        FfiInputMethod::Telex => InputMethodId::Telex,
        FfiInputMethod::Vni => InputMethodId::Vni,
    }
}

/// Convert InputMethodId to FfiInputMethod
pub fn from_input_method_id(id: InputMethodId) -> FfiInputMethod {
    match id {
        InputMethodId::Telex => FfiInputMethod::Telex,
        InputMethodId::Vni => FfiInputMethod::Vni,
        InputMethodId::Plain => FfiInputMethod::Telex, // Fallback
    }
}

/// Convert FfiConfig_v2 to EngineConfig
pub fn to_engine_config_v2(config: &FfiConfig_v2) -> EngineConfig {
    EngineConfig {
        input_method: to_input_method_id(config.input_method),
        tone_strategy: crate::domain::ports::transformation::ToneStrategy::default(),
        enabled: true,
        smart_mode: config.smart_mode,
        spell_check: true,
        auto_correct: false,
        max_history_size: 100,
        buffer_timeout_ms: 1000,
        use_modern_tone_placement: matches!(config.tone_style, FfiToneStyle::New),
        enable_shortcuts: config.enable_shortcuts,
        instant_restore_enabled: config.instant_restore_enabled,
        english_priority_enabled: config.english_priority_enabled,
        esc_restore_enabled: config.esc_restore_enabled,
        bracket_shortcuts_enabled: config.bracket_shortcuts_enabled,
        foreign_consonants_enabled: config.foreign_consonants_enabled,
        auto_capitalise_enabled: config.auto_capitalise_enabled,
        word_history_enabled: config.word_history_enabled,
        free_tone_enabled: config.free_tone_enabled,
        skip_w_shortcut: config.skip_w_shortcut,
        output_encoding: config.output_encoding,
    }
}

/// Convert EngineConfig to FfiConfig_v2
pub fn from_engine_config_v2(config: &EngineConfig) -> FfiConfig_v2 {
    FfiConfig_v2 {
        input_method: from_input_method_id(config.input_method),
        tone_style: if config.use_modern_tone_placement {
            FfiToneStyle::New
        } else {
            FfiToneStyle::Old
        },
        smart_mode: config.smart_mode,
        instant_restore_enabled: config.instant_restore_enabled,
        english_priority_enabled: config.english_priority_enabled,
        esc_restore_enabled: config.esc_restore_enabled,
        enable_shortcuts: config.enable_shortcuts,
        bracket_shortcuts_enabled: config.bracket_shortcuts_enabled,
        foreign_consonants_enabled: config.foreign_consonants_enabled,
        auto_capitalise_enabled: config.auto_capitalise_enabled,
        word_history_enabled: config.word_history_enabled,
        free_tone_enabled: config.free_tone_enabled,
        skip_w_shortcut: config.skip_w_shortcut,
        output_encoding: config.output_encoding,
    }
}

// ============================================================
// v2 ONLY - v1 to_ffi_process_result removed in v3.0.0
// ============================================================
// Use to_ffi_process_result_v2 instead

/// Documented default for `FfiProcessResult_v2::key_consumed`.
///
/// A text transform produced by the engine never consumes the caller's key,
/// so results converted through [`to_ffi_process_result_v2`] start from
/// `false`. Only the key-processing FFI paths see the engine's
/// FLAG_KEY_CONSUMED and overwrite this default with the real state; every
/// FFI path that returns a result MUST still write the field explicitly so a
/// caller-pre-initialized out-param never keeps a stale value.
pub(crate) const FFI_KEY_CONSUMED_DEFAULT: bool = false;

/// Convert TransformResult to FfiProcessResult_v2 (v2 API)
///
/// # Safety
/// Caller must free the `text` field using `ime_free_string_v2()`
///
/// Invariant: this conversion always writes all four out-fields, with
/// `key_consumed` set to the documented default [`FFI_KEY_CONSUMED_DEFAULT`]
/// (`false`). FFI paths that know the engine's consumption state
/// (`ime_process_key_v2`, `ime_process_key_ext_v2`, `ime_key_with_char_v2`)
/// overwrite `key_consumed` afterwards; paths without that state
/// (e.g. `ime_restore_to_raw_v2`) must still write the default explicitly —
/// never rely on the caller's pre-initialized value.
pub fn to_ffi_process_result_v2(
    result: TransformResult,
    encoding: crate::features::encoding::OutputEncoding,
) -> FfiProcessResult_v2 {
    let text_seq = result.new_text();
    let backspace_count = result.backspace_count();
    let encoded;
    let text: &[u8] = if encoding == crate::features::encoding::OutputEncoding::Unicode {
        text_seq.as_str().as_bytes()
    } else {
        encoded = crate::features::encoding::convert_to_encoding(text_seq.as_str(), encoding);
        &encoded
    };

    if text_seq.is_empty() && backspace_count == 0 {
        FfiProcessResult_v2 {
            text: std::ptr::null_mut(),
            backspace_count: 0,
            consumed: false,
            key_consumed: FFI_KEY_CONSUMED_DEFAULT,
        }
    } else {
        let ffi_str = to_ffi_bytes(text);
        FfiProcessResult_v2 {
            text: ffi_str,
            backspace_count,
            consumed: true,
            key_consumed: FFI_KEY_CONSUMED_DEFAULT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input_method_conversions() {
        let telex = FfiInputMethod::Telex;
        let id = to_input_method_id(telex);
        assert_eq!(id, InputMethodId::Telex);
        assert_eq!(from_input_method_id(id), telex);

        let vni = FfiInputMethod::Vni;
        let id = to_input_method_id(vni);
        assert_eq!(id, InputMethodId::Vni);
        assert_eq!(from_input_method_id(id), vni);
    }

    #[test]
    fn free_tone_round_trips_v2() {
        // true → EngineConfig → FfiConfig_v2 → EngineConfig should preserve true
        let ffi = FfiConfig_v2 {
            free_tone_enabled: true,
            ..Default::default()
        };
        let engine_cfg = to_engine_config_v2(&ffi);
        assert!(engine_cfg.free_tone_enabled, "true should round-trip");

        let ffi_back = from_engine_config_v2(&engine_cfg);
        assert!(
            ffi_back.free_tone_enabled,
            "true should survive back-conversion"
        );

        // false path
        let ffi_false = FfiConfig_v2 {
            free_tone_enabled: false,
            ..Default::default()
        };
        let cfg_false = to_engine_config_v2(&ffi_false);
        assert!(!cfg_false.free_tone_enabled, "false should round-trip");
    }

    #[test]
    fn test_to_ffi_process_result_v2_with_text() {
        let transform = TransformResult::new(
            crate::domain::entities::key_event::Action::Insert,
            crate::domain::value_objects::char_sequence::CharSequence::from("việt".to_string()),
        );

        let ffi_result = to_ffi_process_result_v2(
            transform,
            crate::features::encoding::OutputEncoding::Unicode,
        );
        assert!(!ffi_result.text.is_null());
        assert!(ffi_result.consumed);

        unsafe {
            let text = std::ffi::CStr::from_ptr(ffi_result.text).to_str().unwrap();
            assert_eq!(text, "việt");
            drop(std::ffi::CString::from_raw(ffi_result.text));
        }
    }

    #[test]
    fn test_to_ffi_process_result_v2_empty() {
        let transform = TransformResult::new(
            crate::domain::entities::key_event::Action::None,
            crate::domain::value_objects::char_sequence::CharSequence::empty(),
        );
        let ffi_result = to_ffi_process_result_v2(
            transform,
            crate::features::encoding::OutputEncoding::Unicode,
        );

        assert!(ffi_result.text.is_null());
        assert_eq!(ffi_result.backspace_count, 0);
        assert!(!ffi_result.consumed);
    }

    #[test]
    fn test_to_engine_config_v2_free_tone_and_skip_w() {
        let ffi = FfiConfig_v2 {
            free_tone_enabled: true,
            skip_w_shortcut: true,
            ..FfiConfig_v2::default()
        };
        let engine = to_engine_config_v2(&ffi);
        assert!(engine.free_tone_enabled);
        assert!(engine.skip_w_shortcut);
    }

    #[test]
    fn test_from_engine_config_v2_free_tone_and_skip_w() {
        let engine = EngineConfig {
            free_tone_enabled: true,
            skip_w_shortcut: true,
            ..EngineConfig::default()
        };
        let ffi = from_engine_config_v2(&engine);
        assert!(ffi.free_tone_enabled);
        assert!(ffi.skip_w_shortcut);
    }
}
