//! VNI method table.
//!
//! Marks: 1=sắc, 2=huyền, 3=hỏi, 4=ngã, 5=nặng.
//! Modifiers: 6=circumflex, 7=horn, 8=breve.
//! Stroke: 9. Remove: 0.

use super::{mark_from, targets_from, tone_from, KeyRole, Method, ToneTargets, ToneType};
use crate::data::keys;

pub struct Vni;

const MARKS: &[(u16, u8)] = &[
    (keys::N1, 1), // sắc
    (keys::N2, 2), // huyền
    (keys::N3, 3), // hỏi
    (keys::N4, 4), // ngã
    (keys::N5, 5), // nặng
];

const TONES: &[KeyRole] = &[
    (keys::N6, ToneType::Circumflex),
    (keys::N7, ToneType::Horn),
    (keys::N8, ToneType::Breve),
];

/// VNI spells the breve with its own digit, so `7` never targets `a`.
const TARGETS: &[ToneTargets] = &[
    (keys::N6, &[keys::A, keys::E, keys::O]),
    (keys::N7, &[keys::O, keys::U]),
    (keys::N8, &[keys::A]),
];

impl Method for Vni {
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
        key == keys::N9
    }

    fn remove(&self, key: u16) -> bool {
        key == keys::N0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_the_five_digit_keys() {
        let v = Vni;
        assert_eq!(v.mark(keys::N1), Some(1));
        assert_eq!(v.mark(keys::N5), Some(5));
        assert_eq!(v.mark(keys::A), None);
    }

    #[test]
    fn six_seven_eight_are_the_three_modifiers() {
        let v = Vni;
        assert_eq!(v.tone(keys::N6), Some(ToneType::Circumflex));
        assert_eq!(v.tone(keys::N7), Some(ToneType::Horn));
        assert_eq!(v.tone(keys::N8), Some(ToneType::Breve));
        assert_eq!(v.tone(keys::N9), None);
    }

    #[test]
    fn horn_never_targets_a() {
        let v = Vni;
        assert_eq!(v.tone_targets(keys::N7), &[keys::O, keys::U]);
        assert_eq!(v.tone_targets(keys::N8), &[keys::A]);
        assert_eq!(v.tone_targets(keys::N0), &[] as &[u16]);
    }

    #[test]
    fn stroke_and_remove() {
        let v = Vni;
        assert!(v.stroke(keys::N9));
        assert!(!v.stroke(keys::D));
        assert!(v.remove(keys::N0));
    }
}
