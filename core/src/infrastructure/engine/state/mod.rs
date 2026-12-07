//! State management for Vietnamese IME
//!
//! Handles word history and raw input restoration.

mod engine_state;
pub mod history;
pub mod restore;

pub(crate) use engine_state::EngineState;
pub use history::WordHistory;
// restore module provides functions for raw input restoration

use super::Engine;
use crate::data::{chars, keys};
use crate::infrastructure::engine::buffer::Char;
use crate::utils;

impl EngineState {
    /// Clear buffer and raw input history
    pub fn clear(&mut self) {
        // Committing the word ends the "this word began at a sentence boundary"
        // window; only a Backspace that deletes it entirely re-arms the boundary
        // (see `reset_auto_capitalise`).
        self.reset_auto_capitalise(false);
        self.buf.clear();
        self.raw_input.clear();
        self.raw_mode = false;
        self.has_non_letter_prefix = false;
        self.last_transform = None;
        self.cached_syllable_boundary = None;
        self.is_english_word = false;
        self.had_mark_revert = false;
        self.had_circumflex_revert = false;
        self.pending_circumflex_hold = false;
        self.reverted_circumflex_key = None;
        self.had_vowel_triggered_circumflex = false;
        self.had_any_transform = false;
        self.telex_double_raw = None;
        self.telex_double_raw_len = 0;
        self.triple_tone_suppressed = false;
        self.last_bracket_key = None;
        self.restored_pending_clear = false;
        self.restored_is_ascii = false;
        self.pending_u_horn_pos = None;
        // A committed/cleared word also ends any in-progress break-char
        // shortcut prefix (e.g. a lone `-` typed before a space).
        self.shortcut_prefix.clear();
        // Note: Do NOT reset at_sentence_boundary, sentence_punct_pending, or
        // pending_punct_context here. These are set by the DOT/!/? or SPACE/ENTER
        // handlers *before* or *after* commit_and_break_sequence() calls clear();
        // resetting them here would erase them at the wrong time. They are reset
        // explicitly by the auto-capitalise handlers and by clear_all().
        // Note: Do NOT reset skip_w_shortcut here - it's a user config, not state
        // Note: Do NOT reset spaces_after_commit here - managed by on_key_ext
    }

    /// Auto-capitalise bookkeeping for every path that leaves no word in the
    /// buffer. `rearm` restores the sentence boundary, so the next letter is
    /// capitalised again after a delete that puts the cursor back at the start of
    /// the sentence; pass `false` when the key itself starts a new word.
    #[inline]
    pub(in crate::infrastructure::engine) fn reset_auto_capitalise(&mut self, rearm: bool) {
        if self.auto_capitalise_used {
            if rearm {
                self.at_sentence_boundary = true;
            }
            self.auto_capitalise_used = false;
        }
    }

    /// Clear everything including word history
    ///
    /// Used when cursor position changes (mouse click, selection-delete, etc.)
    /// to prevent restoring stale state from history.
    pub fn clear_all(&mut self) {
        self.clear();
        self.word_history.clear();
        self.spaces_after_commit = 0;
        // Also reset auto-capitalise boundary state so a stale boundary from before
        // the cursor jump does not capitalise the first letter at the new cursor position.
        self.at_sentence_boundary = false;
        self.sentence_punct_pending = false;
        self.pending_punct_context.clear();
    }

    /// Restore buffer from a Vietnamese word string
    ///
    /// Used when native app detects cursor at word boundary and wants to edit.
    /// Parses Vietnamese characters back to buffer components.
    pub fn restore_word(&mut self, word: &str) {
        self.clear();
        for c in word.chars() {
            if let Some(parsed) = chars::parse_char(c) {
                let mut ch = Char::new(parsed.key, parsed.caps);
                ch.tone = parsed.tone;
                ch.mark = parsed.mark;
                ch.stroke = parsed.stroke;
                self.buf.push(ch);
                // restore_word receives only key + caps; no shift info is preserved,
                // so default shift to false.
                self.raw_input.push(parsed.key, parsed.caps, false);
            }
        }

        // Arm the restored buffer so the next keystroke is interpreted against
        // it (modifier toggles, u-horn state) instead of a stale composition.
        self.arm_restored_buffer();

        // CRITICAL: Re-detect English status for the restored word
        // This ensures subsequent keys are handled correctly if backspaced into English
        if self.raw_input.len() >= 2
            && (self.is_english_by_phonotactic() || self.has_definite_english_pattern())
        {
            self.is_english_word = true;
        }
    }

    /// Get raw_input as an ASCII string preserving original case.
    pub(super) fn get_raw_input_string_preserve_case(&self) -> String {
        self.raw_input
            .iter()
            .filter_map(|(key, caps, shift)| utils::key_to_char_ext(key, caps, shift))
            .collect()
    }

    /// Check if current buffer is structurally invalid Vietnamese.
    ///
    /// Called mid-word (`is_medial_w_vietnamese_skip`) as well as at the word
    /// boundary, so the key/tone copies are stack arrays rather than `Vec`s.
    pub(super) fn is_buffer_invalid_vietnamese(&self) -> bool {
        if self.buf.is_empty() {
            return false;
        }
        let mut buf_keys = [0u16; crate::shared::buffer::MAX];
        let mut buf_tones = [0u8; crate::shared::buffer::MAX];
        let mut len = 0usize;
        for c in self.buf.iter() {
            buf_keys[len] = c.key;
            buf_tones[len] = c.tone;
            len += 1;
        }
        !crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(
            &buf_keys[..len], &buf_tones[..len],
        )
        .is_valid
    }

    /// Detect an alternating V-M-V-M / V-M-V-M-V pattern at the END of
    /// `raw_input` where the same vowel and same mark alternate. Used by the boundary
    /// keep-English ladder to recognise English words that absorbed a Telex tone
    /// modifier mid-word and then reverted it (e.g. `herere` → `here`).
    ///
    /// Returns `true` ONLY when:
    /// 1. raw_input is NOT a valid English word (so we don't accidentally override
    ///    real English like "theses" by reverting a legitimate letter);
    /// 2. raw_input has at least 4 chars;
    /// 3. either:
    ///    - last 5 keys form V-M-V-M-V with same vowel & same mark (e.g. `herere`),
    ///    - or last 4 keys form V-M-V-M with same vowel & same mark (e.g. `herer`);
    /// 4. buffer has no stroke (đ) — stroke indicates a different intent path.
    ///
    /// Ported from :5048-5116. GoxViet's per-keystroke
    /// logic differs from reference (it doesn't revert marks on already-circumflexed vowels),
    /// so the buf can be dirty at boundary — the ladder's `reconstruct_alternating_tail`
    /// rebuilds the clean form for emission.
    // Phase-2 perf: allocations here include a case-preserving raw String and an
    // `as_slice()` Vec of triples, plus the English-dictionary lookup. Boundary-only.
    pub(super) fn is_alternating_mark_pattern(&self) -> bool {
        use crate::data::keys as k;
        const TONE_MOD_KEYS: &[u16] = &[k::S, k::F, k::R, k::X, k::J];
        const VOWEL_KEYS: &[u16] = &[k::A, k::E, k::I, k::O, k::U, k::Y];

        // Build raw string from raw_input buffer (full keys incl. subsequent ones after
        // the telex_double_raw snapshot). The dictionary lookup handles ASCII case.
        let raw_input_str = self.get_raw_input_string_preserve_case();

        // Avoid overriding real English words like "theses".
        if crate::data::is_english_word(&raw_input_str) {
            return false;
        }

        if self.raw_input.len() < 4 {
            return false;
        }

        // The buffer must NOT have a stroke (đ) — that indicates a different intent path.
        // Note: diacritic marks (sắc/huyền/hỏi/ngã/nặng) and vowel modifiers (circumflex/horn)
        // are expected here for GoxViet (its per-keystroke logic differs from reference and may leave
        // the buf dirty). The ladder's reconstruct_alternating_word() rebuilds the clean form.
        let has_stroke = self.buf.iter().any(|c| c.stroke);
        if has_stroke {
            return false;
        }

        let n = self.raw_input.len();
        // Phase-2 perf: as_slice() boundary allocation; runs only on space/punct/enter.
        let raw: Vec<(u16, bool, bool)> = self.raw_input.as_slice();
        // Trailing keys, indexed from the end. c0 = trailing char, c1 = one-before, etc.
        // Read trailing keys (Shift/Caps ignored — keys are A..Z codes).
        let c0 = raw[n - 1].0;
        let c1 = raw[n - 2].0;
        let c2 = raw[n - 3].0;
        let c3 = raw[n - 4].0;

        // Pattern 1: V-M-V-M-V (ends with vowel) — `herere` = e-r-e-r-e → keep `here`.
        // Reading right→left: c4=V, c3=M, c2=V, c1=M, c0=V.
        let is_vmvmv = if n >= 5 {
            let c4 = raw[n - 5].0;
            VOWEL_KEYS.contains(&c0)
                && TONE_MOD_KEYS.contains(&c1)
                && VOWEL_KEYS.contains(&c2)
                && TONE_MOD_KEYS.contains(&c3)
                && VOWEL_KEYS.contains(&c4)
                && c1 == c3
                && c0 == c2
                && c2 == c4
        } else {
            false
        };

        // Pattern 2: V-M-V-M (ends with mark) — `herer` = e-r-e-r → keep `her`.
        // Reading right→left: c3=M, c2=V, c1=M, c0=V.
        let is_vmvm = TONE_MOD_KEYS.contains(&c0)
            && VOWEL_KEYS.contains(&c1)
            && TONE_MOD_KEYS.contains(&c2)
            && VOWEL_KEYS.contains(&c3)
            && c0 == c2
            && c1 == c3;

        is_vmvmv || is_vmvm
    }

    /// helper: returns `true` if the alternating pattern detected by
    /// `is_alternating_mark_pattern` is V-M-V-M-V (5-tail, ends with vowel); `false`
    /// if it is V-M-V-M (4-tail, ends with mark). Used by the ladder to pick the
    /// correct tail length for `tail_start = n - tail_len`. Caller must have
    /// already confirmed `is_alternating_mark_pattern()` is true.
    pub(super) fn last_alternating_pattern_is_vmvmv(&self) -> bool {
        let n = self.raw_input.len();
        if n < 5 {
            return false;
        }
        let raw: Vec<(u16, bool, bool)> = self.raw_input.as_slice();
        // V-M-V-M-V requires n >= 5 and the rightmost char to be a vowel.
        crate::data::keys::is_vowel(raw[n - 1].0)
    }

    /// Reconstruct ONLY the alternating tail of raw_input. The detector
    /// (`is_alternating_mark_pattern`) has already classified the pattern type
    /// (V-M-V-M-V at last 5 keys, or V-M-V-M at last 4 keys); this walker only walks
    /// those tail keys with revert-aware logic so the ladder can emit the clean form
    /// without rebuilding earlier doubled vowels / transforms in the prefix.
    ///
    /// Returned tuples are `(key, caps, shift, tone, mark)`. The shift bit is preserved
    /// so the ladder can use `key_to_char_ext(key, caps, shift)` (Task 8 parity) and
    /// emit Shift-typed symbols correctly — e.g. Shift+N1 = `!`, not `1`.
    ///
    /// Revert rules (mirroring reference per-keystroke logic, applied here once at boundary):
    ///   - Same tone modifier on an already-marked vowel → revert mark+tone,
    ///     AND append the modifier key as a LITERAL CHARACTER (e.g. the 2nd `r`
    ///     in the V-M-V-M-V tail becomes a literal `r`).
    ///   - Same vowel twice in a row on the first tail key (V₁) → consume the
    ///     2nd vowel as circumflex (tone=1) on the first (e.g. the 2nd `e` in
    ///     `herere` turns `ẻ` into `ể`, which the next `r` reverts).
    ///   - First tone modifier (M₁) on the prior vowel (which the prefix owns) →
    ///     append M₁ as literal (the prefix buf already carries the mark).
    ///   - Anything else → append as a literal char.
    ///
    /// Example trace for V-M-V-M-V `[e, r, e, r, e]` (the tail of `herere`):
    ///   [e] → [ẻ] (r) → [ể] (e consumed as circumflex) → [e, r] (r reverts + literal)
    ///   → [e, r, e] = "ere".
    // Phase-2 perf: boundary-path Vec allocation; runs only on space/punct/enter.
    pub(super) fn reconstruct_alternating_tail(
        &self,
        tail_keys: &[(u16, bool, bool)],
    ) -> Vec<(u16, bool, bool, u8, u8)> {
        use crate::data::keys as k;
        const TONE_MOD_KEYS: &[u16] = &[k::S, k::F, k::R, k::X, k::J];
        const VOWEL_KEYS: &[u16] = &[k::A, k::E, k::I, k::O, k::U, k::Y];

        // Each result entry: (key, caps, shift, mark, tone)
        let mut result: Vec<(u16, bool, bool, u8, u8)> = Vec::with_capacity(tail_keys.len());

        for &(key, caps, shift) in tail_keys.iter() {
            let is_tone_mod = TONE_MOD_KEYS.contains(&key);
            let is_vowel = VOWEL_KEYS.contains(&key);

            if is_tone_mod {
                let mod_mark = match key {
                    k::S => 1, // sắc
                    k::F => 2, // huyền
                    k::R => 3, // hỏi
                    k::X => 4, // ngã
                    k::J => 5, // nặng
                    _ => 0,
                };
                if let Some(last) = result.last_mut() {
                    if VOWEL_KEYS.contains(&last.0) && last.3 == mod_mark {
                        // Revert mark+tone on the vowel; append the modifier as literal.
                        last.3 = 0;
                        last.4 = 0;
                        result.push((key, caps, shift, 0, 0));
                        continue;
                    }
                    if VOWEL_KEYS.contains(&last.0) && last.3 == 0 {
                        last.3 = mod_mark;
                        continue;
                    }
                }
                // Tone modifier with empty/incompatible result → append as literal.
                result.push((key, caps, shift, 0, 0));
            } else if is_vowel {
                let same_vowel = result
                    .last()
                    .map(|last| last.0 == key && VOWEL_KEYS.contains(&key))
                    .unwrap_or(false);
                if same_vowel {
                    if let Some(last) = result.last_mut() {
                        if last.3 > 0 {
                            // Mark present → add tone=1, consume 2nd vowel.
                            last.4 = 1;
                            continue;
                        }
                        if last.4 == 0 {
                            // No mark yet → add tone=1 on first vowel (aa→â).
                            last.4 = 1;
                            continue;
                        }
                    }
                }
                result.push((key, caps, shift, 0, 0));
            } else {
                result.push((key, caps, shift, 0, 0));
            }
        }

        result
    }

    /// Check if raw_input history matches common English word patterns
    /// This is used for auto-restore on space detection
    /// Check if buffer has any Vietnamese transforms (tone, mark, stroke)
    /// Used to distinguish between Vietnamese and English words
    /// Example: "tét" has tone → Vietnamese, "test" no transforms → English
    /// Delegates to restore module.
    pub(super) fn has_vietnamese_transforms(&self) -> bool {
        restore::has_vietnamese_transforms(&self.buf)
    }

    /// Get buffer keys suitable for Vietnamese syllable validation
    /// Filters out W and F when they appear as Telex modifiers (not standalone vowels)
    /// Example: "trương" with buffer [T,R,U,O,W,F,N,G] → [T,R,U,O,N,G]
    ///
    /// This prevents the validator from rejecting Vietnamese words that use Telex modifiers
    /// like "ương" (uow + tone f) which contains W and F as modifiers, not as letter keys.
    pub(super) fn get_buffer_keys_for_validation(&self) -> Vec<u16> {
        let mut cleaned = Vec::new();

        for i in 0..self.buf.len() {
            let Some(c) = self.buf.get(i) else { continue };
            let key = c.key;

            // Skip W and F if they appear in the middle/end of buffer AND previous char is a vowel
            // This indicates they're Telex modifiers, not standalone characters
            if (key == keys::W || key == keys::F) && i > 0 {
                if let Some(prev) = self.buf.get(i - 1) {
                    // If previous is a vowel (a,e,i,o,u,y), then this W/F is a modifier
                    if keys::is_vowel(prev.key) {
                        // Skip this W/F - it's a modifier, not a letter
                        continue;
                    }
                }
            }

            cleaned.push(key);
        }

        cleaned
    }

    /// Returns true if the last two raw keystrokes are the same Telex modifier
    /// (tone key or vowel-doubling key), indicating an intentional revert.
    /// Runs on the break-key path; reads directly from the raw-input slice.
    pub(super) fn ends_with_double_modifier(&self) -> bool {
        if self.raw_input.len() < 2 {
            return false;
        }
        let raw = self.raw_input.as_slice_ref();
        let (last_key, _, _) = raw[raw.len() - 1];
        let (second_last_key, _, _) = raw[raw.len() - 2];
        if last_key != second_last_key {
            return false;
        }
        if self.method == 0 {
            matches!(
                last_key,
                keys::A
                    | keys::E
                    | keys::O
                    | keys::W
                    | keys::S
                    | keys::F
                    | keys::R
                    | keys::X
                    | keys::J
            )
        } else {
            matches!(
                last_key,
                keys::N1
                    | keys::N2
                    | keys::N3
                    | keys::N4
                    | keys::N5
                    | keys::N6
                    | keys::N7
                    | keys::N8
            )
        }
    }
}

impl Engine {
    pub fn clear(&mut self) {
        self.state.clear();
    }

    pub fn clear_all(&mut self) {
        self.state.clear_all();
    }

    pub fn restore_word(&mut self, word: &str) {
        self.state.restore_word(word);
    }
}

#[cfg(test)]
mod tests;
