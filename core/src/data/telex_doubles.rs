//! English words whose raw Telex spelling contains a doubled letter (`oo`, `ee`,
//! `ss`, ...) — the shape the engine's double-key revert handles specially.
//!
//! This used to be a 10k-entry static array. It is a property of the dictionary,
//! so it is answered from the dictionary instead: an English word *with* a
//! doubled letter. No second list to keep in sync, and the lookup costs the same
//! binary search the dictionary already does.
//!
//! Deliberately not "or a word one keystroke away": `taa` undoubles to `ta`, and
//! treating that as English evidence costs the Vietnamese `tâ` (golden entry).

/// True when `text` is an English word that contains two identical letters in a
/// row, case-insensitively.
pub fn contains_case_insensitive(text: &str) -> bool {
    if text.is_empty() || !crate::data::is_english_word(text) {
        return false;
    }
    let bytes = text.as_bytes();
    bytes
        .windows(2)
        .any(|pair| pair[0].eq_ignore_ascii_case(&pair[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubled_english_words_match() {
        for word in ["keep", "book", "coffee", "address", "class"] {
            assert!(contains_case_insensitive(word), "{word}");
        }
    }

    #[test]
    fn single_letter_words_do_not_match() {
        for word in ["guns", "test", "cowan", "epsp", "taa"] {
            assert!(!contains_case_insensitive(word), "{word}");
        }
    }

    #[test]
    fn case_is_ignored() {
        assert!(contains_case_insensitive("KEEP"));
        assert!(contains_case_insensitive("Coffee"));
    }
}
