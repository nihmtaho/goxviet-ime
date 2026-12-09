//! Vietnamese Language Data Modules
//!
//! This module contains all linguistic data for Vietnamese input:
//! - `keys`: Virtual keycode definitions (platform-specific)
//! - `chars`: Unicode character conversion (includes tone/mark constants)
//! - `vowel`: Vietnamese vowel phonology system
//! - `double_consonant`: English words with tone-marker double consonants (ff/ss/rr/xx/jj)
//! - `keep_english`: Short English words (of/has/his) that Telex tone modifiers corrupt
//! - `telex_doubles`: English words containing Telex double patterns for auto-restore
//! - `english_dict`: 245k-word English list for auto-restore and priority
//! - `viet_syllables`: 7.1k-word Vietnamese syllable dictionary (PHF)

pub mod auto_capitalise;
pub mod chars;
pub mod constants;
pub mod double_consonant;
pub mod keep_english;
pub mod keys;
pub mod telex_doubles;
pub mod viet_syllables;
pub mod vowel;

pub use chars::{get_d, mark, to_char, tone};
pub use constants::*;
pub use double_consonant::is_double_consonant_word;
pub use keys::{is_break, is_letter, is_vowel};
pub use vowel::{Modifier, Phonology, Role, Vowel};

pub mod english_dict;
pub use english_dict::is_english_priority_word;
pub use english_dict::is_english_word;
