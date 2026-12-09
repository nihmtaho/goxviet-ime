//! Performance benchmarks for clean architecture FFI API (v2)

use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};
use goxviet_core::{
    ime_create_engine_v2, ime_destroy_engine_v2, ime_free_string_v2, ime_process_key_v2,
    FfiProcessResult_v2, FfiStatusCode,
};
use std::ffi::c_void;
use std::os::raw::c_char;

/// Send one ASCII key through the v2 FFI and free the returned string.
///
/// Mirrors the platform keystroke path: `ime_process_key_v2` writes into an
/// out-parameter, and any allocated `text` must be freed with
/// `ime_free_string_v2`.
fn process_key(engine: *mut c_void, key: u8) {
    let mut result = FfiProcessResult_v2::default();
    let status = ime_process_key_v2(engine, key as c_char, &mut result);
    if status == FfiStatusCode::Success.to_c_int() && !result.text.is_null() {
        ime_free_string_v2(result.text);
    }
}

/// Benchmark single keystroke latency
fn bench_keystroke_latency(c: &mut Criterion) {
    let mut group = c.benchmark_group("keystroke_latency");
    group.throughput(Throughput::Elements(1));

    let engine = ime_create_engine_v2(std::ptr::null());

    group.bench_function("single_char_a", |b| {
        b.iter(|| process_key(black_box(engine), b'a'));
    });

    group.bench_function("tone_mark_s", |b| {
        b.iter(|| process_key(black_box(engine), b's'));
    });

    group.finish();
    ime_destroy_engine_v2(engine);
}

/// Benchmark engine lifecycle
fn bench_engine_lifecycle(c: &mut Criterion) {
    let mut group = c.benchmark_group("engine_lifecycle");

    group.bench_function("create_and_destroy", |b| {
        b.iter(|| {
            let engine = ime_create_engine_v2(std::ptr::null());
            ime_destroy_engine_v2(black_box(engine));
        });
    });

    group.finish();
}

/// Benchmark throughput
fn bench_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("throughput");
    group.sample_size(20);
    group.throughput(Throughput::Elements(6000)); // 1000 * "viets "

    let engine = ime_create_engine_v2(std::ptr::null());

    group.bench_function("1000x_viets", |b| {
        b.iter(|| {
            for _ in 0..1000 {
                for ch in "viets ".chars() {
                    process_key(engine, ch as u8);
                }
            }
        });
    });

    group.finish();
    ime_destroy_engine_v2(engine);
}

criterion_group!(
    benches,
    bench_keystroke_latency,
    bench_engine_lifecycle,
    bench_throughput,
);
criterion_main!(benches);
