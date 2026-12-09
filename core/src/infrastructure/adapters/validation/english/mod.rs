//! English language detection — phonotactic analysis.
//!
//! The dictionary lookups themselves live in `crate::data::english_dict` and
//! `crate::data::viet_syllables`; this module only scores key sequences.

pub mod phonotactic;
