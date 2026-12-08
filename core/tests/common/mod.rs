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
    // A literal `oo` run is typed with one extra `o` (ADR-0003): `xoong` is
    // `xooong`. Telex `oo` alone is `ô`, so the third key is what keeps the
    // pair literal. `ô`/`ơ` do not count — only base `o` with no diacritic.
    let mut literal_o_run = 0u8;
    let mut run_is_first_vowel = false;
    let mut vowel_seen = false;
    let mut first_key = None;
    for (ordinal, c) in word.chars().enumerate() {
        // Panic rather than skip: a silent `continue` shortens the input and
        // the missing keys then read as an engine failure at the corpus gate.
        let Some(parsed) = parse_char(c) else {
            panic!("vn_word_to_telex: no key mapping for {:?} in {:?}", c, word);
        };
        if ordinal == 0 {
            first_key = Some(parsed.key);
        }
        let is_vowel = keys::is_vowel(parsed.key);
        // `gi` and `qu` carry a glide `i`/`u` that is part of the onset, not a
        // vowel run before the `oo` (`gioong` is `gi` + `oong`).
        let is_glide =
            ordinal == 1 && is_vowel && matches!(first_key, Some(keys::G) | Some(keys::Q));
        let is_literal_o = parsed.key == keys::O && parsed.tone == tone::NONE;
        if is_literal_o {
            if literal_o_run == 0 {
                run_is_first_vowel = !vowel_seen;
            }
            literal_o_run += 1;
        } else {
            literal_o_run = 0;
        }
        // Only the word's first vowel run needs the extra key: a later run sits
        // in a multi-syllable word (`kilooat`, `lacooc`) where the engine keeps
        // the literal `oo` already, and an extra `o` would leak as a third one.
        if literal_o_run == 2 && run_is_first_vowel {
            keys_out.push(keys::O);
        }
        keys_out.push(parsed.key);
        if is_vowel && !is_glide {
            vowel_seen = true;
        }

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
