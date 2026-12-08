//! FFI API Facade
//!
//! C-compatible API using out parameter pattern for cross-platform compatibility.
//! All functions use `catch_unwind` to prevent panics crossing FFI boundary.

// Public Rust API is frozen at v3.0.0 ("no public API or ABI change"):
// these #[no_mangle] extern "C" exports must stay safe `pub extern "C" fn`
// because benches/integration tests call them without `unsafe`, and changing
// the Rust signature would be a public API break. Raw-pointer dereference
// safety is guaranteed at each call site by null checks + `catch_unwind`.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use super::conversions::*;
use crate::domain::entities::key_event::KeyEvent;
use crate::presentation::di::Container;
use std::ffi::{c_void, CString};
use std::os::raw::{c_char, c_int};

// ============================================================================
// FFI API v2 - Out Parameter Pattern (Swift-Safe)
// ============================================================================

use crate::presentation::ffi::types::{
    FfiConfig_v2, FfiProcessResult_v2, FfiShortcutExt_v2, FfiStatusCode, FfiVersionInfo,
};

/// Create engine with optional config (v2 API)
///
/// # Arguments
/// * `config` - Optional configuration (NULL for defaults)
///
/// # Returns
/// * Engine pointer on success
/// * NULL on failure
///
/// # Safety
/// Caller must call `ime_destroy_engine_v2()` to free
#[no_mangle]
pub extern "C" fn ime_create_engine_v2(config: *const FfiConfig_v2) -> *mut c_void {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    let result = catch_unwind(AssertUnwindSafe(|| {
        // Parse config or use default
        let container = if config.is_null() {
            Box::new(Container::new())
        } else {
            let ffi_config = unsafe { &*config };
            let engine_config = to_engine_config_v2(ffi_config);
            Box::new(Container::with_config(engine_config))
        };

        Box::into_raw(container) as *mut c_void
    }));

    match result {
        Ok(ptr) => ptr,
        Err(_) => std::ptr::null_mut(),
    }
}

/// Destroy engine (v2 API)
///
/// # Safety
/// Safe to pass NULL
#[no_mangle]
pub extern "C" fn ime_destroy_engine_v2(engine_ptr: *mut c_void) {
    if engine_ptr.is_null() {
        return;
    }

    let _ = std::panic::catch_unwind(|| unsafe {
        let _ = Box::from_raw(engine_ptr as *mut Container);
    });
}

/// Reset buffer state without destroying engine (preserves shortcuts and config)
///
/// Use this instead of destroy+recreate to clear the typing buffer.
///
/// # Safety
/// - `engine_ptr` must be valid Engine pointer from ime_create_engine_v2
#[no_mangle]
pub extern "C" fn ime_reset_buffer_v2(engine_ptr: *mut c_void) -> FfiStatusCode {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine_ptr.is_null() {
        return FfiStatusCode::ErrorInvalidArgument;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine_ptr as *const Container) };
        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        locked.reset_buffer();
        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status,
        Err(_) => FfiStatusCode::ErrorUnknown,
    }
}

/// Reset all state including word history (preserves shortcuts and config)
///
/// Use this instead of destroy+recreate when cursor moves, app switches, etc.
///
/// # Safety
/// - `engine_ptr` must be valid Engine pointer from ime_create_engine_v2
#[no_mangle]
pub extern "C" fn ime_reset_all_v2(engine_ptr: *mut c_void) -> FfiStatusCode {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine_ptr.is_null() {
        return FfiStatusCode::ErrorInvalidArgument;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine_ptr as *const Container) };
        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        locked.reset_all();
        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status,
        Err(_) => FfiStatusCode::ErrorUnknown,
    }
}

/// Process keystroke (v2 API - OUT PARAMETER)
///
/// # Arguments
/// * `engine_ptr` - Engine instance (must not be NULL)
/// * `key_char` - Character to process
/// * `out` - Output result (must not be NULL)
///
/// # Returns
/// * 0 (FFI_SUCCESS) on success
/// * <0 error code on failure
///
/// # Safety
/// - `engine_ptr` must be valid Engine pointer from ime_create_engine_v2
/// - `out` must be valid writable FfiProcessResult_v2 pointer
/// - Caller must free `out->text` with `ime_free_string_v2()`
#[no_mangle]
pub extern "C" fn ime_process_key_v2(
    engine_ptr: *mut c_void,
    key_char: c_char,
    out: *mut FfiProcessResult_v2,
) -> c_int {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    // Null checks
    if engine_ptr.is_null() {
        return FfiStatusCode::ErrorNullEngine.to_c_int();
    }
    if out.is_null() {
        return FfiStatusCode::ErrorNullOutput.to_c_int();
    }

    // Panic safety
    let result = catch_unwind(AssertUnwindSafe(|| {
        // Cast to Container
        let container = unsafe { &*(engine_ptr as *const Container) };

        // Convert ASCII char to macOS virtual keycode (legacy engine uses keycodes)
        let ascii = key_char as u8;
        let keycode = match crate::data::keys::from_ascii(ascii) {
            Some(kc) => kc,
            None => return FfiStatusCode::ErrorInvalidKey,
        };

        let key_event = KeyEvent::new(keycode, false, false, false, false);

        // Process through processor service (following v1 pattern)
        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());

        // Process key
        // NOTE: mirrors ime_process_key_ext_v2 — `process_key_ext` calls the same
        // engine entry point as `process_key` but also surfaces the engine's
        // FLAG_KEY_CONSUMED (flags & 0x01), which the platform needs to avoid
        // re-inserting a trigger key consumed by an immediate shortcut.
        let (transform_result, key_consumed) = match locked.process_key_ext(key_event) {
            Ok(result) => result,
            Err(_) => {
                return FfiStatusCode::ErrorProcessingFailed;
            }
        };

        // Convert to FFI result (v2)
        let ffi_result = to_ffi_process_result_v2(transform_result, locked.output_encoding());

        // Write to out parameter
        unsafe {
            (*out).text = ffi_result.text;
            (*out).backspace_count = ffi_result.backspace_count;
            (*out).consumed = ffi_result.consumed;
            (*out).key_consumed = key_consumed;
        }

        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status.to_c_int(),
        Err(_) => FfiStatusCode::ErrorPanic.to_c_int(),
    }
}

/// Process a key with extended modifiers (v2 API)
///
/// Like `ime_process_key_v2` but also passes caps, shift, ctrl modifiers
/// to the engine. Required for Shift+Backspace (delete word), correct
/// letter casing, and modifier-aware processing.
///
/// # Arguments
/// * `engine_ptr` - Engine instance (must not be NULL)
/// * `key_char` - ASCII character code
/// * `caps` - CapsLock active (for letter case)
/// * `shift` - Shift key pressed (for Shift+Backspace, symbol input)
/// * `ctrl` - Ctrl/Cmd/Alt pressed (bypasses IME)
/// * `out` - Output result (must not be NULL)
///
/// # Safety
/// - `engine_ptr` must be valid Engine pointer from ime_create_engine_v2
/// - `out` must be valid writable FfiProcessResult_v2 pointer
/// - Caller must free `out->text` with `ime_free_string_v2()`
#[no_mangle]
pub extern "C" fn ime_process_key_ext_v2(
    engine_ptr: *mut c_void,
    key_char: c_char,
    caps: bool,
    shift: bool,
    ctrl: bool,
    out: *mut FfiProcessResult_v2,
) -> c_int {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine_ptr.is_null() {
        return FfiStatusCode::ErrorNullEngine.to_c_int();
    }
    if out.is_null() {
        return FfiStatusCode::ErrorNullOutput.to_c_int();
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine_ptr as *const Container) };

        let ascii = key_char as u8;
        let keycode = match crate::data::keys::from_ascii(ascii) {
            Some(kc) => kc,
            None => return FfiStatusCode::ErrorInvalidKey,
        };

        let key_event = KeyEvent::with_caps(keycode, caps, shift, ctrl, false, false);

        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());

        let (transform_result, key_consumed) = match locked.process_key_ext(key_event) {
            Ok(r) => r,
            Err(_) => return FfiStatusCode::ErrorProcessingFailed,
        };

        let ffi_result = to_ffi_process_result_v2(transform_result, locked.output_encoding());

        unsafe {
            (*out).text = ffi_result.text;
            (*out).backspace_count = ffi_result.backspace_count;
            (*out).consumed = ffi_result.consumed;
            (*out).key_consumed = key_consumed;
        }

        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status.to_c_int(),
        Err(_) => FfiStatusCode::ErrorPanic.to_c_int(),
    }
}

/// Process a key event with an optional Unicode character (v2 API).
///
/// Used for Option-modified keys on macOS where keycode stays the same but
/// the Unicode character differs (e.g. Option+V → √).
///
/// # Arguments
/// * `engine_ptr` - Engine pointer from `ime_create_engine_v2`
/// * `key_char`   - ASCII keycode
/// * `caps`       - CapsLock active
/// * `shift`      - Shift pressed
/// * `ctrl`       - Ctrl/Cmd/Alt pressed
/// * `char_code`  - Actual Unicode codepoint (0 = use keycode mapping only)
/// * `out`        - Output (must not be NULL); free `text` with `ime_free_string_v2`
///
/// # Returns
/// 0 on success, negative on error
///
/// # Safety
/// `engine_ptr` and `out` must be valid non-null pointers.
#[no_mangle]
pub extern "C" fn ime_key_with_char_v2(
    engine_ptr: *mut c_void,
    key_char: c_char,
    caps: bool,
    shift: bool,
    ctrl: bool,
    char_code: u32,
    out: *mut FfiProcessResult_v2,
) -> c_int {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine_ptr.is_null() {
        return FfiStatusCode::ErrorNullEngine.to_c_int();
    }
    if out.is_null() {
        return FfiStatusCode::ErrorNullOutput.to_c_int();
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine_ptr as *const Container) };

        let ascii = key_char as u8;
        let keycode = match crate::data::keys::from_ascii(ascii) {
            Some(kc) => kc,
            None => return FfiStatusCode::ErrorInvalidKey,
        };

        let ch = if char_code > 0 {
            char::from_u32(char_code)
        } else {
            None
        };
        let key_event = KeyEvent::with_caps(keycode, caps, shift, ctrl, false, false);

        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());

        let (transform_result, key_consumed) = match locked.process_key_with_char(key_event, ch) {
            Ok(r) => r,
            Err(_) => return FfiStatusCode::ErrorProcessingFailed,
        };

        let ffi_result = to_ffi_process_result_v2(transform_result, locked.output_encoding());

        unsafe {
            (*out).text = ffi_result.text;
            (*out).backspace_count = ffi_result.backspace_count;
            (*out).consumed = ffi_result.consumed;
            (*out).key_consumed = key_consumed;
        }

        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status.to_c_int(),
        Err(_) => FfiStatusCode::ErrorPanic.to_c_int(),
    }
}

/// Get the engine configuration (v2 API)
///
/// # Safety
/// - `engine_ptr` must be a valid pointer from `ime_create_engine_v2`
/// - `out` must not be NULL
///
/// # Arguments
/// * `engine_ptr` - Engine instance (must not be NULL)
/// * `out` - Output config (must not be NULL)
///
/// # Returns
/// * 0 on success
/// * <0 on error
#[no_mangle]
pub extern "C" fn ime_get_config_v2(engine_ptr: *mut c_void, out: *mut FfiConfig_v2) -> c_int {
    // Null checks
    if engine_ptr.is_null() {
        return FfiStatusCode::ErrorNullEngine.to_c_int();
    }
    if out.is_null() {
        return FfiStatusCode::ErrorNullOutput.to_c_int();
    }

    let result = std::panic::catch_unwind(|| {
        let container = unsafe { &*(engine_ptr as *const Container) };

        // Get EngineConfig and convert directly to FfiConfig_v2
        let engine_config = container.get_config();
        let ffi_config_v2 = from_engine_config_v2(&engine_config);

        unsafe {
            *out = ffi_config_v2;
        }

        FfiStatusCode::Success
    });

    match result {
        Ok(status) => status.to_c_int(),
        Err(_) => FfiStatusCode::ErrorPanic.to_c_int(),
    }
}

/// Set engine configuration (v2 API)
///
/// # Safety
/// - `engine_ptr` must be a valid pointer from `ime_create_engine_v2`
/// - `config` must not be NULL
///
/// # Arguments
/// * `engine_ptr` - Engine instance (must not be NULL)
/// * `config` - New configuration (must not be NULL)
///
/// # Returns
/// * 0 on success
/// * <0 on error
#[no_mangle]
pub extern "C" fn ime_set_config_v2(engine_ptr: *mut c_void, config: *const FfiConfig_v2) -> c_int {
    // Null checks
    if engine_ptr.is_null() {
        return FfiStatusCode::ErrorNullEngine.to_c_int();
    }
    if config.is_null() {
        return FfiStatusCode::ErrorNullConfig.to_c_int();
    }

    let result = std::panic::catch_unwind(|| {
        let container = unsafe { &mut *(engine_ptr as *mut Container) };
        let ffi_config = unsafe { &*config };

        // Convert v2 config directly to EngineConfig
        let engine_config = to_engine_config_v2(ffi_config);
        container.update_config(engine_config);

        FfiStatusCode::Success
    });

    match result {
        Ok(status) => status.to_c_int(),
        Err(_) => FfiStatusCode::ErrorPanic.to_c_int(),
    }
}

/// Get version information (v2 API)
///
/// # Safety
/// - `out` must not be NULL
///
/// # Arguments
/// * `out` - Output version info (must not be NULL)
///
/// # Returns
/// * 0 on success
/// * <0 on error
#[no_mangle]
pub extern "C" fn ime_get_version_v2(out: *mut FfiVersionInfo) -> c_int {
    if out.is_null() {
        return FfiStatusCode::ErrorNullOutput.to_c_int();
    }

    unsafe {
        (*out).major = 3;
        (*out).minor = 0;
        (*out).patch = 0;
        (*out).api_version = 2;
    }

    FfiStatusCode::Success.to_c_int()
}

/// Free string allocated by Rust (v2 API)
///
/// # Safety
/// Safe to pass NULL
#[no_mangle]
pub extern "C" fn ime_free_string_v2(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = std::panic::catch_unwind(|| unsafe {
            let _ = CString::from_raw(ptr);
        });
    }
}

// ============================================================================
// Shortcut Management API (v2)
// ============================================================================

/// Add shortcut (v2 API)
///
/// # Arguments
/// * `engine` - Engine pointer
/// * `trigger` - Trigger text (UTF-8)
/// * `expansion` - Expansion text (UTF-8)
///
/// # Returns
/// * `FFI_STATUS_OK` on success
/// * `FFI_STATUS_INVALID_ARG` if NULL
/// * `FFI_STATUS_ALREADY_EXISTS` if trigger exists
///
/// # Safety
/// `trigger` and `expansion` must be valid UTF-8 C strings
#[no_mangle]
pub extern "C" fn ime_add_shortcut_v2(
    engine: *mut c_void,
    trigger: *const c_char,
    expansion: *const c_char,
) -> FfiStatusCode {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine.is_null() || trigger.is_null() || expansion.is_null() {
        return FfiStatusCode::ErrorInvalidArgument;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine as *const Container) };

        let trigger_str = match unsafe { std::ffi::CStr::from_ptr(trigger).to_str() } {
            Ok(s) => s,
            Err(_) => return FfiStatusCode::ErrorInvalidArgument,
        };

        let expansion_str = match unsafe { std::ffi::CStr::from_ptr(expansion).to_str() } {
            Ok(s) => s,
            Err(_) => return FfiStatusCode::ErrorInvalidArgument,
        };

        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        // Symbol-only triggers have no word boundary to wait for, so they must
        // fire the moment the buffer matches.
        use crate::features::shortcut::Shortcut;
        let shortcut = if trigger_str.chars().all(|c| !c.is_alphanumeric()) {
            Shortcut::immediate(trigger_str, expansion_str)
        } else {
            Shortcut::new(trigger_str, expansion_str)
        };
        if locked.add_shortcut_full(shortcut) {
            FfiStatusCode::Success
        } else {
            FfiStatusCode::ErrorAlreadyExists
        }
    }));

    match result {
        Ok(status) => status,
        Err(_) => FfiStatusCode::ErrorUnknown,
    }
}

/// Add a shortcut with extended fields: smart case, trigger condition, input method filter.
///
/// # Arguments
/// * `engine` - Engine pointer (must not be NULL)
/// * `ext` - Extended shortcut descriptor (must not be NULL)
///
/// # Returns
/// * `FfiStatusCode::Success` on success
/// * `FfiStatusCode::ErrorInvalidArgument` if any pointer is NULL or strings are invalid UTF-8
/// * `FfiStatusCode::ErrorAlreadyExists` if shortcut table is at capacity and trigger is new
///
/// # Safety
/// `engine` and `ext` must not be null. Pointer fields in `ext` must be valid null-terminated UTF-8.
#[no_mangle]
pub extern "C" fn ime_add_shortcut_ext_v2(
    engine: *mut c_void,
    ext: *const FfiShortcutExt_v2,
) -> FfiStatusCode {
    use crate::features::shortcut::{CaseMode, InputMethod, Shortcut, TriggerCondition};
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine.is_null() || ext.is_null() {
        return FfiStatusCode::ErrorInvalidArgument;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let ext_ref = unsafe { &*ext };

        if ext_ref.trigger.is_null() || ext_ref.replacement.is_null() {
            return FfiStatusCode::ErrorInvalidArgument;
        }

        let trigger_str = match unsafe { std::ffi::CStr::from_ptr(ext_ref.trigger).to_str() } {
            Ok(s) => s,
            Err(_) => return FfiStatusCode::ErrorInvalidArgument,
        };

        let replacement_str =
            match unsafe { std::ffi::CStr::from_ptr(ext_ref.replacement).to_str() } {
                Ok(s) => s,
                Err(_) => return FfiStatusCode::ErrorInvalidArgument,
            };

        let condition = match ext_ref.trigger_condition {
            1 => TriggerCondition::Immediate,
            _ => TriggerCondition::OnWordBoundary,
        };

        let case_mode = match ext_ref.case_mode {
            1 => CaseMode::Exact,
            _ => CaseMode::MatchCase,
        };

        let input_method = match ext_ref.input_method {
            1 => InputMethod::Telex,
            2 => InputMethod::Vni,
            _ => InputMethod::All,
        };

        let shortcut = Shortcut {
            trigger: trigger_str.to_lowercase(),
            replacement: Shortcut::validate_replacement(replacement_str),
            condition,
            case_mode,
            enabled: ext_ref.enabled,
            input_method,
        };

        let container = unsafe { &*(engine as *const crate::presentation::di::Container) };
        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        if locked.add_shortcut_full(shortcut) {
            FfiStatusCode::Success
        } else {
            FfiStatusCode::ErrorAlreadyExists
        }
    }));

    match result {
        Ok(status) => status,
        Err(_) => FfiStatusCode::ErrorUnknown,
    }
}

/// Remove shortcut (v2 API)
///
/// # Arguments
/// * `engine` - Engine pointer
/// * `trigger` - Trigger text (UTF-8)
///
/// # Returns
/// * `FFI_STATUS_OK` on success
/// * `FFI_STATUS_INVALID_ARG` if NULL
/// * `FFI_STATUS_NOT_FOUND` if trigger doesn't exist
///
/// # Safety
/// `trigger` must be valid UTF-8 C string
#[no_mangle]
pub extern "C" fn ime_remove_shortcut_v2(
    engine: *mut c_void,
    trigger: *const c_char,
) -> FfiStatusCode {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine.is_null() || trigger.is_null() {
        return FfiStatusCode::ErrorInvalidArgument;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine as *const Container) };
        let trigger_str = match unsafe { std::ffi::CStr::from_ptr(trigger).to_str() } {
            Ok(s) => s,
            Err(_) => return FfiStatusCode::ErrorInvalidArgument,
        };

        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        if locked.remove_shortcut(trigger_str) {
            FfiStatusCode::Success
        } else {
            FfiStatusCode::ErrorNotFound
        }
    }));

    match result {
        Ok(status) => status,
        Err(_) => FfiStatusCode::ErrorUnknown,
    }
}

/// Clear all shortcuts (v2 API)
///
/// # Safety
/// - `engine` must be a valid pointer from `ime_create_engine_v2` (or NULL,
///   which returns `ErrorInvalidArgument`)
#[no_mangle]
pub extern "C" fn ime_clear_shortcuts_v2(engine: *mut c_void) -> FfiStatusCode {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine.is_null() {
        return FfiStatusCode::ErrorInvalidArgument;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine as *const Container) };
        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        locked.clear_shortcuts();
        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status,
        Err(_) => FfiStatusCode::ErrorUnknown,
    }
}

/// Get shortcut count (v2 API)
///
/// # Safety
/// - `engine` must be a valid pointer from `ime_create_engine_v2` (or NULL,
///   which returns 0)
#[no_mangle]
pub extern "C" fn ime_shortcuts_count_v2(engine: *mut c_void) -> c_int {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine.is_null() {
        return 0;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine as *const Container) };
        let processor = container.processor_service();
        let locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        locked.shortcuts_count() as c_int
    }));

    result.unwrap_or_default()
}

/// Enable/disable shortcuts globally (v2 API)
///
/// # Safety
/// - `engine` must be a valid pointer from `ime_create_engine_v2` (or NULL,
///   which returns `ErrorInvalidArgument`)
#[no_mangle]
pub extern "C" fn ime_set_shortcuts_enabled_v2(
    engine: *mut c_void,
    enabled: bool,
) -> FfiStatusCode {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine.is_null() {
        return FfiStatusCode::ErrorInvalidArgument;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine as *const Container) };
        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        locked.set_shortcuts_enabled(enabled);
        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status,
        Err(_) => FfiStatusCode::ErrorUnknown,
    }
}

/// Restore current buffer to raw ASCII input (undo all Vietnamese transforms)
/// Returns the raw ASCII text with backspace count to replace current display.
///
/// # Safety
/// - `engine_ptr` must be valid Engine pointer from ime_create_engine_v2
/// - `out` must be valid writable FfiProcessResult_v2 pointer
/// - Caller must free `out->text` with `ime_free_string_v2()`
#[no_mangle]
pub extern "C" fn ime_restore_to_raw_v2(
    engine_ptr: *mut c_void,
    out: *mut FfiProcessResult_v2,
) -> c_int {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine_ptr.is_null() {
        return FfiStatusCode::ErrorNullEngine.to_c_int();
    }
    if out.is_null() {
        return FfiStatusCode::ErrorNullOutput.to_c_int();
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        let container = unsafe { &*(engine_ptr as *const Container) };
        let processor = container.processor_service();
        let mut locked = processor.lock().unwrap_or_else(|e| e.into_inner());
        let transform_result = locked.restore_to_raw();
        let ffi_result = to_ffi_process_result_v2(transform_result, locked.output_encoding());

        unsafe {
            // Invariant: ALL FOUR out-fields are written unconditionally.
            // Restore-to-raw never consumes the caller's key (the engine
            // merely replaces the displayed buffer with the original
            // keystrokes), so `key_consumed` gets the documented default
            // explicitly — the caller's pre-initialized value must not leak
            // through.
            (*out).text = ffi_result.text;
            (*out).backspace_count = ffi_result.backspace_count;
            (*out).consumed = ffi_result.consumed;
            (*out).key_consumed = FFI_KEY_CONSUMED_DEFAULT;
        }

        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status.to_c_int(),
        Err(_) => FfiStatusCode::ErrorPanic.to_c_int(),
    }
}

// ============================================================================
// Buffer Export and Word Restore API
// ============================================================================

/// Export the current displayed buffer as UTF-32 codepoints.
///
/// `out_buf` must be caller-allocated with at least `capacity` elements.
/// Returns the number of codepoints written, or -1 on error.
///
/// # Safety
/// - `engine` must be a valid pointer from `ime_create_engine_v2`
/// - `out_buf` must point to a writable array of at least `capacity` u32 values
#[no_mangle]
pub extern "C" fn ime_get_buffer_v2(engine: *mut c_void, out_buf: *mut u32, capacity: i64) -> i64 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if engine.is_null() || out_buf.is_null() || capacity <= 0 {
            return -1i64;
        }
        let container = unsafe { &*(engine as *const Container) };
        let chars = container.get_buffer_chars();
        let count = chars.len().min(capacity as usize);
        let buf_slice = unsafe { std::slice::from_raw_parts_mut(out_buf, count) };
        for (i, ch) in chars.iter().take(count).enumerate() {
            buf_slice[i] = *ch as u32;
        }
        count as i64
    }))
    .unwrap_or(-1i64)
}

/// Parse a Vietnamese word back into the engine buffer (for backspace-into-word).
///
/// `word` must be null-terminated UTF-8. Clears the current buffer and re-populates
/// it from `word` so that subsequent keystrokes continue from the restored state.
///
/// # Safety
/// - `engine` must be a valid pointer from `ime_create_engine_v2`
/// - `word` must be a valid null-terminated UTF-8 C string
#[no_mangle]
pub extern "C" fn ime_restore_word_v2(engine: *mut c_void, word: *const c_char) -> c_int {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if engine.is_null() {
            return FfiStatusCode::ErrorNullEngine.to_c_int();
        }
        if word.is_null() {
            return FfiStatusCode::ErrorInvalidArgument.to_c_int();
        }
        let container = unsafe { &mut *(engine as *mut Container) };
        let text = match unsafe { std::ffi::CStr::from_ptr(word) }.to_str() {
            Ok(s) => s,
            Err(_) => return FfiStatusCode::ErrorInvalidArgument.to_c_int(),
        };
        container.restore_word(text);
        FfiStatusCode::Success.to_c_int()
    }))
    .unwrap_or(FfiStatusCode::ErrorPanic.to_c_int())
}

// ============================================================================
// Input Method Config API (T6.2)
// ============================================================================

/// Load a data-driven InputMethodConfig from JSON (v2 API — Sprint D)
///
/// Accepts a JSON-encoded `InputMethodConfig` and updates the engine's
/// active input method. Based on KieuGo.ini pattern.
///
/// # JSON format
/// ```json
/// {"name":"telex","mappings":{"s":"tone_sac","f":"tone_huyen","dd":"stroke_d"}}
/// ```
///
/// # Safety
/// * `engine_ptr` must be valid and non-NULL
/// * `config_json` must point to at least `len` readable bytes
/// * Does NOT require NUL terminator — use raw pointer + length
#[no_mangle]
pub extern "C" fn ime_load_input_config_v2(
    engine_ptr: *mut c_void,
    config_json: *const u8,
    len: usize,
) -> FfiStatusCode {
    use crate::domain::entities::input_method_config::InputMethodConfig;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    if engine_ptr.is_null() || config_json.is_null() || len == 0 {
        return FfiStatusCode::ErrorInvalidArgument;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: caller guarantees config_json points to `len` bytes
        let bytes = unsafe { std::slice::from_raw_parts(config_json, len) };

        let config = match InputMethodConfig::from_json_bytes(bytes) {
            Ok(c) => c,
            Err(_) => return FfiStatusCode::ErrorParseError,
        };

        let container = unsafe { &mut *(engine_ptr as *mut Container) };
        container.load_input_config(config);
        FfiStatusCode::Success
    }));

    match result {
        Ok(status) => status,
        Err(_) => FfiStatusCode::ErrorPanic,
    }
}

#[cfg(test)]
mod api_tests {
    use super::*;
    use crate::presentation::ffi::types::FfiProcessResult_v2;

    unsafe fn make_engine() -> *mut std::ffi::c_void {
        ime_create_engine_v2(std::ptr::null())
    }

    #[test]
    fn test_ime_key_with_char_v2_plain_char() {
        unsafe {
            let engine = make_engine();
            let mut out = FfiProcessResult_v2::default();
            let status = ime_key_with_char_v2(engine, b'a' as i8, false, false, false, 0, &mut out);
            assert_eq!(status, 0, "should succeed");
            assert!(!out.key_consumed, "plain letter should not consume key");
            ime_destroy_engine_v2(engine);
        }
    }

    #[test]
    fn test_ime_get_buffer_v2_returns_zero_on_empty() {
        unsafe {
            let engine = make_engine();
            let mut buf = [0u32; 64];
            let count = ime_get_buffer_v2(engine, buf.as_mut_ptr(), 64);
            assert_eq!(count, 0, "empty buffer should return 0 codepoints");
            ime_destroy_engine_v2(engine);
        }
    }

    #[test]
    fn test_ime_process_key_ext_v2_key_consumed_false_for_letter() {
        unsafe {
            let engine = make_engine();
            let mut out = FfiProcessResult_v2::default();
            // 'a' key
            let status = ime_process_key_ext_v2(engine, b'a' as i8, false, false, false, &mut out);
            assert_eq!(status, 0);
            assert!(
                !out.key_consumed,
                "plain letter should not set key_consumed"
            );
            ime_destroy_engine_v2(engine);
        }
    }
}
