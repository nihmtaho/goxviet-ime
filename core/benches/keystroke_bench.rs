//! Keystroke latency: ns per key for a fixed Vietnamese word set.
//!
//! This is the bar pinned in `docs/CONSTRAINTS.md` (≤ 1.500 ns/key). It types
//! whole words rather than isolated keys because the English gate and the
//! restore ladder only run at word boundaries.

use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};
use goxviet_core::utils::{engine_with_method, type_word};

const WORDS: [&str; 8] = [
    "truongwf",
    "nguyeenx",
    "dduowngf",
    "vieetj",
    "khong",
    "nghieemj",
    "thuowng",
    "ddi",
];

fn keystroke_latency(c: &mut Criterion) {
    let mut group = c.benchmark_group("keystroke");
    group.throughput(Throughput::Elements(WORDS.len() as u64 * 9));

    for auto_restore in [false, true] {
        let label = if auto_restore {
            "word_autorestore_on"
        } else {
            "word_autorestore_off"
        };
        group.bench_function(label, |b| {
            let mut engine = engine_with_method(0);
            engine.set_english_auto_restore(auto_restore);
            b.iter(|| {
                let mut screen = 0usize;
                for word in WORDS {
                    screen += type_word(&mut engine, black_box(word)).len();
                }
                black_box(screen)
            });
        });
    }
    group.finish();
}

criterion_group!(benches, keystroke_latency);
criterion_main!(benches);
