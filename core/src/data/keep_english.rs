//! Short English words that Telex/VNI tone modifiers corrupt.
//! "as"→"á", "is"→"í", "of"→"ò", "has"→"hás" etc.
//! At SPACE boundary, check_and_restore_english_at_boundary restores these without phonotactic.

include!(concat!(env!("OUT_DIR"), "/keep_english.rs"));

/// Returns true if `word` is in the keep-English exception list.
pub fn is_keep_english(word: &str) -> bool {
    if word.is_ascii() {
        KEEP_ENGLISH
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(word))
    } else {
        // Preserve Unicode-lowercase behavior for callers outside the ASCII key path.
        KEEP_ENGLISH.contains(word.to_lowercase().as_str())
    }
}
