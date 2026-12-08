//! Vietnamese corpus gate: every single Vietnamese word from
//! `tests/data/vietnamese_69k_pure.txt` must compose back to itself.
//!
//! The keystroke converter (`common::vn_word_to_telex`) is derived from the
//! deleted history implementation: emit each base key and its diacritic
//! modifier, `đ`'s stroke, then the tone key at the end of the word.
//!
//! The corpus mixes both tone-placement conventions (`khóa` modern, `khoá`
//! traditional). Each profile still compares exactly, but an open `oa`/`oe`/`uy`
//! rhyme may come back in the other convention without counting as a real
//! failure: both spellings are correct. The gate prints the real failures and
//! the convention-only ones apart, so 41 correct words do not eat the budget of
//! the 20 real ones.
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

/// The other accepted spelling of an open `oa`/`oe`/`uy` rhyme: modern puts
/// the tone on the second vowel (`hoà`), traditional on the first (`hòa`).
/// Closed rhymes and every other nucleus have one convention, so they return
/// `None` and stay exact.
fn alternate_tone_convention(word: &str) -> Option<String> {
    use goxviet_core::data::chars::{mark, parse_char, to_char};
    use goxviet_core::data::keys;

    let parsed: Vec<_> = word.chars().map(parse_char).collect::<Option<Vec<_>>>()?;
    let vowels: Vec<usize> = parsed
        .iter()
        .enumerate()
        .filter(|(_, p)| keys::is_vowel(p.key))
        .map(|(i, _)| i)
        .collect();
    if vowels.len() != 2 || vowels[1] != vowels[0] + 1 {
        return None;
    }
    if !matches!(
        (parsed[vowels[0]].key, parsed[vowels[1]].key),
        (keys::O, keys::A) | (keys::O, keys::E) | (keys::U, keys::Y)
    ) {
        return None;
    }
    // Open syllable only: a coda makes the position conventional.
    if parsed[vowels[1] + 1..]
        .iter()
        .any(|p| !keys::is_vowel(p.key))
    {
        return None;
    }
    let marked: Vec<usize> = vowels
        .iter()
        .copied()
        .filter(|&i| parsed[i].mark != mark::NONE)
        .collect();
    let [at] = marked.as_slice() else {
        return None; // no tone or two marks: nothing to move
    };
    let to = if *at == vowels[0] {
        vowels[1]
    } else {
        vowels[0]
    };
    let mut out = String::with_capacity(word.len());
    for (i, p) in parsed.iter().enumerate() {
        let mark_value = if i == *at {
            mark::NONE
        } else if i == to {
            parsed[*at].mark
        } else {
            p.mark
        };
        let ch = if p.stroke && p.key == keys::D {
            if p.caps {
                'Đ'
            } else {
                'đ'
            }
        } else if keys::is_vowel(p.key) {
            to_char(p.key, p.caps, p.tone, mark_value)?
        } else {
            goxviet_core::utils::key_to_char_ext(p.key, p.caps, false)?
        };
        out.push(ch);
    }
    Some(out)
}

/// The helper above is the measurement, so pin it: both spellings of an open
/// rhyme, and `None` for a closed one or a `u` glide after `q`.
#[test]
fn tone_convention_alternate_is_open_rhyme_only() {
    assert_eq!(
        alternate_tone_convention("khóa").as_deref(),
        Some("khoá"),
        "modern spelling gets the traditional alternate"
    );
    assert_eq!(
        alternate_tone_convention("khoá").as_deref(),
        Some("khóa"),
        "and the reverse"
    );
    assert_eq!(alternate_tone_convention("khỏe").as_deref(), Some("khoẻ"));
    assert_eq!(
        alternate_tone_convention("hoàn"),
        None,
        "closed rhyme is exact"
    );
    assert_eq!(
        alternate_tone_convention("quá"),
        None,
        "q glide is not a pair"
    );
    assert_eq!(alternate_tone_convention("hoa"), None, "no tone, same form");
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
        let mut convention_only = 0usize;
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
            if output == expected {
                continue;
            }
            let alternate = alternate_tone_convention(word).map(|mut w| {
                if profile.boundary {
                    w.push(' ');
                }
                w
            });
            if alternate.as_deref() == Some(output.as_str()) {
                convention_only += 1;
            } else {
                failures.push((word.clone(), output));
            }
        }

        let pass = total - failures.len();
        let rate = pass as f64 * 100.0 / total as f64;
        println!(
            "[{}] pass {}/{} = {:.2}% (real failures {}, convention-only {}, floor {:.2}%)",
            profile.label,
            pass,
            total,
            rate,
            failures.len(),
            convention_only,
            profile.floor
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
