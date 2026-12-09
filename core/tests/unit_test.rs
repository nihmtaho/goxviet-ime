//! Unit-level baseline: plain vowels with each tone mark, modified vowels, and
//! the plain rhymes the engine must pass through untouched.
//!
//! Every row here encodes behaviour the engine already has.
mod common;

/// Telex: `a e i o u y` × the five tone marks `s f r x j`.
const TELEX_VOWELS: &[(&str, &str)] = &[
    ("as", "á"),
    ("af", "à"),
    ("ar", "ả"),
    ("ax", "ã"),
    ("aj", "ạ"),
    ("es", "é"),
    ("ef", "è"),
    ("er", "ẻ"),
    ("ex", "ẽ"),
    ("ej", "ẹ"),
    ("is", "í"),
    ("if", "ì"),
    ("ir", "ỉ"),
    ("ix", "ĩ"),
    ("ij", "ị"),
    ("os", "ó"),
    ("of", "ò"),
    ("or", "ỏ"),
    ("ox", "õ"),
    ("oj", "ọ"),
    ("us", "ú"),
    ("uf", "ù"),
    ("ur", "ủ"),
    ("ux", "ũ"),
    ("uj", "ụ"),
    ("ys", "ý"),
    ("yf", "ỳ"),
    ("yr", "ỷ"),
    ("yx", "ỹ"),
    ("yj", "ỵ"),
];

/// VNI: the same vowels × the five tone keys `1 2 3 4 5`.
const VNI_VOWELS: &[(&str, &str)] = &[
    ("a1", "á"),
    ("a2", "à"),
    ("a3", "ả"),
    ("a4", "ã"),
    ("a5", "ạ"),
    ("e1", "é"),
    ("e2", "è"),
    ("e3", "ẻ"),
    ("e4", "ẽ"),
    ("e5", "ẹ"),
    ("i1", "í"),
    ("i2", "ì"),
    ("i3", "ỉ"),
    ("i4", "ĩ"),
    ("i5", "ị"),
    ("o1", "ó"),
    ("o2", "ò"),
    ("o3", "ỏ"),
    ("o4", "õ"),
    ("o5", "ọ"),
    ("u1", "ú"),
    ("u2", "ù"),
    ("u3", "ủ"),
    ("u4", "ũ"),
    ("u5", "ụ"),
    ("y1", "ý"),
    ("y2", "ỳ"),
    ("y3", "ỷ"),
    ("y4", "ỹ"),
    ("y5", "ỵ"),
];

/// Telex: the seven modified letters, then a sample of them carrying a tone.
const TELEX_MODIFIED: &[(&str, &str)] = &[
    ("aa", "â"),
    ("ee", "ê"),
    ("oo", "ô"),
    ("ow", "ơ"),
    ("uw", "ư"),
    ("aw", "ă"),
    ("dd", "đ"),
    ("aas", "ấ"),
    ("aaf", "ầ"),
    ("aaj", "ậ"),
    ("ees", "ế"),
    ("eef", "ề"),
    ("oos", "ố"),
    ("oox", "ỗ"),
    ("ows", "ớ"),
    ("owf", "ờ"),
    ("uws", "ứ"),
    ("uwj", "ự"),
    ("aws", "ắ"),
    ("awf", "ằ"),
];

/// Plain rhymes: a vowel plus a real Vietnamese coda. Nothing is transformed,
/// so every row echoes its input.
const CODAS: &[(&str, &str)] = &[
    ("ac", "ac"),
    ("ach", "ach"),
    ("am", "am"),
    ("an", "an"),
    ("ang", "ang"),
    ("anh", "anh"),
    ("ap", "ap"),
    ("at", "at"),
    ("oc", "oc"),
    ("om", "om"),
    ("on", "on"),
    ("ong", "ong"),
    ("op", "op"),
    ("ot", "ot"),
    ("uc", "uc"),
    ("um", "um"),
    ("un", "un"),
    ("ung", "ung"),
    ("up", "up"),
    ("ut", "ut"),
    ("em", "em"),
    ("en", "en"),
    ("eng", "eng"),
    ("ep", "ep"),
    ("et", "et"),
    ("im", "im"),
    ("in", "in"),
    ("inh", "inh"),
    ("ip", "ip"),
    ("it", "it"),
];

#[test]
fn telex_vowels() {
    common::telex(TELEX_VOWELS);
}

#[test]
fn vni_vowels() {
    common::vni(VNI_VOWELS);
}

#[test]
fn telex_modified() {
    common::telex(TELEX_MODIFIED);
}

#[test]
fn plain_codas() {
    common::telex(CODAS);
}
