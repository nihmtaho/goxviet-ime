//! Vietnamese phonology tables.
//!
//! One place for the initials, finals and rhymes the validator accepts, expressed
//! as the base keys they are typed with (modifiers are checked separately, see
//! `MODIFIER_REQUIRED`). Anything that has to know Vietnamese syllable shape
//! reads it from here.

use crate::data::keys;

/// Single consonants that may open a syllable.
pub const VALID_INITIALS_1: &[u16] = &[
    keys::B,
    keys::C,
    keys::D,
    keys::G,
    keys::H,
    keys::K,
    keys::L,
    keys::M,
    keys::N,
    keys::P,
    keys::Q,
    keys::R,
    keys::S,
    keys::T,
    keys::V,
    keys::X,
];

/// Two-consonant openings. `kr` and `qu` are here because Vietnamese text carries
/// them (`Krông Búk`, `quả`) even though only one is a native onset cluster.
pub const VALID_INITIALS_2: &[[u16; 2]] = &[
    [keys::C, keys::H],
    [keys::G, keys::H],
    [keys::G, keys::I],
    [keys::K, keys::H],
    [keys::K, keys::R],
    [keys::N, keys::G],
    [keys::N, keys::H],
    [keys::P, keys::H],
    [keys::Q, keys::U],
    [keys::T, keys::H],
    [keys::T, keys::R],
];

/// Single codas, including the semivowels `i`, `y`, `o`, `u` that close a rhyme.
/// `k` rides along for place names (`Đắk Lắk`).
pub const VALID_FINALS_1: &[u16] = &[
    keys::C,
    keys::K,
    keys::M,
    keys::N,
    keys::P,
    keys::T,
    keys::I,
    keys::Y,
    keys::O,
    keys::U,
];

/// Two-consonant codas.
pub const VALID_FINALS_2: &[[u16; 2]] =
    &[[keys::C, keys::H], [keys::N, keys::G], [keys::N, keys::H]];

/// Rhymes of two vowels, as typed (base keys only).
pub const VALID_DIPHTHONGS: &[[u16; 2]] = &[
    [keys::A, keys::I],
    [keys::A, keys::O],
    [keys::A, keys::U],
    [keys::A, keys::Y],
    [keys::E, keys::O],
    [keys::E, keys::U],
    [keys::I, keys::A],
    [keys::I, keys::E],
    [keys::I, keys::U],
    [keys::O, keys::A],
    [keys::O, keys::E],
    [keys::O, keys::I],
    [keys::U, keys::A],
    [keys::U, keys::E],
    [keys::U, keys::I],
    [keys::U, keys::O],
    [keys::U, keys::Y],
    [keys::U, keys::U],
    [keys::Y, keys::E],
];

/// Rhymes of three vowels, as typed (base keys only).
pub const VALID_TRIPHTHONGS: &[[u16; 3]] = &[
    [keys::I, keys::E, keys::U],
    [keys::Y, keys::E, keys::U],
    [keys::O, keys::A, keys::I],
    [keys::O, keys::A, keys::Y],
    [keys::O, keys::E, keys::O],
    [keys::U, keys::A, keys::Y],
    [keys::U, keys::O, keys::I],
    [keys::U, keys::Y, keys::A],
    [keys::U, keys::O, keys::U],
    [keys::U, keys::Y, keys::E],
    [keys::U, keys::E, keys::U],
];

/// A rhyme is only valid with a circumflex on the first vowel.
pub const V1_CIRCUMFLEX_REQUIRED: &[[u16; 2]] = &[[keys::E, keys::U]];

/// A rhyme is only valid with a circumflex on the second vowel.
pub const V2_CIRCUMFLEX_REQUIRED: &[[u16; 2]] =
    &[[keys::I, keys::E], [keys::U, keys::E], [keys::Y, keys::E]];

/// Spelling rules: `(consonant, vowels, description)`. A match is an *invalid*
/// combination — `c` before `e/i/y` should have been `k`, and the mirror cases.
pub const SPELLING_RULES: &[(&[u16], &[u16], &str)] = &[
    (&[keys::C], &[keys::E, keys::I, keys::Y], "c before e/i/y"),
    (&[keys::K], &[keys::A, keys::O, keys::U], "k before a/o/u"),
    (&[keys::G], &[keys::E], "g before e"),
    (&[keys::N, keys::G], &[keys::E, keys::I], "ng before e/i"),
    (
        &[keys::G, keys::H],
        &[keys::A, keys::O, keys::U],
        "gh before a/o/u",
    ),
    (
        &[keys::N, keys::G, keys::H],
        &[keys::A, keys::O, keys::U],
        "ngh before a/o/u",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_not_empty() {
        assert_eq!(VALID_INITIALS_1.len(), 16);
        assert_eq!(VALID_INITIALS_2.len(), 11);
        assert_eq!(VALID_DIPHTHONGS.len(), 19);
        assert_eq!(VALID_TRIPHTHONGS.len(), 11);
        assert_eq!(SPELLING_RULES.len(), 6);
    }

    #[test]
    fn no_duplicate_diphthongs() {
        for (i, rhyme) in VALID_DIPHTHONGS.iter().enumerate() {
            assert!(
                !VALID_DIPHTHONGS[..i].contains(rhyme),
                "{rhyme:?} appears twice"
            );
        }
    }
}
