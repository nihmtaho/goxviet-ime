//! English dictionary for auto-restore detection.
//!
//! The word list is `core/data/english_words.txt` (The Unlicense, public domain;
//! provenance in `english_words.SOURCE.txt`). Sorted at rest, so a lookup is a
//! binary search over a static slice — no heap allocation per call.
//!
//! Splitting the file into lines allocates once, on first use; the alternative
//! (a generated Rust array) would put 250k string literals in the object file.

use std::sync::LazyLock;

const WORDS_RAW: &str = include_str!("../../data/english_words.txt");
/// Hand-picked abbreviations no dictionary carries (`wwii`, `epsp`).
const EXTRA_RAW: &str = include_str!("../../data/english_extra.txt");

static WORDS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| WORDS_RAW.lines().filter(|l| !l.is_empty()).collect());

static EXTRA: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    EXTRA_RAW
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
});

/// Sorted word list, for callers that need to scan it (see `telex_doubles`).
pub fn words() -> &'static [&'static str] {
    &WORDS
}

/// Returns true if `text` matches a known English word (case-insensitive).
pub fn is_english_word(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let lower: std::borrow::Cow<str> = if text.bytes().all(|b| !b.is_ascii_uppercase()) {
        std::borrow::Cow::Borrowed(text)
    } else {
        std::borrow::Cow::Owned(text.to_lowercase())
    };
    WORDS.binary_search(&lower.as_ref()).is_ok() || EXTRA.iter().any(|w| *w == lower.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_words_are_known() {
        for word in ["view", "lists", "about", "keep", "this", "there"] {
            assert!(is_english_word(word), "{word}");
        }
    }

    #[test]
    fn lookup_ignores_case() {
        assert!(is_english_word("This"));
        assert!(is_english_word("VIEW"));
        assert!(is_english_word("Lists"));
    }

    #[test]
    fn vietnamese_syllables_are_not_english() {
        for word in ["qqqq", "nesu", "zzzz", "đc", "nguyeenx"] {
            assert!(!is_english_word(word), "{word}");
        }
    }

    #[test]
    fn list_is_sorted_and_large_enough() {
        assert!(WORDS.len() > 150_000, "only {} words", WORDS.len());
        assert!(WORDS.windows(2).all(|w| w[0] < w[1]), "list is not sorted");
    }
}
