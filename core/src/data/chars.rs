//! Vietnamese character table.
//!
//! Two directions, one source of truth:
//! - `to_char`: base key + vowel modifier + tone mark → the character.
//! - `parse_char`: the character → those components, for the buffer.
//!
//! Both are lookups. The reverse table is built once from the forward table, so
//! a character can never parse back to components that would not render it.

use super::keys;
use std::sync::LazyLock;

/// Vowel modifiers (dấu phụ) - changes base vowel form.
pub mod tone {
    pub const NONE: u8 = 0;
    pub const CIRCUMFLEX: u8 = 1; // ^ (mũ): a→â, e→ê, o→ô
    pub const HORN: u8 = 2; // ơ, ư or breve ă
}

/// Tone marks (dấu thanh).
pub mod mark {
    pub const NONE: u8 = 0;
    pub const SAC: u8 = 1; // sắc (á)
    pub const HUYEN: u8 = 2; // huyền (à)
    pub const HOI: u8 = 3; // hỏi (ả)
    pub const NGA: u8 = 4; // ngã (ã)
    pub const NANG: u8 = 5; // nặng (ạ)
}

/// The twelve vowel letters, each with its five toned forms.
const VOWELS: [(char, [char; 5]); 12] = [
    ('a', ['á', 'à', 'ả', 'ã', 'ạ']),
    ('ă', ['ắ', 'ằ', 'ẳ', 'ẵ', 'ặ']),
    ('â', ['ấ', 'ầ', 'ẩ', 'ẫ', 'ậ']),
    ('e', ['é', 'è', 'ẻ', 'ẽ', 'ẹ']),
    ('ê', ['ế', 'ề', 'ể', 'ễ', 'ệ']),
    ('i', ['í', 'ì', 'ỉ', 'ĩ', 'ị']),
    ('o', ['ó', 'ò', 'ỏ', 'õ', 'ọ']),
    ('ô', ['ố', 'ồ', 'ổ', 'ỗ', 'ộ']),
    ('ơ', ['ớ', 'ờ', 'ở', 'ỡ', 'ợ']),
    ('u', ['ú', 'ù', 'ủ', 'ũ', 'ụ']),
    ('ư', ['ứ', 'ừ', 'ử', 'ữ', 'ự']),
    ('y', ['ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ']),
];

/// Consonants that are typed as themselves.
const CONSONANTS: [(char, u16); 19] = [
    ('b', keys::B),
    ('c', keys::C),
    ('f', keys::F),
    ('g', keys::G),
    ('h', keys::H),
    ('j', keys::J),
    ('k', keys::K),
    ('l', keys::L),
    ('m', keys::M),
    ('n', keys::N),
    ('p', keys::P),
    ('q', keys::Q),
    ('r', keys::R),
    ('s', keys::S),
    ('t', keys::T),
    ('v', keys::V),
    ('w', keys::W),
    ('x', keys::X),
    ('z', keys::Z),
];

/// Base character for a key plus vowel modifier.
fn base_char(key: u16, t: u8) -> Option<char> {
    Some(match (key, t) {
        (keys::A, tone::CIRCUMFLEX) => 'â',
        (keys::A, tone::HORN) => 'ă',
        (keys::A, _) => 'a',
        (keys::E, tone::CIRCUMFLEX) => 'ê',
        (keys::E, _) => 'e',
        (keys::I, _) => 'i',
        (keys::O, tone::CIRCUMFLEX) => 'ô',
        (keys::O, tone::HORN) => 'ơ',
        (keys::O, _) => 'o',
        (keys::U, tone::HORN) => 'ư',
        (keys::U, _) => 'u',
        (keys::Y, _) => 'y',
        _ => return None,
    })
}

/// Apply a tone mark to a base vowel.
fn apply_mark(base: char, m: u8) -> char {
    if m == mark::NONE {
        return base;
    }
    VOWELS
        .iter()
        .find(|(b, _)| *b == base)
        .map(|(_, marks)| marks[(m - 1) as usize])
        .unwrap_or(base)
}

fn to_upper(ch: char) -> char {
    ch.to_uppercase().next().unwrap_or(ch)
}

/// Convert key + modifiers to a Vietnamese character.
pub fn to_char(key: u16, caps: bool, tone: u8, mark: u8) -> Option<char> {
    // `d` is a consonant that only becomes đ through the stroke, never here.
    if key == keys::D {
        return Some(if caps { 'D' } else { 'd' });
    }
    let marked = apply_mark(base_char(key, tone)?, mark);
    Some(if caps { to_upper(marked) } else { marked })
}

/// Get đ/Đ character.
pub fn get_d(caps: bool) -> char {
    if caps {
        'Đ'
    } else {
        'đ'
    }
}

/// Parsed character components for buffer restoration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParsedChar {
    pub key: u16,
    pub caps: bool,
    pub tone: u8,
    pub mark: u8,
    pub stroke: bool,
}

impl ParsedChar {
    const fn new(key: u16, caps: bool, tone: u8, mark: u8) -> Self {
        Self {
            key,
            caps,
            tone,
            mark,
            stroke: false,
        }
    }

    const fn stroked(caps: bool) -> Self {
        Self {
            key: keys::D,
            caps,
            tone: 0,
            mark: 0,
            stroke: true,
        }
    }
}

/// Character → components, built from the forward table.
///
/// Derived rather than written out: a character that does not render from
/// `(key, tone, mark)` cannot appear here, so the two directions cannot drift.
static REVERSE: LazyLock<Vec<(char, ParsedChar)>> = LazyLock::new(|| {
    let mut table = Vec::with_capacity(180);

    for (key, tone, mark) in vowel_components() {
        if let Some(ch) = to_char(key, false, tone, mark) {
            table.push((ch, ParsedChar::new(key, false, tone, mark)));
            table.push((to_upper(ch), ParsedChar::new(key, true, tone, mark)));
        }
    }
    for (ch, key) in CONSONANTS {
        table.push((ch, ParsedChar::new(key, false, 0, 0)));
        table.push((to_upper(ch), ParsedChar::new(key, true, 0, 0)));
    }
    table.push(('d', ParsedChar::new(keys::D, false, 0, 0)));
    table.push(('D', ParsedChar::new(keys::D, true, 0, 0)));
    table.push(('đ', ParsedChar::stroked(false)));
    table.push(('Đ', ParsedChar::stroked(true)));

    // Plain form first: a modifier that does not change the letter (`u` with a
    // circumflex is still `u`) must not shadow the canonical `(tone 0, mark 0)`.
    table.sort_by_key(|(ch, _)| *ch);
    table.dedup_by_key(|(ch, _)| *ch);
    table
});

/// Every `(key, tone, mark)` the forward table knows, plainest first.
fn vowel_components() -> impl Iterator<Item = (u16, u8, u8)> {
    const VOWEL_KEYS: [u16; 6] = [keys::A, keys::E, keys::I, keys::O, keys::U, keys::Y];
    VOWEL_KEYS.into_iter().flat_map(|key| {
        [tone::NONE, tone::CIRCUMFLEX, tone::HORN]
            .into_iter()
            .flat_map(move |t| (0..=5).map(move |m| (key, t, m)))
    })
}

/// Parse a Vietnamese character back to buffer components.
///
/// Returns None for characters the engine never composes (symbols, digits).
pub fn parse_char(c: char) -> Option<ParsedChar> {
    REVERSE
        .binary_search_by_key(&c, |(ch, _)| *ch)
        .ok()
        .map(|i| REVERSE[i].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_table_covers_the_alphabet() {
        assert_eq!(to_char(keys::A, false, tone::NONE, mark::NONE), Some('a'));
        assert_eq!(
            to_char(keys::A, false, tone::CIRCUMFLEX, mark::SAC),
            Some('ấ')
        );
        assert_eq!(to_char(keys::A, false, tone::HORN, mark::NANG), Some('ặ'));
        assert_eq!(to_char(keys::U, true, tone::HORN, mark::NONE), Some('Ư'));
        assert_eq!(to_char(keys::O, false, tone::HORN, mark::NGA), Some('ỡ'));
        // `d` here is the plain letter; only the stroke makes it đ.
        assert_eq!(to_char(keys::D, false, tone::NONE, mark::NONE), Some('d'));
        assert_eq!(get_d(false), 'đ');
    }

    #[test]
    fn every_rendered_vowel_parses_back() {
        for (key, t, m) in vowel_components() {
            let Some(ch) = to_char(key, false, t, m) else {
                continue;
            };
            let parsed = parse_char(ch).unwrap_or_else(|| panic!("{ch:?} did not parse"));
            // A modifier that leaves the letter unchanged is not recorded, so
            // compare the render, not the components.
            assert_eq!(
                to_char(parsed.key, parsed.caps, parsed.tone, parsed.mark),
                Some(ch),
                "round trip failed for {ch:?}"
            );
        }
    }

    #[test]
    fn consonants_and_stroke_parse() {
        let n = parse_char('n').unwrap();
        assert_eq!((n.key, n.caps, n.stroke), (keys::N, false, false));

        let t = parse_char('T').unwrap();
        assert_eq!((t.key, t.caps), (keys::T, true));

        let d = parse_char('đ').unwrap();
        assert!(d.stroke && !d.caps);
        assert_eq!(parse_char('Đ').unwrap(), ParsedChar::stroked(true));
    }

    #[test]
    fn unknown_characters_are_none() {
        for ch in ['1', '€', ' ', 'ж'] {
            assert_eq!(parse_char(ch), None, "{ch:?}");
        }
    }

    #[test]
    fn reverse_table_has_no_duplicates() {
        assert!(REVERSE.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(REVERSE.len() > 140, "only {} entries", REVERSE.len());
    }
}
