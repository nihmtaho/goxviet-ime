use super::super::{Char, Result};
use crate::data::{
    chars::{self, mark, tone},
    keys,
};
use crate::utils;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Common revert logic: clear modifier, add key to buffer, rebuild output
    pub(in crate::infrastructure::engine) fn revert_and_rebuild(
        &mut self,
        pos: usize,
        key: u16,
        caps: bool,
    ) -> Result {
        // Calculate backspace BEFORE adding key (based on old buffer state)
        // SAFETY: Clamp to u8::MAX to prevent overflow
        let backspace = (self.buf.len() - pos).min(u8::MAX as usize) as u8;

        // Add the reverted key to buffer so validation sees the full sequence
        self.buf.push(Char::new(key, caps));

        // Build output from position (includes new key). reference uses chars::to_char to
        // preserve tone/mark on reverted vowels — e.g. `ấ` (sắc on â) reverts to
        // `á` (sắc on a), not plain `a`. GV was using key_to_char which strips
        // every diacritic — this dropped the sắc after `asaa` (cluster).
        let mut output: Vec<char> = Vec::with_capacity(self.buf.len().saturating_sub(pos));
        for i in pos..self.buf.len() {
            if let Some(c) = self.buf.get(i) {
                if c.key == keys::D && c.stroke {
                    output.push(chars::get_d(c.caps));
                } else if let Some(ch) = chars::to_char(c.key, c.caps, c.tone, c.mark) {
                    output.push(ch);
                } else if let Some(ch) = utils::key_to_char(c.key, c.caps) {
                    output.push(ch);
                }
            }
        }

        Result::send(backspace, &output)
    }
    /// Revert tone transformation
    pub(in crate::infrastructure::engine) fn revert_tone(
        &mut self,
        key: u16,
        caps: bool,
    ) -> Result {
        self.last_transform = None;
        // — Track which vowel triggered the circumflex revert so subsequent
        // same-key vowels (extended vowel mode) append raw instead of re-triggering
        // the circumflex transform. Cleared on backspace.
        self.reverted_circumflex_key = Some(key);

        for pos in self.buf.find_vowels().into_iter().rev() {
            let should_capture = self.buf.get(pos).is_some_and(|c| c.tone > tone::NONE);
            if should_capture {
                // Capture exact raw keystrokes before modification for restore.
                self.telex_double_raw = Some(self.get_raw_input_string_preserve_case());
                if self
                    .buf
                    .get(pos)
                    .is_some_and(|c| c.tone == tone::CIRCUMFLEX)
                {
                    self.had_circumflex_revert = true;
                }
                self.had_mark_revert = true;
                self.had_any_transform = true;
            }

            if let Some(c) = self.buf.get_mut(pos) {
                if c.tone > tone::NONE {
                    c.tone = tone::NONE;

                    // KEEP both keys in raw_input for accurate keystroke history.
                    // The first modifier key was already added by on_key(), and the
                    // second (revert) key was also added. Keeping both allows the
                    // phonotactic engine to detect double consonants (ff, ss, rr, etc.)
                    // which are strong English signals.

                    let result = self.revert_and_rebuild(pos, key, caps);

                    // Trim raw_input to match buf length after tone revert.
                    // When `oo` was typed, the second `o` applied circumflex (oo→ô), so
                    // raw_input has one extra entry vs buf. After reverting ô back to plain `oo`,
                    // buf and raw_input should be in sync again. Without this trim, a phantom
                    // discrepancy remains and causes the sync-to-raw logic below to mis-fire.
                    if self.raw_input.len() >= 2 {
                        let current = self.raw_input.pop();
                        self.raw_input.pop();
                        if let Some((key, caps, saved_shift)) = current {
                            self.raw_input.push(key, caps, saved_shift);
                        }
                    }
                    self.telex_double_raw_len = self.raw_input.len();

                    // Mark as English after tone revert - double modifier key = likely English
                    self.is_english_word = true;

                    return result;
                }
            }
        }
        self.is_english_word = false;
        Result::none()
    }
    /// Revert mark transformation
    pub(in crate::infrastructure::engine) fn revert_mark(
        &mut self,
        key: u16,
        caps: bool,
    ) -> Result {
        self.last_transform = None;

        for pos in self.buf.find_vowels().into_iter().rev() {
            let should_capture = self.buf.get(pos).is_some_and(|c| c.mark > mark::NONE);
            if should_capture {
                // Capture exact raw keystrokes before modification for restore.
                self.telex_double_raw = Some(self.get_raw_input_string_preserve_case());
                self.telex_double_raw_len = self.raw_input.len();
                self.had_mark_revert = true;
                self.had_any_transform = true;
            }

            if let Some(c) = self.buf.get_mut(pos) {
                if c.mark > mark::NONE {
                    c.mark = mark::NONE;

                    // KEEP both keys in raw_input for accurate keystroke history.
                    // Same rationale as revert_tone.

                    let result = self.revert_and_rebuild(pos, key, caps);

                    // Mark as English after mark revert - double modifier key = likely English
                    self.is_english_word = true;

                    return result;
                }
            }
        }
        self.is_english_word = false;
        Result::none()
    }
    /// Revert stroke transformation at specific position
    pub(in crate::infrastructure::engine) fn revert_stroke(
        &mut self,
        key: u16,
        pos: usize,
    ) -> Result {
        self.last_transform = None;

        // Early check if position is valid and char is stroked 'd'
        let should_revert = self
            .buf
            .get(pos)
            .is_some_and(|c| c.key == keys::D && c.stroke);

        if !should_revert {
            return Result::none();
        }

        // Capture exact raw keystrokes before revert for later restore.
        self.telex_double_raw = Some(self.get_raw_input_string_preserve_case());
        self.had_any_transform = true;

        // CRITICAL FIX: Calculate screen length BEFORE unstroke
        // We need to backspace the entire current output (e.g., "đa" = 2 chars)
        // not just the stroked char (1 char)
        let mut old_screen_len = 0;
        for i in pos..self.buf.len() {
            if let Some(ch) = self.buf.get(i) {
                if ch.key == keys::D && ch.stroke
                    || chars::to_char(ch.key, ch.caps, ch.tone, ch.mark).is_some()
                    || utils::key_to_char(ch.key, ch.caps).is_some()
                {
                    old_screen_len += 1; // 'đ' is 1 char; each remaining branch also adds 1
                }
            }
        }

        // Now we can safely mutate
        if let Some(c) = self.buf.get_mut(pos) {
            c.stroke = false; // Clear stroke

            // Add the key back to buffer
            // For "đ" -> "dd", we unstroke 'd' and add 'd'.
            let caps = c.caps;
            self.buf.push(Char::new(key, caps));

            // CRITICAL FIX: Mark as English to prevent re-stroke loop
            self.is_english_word = true;

            // Trim raw_input to match buf length to prevent CASE A misfires.
            // (mirrors what revert_tone does to keep raw_input in sync)
            while self.raw_input.len() > self.buf.len() {
                self.raw_input.pop();
            }
            self.telex_double_raw_len = self.raw_input.len();

            // Use the calculated screen length for backspace
            return self.rebuild_from_with_backspace(pos, old_screen_len);
        }

        Result::none()
    }
    /// Restore a stroked 'd' (and any following chars) to their raw keystrokes.
    ///
    /// Called when `buf.len() == 1` (only the stroked 'd' with nothing after it),
    /// meaning the user typed e.g. "ddd" — the third 'd' triggers an invalid-combo
    /// restore rather than a toggle back to "dd".
    ///
    /// Sets `raw_mode = true` so subsequent letters in the same word cannot
    /// re-apply the stroke transformation.
    pub(in crate::infrastructure::engine) fn restore_stroke_to_raw(
        &mut self,
        pos: usize,
    ) -> Result {
        self.last_transform = None;

        let should_revert = self
            .buf
            .get(pos)
            .is_some_and(|c| c.key == keys::D && c.stroke);

        if should_revert {
            self.telex_double_raw = Some(self.get_raw_input_string_preserve_case());
            self.telex_double_raw_len = self.raw_input.len();
            self.had_any_transform = true;
        }

        if !should_revert {
            return Result::none();
        }

        // Compute how many screen characters are currently displayed from `pos` onward.
        let mut old_screen_len: usize = 0;
        for i in pos..self.buf.len() {
            if let Some(ch) = self.buf.get(i) {
                if ch.key == keys::D && ch.stroke
                    || chars::to_char(ch.key, ch.caps, ch.tone, ch.mark).is_some()
                    || utils::key_to_char(ch.key, ch.caps).is_some()
                {
                    old_screen_len += 1; // 'đ' is 1 char; each remaining branch also adds 1
                }
            }
        }

        // Collect raw chars BEFORE mutating buf.
        let raw_chars: Vec<char> = self
            .raw_input
            .iter()
            .filter_map(|(k, c, s)| utils::key_to_char_ext(k, c, s))
            .collect();

        if raw_chars.is_empty() {
            return Result::none();
        }

        // Sync buf to raw (plain chars, no transforms).
        self.sync_buffer_with_raw_input();
        self.is_english_word = true;
        // Lock out further Vietnamese transforms for this word.
        self.raw_mode = true;

        Result::send(old_screen_len as u8, &raw_chars)
    }
    /// Try to apply remove modifier
    /// Returns Some(Result) if a mark/tone was removed, None if nothing to remove
    /// When None is returned, the key falls through to handle_normal_letter()
    pub(in crate::infrastructure::engine) fn try_remove(&mut self) -> Option<Result> {
        self.last_transform = None;
        for pos in self.buf.find_vowels().into_iter().rev() {
            if let Some(c) = self.buf.get_mut(pos) {
                if c.mark > mark::NONE {
                    c.mark = mark::NONE;
                    return Some(self.rebuild_from(pos));
                }
                if c.tone > tone::NONE {
                    c.tone = tone::NONE;
                    return Some(self.rebuild_from(pos));
                }
            }
        }
        // Nothing to remove - return None so key can be processed as normal letter
        // This allows shortcuts like "zz" to work
        None
    }
}
