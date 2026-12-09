use super::super::{Engine, Result};
use crate::utils;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Helper to handle break sequence commit.
    ///
    /// — break keys
    /// RETAIN the committed word: the buffer is pushed to word history and the
    /// break char counts as one separator in the backspace-restore window
    /// (`spaces_after_commit = 1`), so `word.` + Backspace + tone modifier can
    /// still edit the word. With an empty buffer, any key with VISIBLE output
    /// extends the window (reference's `break_key_to_char` map for punctuation);
    /// navigation keys (TAB/RETURN/arrows) clear the history.
    /// Plain digits never reach here: they are buffered as ordinary word
    /// content (see `handle_normal_letter`), so they cost one backspace each
    /// as buffer characters rather than as counted separators.
    pub(in crate::infrastructure::engine) fn commit_and_break_sequence(
        &mut self,
        key: u16,
        caps: bool,
        shift: bool,
    ) -> Result {
        // — run the auto-restore ladder before the buffer is committed.
        // When it fires, the ladder already left the buffer in plain-keystroke
        // form (repopulates from raw_input; GV does this via
        // sync_buffer_with_raw_input() inside each restore branch).
        let restore_result = self.try_auto_restore_on_break();

        // — push committed buffer to history and arm the restore
        // window; visible characters extend it, navigation keys clear it.
        if !self.buf.is_empty() {
            if self.word_history_enabled {
                self.word_history.push(&self.buf, &self.raw_input);
            }
            self.spaces_after_commit = 1; // Break char counts as 1 space for restore
        } else if self.spaces_after_commit > 0 && utils::key_to_char_ext(key, caps, shift).is_some()
        {
            // — visible output keeps the word one more backspace away.
            // reference's map here is `break_key_to_char` (punctuation incl. shifted
            // symbols); plain digits are NOT break keys in reference —
            // they are buffered as ordinary content and cost exactly one backspace
            // each before the window is reached. GoxViet mirrors that: digits are
            // buffered in `handle_normal_letter` and never arrive at this branch,
            // so it handles punctuation only. A digit still costs exactly one
            // backspace before the window is reached, just as a buffer character:
            // "word." + "123" + Bs×4 restores "word" in both engines, and a
            // digit never clears the history/window.
            self.spaces_after_commit = self.spaces_after_commit.saturating_add(1);
        } else {
            // — keys with NO visible output (TAB, RETURN, arrows)
            // indicate the user moved away: clear the history and the window.
            self.word_history.clear();
            self.spaces_after_commit = 0;
        }

        // The break-char shortcut prefix accumulates across break keys (e.g.
        // `--` → `—`), so it must survive the reset that ends this key's
        // commit. `clear()` now drops the prefix for real word boundaries
        // (space/ESC call it directly), so carry it over explicitly here.
        let shortcut_prefix = std::mem::take(&mut self.shortcut_prefix);
        self.clear();
        self.shortcut_prefix = shortcut_prefix;
        self.cached_syllable_boundary = None;
        self.is_english_word = false;
        restore_result
    }

    /// Handle Shift+Backspace - delete entire word
    ///
    /// Returns Result with backspace count equal to the current displayed word length.
    /// After this, the buffer is completely cleared.
    ///
    /// # Returns
    /// * `Result::send(backspace_count, &[])` if buffer has content
    /// * `Result::none()` if buffer is empty
    pub fn handle_shift_backspace(&mut self) -> Result {
        // If buffer is empty, nothing to delete
        if self.buf.is_empty() {
            // If we have spaces after commit, delete them all and restore previous word
            if self.spaces_after_commit > 0 {
                let spaces_to_delete = self.spaces_after_commit;
                self.spaces_after_commit = 0;

                // Restore previous word from history (only if feature is enabled)
                if self.word_history_enabled {
                    if let Some((restored_buf, _restored_raw)) = self.word_history.pop() {
                        // Calculate the full word length to delete
                        // SAFETY: Clamp to u8::MAX to prevent overflow
                        let word_len = restored_buf
                            .to_full_string()
                            .chars()
                            .count()
                            .min(u8::MAX as usize) as u8;
                        // Don't restore - just return total delete count (spaces + word)
                        return Result::send(spaces_to_delete + word_len, &[]);
                    }
                }

                return Result::send(spaces_to_delete, &[]);
            }

            return Result::none();
        }

        // Calculate the displayed word length (full Vietnamese string with diacritics)
        let displayed_word = self.buf.to_full_string();
        // SAFETY: Clamp to u8::MAX to prevent overflow
        let char_count = displayed_word.chars().count().min(u8::MAX as usize) as u8;

        // Clear everything
        self.buf.clear();
        self.raw_input.clear();
        self.last_transform = None;
        self.cached_syllable_boundary = None;
        self.is_english_word = false;
        self.has_non_letter_prefix = false;
        // The deleted word is gone without a commit: if it was the auto-capitalised
        // word that opened the sentence, the cursor is back at that boundary.
        self.reset_auto_capitalise(true);

        // Return backspace count to delete displayed characters
        Result::send(char_count, &[])
    }

    /// Handle key event - main entry point
    ///
    /// # Arguments
    /// * `key` - macOS virtual keycode
    /// * `caps` - true if Caps Lock is active (for uppercase letters)
    /// * `ctrl` - true if Cmd/Ctrl/Alt is pressed (bypasses IME)
    pub fn on_key(&mut self, key: u16, caps: bool, ctrl: bool) -> Result {
        // reference compatibility: non-ext `on_key` only receives caps, so treat caps as
        // shift for restore purposes (caps || shift both yield uppercase letters).
        self.on_key_ext(key, caps, ctrl, caps)
    }

    /// Process a key event with an optional Unicode character override.
    ///
    /// Used for Option-modified keys on macOS where the keycode maps to one char
    /// but the actual Unicode char is different (e.g. Option+V → √ instead of 'v').
    /// Accumulates non-alphabetic chars in `shortcut_prefix` for multi-char immediate
    /// shortcuts like √√ → ✅.
    pub fn on_key_with_char(
        &mut self,
        key: u16,
        caps: bool,
        ctrl: bool,
        shift: bool,
        ch: Option<char>,
    ) -> Result {
        if ctrl {
            self.shortcut_prefix.clear();
            return self.on_key_ext(key, caps, ctrl, shift);
        }

        if let Some(c) = ch {
            if !c.is_alphabetic() {
                // Cap prefix to prevent unbounded growth for long non-matching sequences
                if self.shortcut_prefix.chars().count() >= 64 {
                    self.shortcut_prefix.clear();
                }
                self.shortcut_prefix.push(c);

                let method = self.current_input_method();
                let prefix_chars: Vec<char> = self.shortcut_prefix.chars().collect();
                for start in 0..prefix_chars.len() {
                    let suffix: String = prefix_chars[start..].iter().collect();
                    if let Some(_m) = self
                        .shortcuts
                        .try_match_for_method(&suffix, None, false, method)
                    {
                        // Chars in suffix minus 1 (the current key is not yet on screen).
                        let bs = suffix.chars().count().saturating_sub(1) as u8;
                        let output: Vec<char> = _m.output.chars().collect();
                        let mut result = Result::send(bs, &output);
                        result.flags |= 0x01; // FLAG_KEY_CONSUMED
                        self.shortcut_prefix.clear();
                        return result;
                    }
                }
                return Result::none();
            }
        }

        self.shortcut_prefix.clear();
        self.on_key_ext(key, caps, ctrl, shift)
    }
}

impl Engine {
    /// Handle Shift+Backspace - delete entire word
    ///
    /// Returns Result with backspace count equal to the current displayed word length.
    /// After this, the buffer is completely cleared.
    ///
    /// # Returns
    /// * `Result::send(backspace_count, &[])` if buffer has content
    /// * `Result::none()` if buffer is empty
    pub fn handle_shift_backspace(&mut self) -> Result {
        self.state.handle_shift_backspace()
    }
    /// Handle key event - main entry point
    ///
    /// # Arguments
    /// * `key` - macOS virtual keycode
    /// * `caps` - true if Caps Lock is active (for uppercase letters)
    /// * `ctrl` - true if Cmd/Ctrl/Alt is pressed (bypasses IME)
    pub fn on_key(&mut self, key: u16, caps: bool, ctrl: bool) -> Result {
        self.state.on_key(key, caps, ctrl)
    }
    /// Process a key event with an optional Unicode character override.
    ///
    /// Used for Option-modified keys on macOS where the keycode maps to one char
    /// but the actual Unicode char is different (e.g. Option+V → √ instead of 'v').
    /// Accumulates non-alphabetic chars in `shortcut_prefix` for multi-char immediate
    /// shortcuts like √√ → ✅.
    pub fn on_key_with_char(
        &mut self,
        key: u16,
        caps: bool,
        ctrl: bool,
        shift: bool,
        ch: Option<char>,
    ) -> Result {
        self.state.on_key_with_char(key, caps, ctrl, shift, ch)
    }
}
