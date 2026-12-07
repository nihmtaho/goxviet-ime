//! English qualification and immediate restore orchestration.

use super::Result;
use crate::data::{chars::tone, keys};
use crate::infrastructure::engine::buffer::Char;
use crate::infrastructure::engine::state::restore as state_restore;
use crate::infrastructure::external::english::phonotactic::PhonotacticEngine;
use crate::utils;

/// Checks if `word` (built from raw keystrokes) contains a triple Telex tone-marker consonant
/// (sss/fff/rrr/xxx/jjj). If so, reduces the first occurrence to the double consonant and checks
/// whether the result is a known English word with that double consonant.
///
/// Returns the corrected word if found, or `None` otherwise.
///
/// # Examples
/// - "assset" (raw of a-s-s-s-e-t) → contains "sss" → "asset" → in dict → Some("asset")
/// - "offfer" (raw of o-f-f-f-e-r) → contains "fff" → "offer" → in dict → Some("offer")
/// - "corrrect" (raw of c-o-r-r-r-e-c-t) → contains "rrr" → "correct" → in dict → Some("correct")
pub(in crate::infrastructure::engine) fn try_correct_triple_consonant(
    word: &str,
) -> Option<String> {
    // Digits and symbols are ordinary word content, not an English typo: a raw
    // keystroke run like "across1" must not be rewritten at all.
    if !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    // Telex tone-marker consonants: s=sắc, f=huyền, r=hỏi, x=ngã, j=nặng
    const TRIPLE_PATTERNS: &[(&str, &str)] = &[
        ("sss", "ss"),
        ("fff", "ff"),
        ("rrr", "rr"),
        ("xxx", "xx"),
        ("jjj", "jj"),
    ];
    for &(triple, double) in TRIPLE_PATTERNS {
        if word.contains(triple) {
            let corrected = word.replacen(triple, double, 1);
            if crate::data::is_double_consonant_word(&corrected) {
                return Some(corrected);
            }
        }
    }
    None
}

/// Correct doubled Telex tone-marker consonants when the result is a single-consonant English word.
///
/// Handles words where the user typed one extra tone-marker key: e.g. typing "i-n-f-f-e-r"
/// (double-f) intending to write "infer" (single-f). The double-key revert mechanism
/// sometimes fails when `is_english_word` is already true before the first modifier,
/// resulting in "inffer" on screen. This function detects and collapses those doubles.
///
/// Distinct from `try_correct_triple_consonant`: only collapses ff→f, ss→s, etc. when the
/// doubled-consonant version is NOT in the double_consonant_words dictionary (real double-
/// consonant words like "offer"/"differ" are handled by the triple-tone correction instead).
///
/// # Examples
/// - "inffer" → contains "ff", "inffer" not in dict, "infer" phonotactic ≥80 → Some("infer")
/// - "caffe" → contains "ff", "caffe" not in dict, "cafe" phonotactic ≥80 → Some("cafe")
/// - "offer" → contains "ff", "offer" IS in dict → None (handled by triple correction)
pub(in crate::infrastructure::engine) fn try_correct_double_tone(word: &str) -> Option<String> {
    // Digits and symbols are ordinary word content, not an English typo: a raw
    // keystroke run like "effort1" must not be rewritten at all.
    if !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    const DOUBLE_PATTERNS: &[(&str, &str)] = &[
        ("ff", "f"),
        ("ss", "s"),
        ("rr", "r"),
        ("xx", "x"),
        ("jj", "j"),
    ];
    for &(double_pat, single) in DOUBLE_PATTERNS {
        if let Some(idx) = word.find(double_pat) {
            // If the word WITH the double consonant is in the dictionary, it's an
            // intentional double — handled by the triple-tone correction instead.
            if crate::data::is_double_consonant_word(word) {
                continue;
            }
            let corrected = format!(
                "{}{}{}",
                &word[..idx],
                single,
                &word[idx + double_pat.len()..]
            );
            // Validate: corrected word must have high English phonotactic confidence.
            let corrected_keys: Vec<(u16, bool, bool)> = corrected
                .chars()
                .filter_map(|c| {
                    let k = crate::utils::char_to_key(c);
                    if k != 255 {
                        Some((k, c.is_uppercase(), false))
                    } else {
                        None
                    }
                })
                .collect();
            let phonotactic =
                crate::infrastructure::external::english::phonotactic::PhonotacticEngine::analyze(
                    &corrected_keys,
                );
            if phonotactic.english_confidence >= 80 {
                return Some(corrected);
            }
        }
    }
    None
}

/// True when `raw` contains a doubled Telex tone-marker consonant
/// (ss/ff/rr/xx/jj) as consecutive keystrokes.
///
/// Allocation-free pre-gate for the live double-tone attempt: ordinary typing
/// pays only a linear scan of the raw keystrokes and never reaches the
/// correction.
fn has_doubled_tone_marker(raw: &[(u16, bool, bool)]) -> bool {
    raw.windows(2).any(|pair| {
        pair[0].0 == pair[1].0
            && matches!(pair[0].0, keys::S | keys::F | keys::R | keys::X | keys::J)
    })
}

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Live double-tone English correction.
    ///
    /// Runs at the end of each Telex keystroke. When the raw keystrokes contain
    /// a doubled tone-marker consonant (ss/ff/rr/xx/jj) and the doubled form is
    /// not itself an English word, the display is rewritten to the corrected
    /// single-consonant word immediately — instead of waiting for the SPACE
    /// boundary. The raw keystrokes are kept intact so backspace/ESC restore
    /// still see what the user typed; only the buffer follows the corrected
    /// word so later keystrokes append to it.
    ///
    /// `base` is the result the normal pipeline produced for this keystroke and
    /// is returned unchanged when no correction applies. `displayed` is the
    /// number of characters on screen for the current word before this
    /// keystroke, used as the backspace count when rewriting the display.
    pub(in crate::infrastructure::engine) fn try_live_double_tone_correction(
        &mut self,
        base: Result,
        displayed: usize,
    ) -> Result {
        if self.method != 0
            || !self.instant_restore_enabled
            || !has_doubled_tone_marker(self.raw_input.as_slice_ref())
        {
            return base;
        }
        let raw_str = self.get_raw_input_string_preserve_case();
        let Some(corrected) = try_correct_double_tone(&raw_str) else {
            return base;
        };
        if corrected == self.buf.to_full_string() {
            return base;
        }
        // Follow the corrected word in the buffer; keep raw_input as typed.
        self.buf.clear();
        for c in corrected.chars() {
            let key = utils::char_to_key(c);
            if key != 255 {
                self.buf.push(Char::new(key, c.is_uppercase()));
            }
        }
        self.last_transform = None;
        let backspace = displayed.min(u8::MAX as usize) as u8;
        let chars: Vec<char> = corrected.chars().collect();
        Result::send(backspace, &chars)
    }

    /// Backspace counterpart of [`try_live_double_tone_correction`].
    ///
    /// When the displayed buffer is currently a live double-tone correction of
    /// the raw keystrokes, a plain pop would desync the display from the
    /// keystroke history. Instead, drop the last raw keystroke and re-render
    /// the remaining raw form, so backspace stays coherent with what the user
    /// actually typed. Returns `None` when the buffer is not in that state.
    pub(in crate::infrastructure::engine) fn backspace_live_double_tone(
        &mut self,
    ) -> Option<Result> {
        if self.method != 0
            || self.raw_input.len() <= self.buf.len()
            || !has_doubled_tone_marker(self.raw_input.as_slice_ref())
        {
            return None;
        }
        let displayed = self.buf.to_full_string();
        let raw_str = self.get_raw_input_string_preserve_case();
        if try_correct_double_tone(&raw_str).as_deref() != Some(displayed.as_str()) {
            return None;
        }
        self.raw_input.pop();
        self.sync_buffer_with_raw_input();
        self.last_transform = None;
        let backspace = displayed.chars().count().min(u8::MAX as usize) as u8;
        let raw_chars: Vec<char> = self
            .raw_input
            .iter()
            .filter_map(|(k, c, s)| utils::key_to_char_ext(k, c, s))
            .collect();
        Some(Result::send(backspace, &raw_chars))
    }
}

impl EngineState {
    /// Check for DEFINITE English patterns (e.g. invalid Vietnamese initials)
    /// High confidence check used for bypassing transforms
    pub(in crate::infrastructure::engine) fn has_definite_english_pattern(&self) -> bool {
        if self.raw_input.is_empty() {
            return false;
        }

        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();

        // 1. Explicit Early Pattern Check (Layer 1 - Unambiguous)
        // Check for 'ex' (export, express) - very strong signal
        if raw_keys.len() >= 2 {
            let k0 = raw_keys[0].0;
            let k1 = raw_keys[1].0;
            if k0 == keys::E && k1 == keys::X {
                return true;
            }
        }

        // CRITICAL: Check Vietnamese validity FIRST
        // Use buffer keys (with transforms applied) PLUS the current key being typed
        // The buffer has "biê" and we're about to add "n", so validate "biên"
        // This prevents valid Vietnamese like "biên" from being marked as English
        //
        // IMPORTANT: Must use validate_with_tones to include circumflex/horn info!
        // Without tones, validator sees ['b','i','e','n'] and rejects 'ien' as invalid.
        // With tones, validator sees 'e' has circumflex, making 'iên' valid.
        let buf_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let buf_tones: Vec<u8> = self.buf.iter().map(|c| c.tone).collect();
        // Check validation of the CURRENT buffer (which already includes the new key)
        let viet_val = crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(&buf_keys, &buf_tones);
        if viet_val.is_valid {
            return false;
        }

        let phonotactic = PhonotacticEngine::analyze(&raw_keys);

        // Highly confident English (>=98%) is "definite"
        // Threshold 98 ensures L6 prefixes (95%, e.g. "rest-") do NOT trigger instant
        // mid-word restore — those words should wait for the SPACE boundary check instead.
        // Only L2 onset clusters (98%) and L1 invalid initials (100%) qualify.
        let layer1_invalid_initials = (phonotactic.matched_layers & 1) != 0;

        phonotactic.english_confidence >= 98 || layer1_invalid_initials
    }

    /// True when the raw keystrokes contain a Telex tone key immediately followed by a
    /// consonant — the English shape (`text`, `next`, `context`), where the tone key
    /// would have fused with the vowel before it, so a consonant right after it cannot
    /// be the syllable's coda.
    ///
    /// Two exemptions keep real Vietnamese shapes:
    /// - `s`/`j` (sắc/nặng) are always exempt: a checked syllable takes only those two
    ///   tones, so `tieest`/`vieejt` are Vietnamese, not English;
    /// - `f`/`r`/`x` (huyền/hỏi/ngã) are exempt before a sonorant coda (`m`/`n`, covering
    ///   `ng`/`nh`): those tones stand on nasal codas (`bafn`→`bàn`, `barn`→`bản`).
    ///
    /// Evaluated at a word boundary over the complete raw keystroke run: the whole word
    /// is known there, so every pair is evidence.
    pub(in crate::infrastructure::engine) fn has_english_modifier_pattern(&self) -> bool {
        // s/f/r/x/j are tone keys in Telex only; in VNI they are literal letters.
        if self.method != 0 || self.raw_input.len() < 2 {
            return false;
        }
        self.raw_input.as_slice_ref().windows(2).any(|pair| {
            let (tone, next) = (pair[0].0, pair[1].0);
            match tone {
                keys::S | keys::J => false,
                keys::F | keys::R | keys::X => {
                    // `w` is a Telex vowel (`ư`), never the coda this shape is looking for.
                    crate::data::keys::is_consonant(next)
                        && !matches!(next, keys::M | keys::N | keys::W)
                }
                _ => false,
            }
        })
    }

    /// True when the buffer ends with the same consonant twice — a shape no
    /// Vietnamese syllable can have (`chucwsc` renders `chứcc`). The extra
    /// consonant is a literal the user typed, so the raw keystrokes are NOT the
    /// English word; keep the buffer the user is looking at.
    ///
    /// Compares `key` only, so a stroked `đ` next to a plain `d` counts as a
    /// duplicate even though a reader sees two different letters. No Vietnamese
    /// syllable has an `đd` coda, so that shape is unreachable in practice.
    pub(in crate::infrastructure::engine) fn has_extra_duplicate_final_consonant(&self) -> bool {
        let len = self.buf.len();
        if len < 2 {
            return false;
        }
        let (Some(prev), Some(last)) = (self.buf.get(len - 2), self.buf.get(len - 1)) else {
            return false;
        };
        last.key == prev.key && keys::is_consonant(last.key)
    }

    /// Keep-signal for the duplicated-final-consonant shape.
    ///
    /// The keep yields when the raw keystrokes are an English word; otherwise it
    /// keeps. The duplicated buffer shape cannot separate `chucwsc` → `chứcc`
    /// from `sextet` → `sễtt`, so the decision comes from outside the buffer, and
    /// it is independent of the order the user typed the modifiers
    /// (`banfn`/`bafnn`, `chucwsc`/`chuwscc`).
    ///
    /// The keep is scoped to a single-vowel-key raw run: the one-nucleus shape
    /// this signal was introduced for (a Vietnamese syllable plus absorbed Telex
    /// modifiers). Multi-vowel runs are words (`banana`, `rococo`, `catatonic`
    /// duplicate a consonant mid-word), so they yield to the restore ladder.
    ///
    /// Cost: four English corpus non-words are single-vowel runs whose doubled
    /// coda keeps (`burtt` → `bủtt`, `distt` → `dítt`, `engrg` → `ẻngg`,
    /// `epsp` → `épp`), taking the rate to 96.858%. That is accepted rather than
    /// adding a per-letter exception: a coda whitelist would make behaviour
    /// depend on which consonant was duplicated.
    pub(in crate::infrastructure::engine) fn duplicate_final_consonant_keep(&self) -> bool {
        self.has_extra_duplicate_final_consonant() && self.duplicate_keep_applies()
    }

    /// True when the duplicate keep applies to the current raw run: a single-vowel
    /// nucleus that is not an English word. Shared with the coda-extension site,
    /// which decides before the duplicate is pushed to the buffer.
    pub(in crate::infrastructure::engine) fn duplicate_keep_applies(&self) -> bool {
        let vowels = self
            .raw_input
            .iter()
            .filter(|(key, _, _)| keys::is_vowel(*key))
            .count();
        vowels <= 1 && !self.raw_input_is_english_word()
    }

    /// True when the raw keystrokes begin with the Telex stroke `dd`, the buffer
    /// carries the resulting stroked `đ`, and the raw keystrokes are not an
    /// English word.
    ///
    /// `dd` is not an English onset: the stroke is an explicit Vietnamese intent,
    /// so an incomplete `đ`-initial buffer (`đea` from `ddead`, `đc` from `ddc`) is
    /// a word in progress, not English. Scoped to the raw `dd` prefix, not the
    /// stroked buffer alone: a later `d` can stroke the initial of an ordinary
    /// English word (`davids` renders `đavis`), and that must still restore.
    /// Shared by the restore ladder and the coda-validity gates.
    pub(in crate::infrastructure::engine) fn stroked_initial_keep(&self) -> bool {
        let mut raw = self.raw_input.iter();
        let is_dd_prefix = matches!(raw.next(), Some((keys::D, _, _)))
            && matches!(raw.next(), Some((keys::D, _, _)));
        is_dd_prefix
            && self.buf.get(0).is_some_and(|c| c.stroke)
            && !self.raw_input_is_english_word()
    }

    /// Stack size for a lowercase Vietnamese render.
    ///
    /// The TuDien syllable table's longest entry is 9 characters, at most 27
    /// UTF-8 bytes, so 64 bytes covers every render that could ever match with
    /// room to spare. A render that does not fit cannot be a TuDien syllable;
    /// `render_lower_into` reports that with `None` instead of truncating.
    const VIET_RENDER_BYTES: usize = 64;

    /// Render the buffer as lowercase Vietnamese into a stack array, without
    /// allocating.
    ///
    /// Mirrors `Buffer::to_full_string` (stroke `đ` first, then the Vietnamese
    /// vowel form, then the plain key) but folds case during the copy. That is
    /// what lets the TuDien lookup take its exact-match fast path instead of
    /// allocating a `to_lowercase()` copy whenever a word is capitalised.
    pub(in crate::infrastructure::engine) fn render_lower_into<'a>(
        &self,
        out: &'a mut [u8; Self::VIET_RENDER_BYTES],
    ) -> Option<&'a str> {
        use crate::data::{chars, keys};
        let mut len = 0usize;
        for c in self.buf.iter() {
            let ch = if c.key == keys::D && c.stroke {
                chars::get_d(c.caps)
            } else {
                chars::to_char(c.key, c.caps, c.tone, c.mark)
                    .or_else(|| utils::key_to_char(c.key, c.caps))?
            };
            // A Vietnamese uppercase letter folds to exactly one lowercase char,
            // so `next()` never drops content here.
            let folded = if ch.is_uppercase() {
                ch.to_lowercase().next().unwrap_or(ch)
            } else {
                ch
            };
            let mut buf = [0u8; 4];
            let bytes = folded.encode_utf8(&mut buf).as_bytes();
            if len + bytes.len() > out.len() {
                return None;
            }
            out[len..len + bytes.len()].copy_from_slice(bytes);
            len += bytes.len();
        }
        std::str::from_utf8(&out[..len]).ok()
    }

    /// True when the rendered buffer is a TuDien syllable.
    ///
    /// Allocation-free replacement for
    /// `is_valid_vietnamese_syllable(&buf.to_full_string())` on the mid-word
    /// path: the lowercase stack render below is already in the table's form.
    pub(in crate::infrastructure::engine) fn buffer_is_viet_syllable(&self) -> bool {
        let mut out = [0u8; Self::VIET_RENDER_BYTES];
        self.render_lower_into(&mut out)
            .is_some_and(crate::data::viet_syllables::is_valid_vietnamese_syllable)
    }

    /// True when the raw keystrokes are a known English word.
    ///
    /// This is the engine's existing dictionary (`data::is_english_word`), reached
    /// without allocation: the raw buffer is bounded at 64 entries, so the
    /// lowercase word is built in a stack array and the dictionary's `Cow` stays
    /// borrowed. Called from the duplicated-final-consonant keep (rare shape) and,
    /// for a word that absorbed three or more modifier keys, on the live path —
    /// both the mid-word restore and the mark that closes the word. The stack
    /// bound keeps the live calls allocation-free too.
    pub(in crate::infrastructure::engine) fn raw_input_is_english_word(&self) -> bool {
        self.raw_input_is_word(crate::data::is_english_word)
    }

    /// Like `raw_input_is_english_word`, but also reads the short function-word
    /// list that only the opt-in English preference uses (`did`, `was`, `the`).
    pub(in crate::infrastructure::engine) fn raw_input_is_english_priority_word(&self) -> bool {
        self.raw_input_is_word(crate::data::is_english_priority_word)
    }

    fn raw_input_is_word(&self, known: fn(&str) -> bool) -> bool {
        let mut word = [0u8; 64];
        let mut len = 0usize;
        for (key, _, _) in self.raw_input.iter() {
            let Some(ch) = utils::key_to_char(key, false) else {
                return false;
            };
            if !ch.is_ascii_alphabetic() || len == word.len() {
                return false;
            }
            word[len] = ch as u8;
            len += 1;
        }
        let Ok(raw) = std::str::from_utf8(&word[..len]) else {
            return false;
        };
        known(raw)
    }

    /// Instant restore to raw ASCII (no trailing space)
    pub(in crate::infrastructure::engine) fn instant_restore_english(&self) -> Result {
        state_restore::instant_restore_english(&self.buf, &self.raw_input)
    }

    /// — auto-restore invalid Vietnamese to raw
    /// English when a BREAK key is pressed (not SPACE). Unlike the space
    /// boundary, the break char itself is NOT emitted — the app types it.
    /// Example: "tẽt" (from "text") + '.' → "text" then the '.' passes
    /// through → "text.".
    ///
    /// Gating: the user's auto-restore switch must be ON and the buffer
    /// non-empty — the break path never bypasses `instant_restore_enabled`.
    pub(in crate::infrastructure::engine) fn try_auto_restore_on_break(&mut self) -> Result {
        if !self.instant_restore_enabled || self.buf.is_empty() {
            return Result::none();
        }
        self.check_and_restore_english_at_boundary(None)
            .unwrap_or_else(Result::none)
    }

    /// Build a boundary restore result: raw keystrokes + optional boundary char.
    ///
    /// `commit_char` is `Some(' ')` on the SPACE boundary (the engine emits the
    /// space and consumes the key) and `None` on the break-key boundary, where
    /// the punctuation itself passes through to the app.
    pub(in crate::infrastructure::engine) fn auto_restore_english_with_space(
        &self,
        commit_char: Option<char>,
    ) -> Result {
        let mut result = state_restore::auto_restore_english(&self.buf, &self.raw_input);
        if commit_char.is_none() && result.count > 0 {
            // — "Does NOT include the break key (it's passed through
            // by the app)". The shared helper always appends a trailing space;
            // trim it for break-boundary restores.
            result.count -= 1;
        }
        result
    }

    /// Build the candidate raw string used for telex_doubles whitelist lookup.
    /// When a double revert happened, reconstruct from the captured base plus any
    /// subsequent keys; otherwise use the full raw_input history.
    // Phase-2 perf: boundary-path String allocation, parity with :4947-4969.
    pub(in crate::infrastructure::engine) fn build_telex_double_candidate(&self) -> String {
        if let Some(ref stored) = self.telex_double_raw {
            let subsequent_start = if self.raw_input.len() < self.telex_double_raw_len {
                self.telex_double_raw_len.saturating_sub(1)
            } else {
                self.telex_double_raw_len
            };
            let subsequent: String = self
                .raw_input
                .iter()
                .skip(subsequent_start.min(self.raw_input.len()))
                .filter_map(|(key, caps, shift)| utils::key_to_char_ext(key, caps, shift))
                .collect();
            format!("{}{}", stored, subsequent)
        } else {
            self.get_raw_input_string_preserve_case()
        }
    }

    /// Build raw chars from telex_double_raw (if stored) + subsequent raw_input,
    /// or fall back to converting all of raw_input to chars, so whitelist-based
    /// restore outputs the exact English word.
    // Phase-2 perf: boundary-path Vec<char> allocation, parity with :4981-5008.
    pub(in crate::infrastructure::engine) fn build_raw_chars_exact(&self) -> Option<Vec<char>> {
        if let Some(ref stored) = self.telex_double_raw {
            let mut chars: Vec<char> = stored.chars().collect();
            let subsequent_start = if self.raw_input.len() < self.telex_double_raw_len {
                self.telex_double_raw_len.saturating_sub(1)
            } else {
                self.telex_double_raw_len
            };
            for (key, caps, shift) in self
                .raw_input
                .iter()
                .skip(subsequent_start.min(self.raw_input.len()))
            {
                if let Some(ch) = utils::key_to_char_ext(key, caps, shift) {
                    chars.push(ch);
                }
            }
            if chars.is_empty() {
                return None;
            }
            Some(chars)
        } else {
            let chars: Vec<char> = self
                .raw_input
                .iter()
                .filter_map(|(key, caps, shift)| utils::key_to_char_ext(key, caps, shift))
                .collect();
            if chars.is_empty() {
                return None;
            }
            Some(chars)
        }
    }

    /// Build a boundary restore result from the exact raw keystrokes, appending
    /// `commit_char` when the boundary consumes it (SPACE emits ' ', break keys
    /// pass their char through —).
    pub(in crate::infrastructure::engine) fn restore_english_exact(
        &self,
        commit_char: Option<char>,
    ) -> Option<Result> {
        let mut chars = self.build_raw_chars_exact()?;
        if let Some(cc) = commit_char {
            chars.push(cc);
        }
        let backspace = self.buf.len().min(u8::MAX as usize) as u8;
        Some(Result::send(backspace, &chars))
    }

    /// Medial-W Vietnamese skip (regression: `banwfg` must commit as `bằng`,
    /// not restore to raw).
    ///
    /// In Telex, `w` typed AFTER a vowel and BEFORE consonants applies a horn/breve
    /// (banw → băn, w → ư family): it is a Vietnamese vowel-modifier attempt, not an
    /// English letter `w`. When the rendered buffer is structurally valid Vietnamese
    /// AND carries a VN-specific mark (circumflex â/ê/ô, horn/breve ơ/ư/ă), the
    /// boundary ladder must skip the phonotactic raw-restore for the whole word —
    /// including non-dictionary syllables like `cằng`/`mằng`/`bẳng` that the TuDien
    /// keep-guard alone would miss.
    ///
    /// Applies a five-condition skip with these exclusions:
    /// - stroke buffer (đ) → `!has_stroke` gate; GV keeps current ladder behaviour
    ///   for stroke words (real Vietnamese survives via the dictionary checks anyway);
    /// - `w` as the LAST raw key → English tail: "law", "saw", "raw";
    /// - no vowel BEFORE `w` → English onset: "west", "water";
    /// - consonants after `w` exclude Telex tone modifiers s/f/r/x/j — they encode
    ///   tones, not letters: in `banwfg` only `g` counts after the `f` (huyền);
    /// - buffer structurally invalid Vietnamese → normal restore ladder continues
    ///   (`buffer_valid_vn`).
    pub(in crate::infrastructure::engine) fn is_medial_w_vietnamese_skip(&self) -> bool {
        // Telex only: in VNI, 'w' is a literal letter, never a horn modifier
        // (same method gate as the trailing-W restore branch below).
        if self.method != 0 {
            return false;
        }
        // — evaluated only when the buffer has no stroke (đ).
        if self.buf.iter().any(|c| c.stroke) {
            return false;
        }
        // VN-specific vowel shape: breve ă shares tone::HORN (see data::chars::tone).
        // Cheap scan first: it is the common case on an English word (no `w` shape
        // at all), and it keeps the validator off most keystrokes.
        let has_vn_specific_mark = self
            .buf
            .iter()
            .any(|c| c.tone == tone::CIRCUMFLEX || c.tone == tone::HORN);
        if !has_vn_specific_mark {
            return false;
        }
        // — buffer must be structurally valid Vietnamese.
        if self.is_buffer_invalid_vietnamese() {
            return false;
        }
        // — reads `raw_input` positionally; borrowed, no copy.
        let raw = self.raw_input.as_slice_ref();
        // — 'w' at final position is English ("law"/"saw"/"raw" keep
        // restoring via the trailing-W branch).
        let w_at_end = raw.last().map(|(k, _, _)| *k == keys::W).unwrap_or(false);
        if w_at_end {
            return false;
        }
        // — context is judged around the LAST 'w' in the sequence.
        let Some(w_pos) = raw.iter().rposition(|(k, _, _)| *k == keys::W) else {
            return false;
        };
        // — a real consonant must follow 'w' (tone modifiers excluded).
        let has_consonants_after_w = raw[w_pos + 1..].iter().any(|(k, _, _)| {
            keys::is_consonant(*k) && !matches!(*k, keys::S | keys::F | keys::R | keys::X | keys::J)
        });
        if !has_consonants_after_w {
            return false;
        }
        // — 'w' must be medial (a vowel precedes it); word-initial 'w'
        // ("west", "water") keeps its English restore behaviour.
        raw[..w_pos].iter().any(|(k, _, _)| keys::is_vowel(*k))
    }
}

#[cfg(test)]
mod tests;
