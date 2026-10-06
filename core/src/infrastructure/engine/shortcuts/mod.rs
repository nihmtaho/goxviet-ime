//! Shortcut trigger and word-boundary application.

use super::Result;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Try word boundary shortcuts (triggered by space, punctuation, etc.)
    /// The `trigger_char` determines whether the trigger char is appended to the output
    /// (space appends, punctuation/Enter do not — the platform types those).
    pub(in crate::infrastructure::engine) fn try_word_boundary_shortcut_with_char(
        &mut self,
        trigger_char: char,
    ) -> Result {
        // Allow shortcuts with special char prefix (like "#fne").
        // If shortcut_prefix is set, we still try to match even with empty buffer.
        if self.buf.is_empty() && self.shortcut_prefix.is_empty() {
            return Result::none();
        }

        // Check global shortcuts enabled flag
        if !self.shortcuts_enabled {
            return Result::none();
        }

        // Don't trigger shortcut if word has non-letter prefix
        // e.g., "149k" should NOT match shortcut "k"
        // But DO allow shortcut_prefix (like "#fne") - that's intentional.
        if self.has_non_letter_prefix {
            return Result::none();
        }

        // Build full trigger string including shortcut_prefix if present
        let full_trigger = if self.shortcut_prefix.is_empty() {
            self.buf.to_full_string()
        } else {
            format!("{}{}", self.shortcut_prefix, self.buf.to_full_string())
        };

        let input_method = self.current_input_method();

        // Check for word boundary shortcut match
        // For SPACE: append to output (space is consumed by the result text).
        // For punctuation/Enter: pass None - don't append, platform layer types it.
        let key_char = if trigger_char == ' ' { Some(' ') } else { None };
        if let Some(m) =
            self.shortcuts
                .try_match_for_method(&full_trigger, key_char, true, input_method)
        {
            let output: Vec<char> = m.output.chars().collect();
            // Clamp the usize trigger length to u8::MAX before the cast —
            // `as u8` alone wraps (256 -> 0), losing all backspaces.
            return Result::send(m.backspace_count.min(u8::MAX as usize) as u8, &output);
        }

        Result::none()
    }

    /// Accumulates `ch` in `shortcut_prefix` and checks for an immediate shortcut match.
    /// Returns `Result::send(...)` with FLAG_KEY_CONSUMED bit set on match, or `Result::none()`.
    pub(in crate::infrastructure::engine) fn try_break_char_shortcut(
        &mut self,
        ch: char,
    ) -> Result {
        // Cap prefix to prevent unbounded growth for long non-matching sequences
        if self.shortcut_prefix.chars().count() >= 64 {
            self.shortcut_prefix.clear();
        }
        self.shortcut_prefix.push(ch);

        if !self.shortcuts_enabled {
            return Result::none();
        }

        let method = self.current_input_method();
        let prefix_chars: Vec<char> = self.shortcut_prefix.chars().collect();
        for start in 0..prefix_chars.len() {
            let suffix: String = prefix_chars[start..].iter().collect();
            if let Some(m) = self
                .shortcuts
                .try_match_for_method(&suffix, None, false, method)
            {
                let bs = (suffix.chars().count().saturating_sub(1)) as u8;
                let output: Vec<char> = m.output.chars().collect();
                let mut result = Result::send(bs, &output);
                result.flags |= 0x01; // FLAG_KEY_CONSUMED
                self.shortcut_prefix.clear();
                return result;
            }
        }
        Result::none()
    }
}
