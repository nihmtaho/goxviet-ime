//! Input methods.
//!
//! A method is a table of key roles, not a match statement: every method answers
//! the same five questions (is this key a tone mark, a vowel modifier, a stroke,
//! a remover, and which vowels does a modifier apply to), so the tables live in
//! one place and the trait methods read them.

pub mod telex;
pub mod vni;

pub use telex::Telex;
pub use vni::Vni;

use crate::data::chars::tone;

/// Tone modifier type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToneType {
    /// Circumflex: â, ê, ô
    Circumflex,
    /// Horn: ơ, ư (and ă for Telex)
    Horn,
    /// Breve: ă (VNI only)
    Breve,
}

impl ToneType {
    pub fn value(&self) -> u8 {
        match self {
            ToneType::Circumflex => tone::CIRCUMFLEX,
            ToneType::Horn => tone::HORN,
            // ă shares the internal horn value; the target vowel tells them apart.
            ToneType::Breve => tone::HORN,
        }
    }
}

/// Input method trait - defines key mappings only.
pub trait Method {
    /// Check if key is a mark modifier.
    /// Returns: 1=sắc, 2=huyền, 3=hỏi, 4=ngã, 5=nặng
    fn mark(&self, key: u16) -> Option<u8>;

    /// Check if key is a tone modifier.
    fn tone(&self, key: u16) -> Option<ToneType>;

    /// Get valid targets for tone key.
    fn tone_targets(&self, key: u16) -> &'static [u16];

    /// Check if key is stroke modifier (d → đ).
    fn stroke(&self, key: u16) -> bool;

    /// Check if key removes diacritics.
    fn remove(&self, key: u16) -> bool;
}

/// `(key, role)` rows shared by both methods.
pub(super) type KeyRole = (u16, ToneType);
/// `(key, vowel targets)` rows.
pub(super) type ToneTargets = (u16, &'static [u16]);

/// First row whose key matches.
pub(super) fn mark_from(table: &[(u16, u8)], key: u16) -> Option<u8> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// First row whose key matches.
pub(super) fn tone_from(table: &[KeyRole], key: u16) -> Option<ToneType> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// First row whose key matches.
pub(super) fn targets_from(table: &[ToneTargets], key: u16) -> &'static [u16] {
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .unwrap_or(&[])
}

/// Static method instances (zero-sized types, no heap allocation).
static TELEX: Telex = Telex;
static VNI: Vni = Vni;

/// Get method by id (returns static reference, no allocation).
pub fn get(id: u8) -> &'static dyn Method {
    match id {
        1 => &VNI,
        _ => &TELEX,
    }
}
