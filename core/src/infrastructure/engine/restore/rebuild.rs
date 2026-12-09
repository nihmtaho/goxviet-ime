//! Rebuild displayed buffer output from Engine state.

use crate::data::{chars, keys};
use crate::infrastructure::engine::Result;
use crate::utils;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Rebuild output from position
    pub(in crate::infrastructure::engine) fn rebuild_from(&self, from: usize) -> Result {
        let mut output = Vec::with_capacity(self.buf.len() - from);
        let mut backspace = 0u8;

        for i in from..self.buf.len() {
            if let Some(c) = self.buf.get(i) {
                backspace += 1;

                if c.key == keys::D && c.stroke {
                    output.push(chars::get_d(c.caps));
                } else if let Some(ch) = chars::to_char(c.key, c.caps, c.tone, c.mark) {
                    output.push(ch);
                } else if let Some(ch) = utils::key_to_char(c.key, c.caps) {
                    output.push(ch);
                }
            }
        }

        if output.is_empty() {
            Result::none()
        } else {
            Result::send(backspace, &output)
        }
    }

    /// Rebuild output from position with explicit backspace count
    /// Used when we need to specify exact number of chars to delete on screen
    /// (e.g., after popping a character, old_length is the screen length before pop)
    pub(in crate::infrastructure::engine) fn rebuild_from_with_backspace(
        &self,
        from: usize,
        old_screen_len: usize,
    ) -> Result {
        let mut output = Vec::with_capacity(self.buf.len() - from);

        for i in from..self.buf.len() {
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

        if output.is_empty() {
            Result::send(old_screen_len as u8, &[])
        } else {
            Result::send(old_screen_len as u8, &output)
        }
    }

    /// Rebuild buffer from `from` position and inject new text after backspacing
    /// Rebuild output from position after a new character was inserted
    ///
    /// Unlike rebuild_from, this accounts for the fact that the last character
    /// in the buffer was just added but NOT yet displayed on screen.
    /// So backspace count = (chars from `from` to BEFORE the new char)
    /// Because the last char (newly added) is not yet on screen, it doesn't need to be backspaced.
    /// And output = (chars from `from` to end INCLUDING new char)
    pub(in crate::infrastructure::engine) fn rebuild_from_after_insert(
        &self,
        from: usize,
    ) -> Result {
        if self.buf.is_empty() {
            return Result::none();
        }

        let mut output = Vec::with_capacity(self.buf.len() - from);
        // Backspace = number of chars from `from` to BEFORE the new char
        // The new char (last in buffer) hasn't been displayed yet
        // SAFETY: Clamp to u8::MAX to prevent overflow
        let backspace = self
            .buf
            .len()
            .saturating_sub(1)
            .saturating_sub(from)
            .min(u8::MAX as usize) as u8;

        for i in from..self.buf.len() {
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

        if output.is_empty() {
            Result::none()
        } else {
            Result::send(backspace, &output)
        }
    }
}
