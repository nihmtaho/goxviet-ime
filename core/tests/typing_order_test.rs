//! Typing-order invariance: the order a user presses the tone key in must not
//! change the word.
//!
//! Order dependence is the engine's most expensive bug class — `cunxg` vs
//! `cungx`, `banwfg` vs `bafnng` — and a table of fixed inputs cannot catch it.
//! This test takes a canonical Telex spelling, moves the tone key to every
//! position after the first vowel, and asserts the rendered word never changes.

mod common;

use goxviet_core::utils::{engine_with_method, type_word};

/// Canonical Telex spellings, one per tone and per rhyme shape.
const WORDS: &[&str] = &[
    "truongwf", // trường, tone after the coda
    "nguyeenx", // nguyễn, triple vowel + coda
    "dduowngf", // đường, horn pair
    "vieetj",   // việt, circumflex + stop coda
    "nghieemj", // nhiệm
    "thuowng",  // thương, no tone
    "khong",    // không, no tone
    "ddi",      // đi, stroke
    "cungx",    // cũng
    "hoaf",     // hoà, open oa
    "quas",     // quá
    "gias",     // giá, gi onset
    "tieengs",  // tiếng
    "moojt",    // một, oo + stop coda
    "aw",       // ă, breve only
    "cos",      // có, single vowel
    "bas",      // bá
    "theer",    // thể
    "nhw",      // như, w as vowel
    "dduwowcj", // được
];

/// Words where a moved modifier is known to change the result today. Each entry
/// is a real gap; remove one when it starts passing.
///
/// One mechanism is left, in two shapes: the modifier arrives after the
/// consonant that already closes the render — the tone before the coda
/// (`truonfgw`) or the horn `w` after it (`thuonwg`) — so the intermediate shape
/// is invalid and is restored to raw before the modifier can apply. The
/// 25-vector group E in `.docs/features/core-engine/gap-review-2026-12-07.html`
/// — tone before the vowel pair — is fixed: `vijeet`, `tiseeng`, `usee` render.
const KNOWN_ORDER_GAPS: &[&str] = &["truonfgw", "thuonwg"];

fn tone_positions(word: &str) -> Option<usize> {
    const TONE_KEYS: [char; 5] = ['s', 'f', 'r', 'x', 'j'];
    let last = word.chars().last()?;
    if !TONE_KEYS.contains(&last) {
        return None;
    }
    Some(word.len() - last.len_utf8())
}

fn first_vowel_byte(word: &str) -> Option<usize> {
    word.char_indices()
        .find(|(_, c)| "aeiouy".contains(*c))
        .map(|(i, _)| i)
}

fn render(input: &str) -> String {
    let mut engine = engine_with_method(0);
    type_word(&mut engine, input)
}

fn moved_variants(word: &str) -> Vec<String> {
    let Some(tone_at) = tone_positions(word) else {
        return Vec::new();
    };
    let (body, _tone) = word.split_at(tone_at);
    let Some(vowel) = first_vowel_byte(body) else {
        return Vec::new();
    };
    // A tone key before the first vowel is not a valid Telex order, so start
    // right after it and stop before the body's end (end == canonical).
    (vowel + 1..body.len())
        .filter(|&at| body.is_char_boundary(at))
        .map(|at| format!("{}{}{}", &body[..at], &word[tone_at..], &body[at..]))
        .collect()
}

/// Move the `w` key to every position after the first vowel. Telex writes the
/// horn/breve modifier in any order relative to the vowel it lands on
/// (`truongwf` / `truowngf`), and the render must not change.
fn w_moved_variants(word: &str) -> Vec<String> {
    let Some(w_at) = word.rfind('w') else {
        return Vec::new();
    };
    let body = format!("{}{}", &word[..w_at], &word[w_at + 1..]);
    let Some(vowel) = first_vowel_byte(&body) else {
        return Vec::new();
    };
    (vowel + 1..body.len())
        .filter(|&at| body.is_char_boundary(at))
        // Two `w` keys in a row are not a Telex order for horn/breve.
        .filter(|&at| !body[..at].ends_with('w') && !body[at..].starts_with('w'))
        .map(|at| format!("{}{}w{}", &body[..at], "", &body[at..]))
        .collect()
}

#[test]
fn tone_before_the_vowel_pair_still_renders() {
    // Group E of the gap review: the tone key lands before the pair is complete.
    // The circumflex closes `uê`, `iê`, `yê`, `uô`, `uâ` and the tone moves to
    // the vowel that carries the main stress. The last three rows pin the
    // blocking rule: `aô`, `oâ`, `oê` are not Vietnamese diphthongs, so the
    // second vowel stays a literal letter.
    let cases: &[(&str, &str)] = &[
        ("usee", "uế"),
        ("husee", "huế"),
        ("tusee", "tuế"),
        ("isee", "iế"),
        ("tisee", "tiế"),
        ("kisee", "kiế"),
        ("usoo", "uố"),
        ("musoo", "muố"),
        ("cusoo", "cuố"),
        ("mufaa", "muầ"),
        ("vijeet", "việt"),
        ("tiseeng", "tiếng"),
        ("nghijeem", "nghiệm"),
        ("nguxyeen", "nguyễn"),
        ("nguyxeen", "nguyễn"),
        ("tafoo", "tàoo"),
        ("tefoo", "tèoo"),
        ("tofaa", "toàa"),
        ("tofee", "toèe"),
    ];
    for &(input, expected) in cases {
        assert_eq!(render(input), expected, "'{input}'");
    }
}
#[test]
fn tone_key_position_does_not_change_the_word() {
    let mut failures = Vec::new();
    let mut checked = 0usize;

    for word in WORDS {
        let expected = render(word);
        for variant in moved_variants(word)
            .into_iter()
            .chain(w_moved_variants(word))
        {
            checked += 1;
            let got = render(&variant);
            if got != expected {
                failures.push(format!(
                    "{} (from {}) -> {}, want {}",
                    variant, word, got, expected
                ));
            }
        }
    }

    println!(
        "checked {checked} order variants across {} words",
        WORDS.len()
    );
    for failure in failures.iter().take(20) {
        println!("  {failure}");
    }

    let unexplained: Vec<&String> = failures
        .iter()
        .filter(|f| {
            let variant = f.split(' ').next().unwrap_or("");
            !KNOWN_ORDER_GAPS.contains(&variant)
        })
        .collect();

    assert!(
        unexplained.is_empty(),
        "{} order variants change the word:\n{}",
        unexplained.len(),
        unexplained
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}
