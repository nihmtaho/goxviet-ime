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
