//! The Vietnamese spelling gate: the validator's notion of "invalid
//! Vietnamese" feeds the English auto-restore ladder, so these rows pin the
//! spellings the gate must reject and the real words it must keep.
//!
//! Words are pinned as their base-letter sequence — the keys the cluster rule
//! actually sees — because `keys_from_str` only maps ASCII: it silently drops
//! every diacritic vowel (`người` → `[N, G, I]`). So `người` (cluster `uoi`) is
//! written `nguoi`, `khuỷu` (cluster `uyu`) is written `khuyu`.

use goxviet_core::infrastructure::adapters::validation::vietnamese_validator::VietnameseSyllableValidator;
use goxviet_core::utils::keys_from_str;

fn valid(w: &str) -> bool {
    VietnameseSyllableValidator::validate(&keys_from_str(w)).is_valid
}

#[test]
fn spelling_rules_are_enforced() {
    for w in [
        "ge", "ce", "ci", "ka", "ko", "gha", "gho", "ngha", "nge", "ngi",
    ] {
        assert!(!valid(w), "{w}");
    }
    for w in ["ghe", "ga", "nga", "nghe", "nghi"] {
        assert!(valid(w), "{w}");
    }
}

#[test]
fn a_syllable_needs_a_vowel() {
    for w in ["ng", "nh", "ch", "ngh", "gh", "b", "c"] {
        assert!(!valid(w), "{w}");
    }
    for w in ["ba", "nha", "cha", "nghe", "a"] {
        assert!(valid(w), "{w}");
    }
}

#[test]
fn foreign_vowel_clusters_are_rejected() {
    for w in ["io", "ya", "yu", "ou"] {
        assert!(!valid(w), "{w}");
    }
}

#[test]
fn minority_initial_cluster_and_triphthong_are_accepted() {
    assert!(valid("krong"), "krong");
    assert!(valid("ngueu"), "ngueu");
}

/// The permitted side of each c/k, g/gh, ng/ngh pair.
#[test]
fn permitted_consonant_vowel_pairs_stay_valid() {
    for w in [
        "ca", "co", "cu", "ke", "ki", "ga", "go", "gu", "ghi", "nghe", "nghi", "ghe", "nga", "ngo",
        "ngu",
    ] {
        assert!(valid(w), "{w}");
    }
}

/// Real Vietnamese vowel clusters that must survive the foreign-cluster rule,
/// including clusters built from the same letters the rejection list names.
/// `khuya`=uya, `khuyu`=uyu, `nguyen`=uyê, `ngoeo`=oeo, `ngoai`=oai,
/// `muoi`=uôi, `nguoi`=ươi, `nhieu`=iêu, `yeu`=yêu, `ruou`/`buou`=ươu (the
/// `(O,U)` internal pair of a triphthong, not a standalone `ou` nucleus).
#[test]
fn real_vowel_clusters_stay_valid() {
    for w in [
        "khuya", "khuyu", "nguyen", "ngoeo", "ngoai", "muoi", "nguoi", "nhieu", "yeu", "ruou",
        "buou",
    ] {
        assert!(valid(w), "{w}");
    }
}

/// `gi` is the /z/ phoneme, not `g` + `i`, so its following vowel is never the
/// `g`/`gh` decision. `gieng`=giếng, `giuong`=giường.
#[test]
fn gi_phoneme_stays_valid() {
    for w in ["gia", "gieo", "gieng", "giuong"] {
        assert!(valid(w), "{w}");
    }
}

/// Raw `[O, O]` is Telex's second `o`, i.e. an `ô` buffer mid-typing, not a
/// foreign `oo` cluster. `keys_from_str("oo")` produces exactly this pair.
#[test]
fn raw_double_o_stays_valid() {
    assert!(valid("oo"), "oo");
}
