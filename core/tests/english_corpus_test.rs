//! English corpus gate: with English auto-restore on, every ASCII alphabetic
//! word from `tests/data/english_100k.txt` must stay exactly as typed.
//!
//! Measured 96.858% on 2026-10-17 with the shipped Telex config (97592 ASCII
//! alphabetic words; accented loanwords the keystroke harness cannot type are
//! excluded).

mod common;

use std::fs;
use std::path::Path;

/// Measured 96.858% on 2026-10-17, rounded down to the nearest 0.5%.
const FLOOR_PERCENT: f64 = 96.5;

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
