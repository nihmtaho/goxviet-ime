//! Phase-1 golden corpus, restored after the suite rebuild dropped its test.
//!
//! `tests/data/golden_phase1.json` is a snapshot of `type_word` output captured
//! before the Clean Architecture refactor. It has three profiles: `default`,
//! `history_enabled` (word history on) and `shortcut343` (three custom
//! shortcuts). Every pair is replayed through the shared harness here, so a
//! behaviour change shows up as a red test instead of a silent regression.
//!
//! The reader is hand-written on purpose: the snapshot is only nested objects
//! of string pairs, so a JSON dependency is not justified. It fails loudly on a
//! missing file or malformed input, including the byte offset of the problem.
//!
//! Six `default`-profile entries were re-baselined on 2026-10-21: `HW`, `hw`,
//! `nhw`, `tw`, `lwu ` and `sow <w`. The snapshot was captured with the
//! test-only `Engine::new` defaults (`skip_w_shortcut = true`, `free_tone =
//! true`), while the shipped configuration — and therefore this harness — has
//! both `false`. Under the shipped config `w` is usable as the Telex vowel `ư`,
//! so those six pairs recorded the opposite of what ships. They now assert the
//! shipped behaviour. The `history_enabled` profile's `sow <w` entry was already
//! correct and was left alone.
//!
//! Note: the snapshot was captured with the crate's test-only `Engine::new`
//! defaults (`skip_w_shortcut` and `free_tone` on). The harness uses the
//! shipped values instead, so a small number of entries fail for configuration
//! reasons rather than behaviour drift; see the fix report.

mod common;
use common::{engine_with_method, type_word};
use goxviet_core::features::Shortcut;

// ── Minimal JSON reader (strings and nested objects only) ──────────────────

enum Json {
    Str(String),
    Obj(Vec<(String, Json)>),
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    fn err(&self, what: &str) -> String {
        format!("{} at byte {}", what, self.pos)
    }

    fn skip_ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn take(&mut self, expected: u8) -> Result<(), String> {
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&expected) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(&format!("expected '{}'", expected as char)))
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn string(&mut self) -> Result<String, String> {
        self.take(b'"')?;
        let mut out = String::new();
        loop {
            let byte = *self
                .bytes
                .get(self.pos)
                .ok_or_else(|| self.err("unterminated string"))?;
            self.pos += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = *self
                        .bytes
                        .get(self.pos)
                        .ok_or_else(|| self.err("unterminated escape"))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = self
                                .bytes
                                .get(self.pos..self.pos + 4)
                                .ok_or_else(|| self.err("short \\u escape"))?;
                            let hex = std::str::from_utf8(hex)
                                .map_err(|_| self.err("non-UTF-8 \\u escape"))?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| self.err("invalid \\u escape"))?;
                            self.pos += 4;
                            out.push(
                                char::from_u32(code)
                                    .ok_or_else(|| self.err("invalid code point"))?,
                            );
                        }
                        other => {
                            return Err(self.err(&format!("unknown escape '{}'", other as char)))
                        }
                    }
                }
                // Multi-byte UTF-8 passes through one byte at a time; pushing the
                // byte back as a char would corrupt it, so copy the whole sequence.
                _ if byte < 0x80 => out.push(byte as char),
                _ => {
                    self.pos -= 1;
                    let rest = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| self.err("invalid UTF-8"))?;
                    let ch = rest
                        .chars()
                        .next()
                        .ok_or_else(|| self.err("truncated UTF-8"))?;
                    self.pos += ch.len_utf8();
                    out.push(ch);
                }
            }
        }
    }

    fn object(&mut self) -> Result<Vec<(String, Json)>, String> {
        self.take(b'{')?;
        let mut members = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(members);
        }
        loop {
            let key = self.string()?;
            self.take(b':')?;
            let value = self.value()?;
            members.push((key, value));
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(members);
                }
                _ => return Err(self.err("expected ',' or '}'")),
            }
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        match self.peek() {
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b'{') => Ok(Json::Obj(self.object()?)),
            _ => Err(self.err("expected string or object")),
        }
    }
}

/// Profile name → ordered (input, expected) pairs.
type Profiles = Vec<(String, Vec<(String, String)>)>;

fn load_profiles(path: &str) -> Result<Profiles, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read golden snapshot {}: {}", path, e))?;
    let mut reader = Reader::new(&text);
    let root = reader.object()?;
    if reader.peek().is_some() {
        return Err(reader.err("trailing content after root object"));
    }
    let mut profiles = Vec::new();
    for (profile, value) in root {
        let Json::Obj(members) = value else {
            return Err(format!("profile '{}' is not an object", profile));
        };
        let mut pairs = Vec::with_capacity(members.len());
        for (input, value) in members {
            let Json::Str(expected) = value else {
                return Err(format!(
                    "profile '{}' entry {:?} is not a string pair",
                    profile, input
                ));
            };
            pairs.push((input, expected));
        }
        profiles.push((profile, pairs));
    }
    Ok(profiles)
}

fn engine_for(profile: &str) -> Result<goxviet_core::engine::Engine, String> {
    let mut engine = engine_with_method(0);
    match profile {
        "default" => {}
        "history_enabled" => engine.set_word_history_enabled(true),
        "shortcut343" => {
            let _ = engine
                .shortcuts_mut()
                .add(Shortcut::new("addr", "123 Nguyễn Huệ\nQuận 1\nTP.HCM"));
            let _ = engine.shortcuts_mut().add(Shortcut::new("br", "\n"));
            let _ = engine
                .shortcuts_mut()
                .add(Shortcut::new("sig", "Trân trọng\nNguyễn Văn A"));
        }
        other => return Err(format!("unknown golden profile '{}'", other)),
    }
    Ok(engine)
}

#[test]
fn golden_phase1_matches_snapshot() {
    let path = format!(
        "{}/tests/data/golden_phase1.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let profiles = load_profiles(&path).unwrap_or_else(|e| panic!("{}", e));

    let mut total = 0usize;
    let mut failures = Vec::new();
    for (profile, pairs) in &profiles {
        for (input, expected) in pairs {
            total += 1;
            let mut engine = engine_for(profile).unwrap_or_else(|e| panic!("{}", e));
            let actual = type_word(&mut engine, input);
            if &actual != expected {
                failures.push(format!(
                    "[{}] {:?}: expected {:?}, got {:?}",
                    profile, input, expected, actual
                ));
            }
        }
    }

    eprintln!(
        "[golden] {} entries across {} profiles, {} failing",
        total,
        profiles.len(),
        failures.len()
    );
    for failure in failures.iter().take(20) {
        eprintln!("[golden] {}", failure);
    }
    assert!(
        failures.is_empty(),
        "golden corpus drift: {} of {} entries fail (first 20 printed above)",
        failures.len(),
        total
    );
}
