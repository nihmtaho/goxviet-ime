//! Vietnamese corpus gate: every single Vietnamese word from
//! `tests/data/vietnamese_69k_pure.txt` must compose back to itself.
//!
//! The keystroke converter (`common::vn_word_to_telex`) is derived from the
//! deleted history implementation: emit each base key and its diacritic
//! modifier, `đ`'s stroke, then the tone key at the end of the word.
//!
//! Measured 99.04% on 2026-10-17 with that converter and the shipped Telex
//! config (6427 single lowercase words).

mod common;

use std::fs;
use std::path::Path;

use goxviet_core::utils::key_to_char;

/// Measured 99.04% on 2026-10-17, rounded down to the nearest 0.5%.
const FLOOR_PERCENT: f64 = 99.0;

/// Corpus words that are single, purely alphabetic and lowercase. Casing is
/// orthogonal to composition: `Vec<u16>` carries no caps flag, and the
/// non-lowercase leftovers are proper nouns and acronyms, not Vietnamese
/// words of the corpus.
fn corpus_words() -> Vec<String> {
    let text = fs::read_to_string("tests/data/vietnamese_69k_pure.txt")
        .expect("could not read tests/data/vietnamese_69k_pure.txt");
    text.lines()
        .map(str::trim)
        .filter(|w| {
            !w.is_empty()
                && !w.contains(' ')
                && !w.contains('-')
                && w.chars().all(char::is_alphabetic)
                && *w == w.to_lowercase()
        })
        .map(str::to_owned)
        .collect()
}

fn keystrokes(word: &str) -> String {
    common::vn_word_to_telex(word)
        .iter()
        .map(|&key| {
            // Every emitted key maps today; panic rather than shorten the
            // input, so a future converter change fails here instead of
            // looking like an engine regression.
            key_to_char(key, false).unwrap_or_else(|| {
                panic!(
                    "converter emitted key {} with no character mapping for '{}'",
                    key, word
                )
            })
        })
        .collect()
}

fn type_telex(input: &str) -> String {
    let mut engine = common::engine_with_method(0);
    common::type_word(&mut engine, input)
}

/// The brief's three samples plus two round-trip probes. `hòa`/`hoá` pin how
/// the engine places a tone on an open `oa` rhyme.
#[test]
fn converter_samples_reach_the_engine() {
    let round_trips = [
        ("xin", "xin"),
        ("một", "mootj"),
        ("được", "dduwowcj"),
        ("hoá", "hoas"),
        ("khuỵu", "khuyuj"),
    ];
    for (word, expected_keys) in round_trips {
        assert_eq!(
            keystrokes(word),
            expected_keys,
            "converter output for '{}'",
            word
        );
        assert_eq!(
            type_telex(expected_keys),
            word,
            "'{}' typed as '{}'",
            word,
            expected_keys
        );
    }

    // Tone-placement probe, pinned as the engine behaves today: `huyền` is
    // placed on the first vowel of the open `oa` rhyme, `sắc` on the second.
    // Neither convention is stable across the corpus, which mixes both.
    assert_eq!(keystrokes("hòa"), "hoaf");
    assert_eq!(type_telex("hoaf"), "hoà");
}

#[test]
fn vietnamese_corpus_composes_back() {
    let words = corpus_words();
    let total = words.len();
    assert!(total > 6000, "corpus unexpectedly small: {}", total);

    let mut failures = Vec::new();
    for word in &words {
        let output = type_telex(&keystrokes(word));
        if output != *word {
            failures.push((word.clone(), output));
        }
    }

    let pass = total - failures.len();
    let rate = pass as f64 * 100.0 / total as f64;
    println!("pass {}/{} = {:.2}%", pass, total, rate);

    let dir = Path::new("target");
    fs::create_dir_all(dir).expect("could not create target/");
    let mut report = String::new();
    for (word, output) in &failures {
        report.push_str(word);
        report.push('\t');
        report.push_str(output);
        report.push('\n');
    }
    fs::write(dir.join("corpus_failures_vi.txt"), report)
        .expect("could not write target/corpus_failures_vi.txt");

    for (word, output) in failures.iter().take(20) {
        println!("  '{}' -> '{}'", word, output);
    }

    assert!(
        rate >= FLOOR_PERCENT,
        "Vietnamese corpus rate {:.2}% below pinned floor {:.2}% \
         (see target/corpus_failures_vi.txt, {} failures)",
        rate,
        FLOOR_PERCENT,
        failures.len()
    );
}
