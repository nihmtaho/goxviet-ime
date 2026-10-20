//! Restore and validation modules for the Engine facade.

pub mod boundary;
mod english;
mod rebuild;

pub use crate::infrastructure::engine::state::restore::{
    auto_restore_english, build_raw_output, build_raw_output_from, find_first_transform_position,
    has_vietnamese_transforms, instant_restore_english, restore_to_raw,
};

use crate::data::{chars::mark, keys, tone};
use crate::infrastructure::engine::buffer::Char;
use crate::infrastructure::engine::state::restore as state_restore;
use crate::infrastructure::engine::{Result, Transform};
use crate::utils;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    pub(in crate::infrastructure::engine) fn arm_restored_buffer(&mut self) {
        self.restored_pending_clear = true;
        self.restored_is_ascii = !self
            .buf
            .iter()
            .any(|c| c.tone != tone::NONE || c.mark != mark::NONE || c.stroke);
        self.re_detect_pending_u_horn();
        self.re_detect_last_transform();
    }

    /// — restore the deferred
    /// u-horn marker from a trailing `u(no tone) + o(horn)` buffer pattern.
    pub(in crate::infrastructure::engine) fn re_detect_pending_u_horn(&mut self) {
        self.pending_u_horn_pos = None;
        let len = self.buf.len();
        if len < 2 {
            return;
        }

        if let (Some(u), Some(o)) = (self.buf.get(len - 2), self.buf.get(len - 1)) {
            if u.key == keys::U && u.tone == tone::NONE && o.key == keys::O && o.tone == tone::HORN
            {
                self.pending_u_horn_pos = Some(len - 2);
            }
        }
    }

    /// — reconstruct modifier
    /// toggle state from the restored buffer so a repeated modifier can revert it.
    pub(in crate::infrastructure::engine) fn re_detect_last_transform(&mut self) {
        self.last_transform = None;
        let is_vni = self.method == 1;

        if let Some(c) = self.buf.iter().rev().find(|c| c.mark != mark::NONE) {
            let key = if is_vni {
                match c.mark {
                    mark::HUYEN => keys::N2,
                    mark::HOI => keys::N3,
                    mark::NGA => keys::N4,
                    mark::NANG => keys::N5,
                    _ => keys::N1,
                }
            } else {
                match c.mark {
                    mark::HUYEN => keys::F,
                    mark::HOI => keys::R,
                    mark::NGA => keys::X,
                    mark::NANG => keys::J,
                    _ => keys::S,
                }
            };
            self.last_transform = Some(Transform::Mark(key, c.mark));
            return;
        }

        let Some(c) = self.buf.last() else { return };
        if c.tone == tone::NONE {
            return;
        }

        let key = if is_vni {
            match c.tone {
                tone::CIRCUMFLEX => keys::N6,
                _ if c.key == keys::A => keys::N8,
                _ => keys::N7,
            }
        } else {
            match c.tone {
                tone::CIRCUMFLEX => c.key,
                _ => keys::W,
            }
        };
        self.last_transform = Some(Transform::Tone(key, c.tone));
    }

    /// Instant restore to raw ASCII including the newly-typed char (no trailing space).
    ///
    /// Used when a new consonant would form an invalid NA-PAC combination.
    /// At this point `raw_input` already contains the new key (pushed before `process()`).
    pub(in crate::infrastructure::engine) fn instant_restore_to_raw_with_char(&mut self) -> Result {
        let backspace = self
            .buf
            .len()
            .min(self.raw_input.len())
            .min(u8::MAX as usize) as u8;
        let output: Vec<char> = self
            .raw_input
            .iter()
            .filter_map(|(k, c, s)| crate::utils::key_to_char_ext(k, c, s))
            .collect();
        self.buf.clear();
        self.sync_buffer_with_raw_input();
        self.last_transform = None;
        self.is_english_word = true;
        Result::send(backspace, &output)
    }

    /// Called when ESC is pressed. Replaces transformed output with original keystrokes.
    /// Example: "tẽt" (from typing "text" in Telex) → "text"
    /// Uses the captured telex_double_raw when available so reverts restore exactly.
    pub(in crate::infrastructure::engine) fn restore_to_raw(&self) -> Result {
        if self.raw_input.is_empty() || self.buf.is_empty() {
            return Result::none();
        }

        let raw_chars: Vec<char> = if let Some(ref base_raw) = self.telex_double_raw {
            let mut chars: Vec<char> = base_raw.chars().collect();
            for (key, caps, shift) in self.raw_input.iter().skip(self.telex_double_raw_len) {
                if let Some(ch) = utils::key_to_char_ext(key, caps, shift) {
                    chars.push(ch);
                }
            }
            chars
        } else {
            state_restore::build_raw_output(&self.raw_input)
        };

        if raw_chars.is_empty() {
            return Result::none();
        }

        let buffer_str = self.buf.to_full_string();
        let raw_str: String = raw_chars.iter().collect();
        if !self.had_any_transform && buffer_str == raw_str {
            return Result::none();
        }

        Result::send(self.buf.len() as u8, &raw_chars)
    }

    /// Restore raw_input from buffer (for ESC restore to work after backspace-restore)
    // DEPRECATED: This function is no longer used after fixing backspace restoration
    // We now store raw_input directly in WordHistory instead of reconstructing it
    // from transformed buffer characters (which loses the original keystroke sequence)
    /// Sync internal buffer with raw input (used for English restoration)
    pub(in crate::infrastructure::engine) fn sync_buffer_with_raw_input(&mut self) {
        self.buf.clear();
        for (key, caps, _shift) in self.raw_input.iter() {
            self.buf.push(Char::new(key, caps));
        }
    }

    /// Check if current buffer should be restored to English based on confidence
    /// Returns Some(Result) if restore happened, None otherwise
    pub(in crate::infrastructure::engine) fn check_and_restore_english(
        &mut self,
        offset: u8,
        strict_mode: bool,
    ) -> Option<Result> {
        if !self.instant_restore_enabled {
            return None;
        }

        // CASE A: After double-consonant revert (ff, ss, rr), buffer has no transforms
        // but raw_input has more entries than buffer (consumed key). Restore to raw input
        // so "diferent" becomes "different", "efect" becomes "effect", etc.
        // NOTE: Skip this during the revert flow (when called from revert check with offset>0)
        // because the revert result hasn't been applied to display yet.
        if offset == 0 && self.is_english_word && self.raw_input.len() > self.buf.len() {
            let result = self.instant_restore_english();
            if !result.requires_action() {
                // No transforms to restore — let the caller produce its own result.
                return None;
            }
            self.sync_buffer_with_raw_input();
            self.last_transform = None; // Clear stale transform after English restore
            return Some(result);
        }

        // Restore conditions:
        // 1. Has transforms (tones/marks)
        if !self.has_vietnamese_transforms() {
            return None;
        }

        // Keep: a duplicated final consonant ("chứcc" from `chucwsc`) is never a
        // valid Vietnamese syllable, so the invalid-Vietnamese branch below would
        // "restore" it back to the raw keystrokes and eat the last letter. The
        // literal is intentional — keep the buffer we already rendered.
        // The keep yields when the raw keystrokes are a known English word
        // (`sextet`, `retest`, ...), whose duplicate came from a mid-word absorption.
        if self.duplicate_final_consonant_keep() {
            return None;
        }

        // A stroked `đ` is an explicit Vietnamese transform (`dd` is not an English
        // onset), so an incomplete `đ`-initial buffer (`đea` from `ddead`) is a word
        // in progress, not English. Only a raw English word (`address`) restores.
        if self.stroked_initial_keep() {
            return None;
        }

        // Medial `w` after a vowel is a Telex horn/breve attempt (`banwrg` →
        // `bẳng`), not the English letter the modifier+consonant signal reads it as.
        // Must sit above every restore branch; the boundary ladder consults it the
        // same way.
        if self.is_medial_w_vietnamese_skip() {
            return None;
        }

        // Heavy-absorption bypass: when raw_input has 2+ more entries than buf,
        // it means 2+ Telex/VNI modifier keys were absorbed (e.g. "safari" absorbs
        // f=huyền, aa=â, r=hỏi → 3 absorbed keys, raw=6 > buf=3).
        // In these cases the buffer is likely a misinterpretation of an English word,
        // not intentional Vietnamese typing (which typically absorbs at most 1 key for
        // the structural diacritic + maybe 1 for tone). We bypass the guard_valid
        // check and go straight to the dict lookup, which itself already has a safety
        // net: is_valid_vietnamese_syllable(output) → if the rendered buffer IS a real
        // Vietnamese word, is_english_dictionary_word() returns false and we don't restore.
        // Example: "safari" raw=6, buf=3, diff=3 ≥ 2 → bypass guard, "safari" in dict,
        //          "sẩi" not a real Vietnamese word → restore ✓
        // Example: "beeps" final (b,e,e,p,s) raw=5, buf=3, diff=2 ≥ 2 → bypass guard,
        //          "beeps" in dict, but "bếp" IS a real Vietnamese word → no restore ✓
        // Example: "boots" final raw=5, buf=3, diff=2 ≥ 2 → bypass guard,
        //          "boots" in dict, but "bốt" IS a real Vietnamese word → no restore ✓
        // Example: "boot" intermediate (b,o,o,t) raw=4, buf=3, diff=1 < 2 → guard fires ✓
        let raw_len = self.raw_input.len();
        let buf_len = self.buf.len();
        if raw_len >= buf_len + 2 {
            let is_dict = self.is_english_by_phonotactic();
            if is_dict {
                self.is_english_word = true;
                let mut result = self.instant_restore_english();
                result.backspace = result.backspace.saturating_sub(offset);
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // Priority 1c fast-path: hard-coded English-only sequences bypass the structural guard.
        // "mic" + Telex modifier R/F/X/W and "rayc..." are NEVER valid Vietnamese, so we
        // restore immediately without waiting for the word-boundary check.
        if self.method == 0 {
            use crate::data::keys as k;
            let raw_keys_1c: Vec<u16> = self.raw_input.iter().map(|(key, _, _)| key).collect();
            const MIC_ENGLISH_MODS: &[u16] = &[k::R, k::F, k::X, k::W];
            let is_1c = (raw_keys_1c.len() >= 4
                && raw_keys_1c[0] == k::M
                && raw_keys_1c[1] == k::I
                && raw_keys_1c[2] == k::C
                && MIC_ENGLISH_MODS.contains(&raw_keys_1c[3]))
                || (raw_keys_1c.len() >= 4
                    && raw_keys_1c[0] == k::R
                    && raw_keys_1c[1] == k::A
                    && raw_keys_1c[2] == k::Y
                    && raw_keys_1c[3] == k::C);
            if is_1c {
                self.is_english_word = true;
                let mut result = self.instant_restore_english();
                result.backspace = result.backspace.saturating_sub(offset);
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // Dictionary-backed heavy absorption: 3+ absorbed modifier keys AND the raw
        // keystrokes a known English word. The rendered buffer may still be a valid
        // Vietnamese syllable ("thế" from "theses"), which is why the guard below would
        // defer to the boundary — but a dictionary word with three absorbed modifiers is
        // stronger evidence than the structure check. Three, not two: `boost`/`roost`
        // absorb two and are the tone-before-coda spellings of `bốt`/`rốt`, so a lower
        // cut made the same Vietnamese word depend on where the tone key was typed.
        // Scoped to the dictionary so real Vietnamese input (whose raw is never an
        // English word) is untouched.
        if raw_len >= buf_len + 3 && self.raw_input_is_english_word() {
            self.is_english_word = true;
            let mut result = self.instant_restore_english();
            result.backspace = result.backspace.saturating_sub(offset);
            self.sync_buffer_with_raw_input();
            self.last_transform = None;
            return Some(result);
        }

        // A rendered Vietnamese word is a veto, not a tie-breaker: the English
        // verdict may only fire on raw keystrokes that are themselves an English
        // word. `chafso`/`cunxg`/`banwfg` are Vietnamese typing with modifiers
        // rewritten mid-word; `wars`/`wow` are English words whose raw form is the
        // evidence (`is_medial_w_vietnamese_skip` used to run after this ladder).
        if !self.raw_input_is_english_word() {
            let output = self.buf.to_full_string();
            if crate::data::viet_syllables::is_valid_vietnamese_syllable(&output) {
                return None;
            }
        }

        // Modifier+consonant English signal, live. A Telex tone key fused with the vowel
        // before it and a consonant right after ("text" → "tẽt", "next") is a shape no
        // Vietnamese coda allows — see `has_english_modifier_pattern` for its `s`/`j` and
        // sonorant-coda exemptions, which keep `tieest`/`bafn`/`barn` Vietnamese. The
        // boundary ladder already consults this; running it here makes the display clean
        // on the keystroke that completes the pattern instead of staying wrong until SPACE.
        if self.has_english_modifier_pattern() {
            self.is_english_word = true;
            let mut result = self.instant_restore_english();
            result.backspace = result.backspace.saturating_sub(offset);
            self.sync_buffer_with_raw_input();
            self.last_transform = None;
            return Some(result);
        }

        // Guard: if buffer is a valid Vietnamese syllable structure WITH its diacritical marks,
        // defer the English decision to the word-boundary check. This prevents mid-word false
        // restore when the raw input matches an English word but the RENDERED output is valid
        // Vietnamese (e.g. "bốt" from "boots": "bôt" after typing t is valid Vietnamese,
        // even though "boot" is in the English dict).
        // Note: we check c.tone (diacritical modifier: circumflex=1, horn=2) not c.mark (tone mark).
        // validate_with_tones([B,O,T],[0,CIRC,0]) = TRUE → defer to boundary ✓
        // validate_with_tones([A,B],[CIRC,0]) = FALSE (B not valid coda) → allow English check ✓
        let buf_keys_guard: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let buf_tones_guard: Vec<u8> = self.buf.iter().map(|c| c.tone).collect();
        let guard_valid = crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(&buf_keys_guard, &buf_tones_guard).is_valid;
        if guard_valid {
            return None; // Valid Vietnamese structure — let boundary check decide
        }

        // Guard: multi-syllable Vietnamese detection.
        // If the buffer has two diacritical-transformed vowels (tone != 0) separated by
        // at least one consonant, this is almost certainly a multi-syllable Vietnamese
        // sequence (e.g., "tuôcnăng"). Restoring it as English would be wrong.
        // Examples:
        //   tuôcnăng: ô(pos=2), ă(pos=5), consonants C+N between → multi-syllable Vietnamese ✓
        //   được: ư(pos=1), ợ(pos=2), adjacent → single syllable, not blocked ✓
        let tone_positions: Vec<usize> = self
            .buf
            .iter()
            .enumerate()
            .filter(|(_, c)| c.tone != 0)
            .map(|(i, _)| i)
            .collect();
        if tone_positions.len() >= 2 {
            for pair in tone_positions.windows(2) {
                let (p1, p2) = (pair[0], pair[1]);
                let has_consonant_between = (p1 + 1..p2).any(|i| {
                    self.buf
                        .get(i)
                        .is_some_and(|c| !crate::data::keys::is_vowel(c.key))
                });
                if has_consonant_between {
                    return None; // Multi-syllable Vietnamese sequence — don't restore as English
                }
            }
        }

        // Raw-suffix instant restore: check unfiltered raw_input for Telex-ambiguous suffixes.
        // In Telex, S(=sắc) and R(=hỏi) are tone modifiers that get stripped from filtered keys,
        // but in English words like "store"/"restore" they are real consonants.
        // We check the raw keys directly (before filtering) for these patterns.
        {
            use crate::data::keys as k;
            let raw_len = self.raw_input.len();
            if raw_len >= 5 {
                let last5: Vec<u16> = self
                    .raw_input
                    .iter()
                    .skip(raw_len - 5)
                    .map(|(key, _, _)| key)
                    .collect();
                // -store suffix: restore, store, offshore, etc.
                if last5 == [k::S, k::T, k::O, k::R, k::E] {
                    self.is_english_word = true;
                    let mut result = self.instant_restore_english();
                    result.backspace = result.backspace.saturating_sub(offset);
                    self.sync_buffer_with_raw_input();
                    self.last_transform = None;
                    return Some(result);
                }
            }
        }

        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();

        // Get Vietnamese validation first (needed to decide phonotactic key trimming)
        let buf_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let viet_validation =
            crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate(
                &buf_keys,
            );

        // Strip all non-initial Telex tone modifier keys when absorption occurred.
        // Absorbed tone keys (s=sắc, f=huyền, r=hỏi, x=ngã, j=nặng) appear in raw_input
        // but NOT as separate buf entries, so raw.len() > buf.len(). These absorbed keys
        // look like English consonants to the phonotactic engine:
        //   "casc"  → raw[C,A,S,C], SC at positions (2,3) → L2 cluster (98) → false restore
        //   "tieesp"→ raw[T,I,E,E,S,P], SP at (4,5) → L2 cluster (98) → false restore
        //   "dduwofng" → raw[D,D,U,W,O,F,N], FN at (5,6) → L8 impossible (80) → false restore
        // Position 0 is always kept so initial consonants like S("scope"), F("frost") are unaffected.
        let filtered_midword_keys: Vec<(u16, bool, bool)>;
        let phonotactic = {
            use crate::data::keys as k;
            const TELEX_TONE_MODIFIERS: &[u16] = &[k::R, k::S, k::F, k::X, k::J];
            let is_telex = self.method
                == crate::infrastructure::engine::types::config::InputMethod::Telex as u8;
            let keys_for_analysis: &[(u16, bool, bool)] =
                if is_telex && raw_keys.len() > self.buf.len() {
                    filtered_midword_keys = raw_keys
                        .iter()
                        .enumerate()
                        .filter(|&(i, &(key, _, _))| i == 0 || !TELEX_TONE_MODIFIERS.contains(&key))
                        .map(|(_, &kv)| kv)
                        .collect();
                    &filtered_midword_keys
                } else {
                    &raw_keys[..]
                };
            crate::infrastructure::external::english::phonotactic::PhonotacticEngine::analyze(
                keys_for_analysis,
            )
        };

        // Restore if: high English confidence (>=80) OR phonotactic match
        // But if buffer is VALID VIETNAMESE, be more conservative:
        // - Require very high confidence (>=90) AND dictionary match to override valid Vietnamese
        // - OR require invalid Vietnamese syllable
        // SPECIAL CASE: Short valid Vietnamese words (2 chars) should be restored more aggressively
        // because they're usually English prefixes (re, to, me, so, etc.)

        let should_restore = if viet_validation.is_valid {
            // Vietnamese collision case (e.g. "ban", "ca", "to", "moe" -> "me")
            // Only restore if we are SUPER confident it's English
            // CRITICAL FIX: Check dictionary against RAW input, not transformed buffer
            let raw_keys_only: Vec<u16> = self.raw_input.iter().map(|item| item.0).collect();
            let is_raw_dict = self.is_english_by_phonotactic();

            // SPECIAL HANDLING: For short 2-character valid Vietnamese words that are NOT
            // in the Vietnamese dictionary (like "re" which appears in English but not as standalone Vietnamese),
            // be more aggressive about restoration when tone/mark is applied.
            // These are usually English prefixes (re, de, to, so, me, etc.) followed by tone modifiers.
            // This catches cases like "rest" → tone on "e" → "ré" → restore to "res"
            //
            // EXCEPTION: If the user explicitly typed a Telex tone key (s, f, r, x, j) to add the mark,
            // we should trust the user's intent to type Vietnamese for these ambiguous short words,
            // UNLESS the word is in the English dictionary (handled separately).
            // This fixes the "rẻ" case (typed "rer") being restored to "rer".
            let is_telex_tone_key = if self.method
                == crate::infrastructure::engine::types::config::InputMethod::Telex as u8
            {
                use crate::data::keys::*;
                let last = raw_keys_only.last().cloned().unwrap_or(0);
                matches!(last, S | F | R | X | J | Z)
            } else {
                false
            };

            let is_short_undocumented =
                self.buf.len() <= 2 && self.has_vietnamese_transforms() && !is_raw_dict;

            if is_short_undocumented {
                // For short undocumented (not in Vietnamese dictionary) words with transforms,
                // use lower threshold: 75. These are likely English prefixes with accidental tone.
                if is_telex_tone_key {
                    // If user extensively used a tone key, require HIGH confidence or dictionary match.
                    // Since dictionary match is false here (is_raw_dict=false), we basically disable auto-restore
                    // for this case unless confidence is super high (e.g. 95+), implies very strong English pattern.
                    // "rer" has 75 confidence. "mos" has ?
                    phonotactic.english_confidence >= 95
                } else {
                    phonotactic.english_confidence >= 95
                }
            } else {
                // For documented Vietnamese words or longer words, use conservative threshold: 97.
                // This requires L2 onset clusters (98) or L1 invalid initials (100) to override
                // valid Vietnamese. L6 prefixes (95) are NOT strong enough on their own.
                (phonotactic.english_confidence >= 97)
                    || (phonotactic.english_confidence >= 80 && is_raw_dict)
            }
        } else {
            // Invalid Vietnamese - AGGRESSIVE restore
            // If it's not valid Vietnamese (e.g., "res", "xyz"), we should restore to English
            // unless it looks like Vietnamese phonotactics.
            // Lowered threshold to 60 because invalid Vietnamese SHOULD be restored.
            // This catches short words like "res" (confidence 75), "off" (confidence 70), etc.
            let is_raw_dict = self.is_english_by_phonotactic();

            if strict_mode {
                is_raw_dict
            } else {
                phonotactic.english_confidence >= 60 || is_raw_dict
            }
        };

        // Use the unused variable to silence lint
        let _ = viet_validation;

        if should_restore {
            self.is_english_word = true;
            let mut result = self.instant_restore_english();
            // Adjust backspace to account for pending characters (buffer > screen)
            result.backspace = result.backspace.saturating_sub(offset);

            self.sync_buffer_with_raw_input();
            self.last_transform = None; // Clear stale transform after English restore
            return Some(result);
        }

        None
    }
}

#[cfg(test)]
mod tests;
