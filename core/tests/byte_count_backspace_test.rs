//! Task 9 regression: backspace counts must derive from *char* counts clamped to
//! `u8::MAX` — never raw UTF-8 bytes, and never an unclamped `as u8` pre-cast
//! (which wraps at the 256 boundary: `256 as u8 == 0`).
//!
//! Sites under test (located by code, Phase 2 task 9 + final-review finding 1):
//! - `infrastructure/adapters/transformation/vietnamese_mark_adapter.rs`
//!   (`apply_mark` / `remove_mark`: `let backspace_count = text.len() as u8;`)
//! - `infrastructure/adapters/transformation/vietnamese_tone_adapter.rs`
//!   (`transform_syllable` / `clear_tone`:
//!   `original_text.chars().count() as u8` — unclamped, wraps at >= 256)
//! - `infrastructure/engine/shortcuts/mod.rs` (word-boundary shortcut glue:
//!   `Result::send(m.backspace_count as u8, &output)` — usize pre-cast)
//! - `presentation/ffi/conversions.rs` (`to_ffi_process_result_v2` — u8
//!   pass-through; the old `backspace_count as u8` pre-cast was removed there
//!   as a redundant cast, pinned here so it stays wrap-free)
//! - `features/shortcut.rs` (`try_match_for_method` — trigger backspace source
//!   is char count, not byte length)

use goxviet_core::domain::entities::{syllable::Syllable, tone::ToneType};
use goxviet_core::domain::ports::transformation::mark_transformer::{MarkTransformer, MarkType};
use goxviet_core::domain::ports::transformation::tone_transformer::{
    ToneStrategy, ToneTransformer,
};
use goxviet_core::domain::value_objects::{
    char_sequence::CharSequence, transformation::TransformResult,
};
use goxviet_core::features::shortcut::{Shortcut, ShortcutTable};
use goxviet_core::infrastructure::adapters::transformation::vietnamese_mark_adapter::VietnameseMarkAdapter;
use goxviet_core::infrastructure::adapters::transformation::vietnamese_tone_adapter::VietnameseToneAdapter;
use goxviet_core::presentation::ffi::api::ime_free_string_v2;
use goxviet_core::presentation::ffi::conversions::to_ffi_process_result_v2;

/// `apply_mark` must delete exactly the visible characters of the old text,
/// never more (UTF-8 bytes) — multi-byte Vietnamese text is the trap.
#[test]
fn apply_mark_backspace_counts_visible_chars_not_bytes() {
    // (label, text, mark, position, expected_visible_chars)
    let cases = &[
        (
            "ascii a -> circumflex",
            "a",
            MarkType::Circumflex,
            0,
            1usize,
        ),
        ("ẹ is 1 char but 3 bytes", "ẹ", MarkType::Circumflex, 0, 1),
        (
            "breve ă is 1 char but 2 bytes",
            "ă",
            MarkType::Circumflex,
            0,
            1,
        ),
        (
            "đá is 2 chars but 4 bytes",
            "đá",
            MarkType::Circumflex,
            1,
            2,
        ),
        (
            "nguyễn is 6 chars but 8 bytes",
            "nguyễn",
            MarkType::Horn,
            2,
            6,
        ),
    ];
    let adapter = VietnameseMarkAdapter::new();
    for &(label, text, mark, position, expected) in cases {
        let seq = CharSequence::from(text);
        let result = adapter.apply_mark(&seq, mark, position);
        assert!(result.is_modified(), "{label}: mark should transform");
        assert_eq!(
            result.backspace_count() as usize,
            expected,
            "{label}: backspace must equal visible char count, not UTF-8 bytes"
        );
        if seq.as_str().len() != seq.len() {
            assert_ne!(
                result.backspace_count() as usize,
                seq.as_str().len(),
                "{label}: backspace must not be the UTF-8 byte length"
            );
        }
    }
}

/// `remove_mark` follows the same char-count contract as `apply_mark`.
#[test]
fn remove_mark_backspace_counts_visible_chars_not_bytes() {
    // (label, text, position, expected_visible_chars)
    let cases = &[
        ("â is 1 char but 2 bytes", "â", 0usize, 1usize),
        ("ế is 1 char but 3 bytes", "ế", 0, 1),
        (
            "nguyễn: drop huyền on ễ, 6 chars but 8 bytes",
            "nguyễn",
            4,
            6,
        ),
    ];
    let adapter = VietnameseMarkAdapter::new();
    for &(label, text, position, expected) in cases {
        let seq = CharSequence::from(text);
        let result = adapter.remove_mark(&seq, position);
        assert!(result.is_modified(), "{label}: mark should be removable");
        assert_eq!(
            result.backspace_count() as usize,
            expected,
            "{label}: backspace must equal visible char count, not UTF-8 bytes"
        );
    }
}

/// Boundary of the unclamped `as u8` pre-cast: char counts 255 pass through,
/// 256/257 must clamp to 255 instead of wrapping (`256 as u8 == 0`,
/// `257 as u8 == 1`). Each row exercises both adapter sites (apply + remove).
#[test]
fn mark_backspace_clamps_at_u8_max_and_never_wraps() {
    // (char_len, expected_backspace)
    let cases = &[
        (254usize, 254u8), // below the boundary: untouched
        (255, 255),        // exact boundary: passes through
        (256, 255),        // first overflow: clamps, does NOT wrap to 0
        (257, 255),        // past boundary: clamps, does NOT wrap to 1
    ];
    let adapter = VietnameseMarkAdapter::new();
    for &(len, expected) in cases {
        // apply_mark target: 'a' + circumflex; filler is plain ASCII.
        let text = format!("a{}", "x".repeat(len - 1));
        let seq = CharSequence::from(text);
        let result = adapter.apply_mark(&seq, MarkType::Circumflex, 0);
        assert!(result.is_modified(), "apply_mark on {len} chars");
        assert_eq!(
            result.backspace_count(),
            expected,
            "apply_mark backspace on a {len}-char text must clamp at u8::MAX, not wrap"
        );

        // remove_mark target: same length, leading char carries a tone.
        let text = format!("â{}", "x".repeat(len - 1));
        let seq = CharSequence::from(text);
        let result = adapter.remove_mark(&seq, 0);
        assert!(result.is_modified(), "remove_mark on {len} chars");
        assert_eq!(
            result.backspace_count(),
            expected,
            "remove_mark backspace on a {len}-char text must clamp at u8::MAX, not wrap"
        );
    }
}

/// A long multi-byte text distinguishes the two failure modes: byte-derived
/// backspaces (200 chars / 598 bytes must stay 200, not clamp to 255) and
/// unclamped char casts (300 chars must clamp to 255, not wrap to 44).
#[test]
fn long_multibyte_backspace_is_char_based_then_clamped() {
    let adapter = VietnameseMarkAdapter::new();
    // (char_len, expected_backspace) — ASCII head at position 0 is transformable.
    let cases = &[(200usize, 200u8), (300, 255)];
    for &(len, expected) in cases {
        // 3 UTF-8 bytes per `ệ`, 1 visible char: bytes far exceed chars.
        let text = format!("a{}", "ệ".repeat(len - 1));
        assert_eq!(text.len(), 1 + 3 * (len - 1), "guard: bytes >> chars");
        let seq = CharSequence::from(text);
        let result = adapter.apply_mark(&seq, MarkType::Circumflex, 0);
        assert!(result.is_modified(), "apply_mark on {len} chars");
        assert_eq!(
            result.backspace_count(),
            expected,
            "{len}-char multi-byte text: char count {len} must drive backspaces\
             (clamped at 255), never the {}-byte length",
            1 + 3 * (len - 1)
        );
    }
}

/// Source pin at the word-boundary shortcut path: `ShortcutMatch::backspace_count`
/// (the usize fed into the `as u8` clamp at `engine/shortcuts/mod.rs`) is the
/// trigger's char count, not its UTF-8 byte length.
#[test]
fn shortcut_match_backspace_count_is_char_count_at_source() {
    let mut table = ShortcutTable::new();
    let trigger = "ệ".repeat(300); // 300 chars, 900 UTF-8 bytes
    assert!(
        table.add(Shortcut::new(&trigger, "X")),
        "long custom shortcut should register"
    );
    let m = table
        .try_match(&trigger, Some(' '), true)
        .expect("exact trigger must match");
    assert_eq!(
        m.backspace_count, 300,
        "shortcut backspace must be trigger char count (900 UTF-8 bytes would overshoot)"
    );
}

/// Pass-through pin for the FFI conversion site: a `u8` backspace reaching
/// `to_ffi_process_result_v2` is forwarded without any re-cast that could wrap
/// (the earlier `backspace_count as u8` pre-cast there was removed as
/// redundant — keep it that way).
#[test]
fn ffi_conversion_forwards_backspace_count_without_wrapping() {
    let ffi = to_ffi_process_result_v2(TransformResult::replace(u8::MAX, "ệ"));
    assert_eq!(ffi.backspace_count, u8::MAX, "255 must pass through intact");
    assert!(ffi.consumed);
    ime_free_string_v2(ffi.text);

    let ffi = to_ffi_process_result_v2(TransformResult::none());
    assert!(ffi.text.is_null(), "no-op must not allocate text");
    assert_eq!(ffi.backspace_count, 0);
}

// ── Tone adapter sites (`vietnamese_tone_adapter.rs` `transform_syllable` /
// `clear_tone`) — final-review finding 1.
//
// End-to-end driving through `Engine` is not possible at the boundary: the
// composition buffer flushes at syllable boundaries, so a 256-char syllable
// never reaches `apply_tone`. Pinned at the adapter level via the public
// `ToneTransformer` trait instead (same treatment as the mark-adapter rows).

fn tone_adapter() -> VietnameseToneAdapter {
    VietnameseToneAdapter::new(ToneStrategy::Modern)
}

/// `apply_tone` / `remove_tone` must delete exactly the visible chars of the
/// old syllable — multi-byte Vietnamese text is the trap.
#[test]
fn tone_backspace_counts_visible_chars_not_bytes() {
    let adapter = tone_adapter();
    // (label, initial, vowel, final, expected_visible_chars)
    let apply_cases = &[
        ("nam + sac (ascii)", "n", "a", "m", 3usize),
        ("nhâu + sac is 4 chars but 5 bytes", "nh", "âu", "", 4),
        ("ệ + sac is 1 char but 3 bytes", "", "ệ", "", 1),
        // 200 chars / 596 bytes: char count <= 255 must pass through as 200;
        // a byte-based clamp would wrongly report 255.
        ("200-char multibyte tail", "n", "a", &"ệ".repeat(198), 200),
    ];
    for &(label, initial, vowel, final_c, expected) in apply_cases {
        let syllable = Syllable::from_parts(initial, vowel, final_c, ToneType::Ngang);
        let result = adapter.apply_tone(&syllable, ToneType::Sac);
        assert!(result.is_modified(), "{label}: tone should transform");
        assert_eq!(
            result.backspace_count() as usize,
            expected,
            "{label}: backspace must equal visible char count, not UTF-8 bytes"
        );
    }

    let remove_cases = &[
        ("nhấu - tone is 4 chars but 5 bytes", "nh", "ấu", "", 4usize),
        ("mệ - tone is 2 chars but 4 bytes", "m", "ệ", "", 2),
    ];
    for &(label, initial, vowel, final_c, expected) in remove_cases {
        let syllable = Syllable::from_parts(initial, vowel, final_c, ToneType::Sac);
        let result = adapter.remove_tone(&syllable);
        assert!(result.is_modified(), "{label}: tone should be removable");
        assert_eq!(
            result.backspace_count() as usize,
            expected,
            "{label}: backspace must equal visible char count, not UTF-8 bytes"
        );
    }
}

/// Boundary of the unclamped `as u8` pre-cast at the tone sites: 255 passes
/// through, 256/257 must clamp to 255 instead of wrapping
/// (`256 as u8 == 0`, `257 as u8 == 1`).
#[test]
fn tone_backspace_clamps_at_u8_max_and_never_wraps() {
    // (char_len, expected_backspace)
    let cases = &[
        (254usize, 254u8), // below the boundary: untouched
        (255, 255),        // exact boundary: passes through
        (256, 255),        // first overflow: clamps, does NOT wrap to 0
        (257, 255),        // past boundary: clamps, does NOT wrap to 1
    ];
    let adapter = tone_adapter();
    for &(len, expected) in cases {
        // apply_tone: single-vowel syllable + ASCII final of len-1 chars.
        let syllable = Syllable::from_parts("", "a", "x".repeat(len - 1), ToneType::Ngang);
        let result = adapter.apply_tone(&syllable, ToneType::Huyen);
        assert!(result.is_modified(), "apply_tone on {len} chars");
        assert_eq!(
            result.backspace_count(),
            expected,
            "apply_tone backspace on a {len}-char syllable must clamp at u8::MAX, not wrap"
        );

        // remove_tone: same shape with a carried mark.
        let syllable = Syllable::from_parts("", "á", "x".repeat(len - 1), ToneType::Sac);
        let result = adapter.remove_tone(&syllable);
        assert!(result.is_modified(), "remove_tone on {len} chars");
        assert_eq!(
            result.backspace_count(),
            expected,
            "remove_tone backspace on a {len}-char syllable must clamp at u8::MAX, not wrap"
        );
    }
}
