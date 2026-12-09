//! Engine-level baseline: reversion of repeated keys, `đ`/stroke handling, tone
//! replacement, `qu`/`gi` onsets, modern vs traditional tone placement, casing,
//! and auto-capitalise after a sentence end.
//!
//! Every value was measured against the engine. `s` is the acute mark, so the
//! modern/traditional split shows up as *which vowel* carries the tone
//! (`hoá` = last vowel, `hóa` = first vowel), not as a different tone.
mod common;

/// A repeated modifier key undoes the transformation it caused.
const REVERT: &[(&str, &str)] = &[("ass", "as"), ("aaa", "aa")];

/// `dd` forms `đ`, including when the stroke key arrives late.
const STROKE: &[(&str, &str)] = &[("dods", "đó"), ("dayddr", "daydr")];

/// A later tone key replaces the earlier one rather than stacking.
const TONE_REPLACE: &[(&str, &str)] = &[("asf", "à"), ("asr", "ả"), ("asx", "ã"), ("asj", "ạ")];

/// `qu` and `gi` stay onsets, so the tone lands on the following vowel.
const ONSETS: &[(&str, &str)] = &[("quas", "quá"), ("gias", "giá"), ("quyeens", "quyến")];

/// Modern tone placement: the tone goes on the last vowel of an open syllable.
const MODERN: &[(&str, &str)] = &[
    ("hoas", "hoá"),
    ("khoes", "khoé"),
    ("thuys", "thuý"),
    ("hoaf", "hoà"),
    ("hoar", "hoả"),
    ("hoax", "hoã"),
    ("hoaj", "hoạ"),
];

/// Traditional tone placement: the tone goes on the first vowel.
const TRADITIONAL: &[(&str, &str)] = &[
    ("hoas", "hóa"),
    ("khoes", "khóe"),
    ("thuys", "thúy"),
    ("hoaf", "hòa"),
    ("hoar", "hỏa"),
    ("hoax", "hõa"),
    ("hoaj", "họa"),
];

/// The same VNI input, asserted through both placement styles.
const TRADITIONAL_VNI: &[(&str, &str)] = &[("hoa1", "hóa"), ("hoa2", "hòa"), ("khoe1", "khóe")];
const MODERN_VNI: &[(&str, &str)] = &[("hoa1", "hoá"), ("hoa2", "hoà"), ("khoe1", "khoé")];

/// Casing follows the typed keys; a stray capital mid-word is left alone.
const CASING: &[(&str, &str)] = &[("Hoas", "Hoá"), ("HOAS", "HOÁ"), ("hOa", "hOa")];

/// Auto-capitalise fires after a sentence end, but the abbreviation table stops
/// it after `v.v.` / `tp.`.
const AUTO_CAPITALISE: &[(&str, &str)] = &[
    ("v.v.", "v.v."),
    ("tp.", "tp."),
    // The abbreviation table outranks a sentence boundary: the word after `v.v.`
    // stays lowercase, which is the ruling the withdrawn parity row rests on.
    ("v.v. tieps", "v.v. tiếp"),
    ("chao. tiep", "chao. Tiep"),
    ("xin chao. tiep", "xin chao. Tiep"),
];

#[test]
fn revert() {
    common::telex(REVERT);
}

#[test]
fn stroke() {
    common::telex(STROKE);
}

#[test]
fn tone_replace() {
    common::telex(TONE_REPLACE);
}

#[test]
fn onsets() {
    common::telex(ONSETS);
}

#[test]
fn modern_placement() {
    common::telex(MODERN);
}

#[test]
fn traditional_placement() {
    common::telex_traditional(TRADITIONAL);
}

#[test]
fn traditional_vni() {
    common::vni_traditional(TRADITIONAL_VNI);
    common::vni(MODERN_VNI);
}

#[test]
fn casing() {
    common::telex(CASING);
}

#[test]
fn auto_capitalise() {
    common::telex_auto_capitalize(AUTO_CAPITALISE);
}
