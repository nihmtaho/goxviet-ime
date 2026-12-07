//! Telex method table.
//!
//! Marks: s=sắc, f=huyền, r=hỏi, x=ngã, j=nặng.
//! Modifiers: a/e/o=circumflex, w=horn (which is also breve on `a`).
//! Stroke: d. Remove: z.

use super::{mark_from, targets_from, tone_from, KeyRole, Method, ToneTargets, ToneType};
use crate::data::keys;

pub struct Telex;

const MARKS: &[(u16, u8)] = &[
    (keys::S, 1), // sắc
    (keys::F, 2), // huyền
    (keys::R, 3), // hỏi
    (keys::X, 4), // ngã
    (keys::J, 5), // nặng
];

const TONES: &[KeyRole] = &[
    (keys::A, ToneType::Circumflex),
    (keys::E, ToneType::Circumflex),
    (keys::O, ToneType::Circumflex),
    (keys::W, ToneType::Horn),
];

/// `w` includes `A` so the same key can produce ă (breve) as well as ơ/ư.
const TARGETS: &[ToneTargets] = &[
    (keys::A, &[keys::A]),
    (keys::E, &[keys::E]),
    (keys::O, &[keys::O]),
    (keys::W, &[keys::A, keys::O, keys::U]),
];

impl Method for Telex {
    fn mark(&self, key: u16) -> Option<u8> {
        mark_from(MARKS, key)
    }

    fn tone(&self, key: u16) -> Option<ToneType> {
        tone_from(TONES, key)
    }

    fn tone_targets(&self, key: u16) -> &'static [u16] {
        targets_from(TARGETS, key)
    }

    fn stroke(&self, key: u16) -> bool {
        key == keys::D
    }

    fn remove(&self, key: u16) -> bool {
        key == keys::Z
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_the_five_tone_keys() {
        let t = Telex;
        assert_eq!(t.mark(keys::S), Some(1));
        assert_eq!(t.mark(keys::F), Some(2));
        assert_eq!(t.mark(keys::A), None);
    }

    #[test]
    fn a_e_o_are_circumflex_and_w_is_horn() {
        let t = Telex;
        assert_eq!(t.tone(keys::A), Some(ToneType::Circumflex));
        assert_eq!(t.tone(keys::E), Some(ToneType::Circumflex));
        assert_eq!(t.tone(keys::O), Some(ToneType::Circumflex));
        assert_eq!(t.tone(keys::W), Some(ToneType::Horn));
        assert_eq!(t.tone(keys::B), None);
    }

    #[test]
    fn w_targets_all_three_horn_vowels() {
        let t = Telex;
        assert_eq!(t.tone_targets(keys::A), &[keys::A]);
        assert_eq!(t.tone_targets(keys::W), &[keys::A, keys::O, keys::U]);
        assert_eq!(t.tone_targets(keys::B), &[] as &[u16]);
    }

    #[test]
    fn stroke_and_remove() {
        let t = Telex;
        assert!(t.stroke(keys::D));
        assert!(!t.stroke(keys::N9));
        assert!(t.remove(keys::Z));
        assert!(!t.remove(keys::S));
    }
}
