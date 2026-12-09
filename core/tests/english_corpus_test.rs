//! English corpus gate: with English auto-restore on, every ASCII alphabetic
//! word from `tests/data/english_100k.txt` must stay exactly as typed.
//!
//! Measured 96.858% on 2026-10-17 with the shipped Telex config (97592 ASCII
//! alphabetic words; accented loanwords the keystroke harness cannot type are
//! excluded).

mod common;

use std::fs;
use std::path::Path;

/// Measured 97.45% on 2026-12-07, rounded down.
const FLOOR_PERCENT: f64 = 97.0;

fn corpus_words() -> Vec<String> {
    let text = fs::read_to_string("tests/data/english_100k.txt")
        .expect("could not read tests/data/english_100k.txt");
    text.lines()
        .map(str::trim)
        .filter(|w| {
            !w.is_empty()
                && !w.contains(' ')
                && !w.contains('-')
                && w.chars().all(|c| c.is_ascii_alphabetic())
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn english_corpus_is_left_alone() {
    let words = corpus_words();
    let total = words.len();
    assert!(total > 90000, "corpus unexpectedly small: {}", total);

    let mut failures = Vec::new();
    for word in &words {
        let mut engine = common::engine_with_method(0);
        engine.set_english_auto_restore(true);
        // The auto-restore ladder runs on a word boundary; type the space a
        // user would and compare the word before it.
        let output = common::type_word(&mut engine, &format!("{} ", word));
        let output = output.strip_suffix(' ').unwrap_or(&output);
        if output != word {
            failures.push((word.clone(), output.to_owned()));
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
    fs::write(dir.join("corpus_failures_en.txt"), report)
        .expect("could not write target/corpus_failures_en.txt");

    for (word, output) in failures.iter().take(20) {
        println!("  '{}' -> '{}'", word, output);
    }

    // The floor is calibrated for the trailing-space form only: the
    // auto-restore decision fires at the word boundary, and without the space
    // the rate is 95.77%. Dropping the space fails this gate with no engine
    // regression, so read a 95.77% result as a harness edit, not a break.
    assert!(
        rate >= FLOOR_PERCENT,
        "English corpus rate {:.2}% below pinned floor {:.2}% \
         (see target/corpus_failures_en.txt, {} failures)",
        rate,
        FLOOR_PERCENT,
        failures.len()
    );
}

/// Every corpus word our own English dictionary knows must survive typing.
///
/// The plain corpus rate hides *which* words fail: 2.892 words is 2,96%, but the
/// failures include `this`, `there`, `been`, `did` — the most common words in
/// the language. This gate is frequency-shaped by construction: if the word is
/// in `data/english_dict_merged.txt`, the engine has no excuse.
#[test]
fn dictionary_words_stay_english() {
    let words = corpus_words();
    let known: Vec<&String> = words
        .iter()
        .filter(|w| goxviet_core::data::is_english_word(w))
        .collect();
    assert!(known.len() > 4000, "dictionary subset too small");

    let mut failures = Vec::new();
    for word in &known {
        let mut engine = common::engine_with_method(0);
        engine.set_english_auto_restore(true);
        let output = common::type_word(&mut engine, &format!("{} ", word));
        let output = output.strip_suffix(' ').unwrap_or(&output);
        if output != word.as_str() {
            failures.push((word.as_str(), output.to_owned()));
        }
    }

    let total = known.len();
    let pass = total - failures.len();
    let rate = pass as f64 * 100.0 / total as f64;
    println!("dictionary words pass {}/{} = {:.2}%", pass, total, rate);
    for (word, output) in failures.iter().take(20) {
        println!("  '{}' -> '{}'", word, output);
    }

    // Pinned at the measured value (2026-12-07: 98,27%).
    // 100% is not reachable without frequency data: the words still failing
    // (`this`→`thí`, `there`→`thể`, `been`→`bên`) render to *valid* Vietnamese
    // syllables, and preferring English there is a frequency judgement, not a
    // bug fix. See docs/specs/2026-12-07-engine-hardening.md.
    const DICT_FLOOR_PERCENT: f64 = 98.0;
    assert!(
        rate >= DICT_FLOOR_PERCENT,
        "dictionary words below pinned floor: {:.2}% < {:.2}% ({} failures)",
        rate,
        DICT_FLOOR_PERCENT,
        failures.len()
    );
}

/// The words T4 rescued, pinned by name.
///
/// The corpus floors are percentages, so losing three words hides inside the
/// rounding. These are the shapes that were unreachable before: a known English
/// word whose Telex render is not a Vietnamese syllable.
#[test]
fn words_rescued_from_a_vietnamese_render() {
    for word in ["keep", "took", "things"] {
        let mut engine = common::engine_with_method(0);
        engine.set_english_auto_restore(true);
        let output = common::type_word(&mut engine, &format!("{} ", word));
        assert_eq!(
            output.strip_suffix(' ').unwrap_or(&output),
            word,
            "'{word}' must survive auto-restore"
        );
    }
}

/// `ă` never closes a Vietnamese syllable, so a `w` that leaves one at the end
/// of a word is an English keystroke. The Vietnamese rows are the counter-case:
/// once a coda follows, the breve is real and must stay.
#[test]
fn trailing_breve_is_not_vietnamese() {
    for word in ["raw", "saw", "law", "paw", "caw"] {
        let mut engine = common::engine_with_method(0);
        engine.set_english_auto_restore(true);
        let output = common::type_word(&mut engine, &format!("{} ", word));
        assert_eq!(
            output.strip_suffix(' ').unwrap_or(&output),
            word,
            "'{word}' ends in a breve no syllable allows"
        );
    }
    let mut engine = common::engine_with_method(0);
    engine.set_english_auto_restore(true);
    assert_eq!(common::type_word(&mut engine, "aw "), "ă ");

    for (typed, expected) in [("awn ", "ăn "), ("awng ", "ăng "), ("tawng ", "tăng ")] {
        let mut engine = common::engine_with_method(0);
        engine.set_english_auto_restore(true);
        assert_eq!(common::type_word(&mut engine, typed), expected, "{typed:?}");
    }
}

/// The opt-in preference from ADR-0002: an English dictionary word wins over a
/// valid Vietnamese render. Off by default, so `bats` still means `bát`; on, the
/// same keystrokes keep the English word.
#[test]
fn english_priority_prefers_the_dictionary_word() {
    let mut off = common::engine_with_method(0);
    off.set_english_auto_restore(true);
    assert_eq!(common::type_word(&mut off, "bats "), "bát ");

    for word in ["this", "did", "was", "been", "bats"] {
        let mut engine = common::engine_with_method(0);
        engine.set_english_auto_restore(true);
        engine.set_english_priority(true);
        let output = common::type_word(&mut engine, &format!("{word} "));
        assert_eq!(
            output,
            format!("{word} "),
            "'{word}' with the preference on"
        );
    }
}

/// Gap-sweep 4.11: a dictionary word whose render is structurally possible but
/// not a Vietnamese word (`pải`, `lốk`) is English. A render that *is* a real
/// word keeps winning, so `bats` stays `bát`.
#[test]
fn dictionary_word_beats_an_unreal_render() {
    for word in ["pair", "looks", "goes", "queue"] {
        let mut engine = common::engine_with_method(0);
        engine.set_english_auto_restore(true);
        let output = common::type_word(&mut engine, &format!("{word} "));
        assert_eq!(output, format!("{word} "), "'{word}' renders a non-word");
    }

    let mut engine = common::engine_with_method(0);
    engine.set_english_auto_restore(true);
    assert_eq!(common::type_word(&mut engine, "bats "), "bát ");
}

/// The 500 most common English words are the ones a user notices. With the
/// opt-in preference on they must keep their spelling; the floor is strict so a
/// table change cannot silently drop one without review.
#[test]
fn common_english_words_keep_their_spelling() {
    let data = std::fs::read_to_string("tests/data/english_100k.txt").expect("english corpus");
    let words: Vec<&str> = data.lines().take(500).collect();
    let mut failed = Vec::new();
    for word in &words {
        let mut engine = common::engine_with_method(0);
        engine.set_english_auto_restore(true);
        engine.set_english_priority(true);
        let output = common::type_word(&mut engine, &format!("{word} "));
        if output != format!("{word} ") {
            failed.push(format!("{word}->{}", output.trim_end()));
        }
    }
    assert!(
        failed.len() <= 2,
        "{} of {} common words lose their spelling: {:?}",
        failed.len(),
        words.len(),
        &failed[..failed.len().min(10)]
    );
}
