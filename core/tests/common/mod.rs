//! Shared harness for integration tests.
#![allow(dead_code)]
// Not every test file uses every runner.
#![allow(unused_imports)]
pub use goxviet_core::utils::{
    engine_with_method, telex, telex_auto_capitalize, telex_auto_restore, telex_traditional,
    type_word, vni, vni_traditional,
};

/// Type a Vietnamese word as Telex key codes.
///
/// Derived from the deleted history implementation: for each character emit
/// its base key, then the diacritic modifier, then `đ`'s stroke; the tone key
/// is held back and appended at the end of the word. The engine moves a tone
/// typed mid-word to its own placement and rejects some rhymes when the tone
/// arrives before the final vowel (`khuỵu`), so the suffixed order is the one
/// that round-trips; see `vietnamese_corpus_test.rs` for the pinned samples.
pub fn vn_word_to_telex(word: &str) -> Vec<u16> {
    use goxviet_core::data::chars::{mark, parse_char, tone};
    use goxviet_core::data::keys;

    let mut keys_out = Vec::with_capacity(word.len() + word.len() / 2);
    let mut tone_key = None;
    for c in word.chars() {
        // Panic rather than skip: a silent `continue` shortens the input and
        // the missing keys then read as an engine failure at the corpus gate.
        let Some(parsed) = parse_char(c) else {
            panic!("vn_word_to_telex: no key mapping for {:?} in {:?}", c, word);
        };
        keys_out.push(parsed.key);

        let modifier = match (parsed.key, parsed.tone) {
            (keys::A, tone::CIRCUMFLEX) => Some(keys::A),
            (keys::A, tone::HORN) => Some(keys::W),
            (keys::E, tone::CIRCUMFLEX) => Some(keys::E),
            (keys::O, tone::CIRCUMFLEX) => Some(keys::O),
            (keys::O, tone::HORN) => Some(keys::W),
            (keys::U, tone::HORN) => Some(keys::W),
            _ => None,
        };
        if let Some(k) = modifier {
            keys_out.push(k);
        }

        if parsed.stroke {
            keys_out.push(keys::D);
        }

        if tone_key.is_none() {
            tone_key = match parsed.mark {
                mark::SAC => Some(keys::S),
                mark::HUYEN => Some(keys::F),
                mark::HOI => Some(keys::R),
                mark::NGA => Some(keys::X),
                mark::NANG => Some(keys::J),
                _ => None,
            };
        }
    }
    keys_out.extend(tone_key);
    keys_out
}
