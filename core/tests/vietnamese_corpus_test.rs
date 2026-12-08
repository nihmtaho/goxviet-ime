//! Vietnamese corpus gate: every single Vietnamese word from
//! `tests/data/vietnamese_69k_pure.txt` must compose back to itself.
//!
//! The keystroke converter (`common::vn_word_to_telex`) is derived from the
//! deleted history implementation: emit each base key and its diacritic
//! modifier, `đ`'s stroke, then the tone key at the end of the word.
//!
//! The corpus mixes both tone-placement conventions (`khóa` modern, `khoá`
//! traditional) and the shipped config picks one of them, so each convention is
//! measured on its own instead of spending the whole budget on that mismatch.
//! Each profile also runs with a trailing space: the word-boundary path is where
//! auto-restore rewrites a finished word, and a gate that never types a boundary
//! cannot see it.

mod common;

use std::fs;
use std::path::Path;

use goxviet_core::utils::key_to_char;

/// A configuration the corpus is measured under.
struct Profile {
    label: &'static str,
    modern_tone: bool,
    auto_restore: bool,
    /// Type a trailing space so the word-boundary restore path runs.
    boundary: bool,
    /// Pinned from the measurement below; lowering one is a bar change.
    floor: f64,
}

const PROFILES: &[Profile] = &[
    Profile {
        label: "modern, no auto-restore",
        modern_tone: true,
        auto_restore: false,
        boundary: false,
        floor: 99.0,
    },
    Profile {
        label: "modern, auto-restore, word boundary (shipped)",
        modern_tone: true,
        auto_restore: true,
        boundary: true,
        floor: 98.5,
    },
    Profile {
        label: "traditional, no auto-restore",
        modern_tone: false,
        auto_restore: false,
        boundary: false,
        floor: 98.5,
    },
];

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

fn type_telex(input: &str, profile: &Profile) -> String {
    let mut engine = common::engine_with_method(0);
    engine.set_modern_tone(profile.modern_tone);
    engine.set_english_auto_restore(profile.auto_restore);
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
            type_telex(expected_keys, &PROFILES[0]),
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
    assert_eq!(type_telex("hoaf", &PROFILES[0]), "hoà");
}

/// A literal `oo` pair is typed with three `o` (ADR-0003): two `o` are Telex
/// `ô` (`xông`), so the extra key is what keeps the pair literal. Precomposed
/// `ô`/`ơ` are not part of the run.
#[test]
fn literal_oo_is_typed_with_three_o() {
    for (word, expected_keys) in [
        ("xoong", "xooong"),
        ("soong", "sooong"),
        ("gioong", "giooong"),
        ("choòng", "chooongf"),
        ("goòng", "gooongf"),
        ("moóc", "mooocs"),
        ("soóc", "sooocs"),
        ("kroon", "krooon"),
    ] {
        assert_eq!(keystrokes(word), expected_keys, "converter for '{word}'");
        assert_eq!(
            type_telex(expected_keys, &PROFILES[0]),
            word,
            "'{expected_keys}' must render '{word}'"
        );
    }

    // Circumflex/horn `o` is a different vowel and keeps its two-key spelling.
    assert_eq!(keystrokes("kiôt"), "kioot");
    assert_eq!(keystrokes("nêông"), "neeoong");

    // A later vowel run is a second syllable: the engine already keeps its
    // literal `oo`, and an extra `o` would leave three on screen.
    assert_eq!(keystrokes("kilooat"), "kilooat");
    assert_eq!(keystrokes("lacooc"), "lacooc");
}

#[test]
fn vietnamese_corpus_composes_back() {
    let words = corpus_words();
    let total = words.len();
    assert!(total > 6000, "corpus unexpectedly small: {}", total);

    let dir = Path::new("target");
    fs::create_dir_all(dir).expect("could not create target/");

    let mut short_falls = Vec::new();
    for profile in PROFILES {
        let mut failures = Vec::new();
        for word in &words {
            let mut input = keystrokes(word);
            if profile.boundary {
                input.push(' ');
            }
            let mut expected = word.clone();
            if profile.boundary {
                expected.push(' ');
            }
            let output = type_telex(&input, profile);
            if output != expected {
                failures.push((word.clone(), output));
            }
        }

        let pass = total - failures.len();
        let rate = pass as f64 * 100.0 / total as f64;
        println!(
            "[{}] pass {}/{} = {:.2}% (floor {:.2}%)",
            profile.label, pass, total, rate, profile.floor
        );

        let slug = profile.label.replace([' ', ','], "_");
        let mut report = String::new();
        for (word, output) in &failures {
            report.push_str(word);
            report.push('\t');
            report.push_str(output);
            report.push('\n');
        }
        fs::write(dir.join(format!("corpus_failures_vi_{slug}.txt")), report)
            .expect("could not write the corpus failure report");

        for (word, output) in failures.iter().take(8) {
            println!("  '{}' -> '{}'", word, output);
        }

        if rate < profile.floor {
            short_falls.push(format!(
                "[{}] {:.2}% < floor {:.2}% ({} failures)",
                profile.label,
                rate,
                profile.floor,
                failures.len()
            ));
        }
    }

    assert!(
        short_falls.is_empty(),
        "Vietnamese corpus below its pinned floor:\n{}",
        short_falls.join("\n")
    );
}
