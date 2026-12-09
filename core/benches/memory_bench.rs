//! Memory efficiency benchmarks for Vietnamese IME Core
//!
//! Measures memory usage and allocation patterns during typing compared to
//! the old Vec-based approach.
//!
//! Uses the v2 FFI interface (out-parameter + status codes) since the engine
//! is an opaque handle to the platform layer.

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use goxviet_core::{
    ime_create_engine_v2, ime_destroy_engine_v2, ime_free_string_v2, ime_process_key_v2,
    FfiConfig_v2, FfiProcessResult_v2, FfiStatusCode,
};
use std::ffi::c_void;
use std::os::raw::c_char;

/// ASCII codes for the keys used below (the v2 API maps ASCII → virtual key).
const KEY_BACKSPACE: u8 = 0x7F;
const KEY_ESC: u8 = 0x1B;
const KEY_SPACE: u8 = b' ';

/// Send one ASCII key through the v2 FFI and free the returned string.
///
/// Returns whether the call succeeded, so callers can `black_box` the result
/// and keep the work from being optimised away.
fn send_key(engine: *mut c_void, key: u8) -> bool {
    let mut result = FfiProcessResult_v2::default();
    let status = ime_process_key_v2(engine, key as c_char, &mut result);
    let success = status == FfiStatusCode::Success.to_c_int();
    if success && !result.text.is_null() {
        ime_free_string_v2(result.text);
    }
    success
}

/// Helper to type a string character by character
fn type_string(engine: *mut c_void, word: &str) -> bool {
    let mut success = true;
    for ch in word.chars() {
        success &= send_key(engine, ch as u8);
    }
    success
}

/// Create a fresh default-configured engine (equivalent to the old `ime_init`).
fn new_engine() -> *mut c_void {
    ime_create_engine_v2(std::ptr::null())
}

/// Create an engine with a custom config.
fn new_engine_with(config: &FfiConfig_v2) -> *mut c_void {
    ime_create_engine_v2(config)
}

/// Benchmark: Memory allocation patterns during normal typing
///
/// This simulates a realistic typing session with word boundaries.
/// The RawInputBuffer should have:
/// - Zero heap allocations during push/pop operations
/// - Auto-clear on word boundaries (space)
/// - Bounded memory usage regardless of session length
fn bench_memory_normal_typing(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_normal_typing");

    // Simulate typing words with varying lengths
    let words = vec![
        "xin", "chao", "vietnam", "tieng", "viet", "go", "nhanh", "hieu", "qua",
    ];

    group.bench_function("typing_with_spaces", |b| {
        b.iter(|| {
            let engine = new_engine();

            for word in &words {
                // Type each word
                black_box(type_string(engine, word));

                // Type space (triggers buffer clear)
                send_key(engine, KEY_SPACE);
            }

            ime_destroy_engine_v2(engine);
        });
    });

    group.finish();
}

/// Benchmark: Buffer operations under capacity
///
/// Tests push/pop performance when buffer stays under 64 elements.
/// Should be O(1) for all operations.
fn bench_memory_buffer_operations(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_buffer_ops");

    // Test different buffer sizes
    for size in [10, 30, 50, 63].iter() {
        group.bench_with_input(
            BenchmarkId::new("push_pop_cycle", size),
            size,
            |b, &size| {
                b.iter(|| {
                    let engine = new_engine();

                    // Push N characters
                    for i in 0..size {
                        let key = b'a' + (i % 26) as u8;
                        black_box(send_key(engine, key));
                    }

                    // Pop all characters via backspace
                    for _ in 0..size {
                        black_box(send_key(engine, KEY_BACKSPACE));
                    }

                    ime_destroy_engine_v2(engine);
                });
            },
        );
    }

    group.finish();
}

/// Benchmark: Buffer behavior at capacity
///
/// Tests performance when buffer reaches 64 elements (capacity).
/// Should gracefully handle overflow without performance degradation.
fn bench_memory_capacity_overflow(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_capacity_overflow");

    group.bench_function("overflow_64_to_80", |b| {
        b.iter(|| {
            let engine = new_engine();

            // Fill to capacity (64 chars)
            for i in 0..64 {
                let key = b'a' + (i % 26) as u8;
                black_box(send_key(engine, key));
            }

            // Push 16 more (triggers shift behavior)
            for i in 0..16 {
                let key = b'a' + (i % 26) as u8;
                black_box(send_key(engine, key));
            }

            ime_destroy_engine_v2(engine);
        });
    });

    group.finish();
}

/// Benchmark: Long editing session
///
/// Simulates a long typing session with multiple words and edits.
/// Tests that memory usage remains bounded over time.
fn bench_memory_long_session(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_long_session");

    group.bench_function("100_words_with_edits", |b| {
        b.iter(|| {
            let engine = new_engine();

            for _ in 0..100 {
                // Type "vietnam"
                black_box(type_string(engine, "vietnam"));

                // Do some backspaces (simulate corrections)
                for _ in 0..2 {
                    send_key(engine, KEY_BACKSPACE);
                }

                // Type "ese"
                black_box(type_string(engine, "ese"));

                // Space to commit word (clears buffer)
                send_key(engine, KEY_SPACE);
            }

            ime_destroy_engine_v2(engine);
        });
    });

    group.finish();
}

/// Benchmark: ESC restore functionality
///
/// Tests the memory efficiency of restoring raw input via ESC.
/// RawInputBuffer iterator should be zero-allocation.
fn bench_memory_esc_restore(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_esc_restore");

    let config = FfiConfig_v2 {
        esc_restore_enabled: true,
        ..FfiConfig_v2::default()
    };

    group.bench_function("restore_after_transforms", |b| {
        b.iter(|| {
            let engine = new_engine_with(&config);

            // Type "tooi" -> "tôi" (with transforms)
            black_box(type_string(engine, "tooi"));

            // ESC to restore (uses raw_input iteration)
            black_box(send_key(engine, KEY_ESC));

            ime_destroy_engine_v2(engine);
        });
    });

    group.finish();
}

/// Benchmark: Multiple word restoration
///
/// Tests backspace-after-space feature with word history.
/// Should efficiently restore previous words.
fn bench_memory_word_restoration(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_word_restoration");

    group.bench_function("restore_after_backspace", |b| {
        b.iter(|| {
            let engine = new_engine();

            // Type "xin"
            black_box(type_string(engine, "xin"));

            // Type space
            send_key(engine, KEY_SPACE);

            // Delete space to restore word
            black_box(send_key(engine, KEY_BACKSPACE));

            // Type "chao"
            black_box(type_string(engine, "chao"));

            ime_destroy_engine_v2(engine);
        });
    });

    group.finish();
}

/// Benchmark: Rapid backspace operations
///
/// Tests memory efficiency during rapid deletion.
/// RawInputBuffer should handle pop operations efficiently.
fn bench_memory_rapid_backspace(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_rapid_backspace");

    group.bench_function("type_and_delete_50_chars", |b| {
        b.iter(|| {
            let engine = new_engine();

            // Type 50 characters
            for i in 0..50 {
                let key = b'a' + (i % 26) as u8;
                send_key(engine, key);
            }

            // Delete all 50 characters rapidly
            for _ in 0..50 {
                black_box(send_key(engine, KEY_BACKSPACE));
            }

            ime_destroy_engine_v2(engine);
        });
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_memory_normal_typing,
    bench_memory_buffer_operations,
    bench_memory_capacity_overflow,
    bench_memory_long_session,
    bench_memory_esc_restore,
    bench_memory_word_restoration,
    bench_memory_rapid_backspace,
);

criterion_main!(benches);
