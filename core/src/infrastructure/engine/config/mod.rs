//! Engine configuration and public configuration methods.

pub use super::core_types::config::*;

use super::{Engine, ShortcutTable};

use crate::infrastructure::engine::state::EngineState;
impl EngineState {
    /// Get current buffer as a full Vietnamese string
    pub fn get_buffer(&self) -> String {
        self.buf.to_full_string()
    }

    pub fn set_method(&mut self, method: u8) {
        self.method = method;
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.buf.clear();
            self.word_history.clear();
            self.spaces_after_commit = 0;
            self.reset_auto_capitalise(false);
        }
    }

    /// Set whether to skip w→ư shortcut in Telex mode
    pub fn set_skip_w_shortcut(&mut self, skip: bool) {
        self.skip_w_shortcut = skip;
    }

    /// Set whether ESC key restores raw ASCII
    pub fn set_esc_restore(&mut self, enabled: bool) {
        self.esc_restore_enabled = enabled;
    }

    /// Set whether to enable free tone placement (skip validation)
    pub fn set_free_tone(&mut self, enabled: bool) {
        self.free_tone_enabled = enabled;
    }

    /// Set whether to use modern orthography for tone placement
    pub fn set_modern_tone(&mut self, modern: bool) {
        self.modern_tone = modern;
    }

    /// Set whether English auto-restore is enabled
    pub fn set_english_auto_restore(&mut self, enabled: bool) {
        self.instant_restore_enabled = enabled;
    }

    /// Set whether an English dictionary word wins over a valid Vietnamese
    /// render (`this` → `this`, not `thí`). Opt-in, off by default.
    pub fn set_english_priority(&mut self, enabled: bool) {
        self.english_priority_enabled = enabled;
    }

    /// Set whether bracket shortcuts are enabled ([→ơ, ]→ư in Telex mode)
    pub fn set_bracket_shortcuts(&mut self, enabled: bool) {
        self.bracket_shortcuts_enabled = enabled;
    }

    /// Set whether foreign consonants (z, w, j, f) are allowed as initials
    pub fn set_foreign_consonants(&mut self, enabled: bool) {
        self.foreign_consonants_enabled = enabled;
    }

    /// Set whether auto-capitalise after sentence end is enabled
    pub fn set_auto_capitalise(&mut self, enabled: bool) {
        self.auto_capitalise_enabled = enabled;
    }

    /// Set whether word history backspace-after-space restore is enabled
    pub fn set_word_history_enabled(&mut self, enabled: bool) {
        self.word_history_enabled = enabled;
    }

    /// Set the byte encoding the FFI returns the text in.
    pub fn set_output_encoding(&mut self, encoding: crate::features::encoding::OutputEncoding) {
        self.output_encoding = encoding;
    }

    /// Current output encoding.
    pub fn output_encoding(&self) -> crate::features::encoding::OutputEncoding {
        self.output_encoding
    }

    /// Return the number of words currently stored in the word history ring buffer.
    ///
    /// Exposed for integration-test assertions (e.g. verifying capacity = 10).
    pub fn word_history_len(&self) -> usize {
        self.word_history.len()
    }

    pub fn shortcuts(&self) -> &ShortcutTable {
        &self.shortcuts
    }

    pub fn shortcuts_mut(&mut self) -> &mut ShortcutTable {
        &mut self.shortcuts
    }
}

impl Engine {
    /// Get current buffer as a full Vietnamese string
    pub fn get_buffer(&self) -> String {
        self.state.get_buffer()
    }
    pub fn set_method(&mut self, method: u8) {
        self.state.set_method(method)
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.state.set_enabled(enabled)
    }
    /// Set whether to skip w→ư shortcut in Telex mode
    pub fn set_skip_w_shortcut(&mut self, skip: bool) {
        self.state.set_skip_w_shortcut(skip)
    }
    /// Set whether ESC key restores raw ASCII
    pub fn set_esc_restore(&mut self, enabled: bool) {
        self.state.set_esc_restore(enabled)
    }
    /// Set whether to enable free tone placement (skip validation)
    pub fn set_free_tone(&mut self, enabled: bool) {
        self.state.set_free_tone(enabled)
    }
    /// Set whether to use modern orthography for tone placement
    pub fn set_modern_tone(&mut self, modern: bool) {
        self.state.set_modern_tone(modern)
    }
    /// Set whether English auto-restore is enabled
    pub fn set_english_auto_restore(&mut self, enabled: bool) {
        self.state.set_english_auto_restore(enabled)
    }
    /// Set whether an English dictionary word wins over a valid Vietnamese render
    pub fn set_english_priority(&mut self, enabled: bool) {
        self.state.set_english_priority(enabled)
    }
    /// Set whether bracket shortcuts are enabled ([→ơ, ]→ư in Telex mode)
    pub fn set_bracket_shortcuts(&mut self, enabled: bool) {
        self.state.set_bracket_shortcuts(enabled)
    }
    /// Set whether foreign consonants (z, w, j, f) are allowed as initials
    pub fn set_foreign_consonants(&mut self, enabled: bool) {
        self.state.set_foreign_consonants(enabled)
    }
    /// Set whether auto-capitalise after sentence end is enabled
    pub fn set_auto_capitalise(&mut self, enabled: bool) {
        self.state.set_auto_capitalise(enabled)
    }
    /// Set whether word history backspace-after-space restore is enabled
    pub fn set_word_history_enabled(&mut self, enabled: bool) {
        self.state.set_word_history_enabled(enabled)
    }
    /// Set the byte encoding the FFI returns the text in
    pub fn set_output_encoding(&mut self, encoding: crate::features::encoding::OutputEncoding) {
        self.state.set_output_encoding(encoding)
    }
    /// Current output encoding
    pub fn output_encoding(&self) -> crate::features::encoding::OutputEncoding {
        self.state.output_encoding()
    }
    /// Return the number of words currently stored in the word history ring buffer.
    ///
    /// Exposed for integration-test assertions (e.g. verifying capacity = 10).
    pub fn word_history_len(&self) -> usize {
        self.state.word_history_len()
    }
    pub fn shortcuts(&self) -> &ShortcutTable {
        self.state.shortcuts()
    }
    pub fn shortcuts_mut(&mut self) -> &mut ShortcutTable {
        self.state.shortcuts_mut()
    }

    pub(crate) fn esc_restore_enabled(&self) -> bool {
        self.state.esc_restore_enabled
    }

    pub fn is_english_word(&self) -> bool {
        self.state.is_english_word
    }

    pub fn set_shortcuts_enabled(&mut self, enabled: bool) {
        self.state.shortcuts_enabled = enabled;
    }
}

mod input_method {
    use super::super::{EngineState, InputMethod};

    impl EngineState {
        /// Get current input method as InputMethod enum
        pub(in crate::infrastructure::engine) fn current_input_method(&self) -> InputMethod {
            match self.method {
                0 => InputMethod::Telex,
                1 => InputMethod::Vni,
                _ => InputMethod::All,
            }
        }
    }
}
