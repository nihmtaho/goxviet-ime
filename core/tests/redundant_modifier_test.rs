//! A modifier key typed again after the compound is fully modified must be
//! absorbed (consumed, nothing changed) instead of falling through as a digit.
mod common;

const VNI: &[(&str, &str)] = &[
    ("u7o7", "ươ"),
    ("u7o7c", "ươc"),
    ("u7o7i", "ươi"),
    ("u7o72", "ườ"),
    ("du7o7c", "dươc"),
    ("thu7o7ng", "thương"),
    ("u7o7i2", "ười"),
];

#[test]
fn redundant_horn_after_complete_compound_is_absorbed() {
    common::vni(VNI);
}

/// A consonant-only buffer has no nucleus, so the absorb guard must not fire:
/// the digit is still typed. Protects against a vacuously-true guard.
const VNI_CONSONANT_ONLY: &[(&str, &str)] = &[("b7", "b7")];

#[test]
fn redundant_modifier_after_consonant_only_buffer_still_emits_digit() {
    common::vni(VNI_CONSONANT_ONLY);
}

/// Pins the guard's full blast radius: breve and horn share the same internal
/// value `tone::HORN` (`core/src/input/mod.rs:37`), so a redundant modifier of the
/// *other* kind on a fully-marked nucleus is absorbed too. Deliberate — revisit if a
/// real expectation ever contradicts it.
const VNI_SHARED_BREVE_HORN: &[(&str, &str)] = &[
    ("u78", "ư"),
    ("o78", "ơ"),
    ("u7o78", "ươ"),
    ("d99", "đ9"),
    ("b7", "b7"),
    ("b8", "b8"),
    ("u6", "u6"),
];

#[test]
fn vni_shared_breve_horn_modifier_is_absorbed() {
    common::vni(VNI_SHARED_BREVE_HORN);
}

/// Same shared-value guard seen through Telex (`w` = horn/breve there).
const TELEX_SHARED_BREVE_HORN: &[(&str, &str)] = &[
    ("aww", "ă"),
    ("uwoww", "ươ"),
    ("dduwowc", "đươc"),
    ("dduwowcw", "đươc"),
];

#[test]
fn telex_shared_breve_horn_modifier_is_absorbed() {
    common::telex(TELEX_SHARED_BREVE_HORN);
}
