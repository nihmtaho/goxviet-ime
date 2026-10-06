//! Vietnamese IME Engine
//!
//! Core engine for Vietnamese input method processing.
//! Uses pattern-based transformation with validation-first approach.
//!
//! ## Architecture
//!
//! 1. **Validation First**: Check if buffer is valid Vietnamese before transforming
//! 2. **Pattern-Based**: Scan entire buffer for patterns instead of case-by-case
//! 3. **Shortcut Support**: User-defined abbreviations with priority
//! 4. **Longest-Match-First**: For diacritic placement
//!
//! ## Module Structure
//!
//! ### Core Types
//! - `types`: Core types (Action, Result, Transform)
//! - `config`: Engine configuration options
//! - `buffer`: Typing buffer with character storage
//!
//! ### Processing
//! - `validation`: Vietnamese spelling validation
//! - `transform`: Vietnamese transformation functions
//! - `syllable`: Vietnamese syllable parser
//! - `tone_positioning`: Diacritic placement rules
//!
//! ### Compound Handling
//! - `vowel_compound`: uo/ươ vowel compound utilities
//!
//! ### English Detection & Restore
//! - `english_detection`: Multi-layer English word detection
//! - `restore`: Raw ASCII restoration utilities
//!
//! ### History & State
//! - `history`: Word history ring buffer for backspace-after-space
//! - `raw_input_buffer`: Raw keystroke history for ESC restore
//! - `rebuild`: Buffer rebuild utilities for output generation
//!
//! ### Features
//! - `shortcut`: User-defined text shortcuts

// SOLID module organization (migrated from legacy_engine)
pub mod buffer;
pub mod config;
pub mod core_types;
pub mod english;
pub mod features;
mod key_handling;
pub mod restore;
mod shortcuts;
pub mod state;
pub mod transform;
mod validation;

// Backward-compatible aliases for old module names
pub mod types {
    //! Backward-compatible re-export of core_types
    pub use super::core_types::*;
}
pub mod vietnamese {
    //! Backward-compatible re-export of transform
    pub use super::transform::*;
}

// Re-export core types
pub use self::core_types::config::{EngineConfig, InputMethod as EngineInputMethod};
pub use self::core_types::{Action, Result, Transform};
pub use self::state::history::WordHistory;

// Re-export external english detection (integrated with infrastructure::external::english)
pub use crate::infrastructure::external::english::language_decision::{
    DecisionResult, LanguageDecisionEngine,
};
pub use crate::infrastructure::external::english::phonotactic::{
    PhonotacticEngine, PhonotacticResult, ValidationResult, VietnameseSyllableValidator,
};

// Flat re-exports for direct access
pub use self::buffer::raw_input_buffer;
pub use self::buffer::rebuild;
pub use self::features::shortcut;
pub use self::state::history;
pub use self::transform::syllable;
pub use self::transform::tone_positioning;
pub use self::transform::vowel_compound;
pub use crate::infrastructure::external::english::phonotactic;

use self::buffer::raw_input_buffer::RawInputBuffer;
use self::buffer::{Buffer, Char};
use self::features::shortcut::{InputMethod, ShortcutTable};

/// Main Vietnamese IME engine
pub struct Engine {
    buf: Buffer,
    method: u8,
    enabled: bool,
    last_transform: Option<Transform>,
    shortcuts: ShortcutTable,
    /// Global enable/disable flag for all shortcuts (text expansion feature)
    pub shortcuts_enabled: bool,
    /// Raw keystroke history for ESC restore (key, caps)
    /// Uses fixed-size circular buffer for bounded memory usage
    raw_input: RawInputBuffer,
    /// Raw mode: skip Vietnamese transforms after prefix chars (@ # $ ^ : > ?)
    raw_mode: bool,
    /// True if current word has non-letter characters before letters
    /// Used to prevent false shortcut matches (e.g., "149k" should not match "k")
    has_non_letter_prefix: bool,
    /// Skip w→ư shortcut in Telex mode (user preference)
    /// When true, typing 'w' at word start stays as 'w' instead of converting to 'ư'
    skip_w_shortcut: bool,
    /// Enable ESC key to restore raw ASCII (undo Vietnamese transforms)
    /// When false, ESC key is passed through without restoration
    pub(crate) esc_restore_enabled: bool,
    /// Enable free tone placement (skip validation)
    /// When true, allows placing diacritics anywhere without spelling validation
    free_tone_enabled: bool,
    /// Use modern orthography for tone placement (hoà vs hòa)
    /// When true: oà, uý (tone on second vowel)
    /// When false: òa, úy (tone on first vowel - traditional)
    modern_tone: bool,
    /// Enable instant auto-restore for English words
    /// When true (default), restores English words immediately upon detection
    instant_restore_enabled: bool,
    /// Enable bracket shortcuts: `[` → ơ, `]` → ư in Telex mode
    bracket_shortcuts_enabled: bool,
    /// Tracks the last bracket key pressed for double-press escape:
    /// `[[` → `[`, `]]` → `]`
    last_bracket_key: Option<u16>,
    /// Enable foreign consonants (z, w, j, f) as valid word-initial consonants
    foreign_consonants_enabled: bool,
    /// Enable auto-capitalise after sentence-ending punctuation
    auto_capitalise_enabled: bool,
    /// Enable backspace-after-space word history restore
    word_history_enabled: bool,
    /// Word history for backspace-after-space feature
    word_history: WordHistory,
    /// Number of spaces typed after committing a word (for backspace tracking)
    /// When this reaches 0 on backspace, we restore the committed word
    spaces_after_commit: u8,
    /// A history-restored buffer is pending a keep-or-clear decision on the next letter.
    restored_pending_clear: bool,
    /// Whether the restored buffer contains only plain ASCII letters.
    restored_is_ascii: bool,
    /// Deferred u-horn position for a restored `u + ơ` sequence.
    pending_u_horn_pos: Option<usize>,
    /// Cached syllable boundary position for performance optimization
    /// Avoids re-scanning buffer on every backspace
    cached_syllable_boundary: Option<usize>,
    /// Track if current buffer is detected as English word
    /// When true and space is pressed, auto-restore to raw input
    pub is_english_word: bool,
    /// Tracks if a mark (Telex tone modifier) was reverted in the current word.
    /// Used by the boundary check to keep displayed English forms like "his" / "bus".
    had_mark_revert: bool,
    /// Tracks if a circumflex vowel pattern (aa/ee/oo) was reverted in the current word.
    had_circumflex_revert: bool,
    /// — Tracks the vowel key that triggered a circumflex revert (e.g. the
    /// 3rd 'o' in `ooo` which reverted `ô` back to `oo`). When `Some(key)`, the
    /// next same-key vowel press skips the circumflex transform in `try_tone`,
    /// appending the vowel raw instead. Cleared on backspace
    /// so a new word can re-trigger circumflex cleanly.
    reverted_circumflex_key: Option<u16>,
    /// — Tracks if a V+C+V delayed-circumflex pattern was triggered by a
    /// vowel key (e.g. `toto` → 2nd 'o' triggers circumflex on first 'o'). Used
    /// by the boundary auto-restore ladder so e.g. `totoo ` keeps `toto`
    /// instead of restoring to English.
    had_vowel_triggered_circumflex: bool,
    /// Tracks if any Vietnamese transform was ever applied during the current word,
    /// even if later reverted. Used by ESC restore to decide raw restoration.
    had_any_transform: bool,
    /// Stores the raw_input string before a Telex double/revert modification.
    /// Ensures ESC and boundary restore output the exact original keystrokes.
    telex_double_raw: Option<String>,
    /// Length of raw_input at the time telex_double_raw was stored.
    telex_double_raw_len: usize,
    /// True if the last keystroke was a suppressed triple-tone marker
    triple_tone_suppressed: bool,
    /// True when the engine is at a sentence boundary (after `.`/`!`/`?` + space)
    /// and the next lowercase letter should be auto-capitalised
    at_sentence_boundary: bool,
    /// True when a sentence-ending punct (./?/!) has been typed and we are waiting for SPACE
    sentence_punct_pending: bool,
    /// Accumulated raw token before the last sentence-ending dot (for abbreviation detection)
    /// e.g. "v.v." is built incrementally across multiple DOT break events.
    /// Stack-allocated (32 bytes) — no heap allocation on the hot path.
    pending_punct_context: key_handling::AbbrevBuf,
    /// Tracks the immediate auto-capitalized character so Backspace can re-arm the boundary.
    auto_capitalise_used: bool,
    /// Accumulates break/special chars for multi-char immediate shortcuts (e.g. "->" → "→").
    /// Also accumulates Option-modified chars (√, ≈) for on_key_with_char.
    /// Cleared when a new alphabetic word starts, when a shortcut fires, or on clear_all().
    shortcut_prefix: String,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Self {
            buf: Buffer::new(),
            method: 0,
            enabled: true,
            last_transform: None,
            shortcuts: ShortcutTable::with_all_defaults(), // FIX: Load default shortcuts
            shortcuts_enabled: true,
            raw_input: RawInputBuffer::new(),
            raw_mode: false,
            has_non_letter_prefix: false,
            skip_w_shortcut: true,
            esc_restore_enabled: false, // Default: OFF (user request)
            free_tone_enabled: true,
            modern_tone: true, // Default: modern style (hoà, thuý)
            instant_restore_enabled: true,
            bracket_shortcuts_enabled: false,
            last_bracket_key: None,
            foreign_consonants_enabled: false,
            auto_capitalise_enabled: false,
            word_history_enabled: false,
            word_history: WordHistory::new(),
            spaces_after_commit: 0,
            restored_pending_clear: false,
            restored_is_ascii: false,
            pending_u_horn_pos: None,
            cached_syllable_boundary: None,
            is_english_word: false,
            had_mark_revert: false,
            had_circumflex_revert: false,
            reverted_circumflex_key: None,
            had_vowel_triggered_circumflex: false,
            had_any_transform: false,
            telex_double_raw: None,
            telex_double_raw_len: 0,
            triple_tone_suppressed: false,
            at_sentence_boundary: false,
            sentence_punct_pending: false,
            pending_punct_context: key_handling::AbbrevBuf::default(),
            auto_capitalise_used: false,
            shortcut_prefix: String::new(),
        }
    }
}
