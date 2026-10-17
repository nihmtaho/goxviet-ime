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
    ("b7", "b7"),
    ("b8", "b8"),
    ("u6", "u6"),
];

/// Repeated stroke (`9`): with no plain `d` left to stroke, undo the most recent
/// stroke and emit the digit. Kept separate from the breve/horn table above —
/// this is the `9` stroke, not the shared `tone::HORN` value.
const VNI_REDUNDANT_STROKE: &[(&str, &str)] = &[
    ("d9", "đ"),
    ("d99", "d9"),
    // Two strokes in the buffer: the repeated `9` must undo the LAST one ("đud9"),
    // not the first ("duđ9").
    ("d9ud99", "đud9"),
];

#[test]
fn vni_redundant_stroke_undoes_the_last_stroke() {
    common::vni(VNI_REDUNDANT_STROKE);
}

/// 1B — a VNI modifier digit over a same-base horn/breve continuation must not be
/// raw-restored by the vowel-cluster check. `a8`→`ă` then a literal `a` continues the
/// run instead of reverting to `a8a`, so a second `8` gives `ăă`; likewise `o7`→`ơ`
/// then `o` → `ơo`. (Not limited to one nucleus: `u7o7o`→`ươo` also takes it.)
const VNI_SAME_BASE_CONTINUATION: &[(&str, &str)] = &[("a8a8", "ăă"), ("o7o", "ơo")];

#[test]
fn vni_same_base_modifier_continuation_is_not_raw_restored() {
    common::vni(VNI_SAME_BASE_CONTINUATION);
}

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

/// Class-1 regression: in Telex the mark keys are LETTERS (`a`/`e`/`o`
/// circumflex, `s f r x j` tones), so a fully-marked nucleus must not absorb
/// them into nothing. Guards the interaction where the swallowed key was real
/// English word content (`choose` lost its `e`, `banana` its final `a`).
const TELEX_LETTER_KEYS_ARE_CONTENT: &[(&str, &str)] = &[
    ("choose", "choose"),
    ("choose ", "choose "),
    ("cheese ", "cheese "),
    ("goose ", "goose "),
    ("loose ", "loose "),
    ("referee ", "referee "),
    ("therefore ", "therefore "),
    // Class-1 fixes the swallowed letter here, but the final blocker for these
    // three is the class-2 duplicate-final-consonant keep (`nn`, `cc`, `tt`);
    // they are also pinned in `duplicate_final_consonant_test.rs`.
    ("banana ", "banana "),
    ("rococo ", "rococo "),
    ("catatonic ", "catatonic "),
];

#[test]
fn telex_letter_modifier_keys_are_not_absorbed() {
    common::telex_auto_restore(TELEX_LETTER_KEYS_ARE_CONTENT);
}
