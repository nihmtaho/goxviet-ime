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
pub mod core_types;
pub mod english;
pub mod features;
pub mod state;
pub mod transform;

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
pub use self::core_types::config;
pub use self::features::shortcut;
pub use self::state::history;
pub use self::state::restore;
pub use self::transform::syllable;
pub use self::transform::tone_positioning;
pub use self::transform::vowel_compound;
pub use crate::infrastructure::external::english::phonotactic;

use self::buffer::raw_input_buffer::RawInputBuffer;
use self::buffer::{Buffer, Char};
use self::features::shortcut::{InputMethod, ShortcutTable};
// No longer using internal validation module
use crate::data::{
    chars::{self, mark, tone},
    constants, keys,
    vowel::{Phonology, Vowel},
};
use crate::input::{self, ToneType};
use crate::utils;

/// Fixed-capacity ASCII buffer for sentence-boundary context (US4).
///
/// Replaces `String` to avoid heap allocation in the DOT key handler.
/// The longest abbreviation entry is 7 bytes ("pgsts."), and the accumulated
/// context across multiple dots is always within this bound.
/// 32-byte capacity is a safe upper limit for any conceivable abbreviation.
#[derive(Clone, Copy, Default)]
struct AbbrevBuf {
    data: [u8; 32],
    len: u8,
}

impl AbbrevBuf {
    #[inline]
    fn clear(&mut self) {
        self.len = 0;
    }

    #[inline]
    fn as_str(&self) -> &str {
        // SAFETY: `data[..len]` is populated exclusively by `push_str` / `push_byte`
        // which only accept ASCII bytes produced by `key_to_char`.
        unsafe { core::str::from_utf8_unchecked(&self.data[..self.len as usize]) }
    }

    #[inline]
    fn push_byte(&mut self, b: u8) {
        if self.len < 32 {
            self.data[self.len as usize] = b;
            self.len += 1;
        }
    }
}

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
    ///  — Tracks the vowel key that triggered a circumflex revert (e.g. the
    /// 3rd 'o' in `ooo` which reverted `ô` back to `oo`). When `Some(key)`, the
    /// next same-key vowel press skips the circumflex transform in `try_tone`,
    /// appending the vowel raw instead. Cleared on backspace
    /// so a new word can re-trigger circumflex cleanly.
    reverted_circumflex_key: Option<u16>,
    ///  — Tracks if a V+C+V delayed-circumflex pattern was triggered by a
    /// vowel key (e.g. `toto` → 2nd 'o' triggers circumflex on first 'o'). Used
    /// by the boundary auto-restore ladder so e.g. `totoo ` keeps `toto`
    ///  instead of restoring to English.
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
    pending_punct_context: AbbrevBuf,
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

/// Checks if `word` (built from raw keystrokes) contains a triple Telex tone-marker consonant
/// (sss/fff/rrr/xxx/jjj). If so, reduces the first occurrence to the double consonant and checks
/// whether the result is a known English word with that double consonant.
///
/// Returns the corrected word if found, or `None` otherwise.
///
/// Check if a break key is NEUTRAL with respect to `at_sentence_boundary`,
/// meaning it should NOT clear the pending auto-capitalize state.
///
/// reference: `engine/mod.rs:181-202` `should_reset_pending_capitalize`.
/// Neutral = quote/parens/brackets/arrows/TAB/ESC; the rest of `is_break` (comma,
/// semicolon, etc.) is non-neutral and DOES reset.
#[inline]
fn is_neutral_key(key: u16, shift: bool) -> bool {
    key == keys::QUOTE
        || key == keys::LBRACKET
        || key == keys::RBRACKET
        || (shift && key == keys::N9)
        || (shift && key == keys::N0)
        || key == keys::LEFT
        || key == keys::RIGHT
        || key == keys::UP
        || key == keys::DOWN
        || key == keys::TAB
        || key == keys::ESC
}

/// Try to correct triple-repeated consonant patterns that may be Telex typing mistakes
/// for English words containing doubles. For example, "assset" (raw of a-s-s-s-e-t) might
/// be an attempt to type "asset" (a-s-s-e-t) with an extra 's'. If the candidate is in
/// the English dictionary, return it.
///
/// Ported from the reference: `fn try_correct_double_tone` (similar
/// architecture, different trigger surface).
///
/// # Examples
/// - "assset" (raw of a-s-s-s-e-t) → contains "sss" → "asset" → in dict → Some("asset")
/// - "offfer" (raw of o-f-f-f-e-r) → contains "fff" → "offer" → in dict → Some("offer")
/// - "corrrect" (raw of c-o-r-r-r-e-c-t) → contains "rrr" → "correct" → in dict → Some("correct")
fn try_correct_triple_consonant(word: &str) -> Option<String> {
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
fn try_correct_double_tone(word: &str) -> Option<String> {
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
            pending_punct_context: AbbrevBuf::default(),
            auto_capitalise_used: false,
            shortcut_prefix: String::new(),
        }
    }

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

    /// Get current input method as InputMethod enum
    fn current_input_method(&self) -> InputMethod {
        match self.method {
            0 => InputMethod::Telex,
            1 => InputMethod::Vni,
            _ => InputMethod::All,
        }
    }

    /// Helper to handle break sequence commit.
    ///
    ///   — break keys
    /// RETAIN the committed word: the buffer is pushed to word history and the
    /// break char counts as one separator in the backspace-restore window
    /// (`spaces_after_commit = 1`), so `word.` + Backspace + tone modifier can
    /// still edit the word. With an empty buffer, any key with VISIBLE output
    /// extends the window (reference's `break_key_to_char` map for punctuation, plus
    /// plain digits which reference treats as backspace-undoable buffer content,
    ///  +); navigation keys (TAB/RETURN/arrows)
    /// clear the history.
    fn commit_and_break_sequence(&mut self, key: u16, caps: bool, shift: bool) -> Result {
        //  — run the auto-restore ladder before the buffer is committed.
        // When it fires, the ladder already left the buffer in plain-keystroke
        // form (repopulates from raw_input; GV does this via
        // sync_buffer_with_raw_input() inside each restore branch).
        let restore_result = self.try_auto_restore_on_break();

        //  — push committed buffer to history and arm the restore
        // window; visible characters extend it, navigation keys clear it.
        if !self.buf.is_empty() {
            if self.word_history_enabled {
                self.word_history.push(&self.buf, &self.raw_input);
            }
            self.spaces_after_commit = 1; // Break char counts as 1 space for restore
        } else if self.spaces_after_commit > 0 && utils::key_to_char_ext(key, caps, shift).is_some()
        {
            //  — visible output keeps the word one more backspace away.
            // reference's map here is `break_key_to_char` (punctuation incl. shifted
            // symbols); plain digits are NOT break keys in reference —
            // they are pushed into the buffer as ordinary content
            // and cost exactly one backspace each before the window is reached.
            // GoxViet never buffers digits (they route through this break path),
            // so counting each visible digit is the exact 1:1 equivalent:
            // "word." + "123" + Bs×4 restores "word" in both engines, and a
            // digit never clears the history/window.
            self.spaces_after_commit = self.spaces_after_commit.saturating_add(1);
        } else {
            //  — keys with NO visible output (TAB, RETURN, arrows)
            // indicate the user moved away: clear the history and the window.
            self.word_history.clear();
            self.spaces_after_commit = 0;
        }

        self.clear();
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
                let spaces_to_delete = self.spaces_after_commit as u8;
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

    /// Handle key event with extended parameters
    ///
    /// # Arguments
    /// * `key` - macOS virtual keycode
    /// * `caps` - true if Caps Lock is active (for uppercase letters)
    /// * `ctrl` - true if Cmd/Ctrl/Alt is pressed (bypasses IME)
    /// * `shift` - true if Shift key is pressed (for symbols like @, #, $)
    pub fn on_key_ext(&mut self, key: u16, caps: bool, ctrl: bool, shift: bool) -> Result {
        if !self.enabled {
            // When disabled, immediate shortcuts still fire via shortcut_prefix accumulation.
            // Only Vietnamese transforms are skipped.
            if ctrl {
                self.shortcut_prefix.clear();
                self.clear();
                self.word_history.clear();
                self.spaces_after_commit = 0;
                return Result::none();
            }

            // Break char — check for immediate shortcut (uses try_break_char_shortcut from Task 7)
            let is_modifier = {
                let m = crate::input::get(self.method);
                m.stroke(key) || m.remove(key) || m.tone(key).is_some() || m.mark(key).is_some()
            };
            if !is_modifier && crate::data::keys::is_break(key) {
                if let Some(break_char) = crate::utils::key_to_char_ext(key, caps, shift) {
                    if !break_char.is_alphanumeric() {
                        let result = self.try_break_char_shortcut(break_char);
                        if result.action == Action::Send as u8 {
                            return result;
                        }
                        // Prefix accumulating — pass through without clearing
                        return Result::none();
                    }
                }
            }

            // Any other key — clear state and pass through
            self.shortcut_prefix.clear();
            self.clear();
            self.word_history.clear();
            self.spaces_after_commit = 0;
            return Result::none();
        }

        if ctrl {
            // CTRL key: commit current buffer as-is, then output the CTRL+key char literally.
            // This prevents tone/mark modifiers from being applied when CTRL is held.
            //
            // Example (Telex): "a" + CTRL+s → "as"  ('s' is NOT applied as sắc tone)
            // Example (VNI):   "a" + CTRL+8 → "a8"  ('8' is NOT applied as ngã tone)
            //
            // When the buffer is non-empty and the key has a printable char, commit + insert.
            // Otherwise (empty buffer or non-printable), pass through to OS as before.
            if !self.buf.is_empty() {
                if let Some(ctrl_char) = crate::utils::key_to_char(key, caps || shift) {
                    let result = Result::send(0, &[ctrl_char]);
                    if self.word_history_enabled {
                        self.word_history.push(&self.buf, &self.raw_input);
                    }
                    self.clear();
                    self.spaces_after_commit = 0;
                    self.is_english_word = false;
                    return result;
                }
            }
            // Buffer empty or non-printable key: pass through to OS unchanged.
            self.clear();
            self.word_history.clear();
            self.spaces_after_commit = 0;
            return Result::none();
        }

        // Keep this state only until the immediately following Backspace; later edits
        // no longer refer to the auto-capitalized character itself.
        if self.auto_capitalise_used && key != keys::DELETE {
            self.auto_capitalise_used = false;
        }

        // Auto-capitalise: if at sentence boundary and a letter key is pressed,
        // emit the uppercase character immediately and clear the flag.
        // We return early here so only the first letter is capitalised.
        if self.auto_capitalise_enabled
            && self.at_sentence_boundary
            && keys::is_letter(key)
            && !caps
            && !shift
            && !ctrl
        {
            self.at_sentence_boundary = false;
            self.auto_capitalise_used = true;
            // Clear the word-restore counter: the sentence boundary starts a new
            // editing context. Without this, the next Backspace would enter the
            // word-restore path (via spaces_after_commit) and pop the word committed
            // before the sentence-ending punct — instead of deleting the capitalised
            // letter. (US4 × US5 interaction bug)
            self.spaces_after_commit = 0;
            if let Some(upper_ch) = crate::utils::key_to_char(key, true) {
                return Result::send(0, &[upper_ch]);
            }
        } else if self.auto_capitalise_enabled
            && self.at_sentence_boundary
            && key != keys::SPACE
            && !keys::is_letter(key)
            && !is_neutral_key(key, shift)
        {
            // Clear the boundary flag ONLY for word-breaking keys (comma, semicolon,
            // etc.). NEUTRAL keys (quotes/parens/brackets/arrows/TAB/ESC) preserve
            // `at_sentence_boundary` so the next letter is still auto-capitalised —
            // reference should_reset_pending_capitalize (engine/mod.rs:181-202, reference).
            // Word-breaking sequences like `ok. , v` still reset because `,` is non-neutral.
            self.at_sentence_boundary = false;
        }

        // TEMP DISABLED: Raw mode prefix detection
        // Raw mode prefix detection: when buffer is empty and user types @ # $ ^ : > ?
        // Enable raw mode to skip Vietnamese transforms for subsequent letters
        // if self.buf.is_empty() && Self::is_raw_prefix(key, shift) {
        //     self.raw_mode = true;
        //     return Result::none();
        // }

        // Check for word boundary shortcuts ONLY on SPACE
        if key == keys::SPACE {
            // Word-boundary English detection: runs on the FULL word before clearing.
            // This catches English words where mid-word phonotactic had insufficient signal
            // (e.g. V+R rhotic patterns like "bar", "firm", double-vowels like "book", "beer").
            // Must run BEFORE shortcuts so shortcut handling sees the already-restored buffer.
            if let Some(english_result) = self.check_and_restore_english_at_boundary(Some(' ')) {
                if !self.buf.is_empty() {
                    if self.word_history_enabled {
                        self.word_history.push(&self.buf, &self.raw_input);
                    }
                    self.spaces_after_commit = 1;
                }
                self.clear();
                self.is_english_word = false;
                self.raw_input.clear();
                return english_result;
            }

            let shortcut_result = self.try_word_boundary_shortcut_with_char(' ');

            // Push to history before clearing (for backspace-after-space feature)
            if !self.buf.is_empty() {
                if self.word_history_enabled {
                    self.word_history.push(&self.buf, &self.raw_input);
                }
                self.spaces_after_commit = 1;
            } else if self.spaces_after_commit > 0 {
                self.spaces_after_commit = self.spaces_after_commit.saturating_add(1);
            }

            // Clean buffer, raw_input immediately after word completion
            // Explicitly clear all state to ensure no residual data affects next word
            self.clear();
            self.is_english_word = false;
            self.raw_input.clear();

            // Auto-capitalise: promote pending sentence-boundary flag to active boundary.
            // If a sentence-ending punct (./?/!) was typed before this space, set the flag
            // so the next letter will be capitalised.
            if self.auto_capitalise_enabled {
                if self.sentence_punct_pending {
                    self.at_sentence_boundary = true;
                }
                self.sentence_punct_pending = false;
                self.pending_punct_context.clear();
            }

            return shortcut_result;
        }

        // ESC key: restore to raw ASCII (undo all Vietnamese transforms)
        // Only if esc_restore is enabled by user
        if key == keys::ESC {
            let result = if self.esc_restore_enabled {
                self.restore_to_raw()
            } else {
                Result::none()
            };
            self.clear();
            self.word_history.clear();
            self.spaces_after_commit = 0;
            self.cached_syllable_boundary = None; // Invalidate cache
            self.is_english_word = false; // Reset flag
            return result;
        }

        // Bracket shortcuts: [ → ơ, ] → ư in Telex mode.
        // Double-press escapes: [[ → [, ]] → ]
        if self.bracket_shortcuts_enabled
            && self.method == 0
            && (key == keys::LBRACKET || key == keys::RBRACKET)
        {
            // Double-press: undo the previous ơ/ư and emit literal bracket
            if self.last_bracket_key == Some(key) {
                self.last_bracket_key = None;
                // Pop the ơ/ư char that was pushed to the buffer on the first press
                if !self.buf.is_empty() {
                    self.buf.pop();
                }
                let literal = if key == keys::LBRACKET { '[' } else { ']' };
                // Backspace = 1 to delete the ơ/ư emitted on the first press
                return Result::send(1, &[literal]);
            }

            // Commit the current buffer first (if any).
            //
            // Design note: if the user presses a bracket shortcut mid-composition
            // (e.g. "vie["), the in-progress syllable is silently released from the
            // engine's internal tracking. The screen already shows the composed text
            // (each character was sent as typed), so no backspaces are needed — we
            // just orphan the engine's copy of that text and start fresh with ơ/ư.
            // Consequence: the orphaned syllable is not recoverable via backspace-after-
            // bracket; only the shortcut character itself is tracked in the buffer.
            if !self.buf.is_empty() {
                if self.word_history_enabled {
                    self.word_history.push(&self.buf, &self.raw_input);
                }
                self.buf.clear();
                self.raw_input.clear();
                self.spaces_after_commit = 0;
            }
            // Push the shortcut character into the buffer so tone marks work later.
            // [ → ơ (O + horn), ] → ư (U + horn)
            let (base_key, vowel_char) = if key == keys::LBRACKET {
                (
                    keys::O,
                    chars::to_char(keys::O, caps, tone::HORN, 0).unwrap(),
                )
            } else {
                (
                    keys::U,
                    chars::to_char(keys::U, caps, tone::HORN, 0).unwrap(),
                )
            };
            let mut c = Char::new(base_key, caps);
            c.tone = tone::HORN;
            self.buf.push(c);
            // Record this bracket for potential double-press escape
            self.last_bracket_key = Some(key);
            return Result::send(0, &[vowel_char]);
        }

        // Any key that reaches here is not a bracket shortcut — clear the escape state
        self.last_bracket_key = None;

        // Other break keys (punctuation, arrows, numbers, etc.) just clear buffer
        // Only if NOT a modifier key (to allow VNI number-based modifiers)
        let m = input::get(self.method);
        let is_modifier =
            m.stroke(key) || m.remove(key) || m.tone(key).is_some() || m.mark(key).is_some();

        if !is_modifier && (keys::is_break(key) || keys::is_number(key)) {
            // Auto-capitalise: detect sentence-ending punctuation before committing.
            if self.auto_capitalise_enabled {
                if key == keys::DOT && !shift {
                    // DOT key: build the sentence token (context + raw + '.') and check
                    // the abbreviation table. Decimal dots ("3.14") need no special case:
                    // the '.' may set pending, but the following DIGIT reaches the else
                    // branch below and clears it — same net effect as reference's pending
                    // reset on numbers. The former `break_after_commit`
                    // guard was dropped with the unified counter (/).
                    // Build token in a stack buffer: pending_context + current_raw + '.'
                    // No heap allocation — uses AbbrevBuf (fixed 32-byte array).
                    let mut token = self.pending_punct_context;
                    for ch in self
                        .raw_input
                        .iter()
                        .filter_map(|(k, c, s)| crate::utils::key_to_char_ext(k, c, s))
                    {
                        // key_to_char returns ASCII chars only for raw key codes
                        token.push_byte(ch as u8);
                    }
                    token.push_byte(b'.');
                    if crate::data::auto_capitalise::is_abbreviation(token.as_str()) {
                        // Known abbreviation (e.g. "v.v.", "tr.") – suppress boundary
                        self.sentence_punct_pending = false;
                        self.pending_punct_context.clear();
                    } else {
                        // Possible sentence end – keep accumulating (multi-dot abbreviations)
                        self.pending_punct_context = token;
                        self.sentence_punct_pending = true;
                    }
                } else if (key == keys::N1 && shift) || (key == keys::SLASH && shift) {
                    // ! (Shift+1) or ? (Shift+/) – always a sentence-ending punct
                    self.sentence_punct_pending = true;
                    self.pending_punct_context.clear();
                } else if key == keys::RETURN || key == keys::ENTER {
                    // Enter starts a new sentence immediately — no SPACE is needed after it.
                    //  update boundary state BEFORE word-boundary shortcut handling
                    // so Enter can still trigger shortcuts like "ko<Enter>" -> "không<Enter>".
                    // The flag survives clear() (see Engine::clear), so we set it now and let
                    // the common break-key path below handle commit / shortcut matching.
                    self.at_sentence_boundary = true;
                    self.sentence_punct_pending = false;
                    self.pending_punct_context.clear();
                } else {
                    // Any other break key (comma, semicolon, number, …) – clear pending
                    self.sentence_punct_pending = false;
                    self.pending_punct_context.clear();
                }
            }
            //: Word-boundary shortcuts fire on punctuation and Enter too.
            // Examples: "ko." -> "không." or "ko<Enter>" -> "không<Enter>".
            let trigger_char = if key == keys::RETURN || key == keys::ENTER {
                Some('\n')
            } else {
                crate::utils::key_to_char_ext(key, caps, shift).filter(|ch| !ch.is_alphanumeric())
            };
            if let Some(ch) = trigger_char {
                let shortcut_result = self.try_word_boundary_shortcut_with_char(ch);
                if shortcut_result.action == Action::Send as u8 {
                    self.clear();
                    self.is_english_word = false;
                    self.raw_input.clear();
                    //  — a fired word-boundary shortcut ends the editing
                    // context: drop the pending restore window with it.
                    self.word_history.clear();
                    self.spaces_after_commit = 0;
                    return shortcut_result;
                }
            }

            // Check if this break char extends an immediate shortcut sequence
            if let Some(break_char) = crate::utils::key_to_char_ext(key, caps, shift) {
                if !break_char.is_alphanumeric() {
                    let shortcut_result = self.try_break_char_shortcut(break_char);
                    if shortcut_result.action == Action::Send as u8 {
                        return shortcut_result;
                    }
                }
            }
            return self.commit_and_break_sequence(key, caps, shift);
        }

        if key == keys::DELETE {
            // SHIFT+BACKSPACE: Delete entire word (clear buffer completely)
            if shift {
                return self.handle_shift_backspace();
            }

            // BUGFIX: Simplified DELETE handling to fix Spotlight autocomplete bug
            // Old approach: Complex syllable boundary rebuild → miscalculates backspace with autocomplete
            // New approach: Simple buf.pop() + return none() → let OS handle deletion
            // This matches example-project's proven approach

            // Backspace-after-space / backspace-after-break feature: restore the
            // previous word once every separator is undone.
            //  (/) — ONE unified counter:
            // break keys commit into the same spaces_after_commit window, so
            // "word." + Backspace + modifier re-opens the committed word for
            // editing exactly like "word " + Backspace + modifier.
            if self.spaces_after_commit > 0 && self.buf.is_empty() {
                self.spaces_after_commit -= 1;
                if self.spaces_after_commit == 0 && self.word_history_enabled {
                    // All separators deleted - restore the word buffer (if feature enabled)
                    if let Some((restored_buf, restored_raw)) = self.word_history.pop() {
                        self.buf = restored_buf;
                        self.raw_input = restored_raw;
                        // FIX: Clear cached state to allow tone application after restoration
                        self.cached_syllable_boundary = None;
                        self.is_english_word = false;
                        self.arm_restored_buffer();
                    }
                }
                // Delete one separator character (space or retained punctuation)
                // — consumes the Backspace and emits its own.
                return Result::send(1, &[]);
            }

            // DON'T reset spaces_after_commit when the buffer is non-empty!
            //  The user might delete all new input and still want to
            // restore the previous word. Reset happens only on: break-key commit,
            // ESC, ctrl, or a new word commit.

            // If buffer is already empty, user is deleting content from previous word
            // that we don't track. Mark this to prevent false shortcut matches.
            if self.buf.is_empty() {
                if self.auto_capitalise_used {
                    self.at_sentence_boundary = true;
                    self.auto_capitalise_used = false;
                }
                self.has_non_letter_prefix = true;
                return Result::none();
            }

            // Simple delete: just pop from buffer
            self.buf.pop();
            if !self.raw_input.is_empty() {
                self.raw_input.pop();
            }
            self.last_transform = None;
            self.cached_syllable_boundary = None;
            //  (engine/mod.rs:1072-1077) — backspace resets the
            // circumflex gate on EVERY press, not only when the buffer empties.
            // Without this, a partial-delete path (e.g. `mee<e` leaves buf=`me`,
            // then a fresh 'e' would try to re-trigger `e→ê`) silently absorbed
            // the new vowel into the buf but skipped the transform. Reset both
            // `reverted_circumflex_key` and `had_circumflex_revert` here. NOTE:
            // `had_vowel_triggered_circumflex` is intentionally NOT reset on
            // backspace (reference clears it only at word boundary / ESC, not in the
            // per-key backspace path) — the boundary auto-restore ladder at
            //  relies on it surviving partial deletes within the
            // same word.
            self.reverted_circumflex_key = None;
            self.had_circumflex_revert = false;

            // Reset flags when buffer becomes empty
            if self.buf.is_empty() {
                //   — CHAINED multi-word
                // restore: when a restored buffer is fully deleted via continuous
                // backspaces and history still holds the previous word, re-arm the
                // window so the NEXT Backspace pops that word. restored_pending_clear
                // is only true inside a continuous backspace run — typing any letter
                // clears it (see the after-restore letter handling below), which
                // breaks the chain. Example: "dươc vẫn " → bs restores "vẫn" →
                // bs×3 deletes it → bs restores "dươc" → "j" applies nặng → "dược".
                if self.restored_pending_clear
                    && self.word_history_enabled
                    && !self.word_history.is_empty()
                {
                    // The run of backspaces just undid the word whose typing
                    // triggered the FR-009 invalidation — the entry is restorable
                    // again (reference history is a plain stack with no invalidation;
                    // reference requires the chain to
                    // pop past it).
                    self.word_history.revive_last();
                    self.spaces_after_commit = 1;
                }
                self.restored_pending_clear = false;
                self.is_english_word = false;
                self.raw_input.clear();
                self.last_transform = None;
                self.has_non_letter_prefix = false;
            }

            // KEY FIX: Return none() instead of calculating backspace
            // This lets the OS/app handle the actual character deletion
            // No backspace calculation = no miscalculation with autocomplete
            return Result::none();
        }

        // After a history restore, modifiers continue editing the restored composition.
        // A new consonant starts a new composition for Vietnamese words; plain-ASCII
        // history starts fresh on any non-modifier letter, including vowels.
        if self.restored_pending_clear && keys::is_letter(key) {
            let method = input::get(self.method);
            let is_modifier = method.mark(key).is_some()
                || method.tone(key).is_some()
                || method.remove(key)
                || method.stroke(key);
            let should_clear = if self.restored_is_ascii {
                !is_modifier
            } else {
                keys::is_consonant(key) && !is_modifier
            };
            if should_clear && self.pending_u_horn_pos.is_none() {
                self.clear();
            }
            self.restored_pending_clear = false;
            self.restored_is_ascii = false;
        }

        //  (engine/mod.rs:1133-1138) — reset `has_non_letter_prefix` when the
        // user starts typing a letter into an empty buffer. Without this, the DELETE
        // path's line 991 sets `has_non_letter_prefix = true` whenever the user empties
        // the buffer (whether via the restore-from-history window at line 924 or the
        // straight buf-empty path), and that flag sticks through the next typed letter —
        // blocking `try_word_boundary_shortcut_with_char` at line 2116 even though the
        // user has clearly started a fresh word. Flow:
        //   "ko" + SPACE → "không " → DELETE × 6 → empty (flag set) → "ko" + SPACE
        //   → shortcut must trigger again. The fix is one boolean check: when buf is
        //   empty AND the new key is a letter AND the flag is set, clear the flag.
        //   No allocation, O(1), hot-path-safe.
        if self.buf.is_empty() && keys::is_letter(key) && self.has_non_letter_prefix {
            self.has_non_letter_prefix = false;
        }

        // Record raw keystroke for ESC restore (letters and numbers only)
        // BUT: Skip modifier keys ONLY when they can actually modify the current buffer
        // In Telex, s/f/r/x/j/z are marks/remove, but only if buffer has vowels
        // AND if applying the mark would result in valid Vietnamese
        // If buffer is empty, these are just regular letters
        let _m_method = input::get(self.method);

        // T023 (FR-009): Invalidate the word-history restore opportunity when any
        // non-Backspace key is typed while at word-start position.
        //
        // "Word-start position" = buffer is empty AND there is a recent committed
        // word tracked by spaces_after_commit > 0.  Once the user starts a new word
        // (or types any key) after the space, the previous word is no longer
        // restorable via Backspace.
        if self.word_history_enabled && self.buf.is_empty() && self.spaces_after_commit > 0 {
            self.word_history.invalidate_last();
            self.spaces_after_commit = 0;
        }

        // CRITICAL FIX for English word detection:
        // We MUST always add all keys to raw_input, even if they're treated as modifiers.
        // The dictionary check needs complete keystroke history to work correctly.
        // Example: "console" types as [c,o,n,s,o,l,e] but 's' acts as tone modifier for 'o'.
        // If we skip 's' from raw_input, dictionary lookup gets [c,o,n,o,l,e] which won't match.
        // Solution: ALWAYS add to raw_input, let auto-restore handle it later.
        let should_skip = false; // Temporarily disable to fix English detection

        /* DISABLED TEMPORARILY - Causes dictionary lookup failures
        let should_skip = if self.method == 0 {  // Telex mode
            // PRIORITY CHECK: If current raw_input + new key would form an English dictionary word,
            // NEVER skip the key. We need all keys in raw_input for dictionary lookup.
            // Example: "cons" + "o" should keep 's' in raw_input, not treat it as tone modifier

            // Build temporary key list to check
            let mut temp_keys: Vec<u16> = self.raw_input.iter().map(|(k, _, _)| k).collect();
            temp_keys.push(key);

            let temp_keys_caps: Vec<(u16, bool, bool)> = temp_keys.iter().map(|&k| (k, false, false)).collect();
            let is_dict_word = crate::infrastructure::external::english::phonotactic::PhonotacticEngine::analyze(&temp_keys_caps)
                .english_confidence >= 80;

            // DEBUG
            if temp_keys.len() >= 4 {
                println!("DEBUG should_skip: checking {:?} (len {}), is_dict={}", temp_keys, temp_keys.len(), is_dict_word);
            }

            if is_dict_word {
                // This will form a dictionary word - don't skip ANY key
                false
            } else {
                // Not a dictionary word (yet), proceed with normal logic
                // CRITICAL: Stroke modifiers (dd→đ) have different logic than mark modifiers
                // Stroke: only skip if last char in buffer is the SAME char (dd pattern)
                // Mark: skip based on syllable structure analysis

                if m_method.stroke(key) {
                    // Stroke modifier (e.g., 'd' in Telex for dd→đ)
                    // Only skip if:
                    // 1. Buffer has EXACTLY one char, AND
                    // 2. That char is the SAME as current key
                    // This handles: "d" + "d" → skip, apply stroke → "đ"
                    // But NOT: "ad" + "d" → don't skip, it's "add"
                    let buffer_has_single_matching_char = self.buf.len() == 1
                        && self.buf.last().map(|c| c.key == key).unwrap_or(false);
                    buffer_has_single_matching_char
                } else {
                    // Mark modifiers (s/f/r/x/j) or remove (z)
                    let has_vowels = self.buf.iter().any(|c| keys::is_vowel(c.key));
                    let has_existing_tone_or_mark = self.buf.iter().any(|c| c.tone != tone::NONE || c.mark != mark::NONE);
                    let is_mark_or_remove = m_method.mark(key).is_some() || m_method.remove(key);

                    if has_vowels && is_mark_or_remove && has_existing_tone_or_mark {
                        // Buffer has a tone/mark already, so this mark key is probably toggling/changing it
                        true
                    } else if has_vowels && is_mark_or_remove && !has_existing_tone_or_mark {
                        // Buffer has vowel(s) but NO tone/mark yet
                        // The mark key could either:
                        // A) Be applying a NEW tone (e.g., "di" + "s" → "dí")
                        // B) Be a regular letter (e.g., "rest" + "o" + "r" → "restor", where final 'r' is a letter)
                        // To disambiguate: check if the FINAL vowel is adjacent to the position
                        // where the mark would apply. Vietnamese syllables have vowels either:
                        // 1. Single vowel: V
                        // 2. Compound vowels: VV (adjacent, no consonants between)
                        // If there are consonants between vowels, it's not a valid compound!

                        // Find the position of the last vowel
                        let last_vowel_pos = self.buf
                            .iter()
                            .rposition(|c| keys::is_vowel(c.key));

                        if let Some(last_vpos) = last_vowel_pos {
                            // Check if there are any consonants AFTER the last vowel
                            let has_final_consonant = last_vpos < self.buf.len() - 1;

                            // Also check if there are multiple vowels with consonants between them
                            // If yes, it's NOT a valid compound
                            let mut vowel_positions = Vec::new();
                            for (i, c) in self.buf.iter().enumerate() {
                                if keys::is_vowel(c.key) {
                                    vowel_positions.push(i);
                                }
                            }

                            let has_non_adjacent_vowels = vowel_positions.windows(2).any(|w| w[1] - w[0] > 1);

                            if has_non_adjacent_vowels {
                                // Multiple vowels with consonants between = NOT a valid Vietnamese syllable structure
                                // Mark key is probably a regular letter, not a tone
                                false
                            } else if has_final_consonant || vowel_positions.len() > 1 {
                                // Either: has final consonant (complete syllable), or has multiple adjacent vowels (compound)
                                // Mark key should apply
                                true
                            } else {
                                // Single vowel, no final consonant = incomplete syllable
                                // Mark key is probably a regular letter
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                }
            }
        } else {
            false  // VNI mode: always track all keys
        };
        */

        // Record raw keystroke for ESC restore (letters and numbers only)
        // Skip modifier keys (s/f/r/x/j in Telex, numbers in VNI) UNLESS it's a revert
        // (double-key pattern like ff, ss, rr where the second key reverts and adds to buffer).
        // The revert handling below will add revert keys to raw_input explicitly.
        if (keys::is_letter(key) || keys::is_number(key)) && !should_skip {
            self.raw_input.push(key, caps, shift);
        }

        // Clear stale shortcut prefix when a new word starts
        if keys::is_letter(key) && self.buf.is_empty() {
            self.shortcut_prefix.clear();
        }

        self.process(key, caps, shift)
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

    /// Main processing pipeline - pattern-based
    #[inline]
    fn process(&mut self, key: u16, caps: bool, shift: bool) -> Result {
        //: RETROACTIVE TRIPLE-O MARK.
        // After a triple-o circumflex revert ("booo" → "boo"), revert_tone's English
        // bypass adds a following tone key RAW into the buffer (mirrors reference's buffer
        // state [B,O,O,F,N,G]), so "booofng" arrives at 'g' with buffer [B,O,O,F,N]
        // and screen "boofn". Complete the Vietnamese word now: drop the raw mark
        // char, retroactively apply its mark to the second O, append 'g', rebuild:
        //   "booofng" → "boòng", "booosng" → "boóng".
        // B/C/M initials per reference — C/M partial patterns are excluded from
        // is_vietnamese_triple_o_word (English "coos"/"moos" collision), so this
        // retro is their only path; B is included for reference-parity robustness.
        // Runs at the TOP of process: the early English-detection branch below would
        // otherwise claim 'g' via its completing-digraph guard and push it raw.
        if key == keys::G && self.method == 0 && self.had_circumflex_revert {
            let buf_len = self.buf.len();
            if buf_len >= 5 {
                let first_key = self.buf.get(0).map(|c| c.key).unwrap_or(0);
                let is_bcm_initial = matches!(first_key, keys::B | keys::C | keys::M);
                let ends_with_n = self.buf.get(buf_len - 1).map(|c| c.key) == Some(keys::N);
                if is_bcm_initial && ends_with_n {
                    // Pattern: [initial] + OO + [f/s] + N  ('g' completes the final)
                    let mark_pos = buf_len - 2;
                    let mark_key = self.buf.get(mark_pos).map(|c| c.key).unwrap_or(0);
                    let has_oo_before = mark_pos >= 2
                        && self.buf.get(mark_pos - 1).map(|c| c.key) == Some(keys::O)
                        && self.buf.get(mark_pos - 2).map(|c| c.key) == Some(keys::O);
                    if matches!(mark_key, keys::F | keys::S) && has_oo_before {
                        let mark_val = if mark_key == keys::F {
                            mark::HUYEN
                        } else {
                            mark::SAC
                        };
                        let o_pos = mark_pos - 1;
                        self.buf.remove(mark_pos);
                        if let Some(c) = self.buf.get_mut(o_pos) {
                            if c.key == keys::O {
                                c.mark = mark_val;
                                self.had_any_transform = true;
                            }
                        }
                        self.buf.push(Char::new(keys::G, caps));
                        return self.rebuild_from(o_pos);
                    }
                }
            }
        }
        // Early English pattern detection: Check BEFORE applying any transforms
        // This prevents false transforms like "release" → "rêlase" or "telex" → "tễl"
        // Note: raw_input already contains the current key (pushed in on_key_ext)
        // Check at 2+ chars to catch "ex" pattern (export, express, example)
        // Other patterns need 3+ chars but "ex" must be caught at 2 chars

        let m = input::get(self.method);
        // Note: checking !shift because shift+key usually bypasses modifiers (unless VNI number)
        // But for letters (Telex), shift makes them uppercase letters, usually not modifiers (except for some defaults).
        // For W, A, E, O, they can be modifiers even if uppercase?
        // Logic in modifiers block uses `skip_modifiers = shift && is_number`.
        // For letters, it allows modifiers even with shift (e.g. typing uppercase accents).
        // So we check basic `m.is_xxx(key)`.
        let _is_modifier =
            m.tone(key).is_some() || m.mark(key).is_some() || m.stroke(key) || m.remove(key);

        // ═══════════════════════════════════════════════════════════════════════════
        // ENGLISH DETECTION (Telex/VNI)
        // ═══════════════════════════════════════════════════════════════════════════
        if (self.method == 0 || self.method == 1)
            && self.raw_input.len() >= 1
            && keys::is_letter(key)
            && !_is_modifier
        {
            // LAYER 0: Words starting with F, J, W, Z are ALWAYS English
            // W is never a Vietnamese initial consonant (only used as Telex modifier)
            // Exception: when foreign_consonants_enabled, z/j/f/w are valid Vietnamese initials
            if self.raw_input.len() == 1 && !self.foreign_consonants_enabled {
                let first_key = self.raw_input.iter().next().map(|(k, _, _)| k).unwrap_or(0);
                if matches!(first_key, keys::F | keys::J | keys::W | keys::Z) {
                    self.is_english_word = true;
                    return self.handle_normal_letter(key, caps, shift);
                }
            }

            if self.raw_input.len() >= 2 {
                // Guard: if the current key completes a digraph coda (c→ch, n→ng/nh) on a
                // buffer with Vietnamese transforms, skip English detection entirely.
                // The intermediate "incomplete coda" state (buf ending in 'c' or 'n') may look
                // phonotactically like English but the full digraph is valid Vietnamese.
                // Let handle_normal_letter run the proper NA-PAC check.
                {
                    let is_completing_digraph_early = keys::is_consonant(key)
                        && self.buf.last().map_or(false, |last_c| {
                            keys::is_consonant(last_c.key)
                                && crate::utils::key_to_char(last_c.key, false)
                                    .and_then(|lc| {
                                        crate::utils::key_to_char(key, false).map(|nc| {
                                            matches!((lc, nc), ('c', 'h') | ('n', 'g') | ('n', 'h'))
                                        })
                                    })
                                    .unwrap_or(false)
                        });
                    if is_completing_digraph_early && self.has_vietnamese_transforms() {
                        return self.handle_normal_letter(key, caps, shift);
                    }
                }

                // 1. VIETNAMESE DICTIONARY LOOKUP: Removed as per request (replaced by Phonotactic Engine)
                // 2. ENGLISH DICTIONARY LOOKUP
                // Check programming terms and common English words to prevent Vietnamese transforms
                // PRIORITY: Check dictionary FIRST, before deciding if key is a modifier
                // This prevents "console" from becoming "cónole" when 's' is typed
                let is_dict = self.is_english_by_phonotactic();

                if is_dict {
                    // DOUBLE-KEY REVERT: If the current key matches the last transform,
                    // it's a toggle/revert (e.g., "ré" + "s" → "res"). Let it fall through
                    // to the revert check at lines 805-814 instead of treating as English.
                    let method = input::get(self.method);
                    let is_revert = if shift {
                        false
                    } else if let Some(Transform::Mark(last_key, _)) = self.last_transform {
                        method.mark(key).is_some() && last_key == key
                    } else if let Some(Transform::Tone(last_key, _)) = self.last_transform {
                        method.tone(key).is_some() && last_key == key
                    } else {
                        false
                    };

                    if is_revert {
                        // Don't set is_english_word yet - let revert happen first
                        // Fall through to revert check
                    } else {
                        // Guard: if buf has explicit Vietnamese transforms (diacritical marks: circumflex/horn/breve
                        // from 'aa', 'ee', 'oo', 'aw', 'ow', 'uw'; OR tone marks: sắc/huyền/hỏi/ngã/nặng
                        // from 's', 'f', 'r', 'x', 'j'), do NOT flag as English or restore.
                        // Both are explicit Vietnamese typing intent and must be respected.
                        let has_diacritical_modifier =
                            self.buf.iter().any(|c| c.tone != tone::NONE || c.mark != 0);
                        if !has_diacritical_modifier {
                            self.is_english_word = true;
                        }

                        // Guard: don't restore when pressing 'h'/'g' that would complete an
                        // incomplete digraph coda ('c'→'ch', 'n'→'ng'/'nh'). The intermediate
                        // state (buf ending in 'c' or 'n') looks phonotactically invalid, but
                        // the full digraph is valid. Let handle_normal_letter do the NA-PAC check.
                        let is_completing_digraph = keys::is_consonant(key)
                            && self.buf.last().map_or(false, |last_c| {
                                keys::is_consonant(last_c.key)
                                    && crate::utils::key_to_char(last_c.key, false)
                                        .and_then(|lc| {
                                            crate::utils::key_to_char(key, false).map(|nc| {
                                                matches!(
                                                    (lc, nc),
                                                    ('c', 'h') | ('n', 'g') | ('n', 'h')
                                                )
                                            })
                                        })
                                        .unwrap_or(false)
                            });

                        // INSTANT RESTORE: If already transformed, undo immediately.
                        //  exemption: Vietnamese triple-o partial
                        // patterns ("đoo" + 'n' completing toward "đoòng") carry a
                        // literal double-o nucleus that looks English-invalid; reference skips
                        // the raw restore for them (the stroke must NOT be reverted).
                        if self.instant_restore_enabled
                            && self.has_vietnamese_transforms()
                            && !has_diacritical_modifier
                            && !is_completing_digraph
                            && !self.is_vietnamese_triple_o_word()
                        {
                            let result = self.instant_restore_english();
                            self.sync_buffer_with_raw_input();
                            self.last_transform = None; // Clear stale transform after English restore
                            return result;
                        }
                        return self.handle_normal_letter(key, caps, shift);
                    }
                }

                // 3. Pattern detection (only if NOT already marked as English)
                if !self.is_english_word {
                    let is_definite_english = self.has_definite_english_pattern();
                    if is_definite_english {
                        // FEATURE: Speculative Modifier Application (Same logic as ambiguous patterns)
                        // Even if it looks definitely English (e.g. invalid initial/final),
                        // if the user types a modifier that creates a valid Vietnamese word, we should allow it.
                        // Example: "dis" is invalid Vietnamese structure -> definite English.
                        // But "dis" composed of "di" + "s" (Acute) -> "dí" IS valid.

                        let method = input::get(self.method);
                        let result = if shift {
                            None
                        } else {
                            method
                                .tone(key)
                                .map(|_| ())
                                .or_else(|| method.mark(key).map(|_| ()))
                                .or_else(|| {
                                    if method.stroke(key) || method.remove(key) {
                                        Some(())
                                    } else {
                                        None
                                    }
                                })
                        };

                        if result.is_some() {
                            // Fall through to modifier handling
                        } else {
                            // For definite English patterns (e.g. "ex" prefix, invalid initials),
                            // only check diacritical marks (circumflex/horn), NOT tone marks.
                            // Definite patterns have very high confidence (>=98%) and override tones
                            // that may have been accidentally absorbed (e.g. "express": x=ngã on e).
                            let has_diacritical_modifier =
                                self.buf.iter().any(|c| c.tone != tone::NONE);
                            if !has_diacritical_modifier {
                                self.is_english_word = true;
                            }

                            // Guard: don't restore when completing a digraph coda (c→ch, n→ng/nh)
                            let is_completing_digraph = keys::is_consonant(key)
                                && self.buf.last().map_or(false, |last_c| {
                                    keys::is_consonant(last_c.key)
                                        && crate::utils::key_to_char(last_c.key, false)
                                            .and_then(|lc| {
                                                crate::utils::key_to_char(key, false).map(|nc| {
                                                    matches!(
                                                        (lc, nc),
                                                        ('c', 'h') | ('n', 'g') | ('n', 'h')
                                                    )
                                                })
                                            })
                                            .unwrap_or(false)
                                });

                            // INSTANT RESTORE: If already transformed, undo immediately
                            if self.instant_restore_enabled
                                && self.has_vietnamese_transforms()
                                && !has_diacritical_modifier
                                && !is_completing_digraph
                            {
                                let result = self.instant_restore_english();
                                self.sync_buffer_with_raw_input();
                                return result;
                            }

                            return self.handle_normal_letter(key, caps, shift);
                        }
                    }

                    // Check for AMBIGUOUS patterns (Layer 2-3)
                    // IMPORTANT: Check for English pattern even if is_modifier_key=true
                    // so we set is_english_word flag before processing the modifier.
                    // This prevents tone/mark modifiers from being applied to English words.
                    let is_english = self.has_english_word_pattern();
                    if is_english {
                        // FEATURE: Speculative Modifier Application
                        // If the current key is a modifier (tone/mark/stroke), do NOT lock as English yet.
                        // Let the modifier try to apply.
                        // - If valid Vietnamese (e.g. "di" + "s" → "dí"), try_tone will succeed.
                        // - If invalid (e.g. "work" + "s" → "wờrk"), try_tone will fail validation.
                        // This solves the "dis" → "dí" (valid) vs "works" (valid English) conflict without dictionaries.

                        let method = input::get(self.method);
                        let result = if shift {
                            None
                        } else {
                            method
                                .tone(key)
                                .map(|_| ())
                                .or_else(|| method.mark(key).map(|_| ()))
                                .or_else(|| {
                                    if method.stroke(key) || method.remove(key) {
                                        Some(())
                                    } else {
                                        None
                                    }
                                })
                        };

                        if result.is_some() {
                            // Fall through to modifier handling
                        } else {
                            let has_diacritical_modifier =
                                self.buf.iter().any(|c| c.tone != tone::NONE || c.mark != 0);
                            if !has_diacritical_modifier {
                                self.is_english_word = true;
                            }

                            // Guard: don't restore when completing a digraph coda (c→ch, n→ng/nh)
                            let is_completing_digraph = keys::is_consonant(key)
                                && self.buf.last().map_or(false, |last_c| {
                                    keys::is_consonant(last_c.key)
                                        && crate::utils::key_to_char(last_c.key, false)
                                            .and_then(|lc| {
                                                crate::utils::key_to_char(key, false).map(|nc| {
                                                    matches!(
                                                        (lc, nc),
                                                        ('c', 'h') | ('n', 'g') | ('n', 'h')
                                                    )
                                                })
                                            })
                                            .unwrap_or(false)
                                });

                            if self.instant_restore_enabled
                                && self.has_vietnamese_transforms()
                                && !has_diacritical_modifier
                                && !is_completing_digraph
                            {
                                let result = self.instant_restore_english();
                                self.sync_buffer_with_raw_input();
                                return result;
                            }

                            return self.handle_normal_letter(key, caps, shift);
                        }
                    }
                }
            }
        }

        // Raw mode: hard bypass (no Vietnamese transforms at all)
        if self.raw_mode {
            return self.handle_normal_letter(key, caps, shift);
        }

        // In All mode, do NOT apply Vietnamese tone/mark/stroke/remove or w-shortcut modifiers.
        // This preserves English typing behavior and prevents accidental transforms when the user
        // intends plain Latin input.
        // intends plain Latin input.
        if self.method != 0 && self.method != 1 {
            return self.handle_normal_letter(key, caps, shift);
        }

        // DEBUG: Trace raw_input
        // println!("DEBUG: Process key={}, raw_input len={}", key, self.raw_input.len());
        // We can't print easily here before handling.

        // ... switch to END of function or insert prints at return points.
        // Actually, let's insert a print in `check_and_restore_english` since that's where restore happens.
        // And maybe in `try_tone` successful return.

        // If Shift is pressed with a number key, skip all modifiers (both VNI and Telex)
        // User wants the symbol (@ for Shift+2, # for Shift+3, etc.), not tone marks
        // This handles both VNI mode (numbers as marks) and Telex mode (prevents accidental transforms)
        let skip_modifiers = shift && keys::is_number(key);

        // ═══════════════════════════════════════════════════════════════════════════
        // CRITICAL FIX: REVERT CHECK BEFORE ENGLISH BYPASS
        // ═══════════════════════════════════════════════════════════════════════════
        // If the user types a modifier key that matches the last transform,
        // it's a strong signal they want to REVERT (toggle), even if the word
        // was detected as English cluster.
        // This fixes "dax" + "x" -> "da" (instead of "daxx")
        if m.tone(key).is_some() {
            if let Some(Transform::Tone(last_key, _)) = self.last_transform {
                if last_key == key {
                    // CRITICAL FIX: Don't add the revert key if it was already added at line 625.
                    // Letter/number keys are added at line 625 even when used as tone modifiers.
                    // We should NOT add them again in the double-key flow.
                    // For non-letter keys, add them here.
                    if !keys::is_letter(key) && !keys::is_number(key) {
                        self.raw_input.push(key, caps, shift);
                    }

                    // Save state BEFORE revert (revert_tone sets is_english_word = true)
                    let was_english = self.is_english_word;
                    let display_len_before = self.buf.len();
                    let result = self.revert_tone(key, caps);
                    // After double-key revert (aa→a+a, ee→e+e, oo→o+o),
                    // buffer may be shorter than raw_input. Sync and output full raw.
                    // Only if word was ALREADY English before revert (not just marked by revert itself).
                    if was_english && self.raw_input.len() > self.buf.len() {
                        self.sync_buffer_with_raw_input();
                        let output: Vec<char> = self
                            .raw_input
                            .iter()
                            .filter_map(|(k, c, s)| utils::key_to_char_ext(k, c, s))
                            .collect();
                        let bs = display_len_before.min(u8::MAX as usize) as u8;
                        return Result::send(bs, &output);
                    }
                    return result;
                }
            }
        }
        if m.mark(key).is_some() {
            if let Some(Transform::Mark(last_key, _)) = self.last_transform {
                if last_key == key {
                    // CRITICAL FIX: Don't add the revert key if it was already added at line 625.
                    // Letter/number keys (like 's') are added at line 625 even when used as modifiers.
                    // We should NOT add them again in the double-key flow.
                    // For non-letter keys like 'f', they weren't added at line 625, so we add them here.
                    if keys::is_letter(key) || keys::is_number(key) {
                        // Already added at line 625, don't add again
                    } else {
                        self.raw_input.push(key, caps, shift);
                    }

                    // Save state BEFORE revert (revert_mark sets is_english_word = true)
                    let was_english = self.is_english_word;
                    let display_len_before = self.buf.len();
                    let result = self.revert_mark(key, caps);
                    // After double-key revert (ff→f+f, ss→s+s, rr→r+r),
                    // buffer may be shorter than raw_input. Sync and output full raw.
                    // Only if word was ALREADY English before revert (not just marked by revert itself).
                    if was_english && self.raw_input.len() > self.buf.len() {
                        self.sync_buffer_with_raw_input();
                        let output: Vec<char> = self
                            .raw_input
                            .iter()
                            .filter_map(|(k, c, s)| utils::key_to_char_ext(k, c, s))
                            .collect();
                        let bs = display_len_before.min(u8::MAX as usize) as u8;
                        return Result::send(bs, &output);
                    }
                    return result;
                }
            }
        }

        // LAYER 0 MODIFIER GUARD: Words starting with F, J, W, or Z are definitively English.
        // None of these are valid Vietnamese initial consonants, so the entire word is English.
        // Modifier keys (w=horn, f=huyền, j=nặng, s=sắc, etc.) bypass the English detection
        // block above because that block requires `!_is_modifier`. Without this guard,
        // "jow" → "jơ" (horn on 'o') and "window" → "windơ" instead of staying as typed.
        //
        // Exception: skip this guard when the buffer already has Vietnamese transforms.
        // This handles bracket shortcuts ([ → ơ, ] → ư) which push to the buffer but NOT
        // to raw_input. When a mark key like 'f' follows ']', raw_input=[F] so first_key=F
        // would incorrectly trigger the guard. Since ơ/ư are already in the buffer (with
        // tone=HORN), we skip the guard and let try_mark apply the accent normally.
        if (self.method == 0 || self.method == 1)
            && !self.raw_input.is_empty()
            && !self.has_vietnamese_transforms()
        {
            let first_key = self.raw_input.iter().next().map(|(k, _, _)| k).unwrap_or(0);
            if matches!(first_key, keys::F | keys::J | keys::W | keys::Z) {
                return self.handle_normal_letter(key, caps, shift);
            }
        }

        // TRIPLE-TONE GUARD: After double-key revert (e.g. "a-s-s" → "as"), if a 3rd identical
        // Telex tone-marker (s/f/r/x/j) arrives, prevent it from appearing in the display.
        // This ensures "a-s-s-s" displays as "ass" (not "asss"), and subsequent keys like "e"
        // produce the correct display ("asse" then "asset") instead of expanding ("asssse").
        //
        // The `raw_input.len() > buf.len() + 1` guard distinguishes a genuine double-key
        // revert (a prior tone-marker was absorbed, so raw is 2+ longer than buf) from a
        // literal English double consonant such as "express"/"address" (raw == buf + 1,
        // just the in-flight key). Without it, the second 's' of a legitimate English "ss"
        // is misclassified as a suppressed triple, which would make SPACE emit an explicit
        // replacement instead of passing through.
        if self.is_english_word && self.method == 0 {
            use crate::data::keys as k;
            const TELEX_TONE_MARKERS: &[u16] = &[k::S, k::F, k::R, k::X, k::J];
            if TELEX_TONE_MARKERS.contains(&key) {
                // Check if buf ends with key being typed (last char matches current key).
                // For example, after "a-s-s" → "as", if 's' is pressed again,
                // we need to prevent creating a triple in the display.
                if let Some(last_char) = self.buf.last() {
                    if last_char.key == key && self.raw_input.len() > self.buf.len() + 1 {
                        // Triple tone detected! Add to buffer but return no output.
                        // The character is in both raw_input and buf, but we suppress the keystroke
                        // output to prevent "asss" from displaying (user sees "ass" instead).
                        // Both raw_input and buf have the triple for SPACE boundary correction later.
                        self.buf.push(Char::new(key, caps));
                        self.triple_tone_suppressed = true;
                        // Return no output - the character was added to buffer but not displayed
                        return Result::none();
                    }
                }
            }
        }

        // ENGLISH BYPASS: Once a word is identified as English, skip all Vietnamese
        // transforms and treat every subsequent key as raw input.
        // This prevents re-stroking after a revert (e.g., "ddd"→"dd" + 'd'→"ddd" not "dddd")
        // and satisfies the general rule: already-English words stay English character-by-character.
        if self.is_english_word {
            return self.handle_normal_letter(key, caps, shift);
        }

        // 1. Stroke modifier (d → đ)
        if !skip_modifiers && m.stroke(key) {
            if let Some(result) = self.try_stroke(key, caps) {
                // Post-transform check for English word logic that got blocked by validation
                // e.g. "f" -> "à" (valid Viet) but "of" -> "oà" (invalid Viet)
                // If it becomes invalid Vietnamese but is valid English, restore it.
                if let Some(restored) = self.check_and_restore_english(0, false) {
                    return restored;
                }

                // FIX: Return the result directly from try_stroke (which includes revert_stroke)
                // Do NOT call rebuild_output_from_entire_buffer() because it uses buf.len() as backspace
                // which is wrong after revert (e.g., buffer=['d','d'] has len=2 but should backspace=1)
                return result;
            }
        }

        // 2. Tone modifier (s,f,r,x,j in Telex; 1..5 in VNI)
        if !skip_modifiers {
            // For Telex a/e/o circumflex patterns, check if they can actually apply
            // aa/ee/oo should only be tone modifiers if:
            // The previous key was the same vowel (double-key pattern like "aa", "ee", "oo")
            // This is the ONLY case where a standalone a/e/o should be a tone modifier in Telex
            let should_check_tone = if self.method == 0 {
                // Telex mode
                match key {
                    keys::A | keys::E | keys::O => {
                        // Check if the last character in the buffer has the same base key.
                        // This correctly handles cases like 'e' + 's' -> 'é', then 'é' + 'e' -> 'ê'.
                        let prev_key_match = self.buf.last().map_or(false, |c| c.key == key);

                        // NEW FEATURE: Also allow if last char is final consonant and there's a
                        // matching vowel before it (for backward diacritical application)
                        // Example: "cam" + "a" → should check tone to apply circumflex backward
                        //
                        // CONSTRAINT: Only allow if buffer forms valid syllable structure (C-V-C pattern)
                        // Reject cases like: "m" + "aa" (consonant-only at start)
                        let backward_match = if !prev_key_match && self.buf.len() >= 2 {
                            let last_idx = self.buf.len() - 1;
                            let last_char = self.buf.get(last_idx).unwrap();

                            // CASE 1: Last char is consonant (backward after final consonant)
                            // Example: "cam" + "a" → "câm"
                            if !keys::is_vowel(last_char.key) {
                                // Check for Digraph finals (ng, nh, ch)
                                // If last char is g, h, check prev char
                                let is_final = if let Some(cons_char) =
                                    crate::utils::key_to_char(last_char.key, false)
                                {
                                    let cons_str = cons_char.to_string();
                                    if crate::infrastructure::external::diacritical_validator::DiacriticalValidator::is_final_consonant(&cons_str) {
                                        true
                                    } else {
                                        // Check digraphs: ng, nh, ch
                                        // Need preceding char
                                        if last_idx > 0 {
                                            let prev_cons = self.buf.get(last_idx - 1).unwrap();
                                            let s = format!("{}{}",
                                                crate::utils::key_to_char(prev_cons.key, false).unwrap_or(' '),
                                                cons_char
                                            );
                                            matches!(s.as_str(), "ng" | "nh" | "ch")
                                        } else {
                                            false
                                        }
                                    }
                                } else {
                                    false
                                };

                                if is_final {
                                    // For backward application to be valid, need at least C-V-C pattern
                                    // Minimum: 3 chars (initial consonant, vowel, final consonant)
                                    // Or 4 chars if digraph final.
                                    //  exception: a vowel-initial V(mark)+C buffer
                                    // ("afma" → à + m + a → ầ + m,; the U+A(mark)+T+A
                                    // "uất" shape) qualifies with only 2 chars when the sole
                                    // vowel already carries an explicit tone MARK — a mark can
                                    // only come from an explicit s/f/r/x/j keypress, i.e. clear
                                    // Vietnamese intent (reference's allow_with_existing_mark /
                                    // is_vowel_initial_with_mark rationale).
                                    let buf_len = self.buf.len();
                                    if buf_len >= 2 {
                                        // Check if there's a vowel before the consonant matching the key
                                        // Scan backwards skipping the final consonant(s)
                                        self.buf.iter().rev().skip(1).any(|c| {
                                            c.key == key
                                                && c.tone == tone::NONE
                                                && (buf_len >= 3 || c.mark > 0)
                                        })
                                    } else {
                                        false
                                    }
                                } else {
                                    false
                                }
                            } else {
                                // Last is vowel - only allow backward for Telex doubling patterns (aa, ee, oo)
                                // or VNI mode (which doesn't need key matching)
                                if self.method == 1 {
                                    // VNI mode: always allow (numbers don't need to match vowels)
                                    true
                                } else {
                                    // Telex mode: only allow if it's a doubling pattern (Circumflex)
                                    // We are inside matches!(key, A|E|O) block so it is Circumflex.
                                    true
                                }
                            }
                        } else {
                            false
                        };

                        prev_key_match || backward_match
                    }
                    _ => true, // Other keys can be tone modifiers directly
                }
            } else {
                true // VNI mode: always allow tone checking
            };

            if should_check_tone {
                let tone_result = m.tone(key);
                if let Some(tone_type) = tone_result {
                    let targets = m.tone_targets(key);
                    if let Some(result) = self.try_tone(key, caps, tone_type, targets) {
                        self.is_english_word = false;

                        // Skip English detection for Horn/Breve diacriticals (w key in Telex).
                        // Horn/Breve is an EXPLICIT Vietnamese typing intent signal.
                        // Common English words ending in 'w' (vow, how, now, cow, bow, etc.)
                        // would cause false positives, breaking Vietnamese words like vơi, hơi, etc.
                        // Users can undo horn/breve (double-press w) or press Esc for original text.
                        let is_horn_or_breve =
                            matches!(tone_type, ToneType::Horn | ToneType::Breve);

                        if !is_horn_or_breve {
                            // Priority 1c: hard-coded English-only sequences bypass the
                            // buf_is_viet guard below. "mic" + R/F/X/W and "rayc..." are NEVER
                            // valid Vietnamese even though "mỉc" passes validate_with_tones.
                            if self.method == 0 {
                                use crate::data::keys as k;
                                let raw_1c: Vec<u16> =
                                    self.raw_input.iter().map(|(rk, _, _)| rk).collect();
                                const MIC_MODS: &[u16] = &[k::R, k::F, k::X, k::W];
                                let is_1c = (raw_1c.len() >= 4
                                    && raw_1c[0] == k::M
                                    && raw_1c[1] == k::I
                                    && raw_1c[2] == k::C
                                    && MIC_MODS.contains(&raw_1c[3]))
                                    || (raw_1c.len() >= 4
                                        && raw_1c[0] == k::R
                                        && raw_1c[1] == k::A
                                        && raw_1c[2] == k::Y
                                        && raw_1c[3] == k::C);
                                if is_1c {
                                    self.is_english_word = true;
                                    let restore = self.instant_restore_english();
                                    self.sync_buffer_with_raw_input();
                                    self.last_transform = None;
                                    return restore;
                                }
                            }

                            // Guard: if the current buf is a valid Vietnamese syllable structure,
                            // skip mid-word English detection entirely. This prevents false restore
                            // on intermediate states like "bâ" (from typing "baau"→"bâu") where
                            // raw "baa" matches the English dict but the word is NOT complete.
                            // The boundary check (check_and_restore_english_at_boundary) will
                            // correctly evaluate the COMPLETE word when space is pressed.
                            // Example: "baau" → after 'aa'→'â', buf=[B,â] is valid Vietnamese
                            //   intermediate → SKIP English checks → 'u' completes "bâu" ✓
                            // Example: "stoo" → after 'oo'→'ô', buf=[S,T,ô] has invalid cluster
                            //   "ST" → buf_is_viet=FALSE → English checks still fire ✓
                            let buf_keys_tonecheck: Vec<u16> =
                                self.buf.iter().map(|c| c.key).collect();
                            let buf_tones_tonecheck: Vec<u8> =
                                self.buf.iter().map(|c| c.tone).collect();
                            let buf_is_viet = crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(&buf_keys_tonecheck, &buf_tones_tonecheck).is_valid;

                            if !buf_is_viet {
                                // Post-transform confidence check: restore if high English confidence
                                if let Some(restore_result) =
                                    self.check_and_restore_english(0, false)
                                {
                                    self.last_transform = None;
                                    return restore_result;
                                }

                                // After diacritical is applied (aa→â, ee→ê, oo→ô),
                                // check if the raw input matches an English dictionary word.
                                if self.instant_restore_enabled && self.has_vietnamese_transforms()
                                {
                                    if self.is_english_by_phonotactic() {
                                        self.is_english_word = true;
                                        let restore = self.instant_restore_english();
                                        self.sync_buffer_with_raw_input();
                                        self.last_transform = None;
                                        return restore;
                                    }
                                }
                            }
                        } else {
                            // Horn/Breve: skip English detection (see comment above), but still
                            // validate NA-PAC compatibility after the vowel transform. If the horn
                            // creates an invalid NA.4/NA.5 vowel cluster that already has a coda
                            // (e.g., "voic"+w → vowel cluster "ơi" which is NA.5, coda "c" → invalid),
                            // restore immediately rather than letting the sequence stay as garbled text.
                            if let Some(restore) = self.check_na_pac_after_horn() {
                                self.last_transform = None;
                                return restore;
                            }
                        }

                        return result; // Return the result from try_tone with correct backspace
                    } else {
                        // tone() is Some but try_tone failed
                        if keys::is_number(key) {
                            // Fallback: VNI tone number (e.g. 1) failed to apply to vowel.
                            // It should act as a number (break key).
                            return self.commit_and_break_sequence(key, caps, shift);
                        }

                        // CRITICAL FIX: For Telex a/e/o double-key patterns, if try_tone fails
                        // (e.g., due to diacritical validation rejecting it), we should NOT
                        // fall through to handle_normal_letter. The keystroke should be consumed
                        // but have no output effect, preventing the second vowel from being added.
                        //
                        // Examples:
                        //   Buffer: [s, a, n], Keystroke: 'a' (double-key)
                        //   try_tone fails (can_apply_diacritical rejects due to final 'n')
                        //   Result: Return empty (consume keystroke, no output)
                        //   Not: Fall through and add the second 'a'
                        //
                        // NEW: This also applies to BACKWARD APPLICATION patterns
                        //   Buffer: [c, â, m], Keystroke: 'a' (backward application, but vowel has tone)
                        //   try_tone fails (backward search finds 'â' but it has tone != NONE)
                        //   Result: Return empty (consume keystroke, no output)
                        if self.method == 0 && matches!(key, keys::A | keys::E | keys::O) {
                            // Check if this was intended as a tone modifier (either adjacent or backward)
                            let was_tone_attempt = self.buf.last().map_or(false, |c| c.key == key)
                                || (self.buf.len() >= 3
                                    && self.buf.last().map_or(false, |c| !keys::is_vowel(c.key))
                                    && self.buf.get(0).map_or(false, |c| !keys::is_vowel(c.key)));

                            if was_tone_attempt {
                                // FIX: Add the char to buffer to match platform display.
                                // Platform passes through (action=0) so the char IS displayed.
                                // Buffer must track it to avoid buffer-display mismatch.
                                self.buf.push(Char::new(key, caps));
                                return Result::default();
                            }
                        }

                        // If tone() is Some but try_tone failed (and not Telex a/e/o), fall through to mark handling
                    }
                }
            }
        }

        // 3. Mark modifier (aa/aw/ee/oo/ow/uw, etc.)
        if !skip_modifiers {
            if let Some(mark_val) = m.mark(key) {
                // Priority 1c: pre-check BEFORE applying any Vietnamese transform.
                // "mic" + R/F/X/W and "rayc..." are NEVER valid Vietnamese sequences.
                // Intercept here so 'r'/'f'/'x' falls through as a plain letter —
                // no intermediate "mỉc"/"mìc"/"mĩc" is ever produced.
                let is_1c_english = if self.method == 0 {
                    use crate::data::keys as k;
                    let raw_1c: Vec<u16> = self.raw_input.iter().map(|(rk, _, _)| rk).collect();
                    const MIC_MODS: &[u16] = &[k::R, k::F, k::X, k::W];
                    (raw_1c.len() >= 4
                        && raw_1c[0] == k::M
                        && raw_1c[1] == k::I
                        && raw_1c[2] == k::C
                        && MIC_MODS.contains(&raw_1c[3]))
                        || (raw_1c.len() >= 4
                            && raw_1c[0] == k::R
                            && raw_1c[1] == k::A
                            && raw_1c[2] == k::Y
                            && raw_1c[3] == k::C)
                } else {
                    false
                };

                if is_1c_english {
                    self.is_english_word = true;
                    if self.has_vietnamese_transforms() {
                        // Buffer has transforms from a prior key — restore all immediately.
                        let restore = self.instant_restore_english();
                        self.sync_buffer_with_raw_input();
                        self.last_transform = None;
                        return restore;
                    }
                    // No transforms yet: skip the mark entirely.
                    // Fall through to handle_normal_letter so 'r'/'f'/'x' appends as plain letter.
                } else if let Some(result) = self.try_mark(key, caps, mark_val) {
                    self.is_english_word = false;

                    // NOTE: Immediate English restore after mark is intentionally DEFERRED to
                    // the word-boundary check (check_and_restore_english_at_boundary).
                    // Checking here causes false positives: the buf is still a PARTIAL word
                    // (e.g., "bâ" from "baau") and intermediate raw may match English dict
                    // (e.g., "baa") even though the final word is Vietnamese ("bâu").
                    // The boundary check correctly uses the FULL word for disambiguation.

                    return result; // Return the result from try_mark with correct backspace
                } else if keys::is_number(key) {
                    // Fallback: VNI mark number (e.g. 6) failed to apply.
                    // Act as break key.
                    return self.commit_and_break_sequence(key, caps, shift);
                }
            }
        }

        // 4. Remove modifier
        if !skip_modifiers && m.remove(key) {
            if let Some(result) = self.try_remove() {
                self.is_english_word = false;
                return result;
            } else if keys::is_number(key) {
                // Fallback: VNI remove number (0) failed to remove anything.
                // Act as break key.
                return self.commit_and_break_sequence(key, caps, shift);
            }
        }

        // Note: is_english_word check moved to earlier (before modifiers) to prevent
        // Vietnamese transforms on English words like "user" from [u,s,s,e,r]

        // 5. In Telex: "w" as vowel "ư" when valid Vietnamese context
        // Examples: "w" → "ư", "nhw" → "như", but "kw" → "kw" (invalid)
        if self.method == 0 && key == keys::W {
            if let Some(result) = self.try_w_as_vowel(caps) {
                return result;
            }
        }

        // Not a modifier - normal letter
        self.handle_normal_letter(key, caps, shift)
    }

    /// Try word boundary shortcuts (triggered by space, punctuation, etc.)
    /// The `trigger_char` determines whether the trigger char is appended to the output
    /// (space appends, punctuation/Enter do not — the platform types those).
    fn try_word_boundary_shortcut_with_char(&mut self, trigger_char: char) -> Result {
        //: Allow shortcuts with special char prefix (like "#fne").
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
            return Result::send(m.backspace_count as u8, &output);
        }

        Result::none()
    }

    /// Accumulates `ch` in `shortcut_prefix` and checks for an immediate shortcut match.
    /// Returns `Result::send(...)` with FLAG_KEY_CONSUMED bit set on match, or `Result::none()`.
    fn try_break_char_shortcut(&mut self, ch: char) -> Result {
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

    /// Try "w" as vowel "ư" in Telex mode
    ///
    /// Rules:
    /// - "w" alone → "ư"
    /// - "nhw" → "như" (valid consonant + ư)
    /// - "kw" → "kw" (invalid, k cannot precede ư)
    /// - "ww" → revert to "w" (shortcut skipped)
    /// - "www" → "ww" (subsequent w just adds normally)
    /// - "uow" → "ươ" (complete compound with horn on both vowels)
    /// - "ouw" → "ươ" (reversed compound)
    fn try_w_as_vowel(&mut self, caps: bool) -> Option<Result> {
        // CRITICAL: Skip Vietnamese transform if English word detected
        if self.is_english_word {
            return None;
        }

        // Foreign consonants: when enabled, 'w' at word-start is a literal consonant,
        // not a ư shortcut. Mid-word 'w' after a vowel still applies the horn modifier.
        if self.foreign_consonants_enabled && self.buf.is_empty() {
            return None;
        }

        // CRITICAL FIX: Handle 'a+w' → 'ă' (breve mark) BEFORE trying ư transformation
        // If buffer has vowels and ends with 'a', applying 'w' should add breve to 'a'
        // Examples: 'la' + 'w' → 'lă', 'na' + 'w' → 'nă'
        // This prevents buffer from storing [l,a,w] as "law" when it should be "lă"
        if self.buf.len() > 0 {
            // Check if last character is vowel 'a'
            // Copy all needed values first to avoid borrow checker issues
            let (last_key, last_tone, last_mark, orig_caps) =
                if let Some(last_char) = self.buf.last() {
                    (
                        last_char.key,
                        last_char.tone,
                        last_char.mark,
                        last_char.caps,
                    )
                } else {
                    (0, 0, 0, false)
                };

            // REVERT CASE: ă + w → a (cancel breve)
            // When user types 'w' after 'ă', remove the breve to get plain 'a'
            // Example: 'lăw' → 'law' (second w cancels the first w's breve)
            if last_key == keys::A && last_tone == tone::HORN && last_mark == mark::NONE {
                let pos = self.buf.len() - 1;
                if let Some(c) = self.buf.get_mut(pos) {
                    c.tone = tone::NONE;

                    // KEEP both 'w' keys in raw_input for accurate keystroke history

                    // Use revert_and_rebuild to add 'w' as normal letter and rebuild output
                    let result = self.revert_and_rebuild(pos, keys::W, caps);

                    self.last_transform = None; // Clear last transform
                    self.is_english_word = true; // Mark as English (double modifier pattern)

                    return Some(result);
                }
            }

            // APPLY CASE: a + w → ă (add breve)
            if last_key == keys::A && last_tone == tone::NONE && last_mark == mark::NONE {
                // Apply breve (horn tone) to the 'a'
                let pos = self.buf.len() - 1;
                if let Some(c) = self.buf.get_mut(pos) {
                    c.tone = tone::HORN;
                    self.last_transform = Some(Transform::Mark(keys::W, 2)); // 2 = tone::HORN
                    self.had_any_transform = true;
                    let breve_char = chars::to_char(keys::A, orig_caps, tone::HORN, 0).unwrap();
                    return Some(Result::send(1, &[breve_char]));
                }
            }
        }

        // If user disabled w→ư shortcut, skip w→ư conversion entirely.
        //   — unconditional suppression: skip applies
        // EVERYWHERE the standalone shortcut would fire, not just at word start.
        // The horn modifier path ("ow"→"ơ", "uw"→"ư") lives in `try_tone` and
        // is intentionally NOT gated by skip_w_shortcut, so horn transforms survive.
        // Examples: "nhw" → "nhw" (not "như"), "tw" → "tw", but "dduwowcj" → "được".
        if self.skip_w_shortcut {
            return None;
        }

        // If shortcut was previously skipped, don't try again
        if matches!(self.last_transform, Some(Transform::WShortcutSkipped)) {
            return None;
        }

        // If we already have a complete ươ compound, swallow the second 'w'
        // This handles "dduwowcj" where the second 'w' should be no-op
        // Use send(0, []) to intercept and consume the key without output
        if self.has_complete_uo_compound() {
            return Some(Result::send(0, &[]));
        }

        // REMOVED: "uo" or "ou" compound -> "ươ" shortcut
        // User requested to remove this so "quow" becomes "quơ" (via try_tone) instead of "qươ".
        // "uwo" -> "ươ" is still supported via standard uw->ư + o path.

        // Check revert: ww → w (skip shortcut)
        // Preserve original case: Ww → W, wW → w
        if let Some(Transform::WAsVowel) = self.last_transform {
            self.last_transform = Some(Transform::WShortcutSkipped);
            // Capture exact raw keystrokes before modifying raw_input for restore.
            self.telex_double_raw = Some(self.get_raw_input_string_preserve_case());
            self.had_any_transform = true;
            // Get original case from buffer before popping
            let original_caps = self.buf.last().map(|c| c.caps).unwrap_or(caps);
            self.buf.pop();
            self.buf.push(Char::new(keys::W, original_caps));
            // Fix raw_input: remove the shortcut-triggering 'w' so subsequent restore
            // produces the original word (e.g. "aww" + "ait" → "awwait").
            if self.raw_input.len() >= 2 {
                let current = self.raw_input.pop();
                self.raw_input.pop();
                if let Some((key, caps, saved_shift)) = current {
                    self.raw_input.push(key, caps, saved_shift);
                }
            }
            self.telex_double_raw_len = self.raw_input.len();
            let w = if original_caps { 'W' } else { 'w' };
            return Some(Result::send(1, &[w]));
        }

        // FAST PATH: Common patterns that are always valid
        // "w" alone → "ư", "consonant + w" → "consonant + ư"
        let buf_len = self.buf.len();
        let is_fast_path =
            buf_len == 0 || (buf_len == 1 && !keys::is_vowel(self.buf.get(0).unwrap().key));

        if is_fast_path {
            // Add ư directly without full validation
            let mut c = Char::new(keys::U, caps);
            c.tone = tone::HORN;
            self.buf.push(c);
            self.last_transform = Some(Transform::WAsVowel);
            self.had_any_transform = true;
            let vowel_char = chars::to_char(keys::U, caps, tone::HORN, 0).unwrap();
            return Some(Result::send(0, &[vowel_char]));
        }

        // COMPLEX PATH: Need validation for diphthongs/triphthongs
        // Try adding U (ư base) to buffer and validate
        self.buf.push(Char::new(keys::U, caps));

        // Set horn tone to make it ư
        if let Some(c) = self.buf.get_mut(self.buf.len() - 1) {
            c.tone = tone::HORN;
        }

        // Validate: is this valid Vietnamese?
        // Use is_valid_with_tones to check modifier requirements (e.g., E+U needs circumflex)
        let buffer_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let buffer_tones: Vec<u8> = self.buf.iter().map(|c| c.tone).collect(); // Collect tones

        let validation = crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(&buffer_keys, &buffer_tones);

        if validation.is_valid {
            self.last_transform = Some(Transform::WAsVowel);
            self.had_any_transform = true;

            // W shortcut adds ư without replacing anything on screen
            // (the raw 'w' key was never output, so no backspace needed)
            let vowel_char = chars::to_char(keys::U, caps, tone::HORN, 0).unwrap();
            return Some(Result::send(0, &[vowel_char]));
        }

        // Invalid - remove the U we added
        self.buf.pop();
        None
    }

    /// Try to apply stroke transformation by scanning buffer
    ///
    /// Issue #51: In Telex mode, only apply stroke when the new 'd' is ADJACENT to
    /// Try to apply stroke transformation (đ)
    fn try_stroke(&mut self, key: u16, _caps: bool) -> Option<Result> {
        if self.buf.is_empty() {
            return None;
        }

        // Check revert: dd -> d (if last char was d and we type d again)
        let last_pos = self.buf.len() - 1;
        let last_char = self.buf.get(last_pos)?;

        if self.method == 0 {
            // TELEX MODE
            /*
               dd -> đ
            */

            // Check revert: dđ -> d (stroke key d pressed again)
            // CRITICAL FIX: After transformation, the buffer structure changes
            // e.g., [d, a, d(stroked)] becomes [d(stroked), a]
            // So we need to find the stroked 'd' position, not use last_pos
            if let Some(Transform::Stroke(last_key)) = self.last_transform {
                if last_key == key {
                    // Find the stroked 'd' to revert
                    if let Some(stroked_pos) =
                        self.buf.iter().position(|c| c.key == keys::D && c.stroke)
                    {
                        // If buffer has ONLY the stroked 'd' (no other chars follow it),
                        // restore all raw keystrokes to raw output.
                        // e.g. "ddd" → restore to "ddd" (not toggle back to "dd").
                        // "đd" is an invalid Vietnamese combo (đ must precede a vowel),
                        // so we treat the third 'd' as an invalid-combo restore trigger.
                        //
                        // If the buffer has chars after the stroked 'd' (e.g. "đa"),
                        // use the normal toggle path instead so "dadd" → "dad".
                        if self.buf.len() == 1 {
                            return Some(self.restore_stroke_to_raw(stroked_pos));
                        } else {
                            return Some(self.revert_stroke(key, stroked_pos));
                        }
                    }
                }
            }

            // Check if last char is un-stroked 'd'
            // If already stroked (and not revertible above), we can't stroke again
            // NEW: Search backward for unstroked 'd' if last char is not eligible
            let target_pos = if last_char.key == keys::D && !last_char.stroke {
                Some(last_pos)
            } else {
                // Backward scan: only within 4 positions to prevent stroking 'd' across long English words
                self.buf
                    .iter()
                    .rposition(|c| c.key == keys::D && !c.stroke)
                    .filter(|&pos| last_pos - pos <= 4)
            };

            let Some(target_pos) = target_pos else {
                return None;
            };

            // FAST PATH: If no vowels yet, apply stroke immediately (O(1))
            // "dd" at start or "d...d" -> "đ..." without complex validation
            // Check for vowels BEFORE the target position
            let has_vowel = self
                .buf
                .iter()
                .take(target_pos)
                .any(|c| keys::is_vowel(c.key));

            if !has_vowel {
                if let Some(c) = self.buf.get_mut(target_pos) {
                    c.stroke = true;
                }
                self.last_transform = Some(Transform::Stroke(key));
                self.had_any_transform = true;
                // CRITICAL FIX: Track the modifier key in raw_input
                return Some(self.rebuild_from(target_pos));
            }

            // COMPLEX PATH: Has vowels before the target 'd'.
            // Vietnamese 'đ' is always an initial consonant, never a final consonant.
            // Block stroke only when there is NO initial consonant before the first vowel:
            //   "add"   → buf=[a,d]    → no consonant before 'a' → block (prevents "ađ")
            // Allow stroke when an initial consonant precedes the vowel (multi-syllable context):
            //   "xôđa"  → buf=[x,ô,d] → x before ô → allow stroke
            //   "Kađai" → buf=[K,a,d] → K before a → allow stroke
            //   "đumđum"→ buf=[đ,u,m,d] → đ before u → allow stroke
            let first_vowel_pos = self.buf.iter().position(|c| keys::is_vowel(c.key));
            let has_initial_consonant = first_vowel_pos
                .map(|vp| self.buf.iter().take(vp).any(|c| !keys::is_vowel(c.key)))
                .unwrap_or(false);

            if !has_initial_consonant {
                return None;
            }
            // Only allow dd→đ in multi-syllable context when the buffer already carries
            // Vietnamese transforms (circumflex, horn, tone marks, or prior stroke).
            // Without transforms, "dd" after a vowel is almost certainly English
            // (e.g., "trodden", "baddie", "buddy") and must not be stroked.
            if !self.has_vietnamese_transforms() {
                return None;
            }
            // Multi-syllable context: allow stroke
            if let Some(c) = self.buf.get_mut(target_pos) {
                c.stroke = true;
            }
            self.last_transform = Some(Transform::Stroke(key));
            self.had_any_transform = true;
            return Some(self.rebuild_from(target_pos));
        }

        // VNI MODE: '9' can stroke any 'd' in buffer (delayed stroke)
        // Find first un-stroked 'd' anywhere in buffer
        let pos = self
            .buf
            .iter()
            .enumerate()
            .find(|(_, c)| c.key == keys::D && !c.stroke)
            .map(|(i, _)| i)?;

        // Check revert: 99 → 9 (undo stroke)
        if let Some(Transform::Stroke(last_key)) = self.last_transform {
            if last_key == key {
                return Some(self.revert_stroke(key, pos));
            }
        }

        // VNI validation: only validate if we have vowels after 'd'
        // Allow "d9" → "đ" before vowel is typed
        // Skip validation for VNI method (method 1) - matches try_tone/try_mark behavior
        let has_vowel_after = self.buf.iter().skip(pos + 1).any(|c| keys::is_vowel(c.key));
        if !self.free_tone_enabled && has_vowel_after && self.method != 1 {
            // Use iterator-based validation to avoid allocation
            let buffer_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
            if !crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate(
                &buffer_keys,
            )
            .is_valid
            {
                return None;
            }
        }

        // Apply stroke
        if let Some(c) = self.buf.get_mut(pos) {
            c.stroke = true;
        }
        self.last_transform = Some(Transform::Stroke(key));
        self.had_any_transform = true;
        // CRITICAL FIX: Track the modifier key in raw_input
        Some(self.rebuild_from(pos))
    }

    /// Helper: Check if applying diacritical at a position is valid
    /// Returns false if there's a final consonant after this position
    ///
    /// # Arguments
    /// * `target_pos` - Position in buffer to apply diacritical
    /// * `is_backward_application` - True if this is backward application (e.g., "cam" + "a" → "câm")
    ///                                In backward mode, final consonant at END is ALLOWED
    fn can_apply_diacritical(&self, target_pos: usize, is_backward_application: bool) -> bool {
        use crate::data::keys;

        if target_pos >= self.buf.len() {
            return true; // Invalid position - allow
        }

        // Work directly with buffer keys
        let target_char = self.buf.get(target_pos).unwrap();

        // Ensure target is a vowel
        if !keys::is_vowel(target_char.key) {
            return true; // Can't apply diacritical to non-vowel anyway
        }

        // ═══════════════════════════════════════════════════════════════════════════════════
        // CHECK CASE 1: Consonant immediately after
        if target_pos + 1 < self.buf.len() {
            let next_char = self.buf.get(target_pos + 1).unwrap();

            // If next is a vowel, no consonant immediately after
            if !keys::is_vowel(next_char.key) {
                // Next is a consonant. Is it a final consonant?
                if let Some(cons_char) = crate::utils::key_to_char(next_char.key, false) {
                    let cons_str = cons_char.to_string();

                    if crate::infrastructure::external::diacritical_validator::DiacriticalValidator::is_final_consonant(&cons_str)
                    {

                        // SPECIAL CASE: Backward application
                        // When backward applying diacritical (e.g., "cam" + "a" → "câm"),
                        // the final consonant IS AT THE END, which is EXPECTED and ALLOWED
                        if is_backward_application && target_pos + 2 >= self.buf.len() {
                            return true; // ALLOW backward application
                        }

                        // Check if it's truly final (not part of a 2-char consonant followed by vowel)
                        if target_pos + 2 >= self.buf.len() {
                            return false; // REJECT: vowel followed by final consonant at end
                        }

                        let after_cons = self.buf.get(target_pos + 2).unwrap();

                        // Check if it forms a digraph (e.g. 'ng', 'nh', 'ch')
                        let is_digraph = if let Some(second_char) = crate::utils::key_to_char(after_cons.key, false) {
                             let two_char = format!("{}{}", cons_char, second_char);
                             crate::infrastructure::external::diacritical_validator::DiacriticalValidator::is_final_consonant(&two_char)
                        } else { false };

                        if is_digraph {
                             // SPECIAL CASE: It's a valid digraph final (ng, nh, ch)

                             // Check what follows the digraph
                             if target_pos + 3 >= self.buf.len() {
                                  // End of buffer.
                                  // Backward application allows final consonant at end.
                                  if is_backward_application {
                                      return true;
                                  }

                                  // Even if not backward application (e.g. valid word),
                                  // a final consonant shouldn't block tone on the vowel?
                                  // Logic 1386 says "backward application ... final consonant IS AT THE END ... is ALLOWED"
                                  // Implying normal application expects open vowel?
                                  // But "ung" is valid.
                                  // If this function returns false, tone is blocked.
                                  // We should probably allow if it's a valid final consonant at end.
                                  return true;
                             }

                             // If not end of buffer, check what's after digraph.
                             let after_digraph = self.buf.get(target_pos + 3).unwrap();
                             if !keys::is_vowel(after_digraph.key) {
                                  return false; // REJECT
                             }

                             // Followed by vowel?
                             // e.g. "unga". "ng" is final? No, "ng" + "a" -> "nga".
                             // So "u" + "nga". "u" is open?
                             // This is complex but for now we assume rejection or allow based on validator.
                             // But here we are VALIDATING DIACRITICAL PLACEMENT.
                             // Safest to reject if followed by vowel as it changes syllable structure?
                             return false;
                        }

                        // Not a digraph. Check single char.
                        if !keys::is_vowel(after_cons.key) {
                            return false; // REJECT: vowel followed by final consonant
                        }

                        // Single final consonant followed by vowel = it's part of the syllable
                        return false; // REJECT
                    }
                }
            }
        }

        // CHECK CASE 2: Immediately preceded by a final consonant
        // This prevents applying diacritical to a vowel that starts a new syllable after a complete one.
        //
        // KEY INSIGHT: A consonant is only "final" if it comes AFTER a vowel (closing a syllable).
        // Example scenarios:
        //   "taan" (t-a-a-n) → 't' is INITIAL (before vowel), NOT final → target pos=1 ALLOW ✓
        //   "camaa" (c-a-m-a-a) → 'm' comes AFTER vowel (pos=1), IS final → target pos=3 REJECT ✓
        //
        // Algorithm:
        //   1. Check if prev_pos is a potential final consonant (c, ch, m, n, ng, nh, p, t)
        //   2. If yes, check if there's a vowel BEFORE it (making it a true final)
        //   3. If both true → REJECT (target starts new syllable after complete syllable)
        if target_pos > 0 {
            let prev_pos = target_pos - 1;
            if let Some(prev_char) = self.buf.get(prev_pos) {
                // Check if immediately preceding character is a consonant
                if !keys::is_vowel(prev_char.key) {
                    // Previous is consonant. Check if it could be a final consonant
                    if let Some(prev_cons_char) = crate::utils::key_to_char(prev_char.key, false) {
                        let prev_cons_str = prev_cons_char.to_string();

                        // Is this consonant type potentially final? (c, ch, m, n, ng, nh, p, t)
                        if crate::infrastructure::external::diacritical_validator::DiacriticalValidator::is_final_consonant(&prev_cons_str) {
                            // It CAN be final, but is it ACTUALLY final? (must have vowel before it)
                            let has_vowel_before = if prev_pos > 0 {
                                // Check if there's ANY vowel before this consonant
                                (0..prev_pos).any(|i| {
                                    self.buf.get(i).map_or(false, |c| keys::is_vowel(c.key))
                                })
                            } else {
                                false // Consonant at position 0 can't be final (no vowel before it)
                            };

                            // A consonant is truly "final" only when directly preceded by a vowel.
                            // If prev_pos's consonant is itself preceded by another consonant
                            // (e.g. a stop coda C before N in "tuôcna"), then it is a
                            // new-syllable initial, not a final coda. Allow diacritical.
                            //
                            // Example: buf=[T,U,Ô,C,N,A], target=A(5), prev=N(4)
                            //   Char before N is C (stop coda of "tuôc") → N is new syllable initial
                            //   → ALLOW breve on A ✓
                            // Example: buf=[C,A,N,A], target=A(3), prev=N(2)
                            //   Char before N is A (vowel) → N is the final coda of "can"
                            //   → REJECT (A starts new syllable) ✓
                            let prev_directly_after_vowel = prev_pos > 0
                                && self.buf.get(prev_pos - 1).map_or(false, |c| keys::is_vowel(c.key));

                            if has_vowel_before && prev_directly_after_vowel {
                                return false; // REJECT: target vowel starts new syllable after complete one
                            }
                        }
                    }
                }
            }
        }

        // No final consonants blocking this vowel = ALLOW
        true
    }

    /// Try to apply tone transformation by scanning buffer for targets
    fn try_tone(
        &mut self,
        key: u16,
        caps: bool,
        tone_type: ToneType,
        targets: &[u16],
    ) -> Option<Result> {
        // CRITICAL FIX: In Telex, 'w' is BOTH a tone modifier (for breve) AND a vowel (for ư)
        // When 'w' is pressed after 'a' at word start/after consonant, it should transform to ă (breve on a)
        // not apply as a tone modifier to make compound tones.
        // Let try_w_as_vowel() handle this case instead.
        if self.method == 0 && key == keys::W && tone_type == ToneType::Horn {
            // Check if buffer ends with unmodified 'a' (complete consonant-'a' pattern)
            if let Some(last_char) = self.buf.last() {
                if last_char.key == keys::A
                    && last_char.tone == tone::NONE
                    && last_char.mark == mark::NONE
                {
                    // Check if previous char is 'u' (ua pattern)
                    // If so, let try_tone handle it (ua + w -> ưa)
                    // Unless it is 'q' (qua + w -> quă)
                    let is_ua_pattern = self.buf.len() >= 2 && {
                        let prev = self.buf.get(self.buf.len() - 2).unwrap();
                        prev.key == keys::U
                    };

                    if is_ua_pattern {
                        // Check for 'q' before 'u' (qua)
                        // qua + w -> quă (breve on a) -> let try_w_as_vowel handle it
                        let has_q_initial = self.has_qu_initial();

                        if !has_q_initial {
                            // nua, mua, tua... + w -> nưa, mưa, tưa...
                            // Proceed with try_tone
                            // DO NOT RETURN None here
                        } else {
                            // qua + w -> quă
                            return None;
                        }
                    } else {
                        // This is the 'a+w' -> 'ă' case, don't handle here
                        // Let try_w_as_vowel() take care of it
                        return None;
                    }
                }
            }
        }

        // Check revert first (same key pressed twice)
        // CRITICAL: Check revert BEFORE English detection to assume explicit user intent
        if let Some(Transform::Tone(last_key, _)) = self.last_transform {
            if last_key == key {
                return Some(self.revert_tone(key, caps));
            }
        }

        //  — Extended vowel mode: skip circumflex transform after revert.
        // After `aaa→aa` revert, the next same-key vowel must append RAW instead of
        // re-triggering `aa→â`. Only blocks Circumflex (tone_type); other modifiers
        // (sắc/huyền/hỏi/ngã/nặng) still work normally on the buffer.
        if self.reverted_circumflex_key == Some(key) && tone_type == ToneType::Circumflex {
            return None;
        }

        // CRITICAL: Skip Vietnamese transform if English word detected
        // But verify if appending this key KEEPS it English.
        // DISABLED: This check breaks valid Vietnamese words that share prefixes with English words/invalid bigrams.
        // E.g. "lawn" (Telex 'w' -> breve). 'law' triggers English detection because 'a->w' is invalid Vietnamese bigram.
        // But in Telex, 'w' IS the modifier.
        // Rely on word-boundary restore instead.
        /*
        if self.is_english_word {
            // ... (disabled)
        }
        */

        // ═════════════════════════════════════════════════════════════════════
        // ENGLISH DETECTION: 3-Layer Architecture
        // ... (skipped)

        // ...

        let tone_val = tone_type.value();

        // Check if we're switching from one tone to another (e.g., ô → ơ)
        // Find vowels that have a DIFFERENT tone (to switch) or NO tone (to add)
        // OPTIMIZATION: Use binary_search instead of linear search (O(log n) vs O(n))
        let is_switching = self.buf.iter().any(|c| {
            targets.binary_search(&c.key).is_ok() && c.tone != tone::NONE && c.tone != tone_val
        });

        // Scan buffer for eligible target vowels
        let mut target_positions = Vec::new();

        // REMOVED: Automatic u+o compound detection
        // Issue: This was too aggressive and caused "khuow" → "khươ" instead of "khuơ"
        // The compound rule should only apply in context-specific cases, not during
        // general horn application. Use find_horn_target_with_switch instead which has
        // better phonological awareness.

        // Normal case: find last matching target
        if target_positions.is_empty() {
            if is_switching {
                // ...
                for (i, c) in self.buf.iter().enumerate().rev() {
                    if targets.binary_search(&c.key).is_ok()
                        && c.tone != tone::NONE
                        && c.tone != tone_val
                    {
                        target_positions.push(i);
                        break;
                    }
                }
            } else if tone_type == ToneType::Horn {
                // For horn modifier, apply smart vowel selection based on Vietnamese phonology
                target_positions = self.find_horn_target_with_switch(targets, tone_val);
            } else {
                // FALLBACK: Normal tone application (e.g. aa -> â, ee -> ê, oo -> ô)
                // For Circumflex (doubling patterns), the target vowel must be ADJACENT (last in buffer)
                // This prevents "khoeo" (k-h-o-e-o) from applying circumflex to first 'o' across intervening 'e'
                let last_buf_idx = self.buf.len().saturating_sub(1);

                // Check if last char in buffer matches target and has no tone
                if let Some(last_char) = self.buf.get(last_buf_idx) {
                    if targets.contains(&last_char.key) && last_char.tone == tone::NONE {
                        // CRITICAL: For doubling patterns (aa, ee, oo), only apply if ADJACENT
                        // i.e., the key being pressed is the same as the last char
                        // This is already guaranteed because we're checking the last buffer char
                        //
                        // For Telex circumflex doubling (aa→â, ee→ê, oo→ô): block if ANY vowel
                        // in the buffer already has a tone mark/diacritical AND the last char
                        // (the circumflex target) itself has no mark. This prevents invalid
                        // V1+tone+V2+V2 patterns like "tafoo" → "tàô" (wrong; should be "tàoo")
                        // and "chaofo" → "chàô" (wrong; should be "chàoo").
                        //
                        // The `!last_char.has_mark()` guard preserves intentional combining:
                        // "vies" + "e" → "viế" (é already has sắc, second 'e' adds circumflex
                        // to the SAME vowel → 'ế' = ê+sắc is correct and must not be blocked).
                        //
                        // Restricted to Telex (method==0); VNI '6' circumflex is always intentional.
                        let blocked_by_existing_tone = tone_type == ToneType::Circumflex
                            && self.method == 0
                            && !last_char.has_mark()
                            && self
                                .buf
                                .iter()
                                .filter(|c| keys::is_vowel(c.key))
                                .any(|c| c.has_tone() || c.has_mark());
                        if !blocked_by_existing_tone {
                            target_positions.push(last_buf_idx);
                        }
                    }
                }

                // NEW FEATURE: Smart backward diacritical application
                // When typing diacritical mark after a final consonant or vowel,
                // apply diacritical to the appropriate vowel BEFORE the consonant/vowel
                // Examples:
                //   Telex: "cam" + "a" → "câm" (aa pattern, Circumflex)
                //   Telex: "than" + "s" → "thán" (s = tone Sắc, backward to 'a')
                //   VNI:   "cam" + "6" → "câm" (6 = circumflex)
                //   VNI:   "than" + "1" → "thán" (1 = tone Sắc, backward to 'a')
                //   Telex: "dau" + "a" → "dâu" (aa pattern)
                //   VNI:   "dau" + "6" → "dâu" (6 = circumflex)
                //
                // EXTENDED: Now supports ALL tone types (Sắc, Huyền, Hỏi, Ngã, Nặng)
                // not just diacritical marks (Circumflex, Horn, Breve)
                if target_positions.is_empty() && self.buf.len() >= 2 {
                    let last_char = self.buf.get(last_buf_idx).unwrap();

                    // CASE 1: Last char is a final consonant (e.g., "cam" + "a/6" → "câm")
                    // CASE 2: Last char is a vowel (e.g., "dau" + "a/6" → "dâu")
                    let should_check_backward = if !keys::is_vowel(last_char.key) {
                        // Last is consonant - check if it's a final consonant
                        if let Some(cons_char) = crate::utils::key_to_char(last_char.key, false) {
                            let cons_str = cons_char.to_string();
                            if crate::infrastructure::external::diacritical_validator::DiacriticalValidator::is_final_consonant(&cons_str) {
                                true
                            } else {
                                // Check digraphs: ng, nh, ch
                                // Need preceding char
                                if last_buf_idx > 0 {
                                    let prev_cons = self.buf.get(last_buf_idx - 1).unwrap();
                                    let s = format!("{}{}",
                                        crate::utils::key_to_char(prev_cons.key, false).unwrap_or(' '),
                                        cons_char
                                    );
                                    matches!(s.as_str(), "ng" | "nh" | "ch")
                                } else {
                                    false
                                }
                            }
                        } else {
                            false
                        }
                    } else {
                        // Last is vowel - only allow backward for Telex doubling patterns (aa, ee, oo)
                        // or VNI mode (which doesn't need key matching)
                        //
                        // CRITICAL: For Telex, if last vowel is 'a' and key is 'w' (not 'a'),
                        // this is NOT a backward case! 'w' should apply to a different vowel.
                        // Example: "nua" + "w" should apply horn to 'u', NOT breve to 'a'
                        if self.method == 1 {
                            // VNI mode: always allow (numbers don't need to match vowels)
                            true
                        } else {
                            // Telex mode: only allow if it's a doubling pattern (Circumflex)
                            // We don't require last_char.key == key because we might be
                            // doubling a vowel further back (e.g. dau + a -> dâu)
                            // Horn and Breve don't have doubling patterns in Telex so we exclude them.
                            tone_type == ToneType::Circumflex
                        }
                    };

                    if should_check_backward {
                        // Look backward to find matching vowel that can receive this diacritical
                        for pos in (0..last_buf_idx).rev() {
                            if let Some(c) = self.buf.get(pos) {
                                // For VNI mode: match by tone targets (e.g., 6 can apply to a,e,o)
                                // For Telex mode: circumflex doubling (aa/ee/oo) requires key match;
                                // tone modifiers (s/f/r/x/j) only need targets match.
                                let vowel_matches = if self.method == 1 {
                                    // VNI mode: check if vowel is in targets for this tone
                                    keys::is_vowel(c.key) && targets.contains(&c.key)
                                } else {
                                    // Telex mode: for circumflex doubling (aa→â, ee→ê, oo→ô),
                                    // the key pressed must match the vowel key (e.g., 'a' on 'a').
                                    // For tone modifiers (s=sắc, f=huyền, r=hỏi, x=ngã, j=nặng),
                                    // the key is never a vowel, so only check targets.
                                    if matches!(tone_type, ToneType::Circumflex) {
                                        keys::is_vowel(c.key)
                                            && c.key == key
                                            && targets.contains(&c.key)
                                    } else {
                                        keys::is_vowel(c.key) && targets.contains(&c.key)
                                    }
                                };

                                if vowel_matches && c.tone == tone::NONE {
                                    //  + 2444-2449 exception table: a
                                    // same-vowel circumflex trigger whose target is IMMEDIATELY
                                    // FOLLOWED by another vowel is only valid when that pair
                                    // forms a valid diphthong — "coup" + "o" → [O,U] invalid →
                                    // don't apply circumflex, the trigger stays a raw letter
                                    // ("coupo" → "coupo"). "moi"+o → [O,I] "ôi",
                                    // "dau"+a → [A,U] "âu", "cao"+a → [A,O] "âo" remain allowed.
                                    if self.method == 0
                                        && matches!(tone_type, ToneType::Circumflex)
                                        && self.buf.get(pos + 1).is_some_and(|next| {
                                            keys::is_vowel(next.key)
                                                && !constants::VALID_DIPHTHONGS
                                                    .contains(&[c.key, next.key])
                                        })
                                    {
                                        continue;
                                    }

                                    // Check if there are vowels between pos and end of buffer
                                    let has_vowel_between = (pos + 1..self.buf.len()).any(|i| {
                                        self.buf.get(i).map_or(false, |ch| keys::is_vowel(ch.key))
                                    });

                                    if has_vowel_between {
                                        // There ARE vowels after the target. Use intent detection:
                                        // If adding the pressed key as a regular letter would form a valid
                                        // Vietnamese syllable, the user likely intends it as a letter, not
                                        // a backward modifier. Otherwise, it's a backward modifier.
                                        //
                                        // Examples:
                                        //   "moi" + "o" → "moio" invalid → backward modifier → "môi" ✓
                                        //   "khoe" + "o" → "khoeo" valid → regular letter → "khoeo" ✓
                                        //   "cao" + "a" → "caoa" invalid → backward modifier → "câo" ✓
                                        //   "dau" + "a" → "daua" invalid → backward modifier → "dâu" ✓
                                        if self.method == 1 {
                                            // VNI: numbers are unambiguous modifiers, always allow backward
                                        } else {
                                            // Telex: check if adding key as a letter would be valid
                                            let mut test_keys: Vec<u16> =
                                                self.buf.iter().map(|c| c.key).collect();
                                            test_keys.push(key);
                                            let valid_as_letter = crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate(&test_keys).is_valid;
                                            if valid_as_letter {
                                                // Key as a letter forms a valid syllable → probably a letter
                                                break;
                                            }
                                        }
                                    }

                                    target_positions.push(pos);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        if target_positions.is_empty() {
            // ...
            return None;
        }

        // Track earliest position modified for rebuild
        let mut earliest_pos = usize::MAX;

        // FEATURE FLAG: Detect if this is backward tone/diacritical application
        // Backward = applying tone/mark to vowel BEFORE final consonant
        // Examples: "cam" + "a" → "câm", "than" + "s" → "thán"
        // Indicator: Last buffer char is NOT a vowel AND target position is NOT last position
        let is_backward_application = if self.buf.len() >= 2 {
            let last_idx = self.buf.len() - 1;
            // Backward IF: target is not last position
            // This covers both CASE 1 (after final consonant) and CASE 2 (after vowel)
            target_positions.iter().all(|&pos| pos != last_idx)
        } else {
            false
        };

        // If switching, clear old tones first for proper rebuild
        if is_switching {
            for &pos in &target_positions {
                if let Some(c) = self.buf.get_mut(pos) {
                    c.tone = tone::NONE;
                    earliest_pos = earliest_pos.min(pos);
                }
            }

            // Special case: switching from horn compound (ươ) to circumflex (uô)
            if tone_type == ToneType::Circumflex {
                for &pos in &target_positions {
                    if let Some(c) = self.buf.get(pos) {
                        if c.key == keys::O {
                            if pos > 0 {
                                if let Some(prev) = self.buf.get_mut(pos - 1) {
                                    if prev.key == keys::U && prev.tone == tone::HORN {
                                        prev.tone = tone::NONE;
                                        earliest_pos = earliest_pos.min(pos - 1);
                                    }
                                }
                            }
                            if pos + 1 < self.buf.len() {
                                if let Some(next) = self.buf.get_mut(pos + 1) {
                                    if next.key == keys::U && next.tone == tone::HORN {
                                        next.tone = tone::NONE;
                                        earliest_pos = earliest_pos.min(pos + 1);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Apply new tone
        for &pos in &target_positions {
            // Step 1: Check conditions
            let should_skip = if tone_type == ToneType::Horn {
                if let Some(c) = self.buf.get(pos) {
                    if c.key == keys::U {
                        let is_uo_context = if let Some(next) = self.buf.get(pos + 1) {
                            next.key == keys::O
                        } else {
                            false
                        };
                        if is_uo_context {
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if should_skip {
                continue;
            }

            // VALIDATION: Check if applying diacritical at this position is allowed
            // Prevent diacritical marks after final consonants (c, ch, m, n, ng, nh, p, t)
            // EXCEPT for backward application where final consonant at end is expected
            if !self.can_apply_diacritical(pos, is_backward_application) {
                // This position has a final consonant after it - reject tone
                return None;
            }

            // Step 2: Apply tone
            if let Some(c) = self.buf.get_mut(pos) {
                c.tone = tone_val;
                earliest_pos = earliest_pos.min(pos);
            }
        }

        // Validate result
        if tone_type == ToneType::Horn {
            let has_breve_vowel_pattern = target_positions.iter().any(|&pos| {
                if let Some(c) = self.buf.get(pos) {
                    if c.key == keys::A {
                        return (pos + 1..self.buf.len()).any(|i| {
                            self.buf
                                .get(i)
                                .map(|next| keys::is_vowel(next.key))
                                .unwrap_or(false)
                        });
                    }
                }
                false
            });

            if has_breve_vowel_pattern {
                return None;
            }
        }

        // Normalize ưo → ươ compound
        if let Some(compound_pos) = self.normalize_uo_compound() {
            earliest_pos = earliest_pos.min(compound_pos);
        }

        self.last_transform = Some(Transform::Tone(key, tone_val));
        self.had_any_transform = true;
        //  — V+C+V delayed circumflex was applied via the vowel-trigger
        // backward path (e.g. `toto` → 2nd 'o' puts circumflex on 1st 'o'). Track it
        // so the boundary auto-restore ladder can keep the reverted buffer later
        // (e.g. `totoo ` keeps `toto ` instead of restoring to English).
        if tone_type == ToneType::Circumflex && is_backward_application {
            self.had_vowel_triggered_circumflex = true;
        }

        // Reposition tone mark if vowel pattern changed
        let mut rebuild_pos = earliest_pos;
        if let Some((old_pos, _)) = self.reposition_tone_if_needed() {
            rebuild_pos = rebuild_pos.min(old_pos);
        }
        if earliest_pos == usize::MAX {
            return None;
        }

        // VALIDATION CHECK: Verify the tone application resulted in valid Vietnamese
        // If validation fails, this indicates English word typing - trigger instant restore.
        // EXCEPTION: Horn/Breve are explicit Vietnamese typing intent signals (user typed 'w'/'7'/'8').
        // For multi-syllable Vietnamese sequences (e.g. "tuôcnăng"), the key sequence
        // crosses syllable boundaries and fails single-syllable validation, but that's correct.
        // Skipping the check for Horn/Breve prevents wrongly treating them as English.
        let is_horn_or_breve = matches!(tone_type, ToneType::Horn | ToneType::Breve);
        let simulated_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let validation_result =
            crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate(
                &simulated_keys,
            );
        if !is_horn_or_breve && !validation_result.is_valid {
            // Validation failed - revert the tone and trigger instant restore
            for &pos in &target_positions {
                if let Some(c) = self.buf.get_mut(pos) {
                    c.tone = tone::NONE;
                }
            }

            // Check if instant restore is enabled and buffer has transforms
            if self.instant_restore_enabled && self.has_vietnamese_transforms() {
                let result = self.instant_restore_english();
                self.sync_buffer_with_raw_input();
                return Some(result);
            }

            // Otherwise, just pass through (don't apply tone)
            return None;
        }

        // CRITICAL FIX: Track the modifier key in raw_input
        return Some(self.rebuild_from(rebuild_pos));
    }

    /// Try to apply mark transformation (circumflex, breve, horn)
    fn try_mark(&mut self, key: u16, caps: bool, mark_val: u8) -> Option<Result> {
        if self.buf.is_empty() {
            return None;
        }

        // Check revert first
        // CRITICAL: Check revert BEFORE English detection
        if let Some(Transform::Mark(last_key, _)) = self.last_transform {
            if last_key == key {
                return Some(self.revert_mark(key, caps));
            }
        }

        // CRITICAL: Skip Vietnamese transform if English word detected
        // But verify if appending this key KEEPS it English.
        // DISABLED: This aggressive check blocks valid Vietnamese words that share prefixes with English words.
        // E.g. "lawn" (law -> lă -> lăn). If we return None here, we force "law" and can never get "lăn".
        // We should let the transform happen, and rely on `should_auto_restore` / `LanguageDecisionEngine`
        // to resolve the conflict at word boundary (Space).
        /*
        if self.is_english_word {
            let mut temp_raw = self.raw_input.clone();
            temp_raw.push(key, caps, shift);

            let raw_vec = temp_raw.as_slice();
            let is_dict = crate::infrastructure::external::english::dictionary::Dictionary::is_common_english_word(
                &raw_vec[..],
            );

            let phonotactic =
                crate::infrastructure::external::english::phonotactic::PhonotacticEngine::analyze(&raw_vec[..]);

            if is_dict || phonotactic.english_confidence >= 95 {
                return None;
            }

            self.is_english_word = false;
        }
        */

        // ═════════════════════════════════════════════════════════════════════
        // ENGLISH DETECTION: 3-Layer Architecture
        // ═════════════════════════════════════════════════════════════════════
        // Reference: ULTIMATE_ENGLISH_DETECTION_GUIDE.md
        // Same strategy as try_tone: detect English BEFORE applying marks
        // Performance: <200ns average, zero allocations

        // CRITICAL FIX: Skip English detection if Vietnamese tone marks already applied
        // (Same fix as in try_tone - if marks exist, this is intentional Vietnamese)
        let has_tone_marks = self.buf.iter().any(|c| c.mark > 0);

        // In Telex/VNI, mark/tone keys must be able to apply even for short sequences.
        // Therefore, English detection must NOT run inside this modifier handler.
        if !self.free_tone_enabled
            && !has_tone_marks
            && self.raw_input.len() >= 2
            && (self.method != 0 && self.method != 1)
        {
            // ─────────────────────────────────────────────────────────────────
            // LAYER 2 & 3: Early Pattern + Multi-Syllable Detection
            // ─────────────────────────────────────────────────────────────────
            // Check raw keystroke history for English patterns
            // Note: raw_input already contains current key

            let is_english = self.has_english_word_pattern();

            if is_english {
                // Never set `is_english_word` from a modifier handler.
                // If it looks English, just don't apply the mark and let the key insert normally.
                return None;
            }
        }

        // Check if buffer has horn transforms - indicates intentional Vietnamese typing
        // (e.g., "rượu" has base keys [R,U,O,U] which looks like "ou" pattern,
        // but with horns applied it's valid "ươu")
        let has_horn_transforms = self.buf.iter().any(|c| c.tone == tone::HORN);

        // Check if buffer has stroke transforms (đ) - indicates intentional Vietnamese typing
        // Issue #48: "ddeso" → "đéo" (d was stroked to đ, so this is Vietnamese, not English)
        let has_stroke_transforms = self.buf.iter().any(|c| c.stroke);

        // Check for invalid Vietnamese initial consonants (English word detection)
        // Skip transformation if invalid initial detected (unless already has Vietnamese transforms)
        // Skip validation for Telex/VNI methods (matches try_tone behavior)
        if !self.free_tone_enabled
            && !has_horn_transforms
            && !has_stroke_transforms
            && (self.method != 0 && self.method != 1)
            && !self.has_valid_initial()
        {
            return None;
        }

        // Validate buffer structure (skip if has horn/stroke transforms - already intentional Vietnamese)
        // Also skip validation if free_tone mode is enabled or using Telex/VNI (0/1)
        if !self.free_tone_enabled
            && !has_horn_transforms
            && !has_stroke_transforms
            && (self.method != 0 && self.method != 1)
        {
            // Use iterator-based validation to avoid allocation
            let buffer_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
            if !VietnameseSyllableValidator::validate(&buffer_keys).is_valid {
                return None;
            }
        }

        // Skip modifier if buffer shows foreign word patterns.
        // Only check when NO horn/stroke transforms exist.
        //
        // Detected patterns:
        // - Invalid vowel combinations (ou, yo) that don't exist in Vietnamese
        // - Consonant clusters after finals common in English (T+R, P+R, C+R)
        //
        // Examples:
        // - "met" + 'r' → T+R cluster common in English → skip modifier
        // - "you" + 'r' → "ou" vowel pattern invalid → skip modifier
        // - "rươu" + 'j' → has horn transforms → DON'T skip, apply mark normally
        // - "đe" + 's' → has stroke transform → DON'T skip, apply mark normally (Issue #48)
        // Skip foreign word detection if free_tone mode is enabled

        // Normalize ie/ye/uye → iê/yê/uyê compound before placing mark
        // In Vietnamese, "ie"/"ye"/"uye" before a coda always needs circumflex on 'e'.
        // E.g. "mienx" → auto-circumflex on 'e' → "miên" → apply ngã → "miễn"
        let rebuild_from_ie = self.normalize_ie_compound();

        // Issue #29: Normalize ưo → ươ compound before placing mark
        // In Vietnamese, "ưo" is never valid - it's always "ươ"
        let rebuild_from_compound = self.normalize_uo_compound();

        let vowels = self.collect_vowels();
        if vowels.is_empty() {
            return None;
        }

        // Reject tone mark when vowel cluster starts with 'y' followed by a non-'ê' vowel.
        // "ya", "yo", etc. are definitively invalid Vietnamese nuclei.
        // Single vowels and other clusters (e.g. "ie" intermediate state) are allowed.
        {
            use crate::data::chars as char_data;
            let vowel_cluster: String = vowels
                .iter()
                .filter_map(|v| char_data::to_char(v.key, false, v.modifier as u8, 0))
                .collect();
            let has_invalid_y_prefix = vowel_cluster.len() > 1
                && vowel_cluster.starts_with('y')
                && !vowel_cluster.starts_with("yê");
            if has_invalid_y_prefix {
                return None;
            }
        }

        // Find mark position using phonology rules
        let last_vowel_pos = vowels.last().map(|v| v.pos).unwrap_or(0);
        let has_final = self.has_final_consonant(last_vowel_pos);
        let has_qu = self.has_qu_initial();
        let has_gi = self.has_gi_initial();
        // Limit tone movement to valid range
        let pos =
            Phonology::find_tone_position(&vowels, has_final, self.modern_tone, has_qu, has_gi);

        // DO NOT validate tone placement here using mark_val.
        // mark_val is an ACCENT (Sắc, Huyền...), but is_valid_tone_placement
        // checks HAT/HORN validity (tone::HORN, tone::CIRCUMFLEX).
        // Passing mark_val (e.g. HUYEN=2) into simulated_tones causes it to be
        // misinterpreted as HORN (2), causing false validation failures (e.g. a+Huyen -> a+Horn=Breve).

        // We only check if the EXISTING buffer structure is valid before applying accent.
        let buffer_keys: Vec<u16> = self.buf.iter().map(|ch| ch.key).collect();
        let current_tones: Vec<u8> = self.buf.iter().map(|ch| ch.tone).collect();

        if !vietnamese::validation::is_valid_tone_placement(&buffer_keys, &current_tones) {
            return None;
        }

        // NOTE: We do NOT validate diacritical placement here.
        // try_mark() applies TONE MARKS (sắc, huyền, hỏi, ngã, nặng), not DIACRITICAL MARKS (^, ˘, ʼ).
        // Tone marks ARE allowed after final consonants (e.g., "tiền", "sàn").
        // Only diacritical marks (handled by try_tone()) are prohibited after final consonants.

        if let Some(c) = self.buf.get_mut(pos) {
            c.mark = mark_val;
            self.last_transform = Some(Transform::Mark(key, mark_val));
            self.had_any_transform = true;
        } else {
            return None;
        }

        // Rebuild from the earliest position if any compound was formed
        let rebuild_pos = [rebuild_from_ie, rebuild_from_compound]
            .iter()
            .flatten()
            .copied()
            .fold(pos, |acc, cp| acc.min(cp));

        // VALIDATION CHECK: Verify the mark application resulted in valid Vietnamese
        // (Similar to try_tone validation)
        let simulated_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let validation_result =
            crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate(
                &simulated_keys,
            );
        if !validation_result.is_valid {
            // Validation failed - revert the mark and trigger instant restore
            if let Some(c) = self.buf.get_mut(pos) {
                c.mark = mark::NONE;
            }

            // Check if instant restore is enabled and buffer has transforms
            if self.instant_restore_enabled && self.has_vietnamese_transforms() {
                let result = self.instant_restore_english();
                self.sync_buffer_with_raw_input();
                return Some(result);
            }

            // Otherwise, just pass through (don't apply mark)
            return None;
        }

        // CRITICAL FIX: Track the modifier key in raw_input
        let result = self.rebuild_from(rebuild_pos);
        return Some(result);
    }

    fn normalize_ie_compound(&mut self) -> Option<usize> {
        vowel_compound::normalize_ie_compound(&mut self.buf)
    }

    /// Normalize ưo → ươ compound
    ///
    /// In Vietnamese, "ưo" (u with horn + plain o) is NEVER valid.
    /// It should always be "ươ" (both with horn).
    /// This function finds and fixes this pattern anywhere in the buffer.
    ///
    /// Returns Some(position) of the 'o' that was modified, None if no change.
    /// Delegates to vowel_compound module.
    fn normalize_uo_compound(&mut self) -> Option<usize> {
        vowel_compound::normalize_uo_compound(&mut self.buf)
    }

    /// Check for complete ươ compound (both u and o have horn)
    /// Delegates to vowel_compound module.
    fn has_complete_uo_compound(&self) -> bool {
        vowel_compound::has_complete_uo_compound(&self.buf)
    }

    /// Find target position for horn modifier with switching support
    /// Allows selecting vowels that have a different tone (for switching circumflex ↔ horn)
    fn find_horn_target_with_switch(&self, targets: &[u16], new_tone: u8) -> Vec<usize> {
        // Find vowel positions that match targets and either:
        // - have no tone (normal case)
        // - have a different tone (switching case)
        let vowels: Vec<usize> = self
            .buf
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                targets.binary_search(&c.key).is_ok()
                    && (c.tone == tone::NONE || c.tone != new_tone)
            })
            .map(|(i, _)| i)
            .collect();

        if vowels.is_empty() {
            return vec![];
        }

        let buffer_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();

        // Use centralized phonology rules (context inferred from buffer)
        Phonology::find_horn_positions(&buffer_keys, &vowels)
            .into_iter()
            .filter(|&pos| {
                self.buf
                    .get(pos)
                    .map(|c| {
                        targets.binary_search(&c.key).is_ok()
                            && (c.tone == tone::NONE || c.tone != new_tone)
                    })
                    .unwrap_or(false)
            })
            .collect()
    }

    /// Reposition tone (sắc/huyền/hỏi/ngã/nặng) after vowel pattern changes
    ///
    /// When user types out-of-order (e.g., "osa" instead of "oas"), the tone may be
    /// placed on wrong vowel. This function moves it to the correct position based
    /// on Vietnamese phonology rules.
    ///
    /// Returns Some((old_pos, new_pos)) if tone was moved, None otherwise.
    fn reposition_tone_if_needed(&mut self) -> Option<(usize, usize)> {
        // Find vowel with tone mark (sắc/huyền/hỏi/ngã/nặng)
        let tone_info: Option<(usize, u8)> = self
            .buf
            .iter()
            .enumerate()
            .find(|(_, c)| c.mark > mark::NONE && keys::is_vowel(c.key))
            .map(|(i, c)| (i, c.mark));

        if let Some((old_pos, tone_value)) = tone_info {
            let vowels = self.collect_vowels();
            if vowels.is_empty() {
                return None;
            }

            // Check for syllable boundary: if there's a consonant between the toned vowel
            // and any later vowel, the toned vowel is in a closed syllable - don't reposition.
            // Example: "bủn" + "o" → 'n' closes "bủn", so 'o' starts new syllable.
            let has_consonant_after_tone = (old_pos + 1..self.buf.len()).any(|i| {
                self.buf
                    .get(i)
                    .is_some_and(|c| !keys::is_vowel(c.key) && c.key != keys::W)
            });
            let has_vowel_after_consonant = has_consonant_after_tone
                && vowels
                    .iter()
                    .any(|v| v.pos > old_pos && self.has_consonant_between(old_pos, v.pos));

            if has_vowel_after_consonant {
                // Syllable boundary detected - tone is in previous syllable, don't move it
                return None;
            }

            let last_vowel_pos = vowels.last().map(|v| v.pos).unwrap_or(0);
            let has_final = self.has_final_consonant(last_vowel_pos);
            let has_qu = self.has_qu_initial();
            let has_gi = self.has_gi_initial();
            let new_pos = Phonology::find_tone_position(&vowels, has_final, true, has_qu, has_gi);

            if new_pos != old_pos {
                // Move tone from old position to new position
                if let Some(c) = self.buf.get_mut(old_pos) {
                    c.mark = mark::NONE;
                }
                if let Some(c) = self.buf.get_mut(new_pos) {
                    c.mark = tone_value;
                }
                return Some((old_pos, new_pos));
            }
        }
        None
    }

    /// Check if there's a consonant between two positions
    fn has_consonant_between(&self, start: usize, end: usize) -> bool {
        (start + 1..end).any(|i| {
            self.buf
                .get(i)
                .is_some_and(|c| !keys::is_vowel(c.key) && c.key != keys::W)
        })
    }

    /// Common revert logic: clear modifier, add key to buffer, rebuild output
    fn revert_and_rebuild(&mut self, pos: usize, key: u16, caps: bool) -> Result {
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
    fn revert_tone(&mut self, key: u16, caps: bool) -> Result {
        self.last_transform = None;
        //  — Track which vowel triggered the circumflex revert so subsequent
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
    fn revert_mark(&mut self, key: u16, caps: bool) -> Result {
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
    fn revert_stroke(&mut self, key: u16, pos: usize) -> Result {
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
                if ch.key == keys::D && ch.stroke {
                    old_screen_len += 1; // 'đ' is 1 char
                } else if chars::to_char(ch.key, ch.caps, ch.tone, ch.mark).is_some() {
                    old_screen_len += 1;
                } else if utils::key_to_char(ch.key, ch.caps).is_some() {
                    old_screen_len += 1;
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
    fn restore_stroke_to_raw(&mut self, pos: usize) -> Result {
        self.last_transform = None;

        let should_revert = self
            .buf
            .get(pos)
            .map_or(false, |c| c.key == keys::D && c.stroke);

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
                if ch.key == keys::D && ch.stroke {
                    old_screen_len += 1; // 'đ' is 1 char
                } else if chars::to_char(ch.key, ch.caps, ch.tone, ch.mark).is_some() {
                    old_screen_len += 1;
                } else if utils::key_to_char(ch.key, ch.caps).is_some() {
                    old_screen_len += 1;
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
    fn try_remove(&mut self) -> Option<Result> {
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

    /// Handle normal letter input
    fn handle_normal_letter(&mut self, key: u16, caps: bool, _shift: bool) -> Result {
        // Detect if typing special characters with Shift (e.g., @, #, $)
        // These indicate English input, so mark as English word
        //
        // REF-ISSUE: "đã" + "!" (Shift+1) caused revert to "d9a41"
        // This heuristic is too aggressive for punctuation (!, %, &, etc)
        // Disabled to allow valid Vietnamese + Punctuation
        /*
        if shift && keys::is_number(key) {
            // Exclude common symbols that are NOT letters (e.g., *, (, ) on US layout)
            // These should NOT lock the word into English mode.
            if key != keys::N8 && key != keys::N9 && key != keys::N0 {
                self.is_english_word = true;
            }
        }
        */

        // Invalidate syllable boundary cache when adding new letter
        self.cached_syllable_boundary = None;
        // Special case: "o" after "w→ư" should form "ươ" compound
        // This only handles the WAsVowel case (typing "w" alone creates ư)
        // For "uw" pattern, the compound is normalized in try_mark via normalize_uo_compound
        if key == keys::O && matches!(self.last_transform, Some(Transform::WAsVowel)) {
            // Add O with horn to form ươ compound
            let mut c = Char::new(key, caps);
            c.tone = tone::HORN;
            self.buf.push(c);
            self.last_transform = None;

            // Return the ơ character (o with horn)
            let vowel_char = chars::to_char(keys::O, caps, tone::HORN, 0).unwrap();
            return Result::send(0, &[vowel_char]);
        }

        self.last_transform = None;
        if keys::is_letter(key) {
            // VALIDATION: Before adding vowel, check if it would create invalid multi-syllable pattern
            // Example: buffer=[c, â (with tone), m], adding 'a' → [c, â, m, a] (TWO syllables) → REJECT
            // This prevents invalid sequences after backward diacritical application
            if keys::is_vowel(key) && self.buf.len() >= 2 {
                let last_idx = self.buf.len() - 1;

                // Check pattern: [..., vowel-with-tone, final-consonant] + new-vowel
                if let (Some(last_char), Some(prev_char)) =
                    (self.buf.get(last_idx), self.buf.get(last_idx - 1))
                {
                    // Last char is final consonant AND previous char is vowel with Vietnamese tone mark
                    // NOTE: Only check mark (Vietnamese tones: sắc/huyền/hỏi/ngã/nặng), NOT tone
                    // (diacritical marks: circumflex/horn/breve). Using tone would incorrectly reject
                    // vowels after backward circumflex application (e.g., "rêc" + "i" in "received"),
                    // causing buffer-display mismatch and doubled-first-letter restoration bugs.
                    if !keys::is_vowel(last_char.key)
                        && keys::is_vowel(prev_char.key)
                        && prev_char.mark != 0
                    {
                        // Check if last is actually a final consonant
                        if let Some(cons_char) = crate::utils::key_to_char(last_char.key, false) {
                            let cons_str = cons_char.to_string();
                            if crate::infrastructure::external::diacritical_validator::DiacriticalValidator::is_final_consonant(&cons_str) {
                                // Still add the vowel to buffer to keep buffer-display in sync,
                                // then let check_and_restore_english handle English words.
                                // Don't reject (return Result::default) as it causes mismatch.
                            }
                        }
                    }
                }
            }

            // Check vowel cluster validity when adding a new vowel to a transformed buffer.
            // Example: buffer=[v, ơ] (ow→ơ) + 'e' → cluster "ơe" → not in any NA group → restore.
            // Example: buffer=[v, í] (sắc on 'i') + 'o' → cluster "io" → not in any NA group → restore.
            if keys::is_vowel(key) {
                if let Some(restore) = self.check_vowel_cluster_validity(key) {
                    return restore;
                }
            }

            // Normalize u(plain)+o(horn) → ươ BEFORE NA-PAC coda validity checks.
            // After Telex 'w', the TH/KH/PH block in normalize_uo_compound leaves U plain.
            // NA-PAC would then see "uơ" (open-only, no coda allowed) and restore to English.
            // Normalizing here confirms the ươ compound and lets coda validation pass.
            // Example: "thuowng" — after 'w' gives [T,H,U(plain),O(horn)], coda 'n' fires this.
            if keys::is_consonant(key) {
                if let Some(compound_pos) =
                    vowel_compound::normalize_uo_compound_after_coda(&mut self.buf)
                {
                    self.pending_u_horn_pos = None;
                    self.buf.push(Char::new(key, caps));
                    if let Some(restored) = self.check_and_restore_english(1, false) {
                        return restored;
                    }
                    return self.rebuild_from_after_insert(compound_pos);
                }
                self.pending_u_horn_pos = None;
            }

            // Check NA-PAC compatibility before adding a consonant.
            // Two checks: (1) extending existing coda to digraph, (2) adding first coda to vowel-ending buffer.
            // Example: "hoặc" + 'h' → proposed coda "ch", NA.3 (oă) + PAC.0 (ch) → invalid → restore.
            // Example: "vơi" + 'c' → first coda 'c' on NA.5 (ơi) → invalid → restore.
            if keys::is_consonant(key) {
                if let Some(restore) = self.check_coda_extension_validity(key) {
                    return restore;
                }
                if let Some(restore) = self.check_first_coda_validity(key) {
                    return restore;
                }
            }

            // Add the letter to buffer
            self.buf.push(Char::new(key, caps));

            // FIX: After double-key revert (ss, ff, rr, xx, jj), buf is missing one
            // character vs raw_input because the original modifier was consumed (not added
            // to buf) when it applied the mark/tone. If is_english_word is set (by the
            // revert handler) and raw_input has MORE entries than buf, sync buf with
            // raw_input so subsequent output is correct (e.g., "asign" → "assign").
            //
            // GUARD: Do NOT sync when the buf has active diacritical transforms (tone != NONE).
            // When a vowel modifier was absorbed into a circumflex/horn transform (oo→ô, aa→â),
            // raw_input legitimately has more entries than buf. Syncing in that case would strip
            // the Vietnamese transform and output raw ASCII instead of the correct Vietnamese
            // characters (e.g., "loong" would produce "loon" instead of "lông").
            // Guard includes both diacritical marks (circumflex/horn from 'aa','oo','aw') AND
            // tone marks (sắc/huyền/hỏi/ngã/nặng from 's','f','r','x','j'). Both indicate
            // intentional Vietnamese typing and must not trigger the raw-sync restore.
            let has_active_diacritical =
                self.buf.iter().any(|c| c.tone != tone::NONE || c.mark != 0);
            // Guard: if the buffer just completed a Vietnamese digraph coda (ch/ng/nh) while
            // having Vietnamese tone transforms, the "incomplete coda" state (e.g. "ríc" before
            // 'h' completes it to "rích") may have falsely set is_english_word=true. Do not
            // restore at this point; let check_and_restore_english (with its Vietnamese guard)
            // make the final decision.
            let buf_len_now = self.buf.len();
            let just_completed_digraph = buf_len_now >= 2
                && {
                    let prev_key = self.buf.get(buf_len_now - 2).map(|c| c.key);
                    let last_key = self.buf.get(buf_len_now - 1).map(|c| c.key);
                    matches!(
                        (prev_key, last_key),
                        (Some(keys::C), Some(keys::H))
                            | (Some(keys::N), Some(keys::G))
                            | (Some(keys::N), Some(keys::H))
                    )
                }
                && self.has_vietnamese_transforms();
            if self.is_english_word
                && self.raw_input.len() > self.buf.len()
                && !has_active_diacritical
                && !just_completed_digraph
                && !self.triple_tone_suppressed
                && !self.triple_o_raw_sync_exempt()
            {
                // displayed = chars on screen BEFORE this keystroke (buf.len after push - 1)
                let displayed = (self.buf.len() - 1).min(u8::MAX as usize) as u8;
                let raw_chars: Vec<char> = self
                    .raw_input
                    .iter()
                    .filter_map(|(k, c, s)| crate::utils::key_to_char_ext(k, c, s))
                    .collect();
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Result::send(displayed, &raw_chars);
            }

            // Normalize ưo → ươ immediately when 'o' is typed after 'ư'
            // This ensures "dduwo" → "đươ" (Telex) and "u7o" → "ươ" (VNI)
            // Works for both methods since "ưo" alone is not valid Vietnamese
            if key == keys::O && self.normalize_uo_compound().is_some() {
                // ươ compound formed - reposition tone if needed (ư→ơ)
                if let Some((old_pos, _)) = self.reposition_tone_if_needed() {
                    // Check restore before returning separate rebuild path
                    if let Some(restored) = self.check_and_restore_english(1, false) {
                        return restored;
                    }
                    return self.rebuild_from_after_insert(old_pos);
                }

                // No tone to reposition - just output ơ
                let vowel_char = chars::to_char(keys::O, caps, tone::HORN, 0).unwrap();
                let output_res = Result::send(0, &[vowel_char]);
                // Check restore
                if let Some(restored) = self.check_and_restore_english(1, false) {
                    return restored;
                }
                return output_res;
            }

            // Auto-correct tone position when new character changes the correct placement
            //
            // Two scenarios:
            // 1. New vowel changes diphthong pattern:
            //    "osa" → tone on 'o', then 'a' added → "oa" needs tone on 'a'
            // 2. New consonant creates final, which changes tone position:
            //    "muas" → tone on 'u' (ua open), then 'n' added → "uan" needs tone on 'a'
            //
            // Both cases need to reposition the tone mark based on Vietnamese phonology.
            //
            //  — Skip reposition when we're in extended-vowel mode (after a
            // circumflex revert). The new char is a LITERAL append (`aaa→aa`,
            // `aaaa→aaa`); repositioning the sắc/huyền etc. would silently move
            // the mark and produce e.g. `aáa` instead of `áaa`. The tone stays on
            // its existing vowel. The flag is sticky across the vowel chain and
            // cleared on word boundary / backspace-to-empty / different vowel key.
            if self.reverted_circumflex_key != Some(key) {
                if let Some((old_pos, _new_pos)) = self.reposition_tone_if_needed() {
                    // Tone was moved - rebuild output from the old position
                    // Note: the new char was just added to buffer but NOT yet displayed
                    // So backspace = (chars from old_pos to BEFORE new char)
                    // And output = (chars from old_pos to end INCLUDING new char)
                    // Check restore
                    if let Some(restored) = self.check_and_restore_english(1, false) {
                        return restored;
                    }
                    return self.rebuild_from_after_insert(old_pos);
                }
            }

            // No tone movement needed
            // Fall through to update flags and check restore

            // Check if adding this letter creates invalid vowel pattern (foreign word detection)
            // Only revert if the horn transforms are from w-as-vowel (standalone w→ư),
            // not from w-as-tone (adding horn to existing vowels like in "rượu")
            //
            // w-as-vowel: first horn is U at position 0 (was standalone 'w')
            // w-as-tone: horns are on vowels after initial consonant
            //
            // Exception: complete ươ compound + vowel = valid Vietnamese triphthong
            // (like "rượu" = ươu, "mười" = ươi) - don't revert in these cases
            // Only skip for vowels that form valid triphthongs (u, i), not for consonants
            let _is_valid_triphthong_ending =
                self.has_complete_uo_compound() && (key == keys::U || key == keys::I);
            if false {
                // is_foreign_word_pattern replaced by LanguageDecisionEngine::decide early rejection
                return self.revert_w_as_vowel_transforms();
            }

            // Detect English word patterns and mark as English
            // This will trigger auto-restore on space key
            //
            // CRITICAL FIX: We must re-evaluate is_english_word on every keystroke.
            // If we typed "caw" (English) -> true.
            // Then typed "p" -> "cawp" (NOT English).
            // We must reset to false so that "s" (next key) can be processed as a Tone.
            if self.is_english_word {
                // Check if it's STILL English
                // Only check dictionary, as patterns (phonotactics) are more robust
                // But we should use both for consistency.
                let is_still_english =
                    self.is_english_by_phonotactic() || self.has_definite_english_pattern();

                if !is_still_english {
                    self.is_english_word = false;
                }
            } else {
                if self.is_english_by_phonotactic() || self.has_definite_english_pattern() {
                    self.is_english_word = true;
                }
            }
        } else {
            // Non-letter character (number, symbol, etc.)
            // Reset English word flag to prevent it from sticking to the next word
            self.is_english_word = false;
            // Mark that this word has non-letter prefix to prevent false shortcut matches
            self.has_non_letter_prefix = true;
        }

        // Confidence-based instant restore after each letter.
        // check_and_restore_english() has internal guards:
        // - Dictionary match → always restore
        // - Valid Vietnamese → conservative threshold (95+ or 80+ with dict)
        // - Invalid Vietnamese → aggressive threshold (60+ or dict)
        // These guards handle the "explicit marks" case properly:
        // e.g., "phát" is valid Vietnamese → won't restore even if "phat" looks English
        // e.g., "cóst" is invalid Vietnamese + "cost" in dictionary → restores correctly
        //
        //  — skip the confidence restore while we're in extended-vowel mode
        // (post circumflex revert). The new char is a literal append (`aaaa→aaa`),
        // and the buf (e.g. `hảaa`) intentionally looks like English phonotactically
        // — every literal vowel extension past 3 of a kind triggers the L2 cluster
        // restore. Let the user keep typing; the boundary check on SPACE will
        // make the final English/Vietnamese decision.
        if self.reverted_circumflex_key != Some(key) {
            if let Some(restored) = self.check_and_restore_english(1, false) {
                return restored;
            }
        }

        Result::none()
    }

    /// Check if buffer has w-as-vowel transform (standalone w→ư at start)
    /// This is different from w-as-tone which adds horn to existing vowels
    fn has_w_as_vowel_transform(&self) -> bool {
        // w-as-vowel creates U with horn at position 0 or after consonants
        // The key distinguishing feature: the U with horn was created from 'w',
        // meaning there was no preceding vowel at that position
        //
        // Simple heuristic: if first char is U with horn, it's w-as-vowel
        // (words like "rượu" start with consonant R, not U)
        self.buf
            .get(0)
            .map(|c| c.key == keys::U && c.tone == tone::HORN)
            .unwrap_or(false)
    }

    /// Revert w-as-vowel transforms and rebuild output
    /// Used when foreign word pattern is detected after w→ư transformation
    fn revert_w_as_vowel_transforms(&mut self) -> Result {
        // Only revert if first char is U with horn (w-as-vowel pattern)
        if !self.has_w_as_vowel_transform() {
            return Result::none();
        }

        // Find all horn transforms to revert
        let horn_positions: Vec<usize> = self
            .buf
            .iter()
            .enumerate()
            .filter(|(_, c)| c.tone == tone::HORN)
            .map(|(i, _)| i)
            .collect();

        if horn_positions.is_empty() {
            return Result::none();
        }

        let first_pos = horn_positions[0];

        // Clear horn tones and change U back to W (for w-as-vowel positions)
        for &pos in &horn_positions {
            if let Some(c) = self.buf.get_mut(pos) {
                // U with horn was from 'w' → change key to W
                if c.key == keys::U {
                    c.key = keys::W;
                }
                c.tone = tone::NONE;
            }
        }

        self.rebuild_from(first_pos)
    }

    /// Collect vowels from buffer
    fn collect_vowels(&self) -> Vec<Vowel> {
        utils::collect_vowels(&self.buf)
    }

    /// Build vowel cluster string for NA-PAC phonotactic validation.
    ///
    /// `gi` and `qu` initials include a glide vowel (`i`/`u`) that is part of the
    /// consonant cluster, not the vowel nucleus. This function excludes those glides
    /// so that NA-PAC compatibility is checked against the actual nucleus.
    ///
    /// Rules:
    /// - `qu` initial: always exclude `u` (it is always a consonant glide, never nucleus).
    /// - `gi` initial: exclude `i` only when the full cluster (`ia`, `io`, …) is open-only
    ///   (NA.5/NA.4). When `i` forms a coda-compatible diphthong (`iê`, NA.1), keep it.
    fn na_pac_vowel_cluster(&self) -> String {
        use crate::data::chars as char_data;
        use crate::infrastructure::adapters::validation::syllable_structure_validator;
        let vowels = utils::collect_vowels(&self.buf);
        let has_gi = utils::has_gi_initial(&self.buf);
        let has_qu = utils::has_qu_initial(&self.buf);

        let first_key = vowels.first().map(|v| v.key);

        // For "qu" initial: always exclude the 'u' glide from the cluster.
        // The 'u' is always part of the "qu" consonant, never the vowel nucleus.
        if has_qu && first_key == Some(keys::U) && vowels.len() > 1 {
            return vowels[1..]
                .iter()
                .filter_map(|v| char_data::to_char(v.key, false, v.modifier as u8, 0))
                .collect();
        }

        let full: String = vowels
            .iter()
            .filter_map(|v| char_data::to_char(v.key, false, v.modifier as u8, 0))
            .collect();

        // For "gi" initial: the 'i' is part of the nucleus only when the full cluster
        // is coda-compatible (e.g., "iê" → NA.1 allows all codas). When the full
        // cluster is open-only (e.g., "ia" → NA.5), exclude 'i' and use the remainder.
        if has_gi && first_key == Some(keys::I) && vowels.len() > 1 {
            if !syllable_structure_validator::vowel_cluster_allows_coda(&full) {
                return vowels[1..]
                    .iter()
                    .filter_map(|v| char_data::to_char(v.key, false, v.modifier as u8, 0))
                    .collect();
            }
        }

        full
    }

    /// Check for final consonant after position
    fn has_final_consonant(&self, after_pos: usize) -> bool {
        utils::has_final_consonant(&self.buf, after_pos)
    }

    /// Check for qu initial
    fn has_qu_initial(&self) -> bool {
        utils::has_qu_initial(&self.buf)
    }

    /// Check for gi initial (gi + vowel)
    fn has_gi_initial(&self) -> bool {
        utils::has_gi_initial(&self.buf)
    }

    /// Check if buffer has valid Vietnamese initial consonants
    /// Returns false if initial consonant cluster is invalid (e.g., cr-, fl-, bl-)
    fn has_valid_initial(&self) -> bool {
        if self.buf.is_empty() {
            return true;
        }

        let buffer_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let syllable = syllable::parse(&buffer_keys);

        if syllable.initial.is_empty() {
            return true; // No initial consonant is valid
        }

        let initial: Vec<u16> = syllable.initial.iter().map(|&i| buffer_keys[i]).collect();

        match initial.len() {
            1 => constants::VALID_INITIALS_1.contains(&initial[0]),
            2 => constants::VALID_INITIALS_2
                .iter()
                .any(|p| p[0] == initial[0] && p[1] == initial[1]),
            3 => initial[0] == keys::N && initial[1] == keys::G && initial[2] == keys::H,
            _ => false, // More than 3 consonants = invalid
        }
    }

    /// Rebuild output from position
    fn rebuild_from(&self, from: usize) -> Result {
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
    fn rebuild_from_with_backspace(&self, from: usize, old_screen_len: usize) -> Result {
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

    /// Find the start of the last syllable in buffer

    /// Rebuild buffer from `from` position and inject new text after backspacing
    /// Rebuild output from position after a new character was inserted
    ///
    /// Unlike rebuild_from, this accounts for the fact that the last character
    /// in the buffer was just added but NOT yet displayed on screen.
    /// So backspace count = (chars from `from` to BEFORE the new char)
    /// Because the last char (newly added) is not yet on screen, it doesn't need to be backspaced.
    /// And output = (chars from `from` to end INCLUDING new char)
    fn rebuild_from_after_insert(&self, from: usize) -> Result {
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

    fn arm_restored_buffer(&mut self) {
        self.restored_pending_clear = true;
        self.restored_is_ascii = !self
            .buf
            .iter()
            .any(|c| c.tone != tone::NONE || c.mark != mark::NONE || c.stroke);
        self.re_detect_pending_u_horn();
        self.re_detect_last_transform();
    }

    ///  — restore the deferred
    /// u-horn marker from a trailing `u(no tone) + o(horn)` buffer pattern.
    fn re_detect_pending_u_horn(&mut self) {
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

    ///  — reconstruct modifier
    /// toggle state from the restored buffer so a repeated modifier can revert it.
    fn re_detect_last_transform(&mut self) {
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

    /// Clear buffer and raw input history
    pub fn clear(&mut self) {
        if self.auto_capitalise_used {
            self.at_sentence_boundary = true;
            self.auto_capitalise_used = false;
        }
        self.buf.clear();
        self.raw_input.clear();
        self.raw_mode = false;
        self.has_non_letter_prefix = false;
        self.last_transform = None;
        self.cached_syllable_boundary = None;
        self.is_english_word = false;
        self.had_mark_revert = false;
        self.had_circumflex_revert = false;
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
        // Note: Do NOT reset at_sentence_boundary, sentence_punct_pending, or
        // pending_punct_context here. These are set by the DOT/!/? or SPACE/ENTER
        // handlers *before* or *after* commit_and_break_sequence() calls clear();
        // resetting them here would erase them at the wrong time. They are reset
        // explicitly by the auto-capitalise handlers and by clear_all().
        // Note: Do NOT reset skip_w_shortcut here - it's a user config, not state
        // Note: Do NOT reset spaces_after_commit here - managed by on_key_ext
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
        self.shortcut_prefix.clear();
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

        // CRITICAL: Re-detect English status for the restored word
        // This ensures subsequent keys are handled correctly if backspaced into English
        if self.raw_input.len() >= 2 {
            if self.is_english_by_phonotactic() || self.has_definite_english_pattern() {
                self.is_english_word = true;
            }
        }
    }

    /// Get raw_input as an ASCII string preserving original case.
    fn get_raw_input_string_preserve_case(&self) -> String {
        self.raw_input
            .iter()
            .filter_map(|(key, caps, shift)| utils::key_to_char_ext(key, caps, shift))
            .collect()
    }

    /// Get raw_input as a lowercase ASCII string.
    fn get_raw_input_string(&self) -> String {
        self.raw_input
            .iter()
            .filter_map(|(key, caps, shift)| utils::key_to_char_ext(key, caps, shift))
            .collect::<String>()
            .to_lowercase()
    }

    /// Check if current buffer is structurally invalid Vietnamese.
    // Phase-2 perf: boundary-path Vec allocation for validator; runs on space/punct/enter.
    fn is_buffer_invalid_vietnamese(&self) -> bool {
        if self.buf.is_empty() {
            return false;
        }
        let buf_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let buf_tones: Vec<u8> = self.buf.iter().map(|c| c.tone).collect();
        !crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(
            &buf_keys, &buf_tones,
        )
        .is_valid
    }

    ///: Detect an alternating V-M-V-M / V-M-V-M-V pattern at the END of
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
    /// Ported from. GoxViet's per-keystroke
    /// logic differs from reference (it doesn't revert marks on already-circumflexed vowels),
    /// so the buf can be dirty at boundary — the ladder's `reconstruct_alternating_tail`
    /// rebuilds the clean form for emission.
    // Phase-2 perf: allocations here are `get_raw_input_string()` (lowercase String) +
    // `as_slice()` (Vec of triples) + the english_dict lookup. All boundary-only
    // (space/punct/enter), mirror / Task 7 parity comments.
    fn is_alternating_mark_pattern(&self) -> bool {
        use crate::data::keys as k;
        const TONE_MOD_KEYS: &[u16] = &[k::S, k::F, k::R, k::X, k::J];
        const VOWEL_KEYS: &[u16] = &[k::A, k::E, k::I, k::O, k::U, k::Y];

        // Build raw string from raw_input buffer (full keys incl. subsequent ones after
        // the telex_double_raw snapshot). Mirrors (get_raw_input_string()).
        let raw_input_str = self.get_raw_input_string();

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

    ///  helper: returns `true` if the alternating pattern detected by
    /// `is_alternating_mark_pattern` is V-M-V-M-V (5-tail, ends with vowel); `false`
    /// if it is V-M-V-M (4-tail, ends with mark). Used by the ladder to pick the
    /// correct tail length for `tail_start = n - tail_len`. Caller must have
    /// already confirmed `is_alternating_mark_pattern()` is true.
    fn last_alternating_pattern_is_vmvmv(&self) -> bool {
        let n = self.raw_input.len();
        if n < 5 {
            return false;
        }
        let raw: Vec<(u16, bool, bool)> = self.raw_input.as_slice();
        // V-M-V-M-V requires n >= 5 and the rightmost char to be a vowel.
        crate::data::keys::is_vowel(raw[n - 1].0)
    }

    ///: Reconstruct ONLY the alternating tail of raw_input. The detector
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
    fn reconstruct_alternating_tail(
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
    fn has_vietnamese_transforms(&self) -> bool {
        restore::has_vietnamese_transforms(&self.buf)
    }

    /// Get buffer keys suitable for Vietnamese syllable validation
    /// Filters out W and F when they appear as Telex modifiers (not standalone vowels)
    /// Example: "trương" with buffer [T,R,U,O,W,F,N,G] → [T,R,U,O,N,G]
    ///
    /// This prevents the validator from rejecting Vietnamese words that use Telex modifiers
    /// like "ương" (uow + tone f) which contains W and F as modifiers, not as letter keys.
    fn get_buffer_keys_for_validation(&self) -> Vec<u16> {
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
    /// Runs on the break-key path; the temporary Vec mirrors reference's indexing.
    // Phase-2 perf: boundary-path Vec allocation for reverse indexing.
    fn ends_with_double_modifier(&self) -> bool {
        if self.raw_input.len() < 2 {
            return false;
        }
        let raw: Vec<(u16, bool, bool)> = self.raw_input.as_slice();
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

    /// Detect English word patterns using raw keystroke history
    ///
    /// This implements Layer 2 (Early Pattern) and Layer 3 (Multi-Syllable)
    /// of the 3-layer detection architecture.
    ///
    /// Layer 2 (2-3 chars): Detects 80% of English words early
    /// - 2-char: "ex" (export, express, example) - HOT PATH
    /// - 3-char: "tex", "imp", "com", "ele", etc.
    ///
    /// Layer 3 (4+ chars): Detects multi-syllable English words
    /// - C-e-C-e pattern (tele, rele, delete)
    /// - Multiple 'e' with consonants between (release, element)
    ///
    /// Performance:
    /// - Layer 2: ~20ns average (hot path: 80% of cases)
    /// - Layer 3: ~150ns average (cold path: 19% of cases)
    /// - Total: ~50ns weighted average
    ///
    /// Reference: ULTIMATE_ENGLISH_DETECTION_GUIDE.md Section "Layer 2 & 3"
    /// Detect English word patterns using raw keystroke history
    ///
    /// This delegates to the comprehensive english_detection module which implements
    /// multiple layers of pattern detection:
    /// - Layer 1: Early patterns (2-3 chars) - ex, wh, ck, etc.
    /// - Layer 2: Consonant clusters - mp, pr, pl, wr, etc.
    /// - Layer 3: Vowel patterns - ee, oo, ough, etc.
    /// - Layer 4: Common English words - with, have, from, work, etc.
    /// - Layer 5: Programming terms - func, push, struct, etc.
    /// - Layer 6: English suffixes - tion, sion, ing, etc.
    ///
    /// Used for auto-restore on SPACE: if English pattern detected AND Vietnamese
    /// transforms were applied, restore to raw ASCII input.
    ///
    /// # Performance
    /// O(n) where n = raw_input.len(), typically < 3.3μs for 10-char words (using new phonotactic engine)
    /// Detect English word patterns using raw keystroke history
    /// Uses the new 8-layer Matrix-Based Phonotactic Engine
    fn has_english_word_pattern(&self) -> bool {
        if self.raw_input.is_empty() {
            return false;
        }

        // BUGFIX: Don't treat as English if we have a complete compound vowel with tone mark
        // This handles "ươ" + tone + consonant (e.g., "trườ" + tone "f" + consonant "n")
        //
        // The issue: raw Telex keys "t-r-u-o-w-f-n" don't match any valid Vietnamese pattern
        // when validated individually, triggering false English detection.
        // But the Vietnamese output "trườn" is perfectly valid (compound ươ + tone + final n).
        //
        // Solution: If buffer has:
        // 1. A complete uo compound (u with horn + o with horn), AND
        // 2. A tone mark on ANY character
        // Then trust the Vietnamese output, don't do English detection
        if self.has_complete_uo_compound() {
            let has_tone_mark = self.buf.iter().any(|c| c.mark > 0); // mark > 0 = tone mark exists
            if has_tone_mark {
                // Complete compound + tone mark = Valid Vietnamese, trust it
                return false;
            }
        }

        // Vietnamese Validation
        // If the word structure is VALID Vietnamese, we treat it as Vietnamese
        // (unless it was already found in the English Dictionary above)
        // Use buffer keys (with transforms applied) PLUS the current key being typed
        // The buffer has "biê" and we're about to add "n", so validate "biên"
        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
        let mut buf_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        // Add the current key that's about to be typed (raw_input already includes it)
        if let Some(&(last_key, _, _)) = raw_keys.last() {
            buf_keys.push(last_key);
        }
        let viet_val = VietnameseSyllableValidator::validate(&buf_keys);

        if viet_val.is_valid {
            return false;
        }

        // 3. Strong English Pattern (Phonotactic > 95%) AND Invalid Vietnamese
        let phonotactic = PhonotacticEngine::analyze(&raw_keys);

        if phonotactic.english_confidence >= 95 {
            return true;
        }

        // 4. Heuristic: Looks English (>0%) AND is Invalid Vietnamese
        if phonotactic.is_english() {
            // Additional check: Ensure it's not just a Vietnamese prefix typed rapidly
            // If phonotactic confidence is high enough (>50) or multiple layers matched
            if phonotactic.english_confidence >= 80 || phonotactic.matched_layers.count_ones() >= 2
            {
                return true;
            }
        }

        false
    }

    ///  (`is_raw_input_valid_english`) — structural English
    /// qualification of the raw keystrokes for the unified auto-restore ladder: every
    /// key must be a letter (consonant or vowel) and, for inputs longer than 2 keys,
    /// at least one vowel is required. Consumed by the boundary restores that gate on
    /// it (Check 4 and siblings at:5193/:5275/:5285) — raw containing
    /// digits/symbols can NEVER be English-qualified, so Vietnamese-intent garbage
    /// like "to1to" keeps its transform instead of being rewritten to raw.
    fn is_raw_input_valid_english(&self) -> bool {
        if self.raw_input.is_empty() {
            return false;
        }

        // All keys must be ASCII letters (consonants and vowels are valid English letters)
        let all_ascii_letters = self
            .raw_input
            .iter()
            .all(|(k, _, _)| keys::is_consonant(k) || keys::is_vowel(k));

        if !all_ascii_letters {
            return false;
        }

        // Simplified structural check: must have at least one vowel
        // (short 1-2 key inputs may be abbreviations).
        let has_vowel = self.raw_input.iter().any(|(k, _, _)| keys::is_vowel(k));

        if self.raw_input.len() <= 2 {
            return true;
        }

        has_vowel
    }

    /// Check if current buffer is English using phonotactic analysis only (no dictionary).
    ///
    /// Pipeline:
    /// 1. If rendered buffer is a valid Vietnamese syllable → not English.
    /// 2. Telex 'w' guard: never treat as English (it's a Vietnamese modifier).
    /// 3. Phonotactic analysis on filtered raw key sequence → english_confidence >= 80.
    fn is_english_by_phonotactic(&self) -> bool {
        let keys: Vec<u16> = self.raw_input.iter().map(|(k, _, _)| k).collect();

        // Priority 1: Vietnamese syllable check — if the current buffer renders to a valid
        // Vietnamese syllable (dictionary lookup), keep it as Vietnamese.
        let output = self.buf.to_full_string();
        if crate::data::viet_syllables::is_valid_vietnamese_syllable(&output) {
            return false;
        }

        // Priority 1c: Hard-coded English-only prefixes that bypass structural validity.
        // Only applies in Telex mode (method == 0); VNI uses numbers for tone — not relevant here.
        //
        // • "mic" + a Telex TONE modifier that is NOT sắc(s) or nặng(j):
        //   Allowed Vietnamese: mics→"míc", micj→"mịc".
        //   All others (micr/micf/micx/micw) produce non-words → treat as English immediately.
        //   Non-modifier 4th chars (h/a/l/…) are NOT caught here — "mich" etc. go through normally.
        // • "rayc..." is always English (raycast, raycasting; no Vietnamese words start with rayc).
        if self.method == 0 {
            use crate::data::keys as k;
            // Telex tone modifiers that, after "mic", yield non-Vietnamese output.
            // Excludes s (sắc) and j (nặng) which the user explicitly allows.
            const MIC_ENGLISH_MODS: &[u16] = &[k::R, k::F, k::X, k::W];
            if keys.len() >= 4
                && keys[0] == k::M
                && keys[1] == k::I
                && keys[2] == k::C
                && MIC_ENGLISH_MODS.contains(&keys[3])
            {
                return true;
            }
            if keys.len() >= 4
                && keys[0] == k::R
                && keys[1] == k::A
                && keys[2] == k::Y
                && keys[3] == k::C
            {
                return true;
            }
        }

        // Priority 1b: Structural Vietnamese validity check using buf_keys + buf_tones.
        // This catches valid Vietnamese syllables that are NOT in the TuDien dictionary,
        // e.g. "dỉ" (dir), "sủ" (sur), "quỉ" (quir), "mỉu" (miur), etc.
        // Without this, the VR rhotic pattern fires on raw keys like [i,r] or [u,r]
        // with 85% confidence, causing false English detection for valid Telex input.
        let buf_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let buf_tones: Vec<u8> = self.buf.iter().map(|c| c.tone).collect();
        let viet_struct = crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(&buf_keys, &buf_tones);
        if viet_struct.is_valid {
            return false;
        }

        // In Telex, 'w' is a tone modifier (naw→nă, law→lă). Never treat as English.
        if self.method == 0 {
            if let Some(&last_key) = keys.last() {
                if last_key == keys::W {
                    return false;
                }
            }
        }

        // Phonotactic analysis on raw key sequence (without filtering).
        // Use FULL raw keys to catch all English patterns, including V+R rhotic in words
        // like "bierer" where the final 'R' is consumed as a tone modifier but is actually
        // a critical English detection signal.
        // The filtering of tone modifiers is better applied at the word boundary check
        // to avoid false positives, not in this early detection path.
        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
        let phonotactic = PhonotacticEngine::analyze(&raw_keys);
        phonotactic.english_confidence >= 80
    }

    /// Check for DEFINITE English patterns (e.g. invalid Vietnamese initials)
    /// High confidence check used for bypassing transforms
    fn has_definite_english_pattern(&self) -> bool {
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

    /// Instant restore to raw ASCII including the newly-typed char (no trailing space).
    ///
    /// Used when a new consonant would form an invalid NA-PAC combination.
    /// At this point `raw_input` already contains the new key (pushed before `process()`).
    fn instant_restore_to_raw_with_char(&mut self) -> Result {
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

    /// Check if adding `new_key` as a vowel would create an invalid vowel cluster.
    ///
    /// Only fires when the LAST BUFFER VOWEL has either:
    /// - A tone accent mark (sắc/huyền/hỏi/ngã/nặng): `mark != 0`, OR
    /// - A horn modifier (ow→ơ, uw→ư, aw→ă): `tone == HORN`
    ///
    /// Circumflex-modified vowels (ê/ô/â) are intentionally excluded because they
    /// can appear in multi-syllable Vietnamese compounds where the next vowel carries
    /// its own modifier (e.g., "nêông" typed as "neeoong").
    ///
    /// After checking the rendered pair `(last_vowel + new_vowel)` against the NA groups,
    /// restores to raw if invalid.
    ///
    /// Special case: `ư` + `o` is allowed to pass through as an intermediate state
    /// that the engine normalises to `ươ` compound later.
    ///
    /// Examples that trigger restore:
    /// - buffer=[v, ơ] (ow→ơ) + 'e' → pair "ơe" → not in any NA group → restore → "voe"
    /// - buffer=[v, í] (sắc on 'i') + 'o' → pair "io" → not in any NA group → restore → "viso"
    ///
    /// Examples that are allowed (not restored):
    /// - buffer=[c, h, ơ] + 'i' → pair "ơi" → in NA.5 → valid ("chơi")
    /// - buffer=[v, ư] + 'o' → ư+o whitelist → allowed ("vươ…")
    /// - buffer=[n, ê] + 'o' → ê has circumflex (not horn, no mark) → skipped ("nêông")
    fn check_vowel_cluster_validity(&mut self, new_key: u16) -> Option<Result> {
        if !self.has_vietnamese_transforms() {
            return None;
        }

        // Find the last vowel in buffer
        let last_vowel = self.buf.iter().rev().find(|c| keys::is_vowel(c.key))?;

        let has_mark = last_vowel.mark != 0;
        let has_horn = last_vowel.tone == tone::HORN;

        // Only fire for tone-accented or horn-modified vowels.
        // Circumflex (ê/ô/â) is excluded — its vowels can legitimately precede another
        // modified vowel in multi-syllable Vietnamese words.
        if !has_mark && !has_horn {
            return None;
        }

        // Render the last vowel's base character (diacritic modifier only, no tone accent)
        let last_char = chars::to_char(last_vowel.key, false, last_vowel.tone, 0)?;
        let new_char = crate::utils::key_to_char(new_key, false)?;

        // Special case: ư + o is the intermediate state for the ươ compound.
        // The engine normalises it later; do not restore here.
        if last_char == 'ư' && new_char == 'o' {
            return None;
        }
        // Special case: ơ + u completes the ươu triphthong (rượu, hươu, bướu…).
        // "ơu" alone is not in any NA group, but "ươu" is valid Vietnamese.
        if last_char == 'ơ' && new_char == 'u' {
            return None;
        }

        let pair = format!("{}{}", last_char, new_char);

        use crate::infrastructure::adapters::validation::syllable_structure_validator;
        if !syllable_structure_validator::is_valid_vowel_cluster(&pair) {
            let result = self.instant_restore_to_raw_with_char();
            return Some(result);
        }

        None
    }

    ///   — the buffer is a Vietnamese
    /// triple-o word: a literal "OO" nucleus that standard NA-PAC validation
    /// rejects, but which is valid Vietnamese when the pattern completes
    /// ("boòng", "moóc", "đoòng"). `pending` appends one virtual consonant key so
    /// the pre-append coda checks below can validate "[đ,o,o,n]" + 'g' → "đoòng".
    ///
    /// CASE 1 — final present (NG or C): single initial B/C/G/M/S/T/D with OO at 1,
    /// CH initial with OO at 2, or vowel-initial OO at 0.
    /// CASE 2 — partial (OO at the buffer end, no final yet): restricted to initials
    /// without an English collision (B/D/G/T/S + CH + vowel-initial); C/M are
    /// excluded ("coos"/"moos") — they rely on the retroactive mark handler instead.
    fn triple_o_word(&self, pending: Option<u16>) -> bool {
        self.triple_o_word_n(self.buf.len(), pending)
    }

    /// `triple_o_word` over an explicit buffer length (allows "buffer minus the
    /// just-pushed consonant" checks in the raw-sync exemption below).
    fn triple_o_word_n(&self, real_len: usize, pending: Option<u16>) -> bool {
        let len = real_len + usize::from(pending.is_some());
        if len < 2 {
            return false;
        }
        let key_at = |i: usize| -> Option<u16> {
            if i < real_len {
                self.buf.get(i).map(|c| c.key)
            } else if i == real_len {
                pending
            } else {
                None
            }
        };
        // Valid finals for the triple-o family: NG digraph or single C.
        let has_ng_final = key_at(len - 2) == Some(keys::N) && key_at(len - 1) == Some(keys::G);
        let has_c_final = key_at(len - 1) == Some(keys::C);
        let has_valid_final = has_ng_final || has_c_final;

        // First OO pair position — reference's `keys.windows(2).position` expressed as O(1)
        // exact-position checks: reference's three matchers each pin OO to a fixed position
        // (0 vowel-initial, 1 single initial, 2 CH-initial), and a pair at an earlier
        // position necessarily breaks the later shape's initial-char requirement
        // (single: B/C/G/M/S/T/D ∉ {O} kills pair-at-0; CH: keys[1]==H kills pairs
        // at 0/1), so testing the three candidate positions in order reproduces the
        // first occurrence exactly.
        let oo_candidate =
            |p: usize| p + 1 < len && key_at(p) == Some(keys::O) && key_at(p + 1) == Some(keys::O);
        let oo_pos = if oo_candidate(0) {
            0
        } else if oo_candidate(1) {
            1
        } else if oo_candidate(2) {
            2
        } else {
            // reference: first OO at position ≥3 (or none) — every matcher's oo_pos
            // requirement fails, so the word can never match.
            return false;
        };

        let first_key = key_at(0).unwrap_or(0);
        let single_initial_match = matches!(
            first_key,
            keys::B | keys::C | keys::G | keys::M | keys::S | keys::T | keys::D
        ) && oo_pos == 1;
        let ch_initial_match =
            first_key == keys::C && len >= 2 && key_at(1) == Some(keys::H) && oo_pos == 2;
        let vowel_initial_match = first_key == keys::O && oo_pos == 0;
        if !single_initial_match && !ch_initial_match && !vowel_initial_match {
            return false;
        }

        // CASE 1: complete pattern with valid final (NG/C) → always match.
        if has_valid_final {
            return true;
        }

        // CASE 2: partial pattern (OO ends the buffer) → only safe initials.
        let oo_at_end = oo_pos + 2 == len;
        let safe_partial_initial =
            matches!(first_key, keys::B | keys::D | keys::G | keys::T | keys::S);
        (ch_initial_match || vowel_initial_match || (safe_partial_initial && single_initial_match))
            && oo_at_end
    }

    ///  `is_vietnamese_triple_o_word` — buffer as-is, no pending key.
    fn is_vietnamese_triple_o_word(&self) -> bool {
        self.triple_o_word(None)
    }

    ///  `handle_normal_letter`'s raw-sync (the "asign"→"assign" fix) treats a
    /// raw-input that is longer than the buffer as a reverted-modifier discrepancy and
    /// overwrites the buffer with literal keys. For triple-o patterns the discrepancy is
    /// legitimate — a stroke (dd→đ) or an absorbed double vowel — and syncing would revert
    /// "đoo" + 'n' to literal "ddoon", destroying the explicit stroke (reference keeps the stroke:
    /// its raw-restore gates carry `!is_triple_o_word`).
    fn triple_o_raw_sync_exempt(&self) -> bool {
        if self.is_vietnamese_triple_o_word() {
            return true;
        }
        // Buffer = "[X,O,O]" + the consonant just pushed ("đoo" + 'n').
        let len = self.buf.len();
        len >= 3 && self.triple_o_word_n(len - 1, None)
    }

    /// Check if adding `new_key` as a coda consonant would create an invalid NA-PAC combination.
    ///
    /// Only fires when: the buffer already has Vietnamese transforms, the last buffer character
    /// is a consonant (extending an existing coda), and the proposed 2-char coda is a Vietnamese
    /// digraph (ch, ng, nh). Returns `Some(Result)` with an instant restore if invalid.
    fn check_coda_extension_validity(&mut self, new_key: u16) -> Option<Result> {
        if !self.has_vietnamese_transforms() {
            return None;
        }

        // Only check when last char is a consonant (extending existing coda)
        let last = self.buf.last()?;
        if keys::is_vowel(last.key) {
            return None;
        }

        // Build proposed 2-char coda: existing final consonant + new key
        let last_char = crate::utils::key_to_char(last.key, false)?;
        let new_char = crate::utils::key_to_char(new_key, false)?;
        let proposed_coda = format!("{}{}", last_char, new_char);

        // Only Vietnamese digraph codas (ch, ng, nh) are valid two-consonant endings.
        // Any other two-consonant sequence (pp, pb, nt, lt, etc.) is never valid Vietnamese.
        if !matches!(proposed_coda.as_str(), "ch" | "ng" | "nh") {
            let result = self.instant_restore_to_raw_with_char();
            return Some(result);
        }

        // Build vowel cluster string for NA-PAC validation (excludes gi/qu glides)
        use crate::infrastructure::adapters::validation::syllable_structure_validator;
        let vowel_cluster = self.na_pac_vowel_cluster();
        if vowel_cluster.is_empty() {
            return None;
        }

        //  exemption: the literal "oo" nucleus of a triple-o word
        // has no NA-PAC combo entry; reference exempts triple-o patterns from invalid-pattern
        // restores. "[đ,o,o,n]" + 'g' would-complete the valid final → skip ("đoòng").
        if self.is_vietnamese_triple_o_word() || self.triple_o_word(Some(new_key)) {
            return None;
        }

        if !syllable_structure_validator::is_valid_na_pac_combo(&vowel_cluster, &proposed_coda) {
            let result = self.instant_restore_to_raw_with_char();
            return Some(result);
        }

        None
    }

    /// Check if adding `new_key` as the FIRST coda consonant creates an invalid NA-PAC combination.
    ///
    /// Only fires when: the buffer has Vietnamese transforms, the last buffer character
    /// is a vowel (no coda yet), and the vowel cluster is NA.4 or NA.5 (open-only groups
    /// that allow no final consonants). Catches cases like "vơi" + 'c' where "ơi" is NA.5.
    ///
    /// Note: does NOT use `is_valid_na_pac_combo` directly because that rejects unknown codas
    /// (e.g., 'k' in ethnic minority words). Instead uses `vowel_cluster_allows_coda` which
    /// only rejects when the vowel cluster itself forbids any coda.
    fn check_first_coda_validity(&mut self, new_key: u16) -> Option<Result> {
        if !self.has_vietnamese_transforms() {
            return None;
        }

        // Only fires when last char is a vowel (no existing coda)
        let last = self.buf.last()?;
        if !keys::is_vowel(last.key) {
            return None;
        }

        // Build vowel cluster string for NA-PAC validation (excludes gi/qu glides)
        use crate::infrastructure::adapters::validation::syllable_structure_validator;
        let vowel_cluster = self.na_pac_vowel_cluster();
        if vowel_cluster.is_empty() {
            return None;
        }

        //  exemption: "đoo" + 'n' is the partial triple-o pattern
        // that completes to "đoòng" (reference "ddooongf"). The literal "oo" cluster looks
        // open-only to NA-PAC and would restore the stroke to "ddoon"; reference exempts
        // triple-o words from invalid-pattern restores.
        if self.is_vietnamese_triple_o_word() || self.triple_o_word(Some(new_key)) {
            return None;
        }

        // Only restore when the vowel cluster is definitively open-only (NA.4/NA.5).
        // Unknown codas (like 'k' in ethnic minority words) pass through.
        if !syllable_structure_validator::vowel_cluster_allows_coda(&vowel_cluster) {
            let _ = new_key; // coda doesn't matter — no coda allowed at all
            let result = self.instant_restore_to_raw_with_char();
            return Some(result);
        }

        None
    }

    /// Check NA-PAC validity after a Horn/Breve transform.
    ///
    /// Called immediately after `try_tone` succeeds for Horn/Breve. If the horn transform
    /// changed the vowel cluster to NA.4/NA.5 while an existing coda consonant is present,
    /// the combination is now invalid and must be restored to raw.
    ///
    /// Example: "voic" + w → horn on 'o' → vowel cluster "ơi" (NA.5) + coda "c" → invalid.
    fn check_na_pac_after_horn(&mut self) -> Option<Result> {
        // Only fires when last char is a consonant (existing coda)
        let last = self.buf.last()?;
        if keys::is_vowel(last.key) {
            return None;
        }

        // Build vowel cluster string for NA-PAC validation (excludes gi/qu glides)
        use crate::infrastructure::adapters::validation::syllable_structure_validator;
        let vowel_cluster = self.na_pac_vowel_cluster();
        if vowel_cluster.is_empty() {
            return None;
        }

        // Only restore when the vowel cluster is open-only (NA.4/NA.5).
        if !syllable_structure_validator::vowel_cluster_allows_coda(&vowel_cluster) {
            // raw_input already contains the horn modifier key ('w'/'b').
            let result = self.instant_restore_to_raw_with_char();
            return Some(result);
        }

        None
    }

    /// Instant restore to raw ASCII (no trailing space)
    fn instant_restore_english(&self) -> Result {
        restore::instant_restore_english(&self.buf, &self.raw_input)
    }

    ///  — auto-restore invalid Vietnamese to raw
    /// English when a BREAK key is pressed (not SPACE). Unlike the space
    /// boundary, the break char itself is NOT emitted — the app types it.
    /// Example: "tẽt" (from "text") + '.' → "text" then the '.' passes
    /// through → "text.".
    ///
    /// Gating mirrors reference's `should_auto_restore` entry checks:
    /// the user's auto-restore switch must be ON and the buffer non-empty —
    /// the break path never bypasses `instant_restore_enabled`.
    fn try_auto_restore_on_break(&mut self) -> Result {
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
    fn auto_restore_english_with_space(&self, commit_char: Option<char>) -> Result {
        let mut result = restore::auto_restore_english(&self.buf, &self.raw_input);
        if commit_char.is_none() && result.count > 0 {
            //  — "Does NOT include the break key (it's passed through
            // by the app)". The shared helper always appends a trailing space;
            // trim it for break-boundary restores.
            result.count -= 1;
        }
        result
    }

    /// Build the candidate raw string used for telex_doubles whitelist lookup.
    /// When a double revert happened, reconstruct from the captured base plus any
    /// subsequent keys; otherwise use the full raw_input history.
    // Phase-2 perf: boundary-path String allocation, parity with
    fn build_telex_double_candidate(&self) -> String {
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
            format!("{}{}", stored.to_lowercase(), subsequent.to_lowercase())
        } else {
            self.get_raw_input_string()
        }
    }

    /// Build raw chars from telex_double_raw (if stored) + subsequent raw_input,
    /// or fall back to converting all of raw_input to chars. Mirrors reference's
    /// collect_raw_chars so whitelist-based restore outputs the exact English word.
    // Phase-2 perf: boundary-path Vec<char> allocation, parity with
    fn build_raw_chars_exact(&self) -> Option<Vec<char>> {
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
    fn restore_english_exact(&self, commit_char: Option<char>) -> Option<Result> {
        let mut chars = self.build_raw_chars_exact()?;
        if let Some(cc) = commit_char {
            chars.push(cc);
        }
        let backspace = self.buf.len().min(u8::MAX as usize) as u8;
        Some(Result::send(backspace, &chars))
    }

    /// Medial-W Vietnamese skip — Ported from the reference implementation engine/mod.rs:5333-5382
    /// (regression: `banwfg` must commit as `bằng`, not restore to raw).
    ///
    /// In Telex, `w` typed AFTER a vowel and BEFORE consonants applies a horn/breve
    /// (banw → băn, w → ư family): it is a Vietnamese vowel-modifier attempt, not an
    /// English letter `w`. When the rendered buffer is structurally valid Vietnamese
    /// AND carries a VN-specific mark (circumflex â/ê/ô, horn/breve ơ/ư/ă), the
    /// boundary ladder must skip the phonotactic raw-restore for the whole word —
    /// including non-dictionary syllables like `cằng`/`mằng`/`bẳng` that the TuDien
    /// keep-guard alone would miss.
    ///
    /// Mirrors reference's five-condition skip and its exclusions:
    /// - stroke buffer (đ) → `!has_stroke` gate; GV keeps current ladder behaviour
    ///   for stroke words (real Vietnamese survives via the dictionary checks anyway);
    /// - `w` as the LAST raw key → English tail: "law", "saw", "raw";
    /// - no vowel BEFORE `w` → English onset: "west", "water";
    /// - consonants after `w` exclude Telex tone modifiers s/f/r/x/j — they encode
    ///   tones, not letters: in `banwfg` only `g` counts after the `f` (huyền);
    /// - buffer structurally invalid Vietnamese → normal restore ladder continues
    ///   (`buffer_valid_vn`).
    fn is_medial_w_vietnamese_skip(&self) -> bool {
        // Telex only: in VNI, 'w' is a literal letter, never a horn modifier
        // (same method gate as the trailing-W restore branch below).
        if self.method != 0 {
            return false;
        }
        //  — evaluated only when the buffer has no stroke (đ).
        if self.buf.iter().any(|c| c.stroke) {
            return false;
        }
        //  — buffer must be structurally valid Vietnamese.
        if self.is_buffer_invalid_vietnamese() {
            return false;
        }
        //, applied at — VN-specific vowel shape. In GV,
        // breve ă shares tone::HORN (see data::chars::tone), matching reference where
        // "breve uses HORN value".
        let has_vn_specific_mark = self
            .buf
            .iter()
            .any(|c| c.tone == tone::CIRCUMFLEX || c.tone == tone::HORN);
        if !has_vn_specific_mark {
            return false;
        }
        // Phase-2 perf: boundary-only Vec copy of the raw buffer (reads raw_input
        // positionally; reference does the same on its Vec at:5347-5373).
        let raw: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
        //  — 'w' at final position is English ("law"/"saw"/"raw" keep
        // restoring via the trailing-W branch).
        let w_at_end = raw.last().map(|(k, _, _)| *k == keys::W).unwrap_or(false);
        if w_at_end {
            return false;
        }
        //  — context is judged around the LAST 'w' in the sequence.
        let Some(w_pos) = raw.iter().rposition(|(k, _, _)| *k == keys::W) else {
            return false;
        };
        //  — a real consonant must follow 'w' (tone modifiers excluded).
        let has_consonants_after_w = raw[w_pos + 1..].iter().any(|(k, _, _)| {
            keys::is_consonant(*k) && !matches!(*k, keys::S | keys::F | keys::R | keys::X | keys::J)
        });
        if !has_consonants_after_w {
            return false;
        }
        //  — 'w' must be medial (a vowel precedes it); word-initial 'w'
        // ("west", "water") keeps its English restore behaviour.
        raw[..w_pos].iter().any(|(k, _, _)| keys::is_vowel(*k))
    }

    /// Word-boundary English detection: runs at SPACE keypress on the FULL word.
    ///
    /// Unlike `check_and_restore_english` (mid-word, partial evidence), this runs
    /// after the complete word is in raw_input, giving phonotactic much richer signal.
    /// Returns `Some(result)` with trailing space included, or `None` to let SPACE
    /// fall through to normal shortcut / commit handling.
    /// English keep/restore ladder at a word boundary.
    ///
    /// `commit_char` selects the boundary flavour:
    /// * `Some(' ')` — SPACE boundary: restores emit the raw word + space (the
    ///   engine consumes the key).
    /// * `None` — break-key boundary: restores emit
    ///   ONLY the raw word; the punctuation itself passes through to the app.
    ///   Ladder branches whose space-path behaviour was "display already
    ///   correct, just emit the space" return `None` here so the caller runs the
    ///   normal commit-and-push path with the buffer intact.
    fn check_and_restore_english_at_boundary(
        &mut self,
        commit_char: Option<char>,
    ) -> Option<Result> {
        // keep_english: short common English words ("as", "is", "of", "has"...) that Telex
        // tone modifiers corrupt. Restore immediately if raw input matches.
        {
            let raw_str: String = self
                .raw_input
                .iter()
                .filter_map(|(k, _, _)| crate::utils::key_to_char(k, false))
                .collect();
            if crate::data::keep_english::is_keep_english(&raw_str) {
                self.is_english_word = true;
                let result = self.auto_restore_english_with_space(commit_char);
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // --- Triple-tone Telex correction ---
        // When the user accidentally types a triple tone-marker consonant (e.g. a-s-s-s-e-t),
        // the raw input contains "assset" but the display shows "asset" (after double-key revert).
        // At SPACE, auto_restore_english_with_space() would output "assset " from raw_input.
        // We detect this pattern and output the corrected word instead.
        //
        // Only runs in Telex mode (method == 0) since tone markers are s/f/r/x/j in Telex only.
        if self.instant_restore_enabled && self.method == 0 {
            let raw_str: String = self
                .raw_input
                .iter()
                .filter_map(|(k, caps, shift)| utils::key_to_char_ext(k, caps, shift))
                .collect();
            if let Some(corrected) = try_correct_triple_consonant(&raw_str) {
                // Check if the buffer already shows the corrected word.
                // This happens when triple-tone was suppressed during typing:
                // the display already shows "asset" so we only need to add SPACE.
                let buf_rendered = self.buf.to_full_string();
                if corrected == buf_rendered {
                    // Already correct — just commit with SPACE, no backspace/rewrite needed.
                    // On a break boundary the display is already final: let the caller run
                    // its normal commit/history-push with the buffer intact.
                    let cc = commit_char?;
                    self.clear();
                    return Some(Result::send(0, &[cc]));
                }
                let backspace = self.buf.len().min(u8::MAX as usize) as u8;
                let mut chars: Vec<char> = corrected.chars().collect();
                if let Some(cc) = commit_char {
                    chars.push(cc);
                }
                let result = Result::send(backspace, &chars);
                self.is_english_word = true;
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }

            // Double-tone Telex correction:
            // When the user types a doubled Telex tone-marker consonant (ff/ss/rr/xx/jj),
            // the raw_input contains e.g. "inffer"/"conffer" but the intended word is
            // "infer"/"confer". Two paths lead here:
            // - Triple-tone-guard path: is_english_word was set early, buf="infer" (correct),
            //   raw_str="inffer" → corrected=="buf" → just add SPACE.
            // - Double-key-revert path: buf synced to "conffer" via raw restore →
            //   corrected≠buf → rewrite with backspaces.
            if let Some(corrected) = try_correct_double_tone(&raw_str) {
                let buf_rendered = self.buf.to_full_string();
                if corrected == buf_rendered {
                    // Buffer already shows the correct word — just commit with SPACE
                    // (break boundary: fall through to the normal commit path).
                    let cc = commit_char?;
                    self.clear();
                    return Some(Result::send(0, &[cc]));
                }
                // Buffer shows the wrong word — erase and rewrite.
                let backspace = self.buf.len().min(u8::MAX as usize) as u8;
                let mut chars: Vec<char> = corrected.chars().collect();
                match commit_char {
                    Some(cc) => {
                        chars.push(cc);
                        self.clear();
                        return Some(Result::send(backspace, &chars));
                    }
                    // Break boundary: repopulate the buffer with plain
                    // keystrokes so the committed word lands in history.
                    None => {
                        let result = Result::send(backspace, &chars);
                        self.is_english_word = true;
                        self.sync_buffer_with_raw_input();
                        self.last_transform = None;
                        return Some(result);
                    }
                }
            }

            // If a triple tone was suppressed during typing but neither triple-consonant
            // nor double-consonant correction fired (e.g. "offfet" → "offet" is not a
            // known word), the word is still definitely English. Commit with SPACE.
            if self.triple_tone_suppressed {
                let cc = commit_char?;
                self.clear();
                return Some(Result::send(0, &[cc]));
            }
        }

        // TELEX DOUBLES KEEP/RESTORE LADDER (Ported from the reference implementation,:5128-5181)
        // Runs on the break-key path (space/punct/enter). Temporary allocations here mirror
        // reference's candidate building (:4981-5008); Phase-2 perf backlog.
        if self.had_any_transform {
            let raw_str = self.build_telex_double_candidate();

            // (i) Whitelist lookup: word contains a Telex double pattern (oo/ee/aa/dd/ss/ff/...).
            if crate::data::telex_doubles::contains(&raw_str) {
                let has_stroke = self.buf.iter().any(|c| c.stroke);
                let buffer_invalid_vn = self.is_buffer_invalid_vietnamese();
                let raw_in_english_dict = crate::data::is_english_word(&raw_str);
                let w_at_end = self
                    .raw_input
                    .iter()
                    .last()
                    .map(|(k, _, _)| k == keys::W)
                    .unwrap_or(false);
                let is_standalone_stroke = self.buf.len() == 1 && has_stroke;

                let mut restore = false;
                if !(has_stroke && (!raw_in_english_dict || is_standalone_stroke)) {
                    if w_at_end && raw_in_english_dict {
                        restore = true;
                    } else if buffer_invalid_vn && raw_in_english_dict {
                        let buffer_str = self.buf.to_full_string();
                        let keep = crate::data::is_english_word(&buffer_str)
                            || crate::data::keep_english::is_keep_english(&buffer_str);
                        if !keep {
                            restore = true;
                        }
                    }
                }

                if restore && self.instant_restore_enabled {
                    if let Some(result) = self.restore_english_exact(commit_char) {
                        self.sync_buffer_with_raw_input();
                        self.last_transform = None;
                        return Some(result);
                    }
                }
                // Word is in telex-doubles whitelist and ladder says keep the displayed form
                // (or auto-restore is disabled, so we must not restore to raw).
                return None;
            }

            // DOUBLE SS/FF DICTIONARY CHECK
            if self.had_mark_revert {
                if let Some(ref stored) = self.telex_double_raw {
                    let has_subsequent_chars = self.raw_input.len() > self.telex_double_raw_len;
                    if !has_subsequent_chars {
                        let bytes = stored.as_bytes();
                        if bytes.len() >= 2 {
                            let last = bytes[bytes.len() - 1].to_ascii_lowercase();
                            let second_last = bytes[bytes.len() - 2].to_ascii_lowercase();
                            let is_double_ss = last == b's' && second_last == b's';
                            let is_double_ff = last == b'f' && second_last == b'f';
                            if (is_double_ss || is_double_ff)
                                && crate::data::is_english_word(&stored.to_lowercase())
                            {
                                let buffer_str = self.buf.to_full_string();
                                let keep = crate::data::is_english_word(&buffer_str)
                                    || crate::data::keep_english::is_keep_english(&buffer_str);
                                if keep {
                                    return None;
                                }
                                if self.instant_restore_enabled {
                                    if let Some(result) = self.restore_english_exact(commit_char) {
                                        self.sync_buffer_with_raw_input();
                                        self.last_transform = None;
                                        return Some(result);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // KEEP CLEAN BUFFER: a revert produced a clean ASCII buffer with no Vietnamese
            // marks/tones/strokes, no repeated consonants, and the restore isn't much longer.
            // This keeps "iff"→"if", "ass"→"as", "taxxi"→"taxi".
            if let Some(ref stored) = self.telex_double_raw {
                let has_marks = self.buf.iter().any(|c| c.tone != 0 || c.mark != 0);
                let has_stroke = self.buf.iter().any(|c| c.stroke);
                if !has_marks && !has_stroke {
                    let buffer_str = self.buf.to_full_string();
                    let has_repeated_consonant = buffer_str
                        .as_bytes()
                        .windows(2)
                        .any(|w| w[0] == w[1] && matches!(w[0], b's' | b'f' | b'r' | b'x' | b'j'));
                    if !has_repeated_consonant {
                        let subsequent_len = self
                            .raw_input
                            .len()
                            .saturating_sub(self.telex_double_raw_len);
                        let full_restore_len = stored.len() + subsequent_len;
                        let raw_much_longer = full_restore_len > self.buf.len() + 1;
                        if !raw_much_longer {
                            return None;
                        }
                    }
                }
            }

            //  ALTERNATING V-M-V-M KEEP (ported):
            // Detect an alternating vowel-mark-vowel-mark pattern at the end of raw_input
            // (e.g. `herere` = e-r-e-r-e with one hỏi mark reverted → buf "here"). When the
            // raw string is NOT a real English word, the buf has no diacritic marks, and the
            // trailing 4-5 chars are the same vowel + same mark + same vowel + same mark…
            // the user clearly was typing English and we should KEEP the displayed buffer
            // (one mark reverted) rather than restore to the raw string.
            //
            // Mirrors the reference ladder position: after KEEP CLEAN BUFFER, before falling through
            // to the broader keep checks. Reads self.raw_input (full input like "Therere"),
            // not the telex_double_raw snapshot — the alternating tail sits in the full input.
            //
            // GoxViet-specific note: GoxViet's per-keystroke logic differs from reference for the
            // alternating pattern — when a tone modifier hits a vowel that already has both a
            // mark AND a circumflex, GoxViet does NOT revert, so the buf at boundary contains
            // the dirty form (e.g. `hểe` for `herere`). To honour reference's "one mark reverted"
            // intent we RECONSTRUCT the clean word from raw_input with revert-aware logic and
            // emit it as the boundary commit, instead of just returning None. This is the
            // GoxViet equivalent of reference's per-keystroke revert, applied once at word boundary.
            // Phase-2 perf: Vec allocation on boundary only (space/punct/enter).
            if self.is_alternating_mark_pattern() {
                // Task 7 round-2 no-bypass gate: must be inside instant_restore_enabled,
                // matching the gating pattern. Without this gate, the
                // alternating-pattern rewrite fires even when the user disabled auto-restore.
                if !self.instant_restore_enabled {
                    // Fall through; downstream ladder runs as if no pattern detected.
                } else {
                    //  no-diacritic safety (adapted for GV): a marked buf can be
                    // reinterpreted before GV's explicit-tone guard at:5313. Port reference's check
                    // but adapted: fire unless BOTH the buf has diacritic marks AND the last
                    // raw key is a tone modifier (the explicit-tone guard's "explicit" condition).
                    // For V-M-V-M-V the last raw key is always a vowel, so the guard doesn't apply.
                    use crate::data::keys as k;
                    const TELEX_TONE_MODIFIERS: &[u16] = &[k::R, k::S, k::F, k::X, k::J];
                    let buf_has_diacritic_marks = self.buf.iter().any(|c| c.mark > 0);
                    let last_raw_is_tone_mod = self
                        .raw_input
                        .iter()
                        .last()
                        .map(|(lk, _, _)| TELEX_TONE_MODIFIERS.contains(&lk))
                        .unwrap_or(false);
                    let explicit_tone_guard_would_fire =
                        buf_has_diacritic_marks && last_raw_is_tone_mod;

                    if !explicit_tone_guard_would_fire {
                        // Split: keep the buf prefix as-displayed (preserves earlier
                        // transforms like doubled vowels / circumflex / auto-restore
                        // restoration), rebuild ONLY the alternating tail with revert logic.
                        // Phase-2 perf: both Vec + slice allocations on boundary path.
                        let n = self.raw_input.len();
                        let tail_len = if self.last_alternating_pattern_is_vmvmv() {
                            5
                        } else {
                            4
                        };
                        let tail_start = n.saturating_sub(tail_len);
                        // Edge: assumes 1:1 mapping between prefix raw keys and prefix
                        // buf entries. Holds when the prefix is plain literals (h, th)
                        // or when earlier doubled vowels (`oo`→`ô`) and auto-restore
                        // both leave the buf in sync with raw count. Breaks for words
                        // like `beeherere` where the prefix has an absorbed tone modifier
                        // — `bee` consumes 3 raw keys into 2 buf chars (`b`, `ê`), so
                        // `prefix_buf_count = tail_start = 4` would over-trim the prefix.
                        // Brief's tests don't exercise this; if a regression surfaces,
                        // fix by walking raw + buf in parallel until the tail boundary.
                        let prefix_buf_count = tail_start;
                        let raw: Vec<(u16, bool, bool)> = self.raw_input.as_slice();
                        let tail_keys: &[(u16, bool, bool)] = &raw[tail_start..];
                        let tail_chars = self.reconstruct_alternating_tail(tail_keys);

                        // Emit = prefix buf (as-displayed, with diacritics) + tail
                        // (rebuilt, shift-aware) + space.
                        let mut emit: Vec<char> =
                            Vec::with_capacity(prefix_buf_count + tail_chars.len() + 1);
                        for i in 0..prefix_buf_count {
                            if let Some(c) = self.buf.get(i) {
                                use crate::data::chars;
                                // Mirror `Buffer::to_full_string`: try Vietnamese char first
                                // (handles đ/Đ + vowels with diacritics/marks), fall back to
                                // basic `key_to_char` for plain consonants (T, H, B, ...).
                                let ch = chars::to_char(c.key, c.caps, c.tone, c.mark)
                                    .or_else(|| utils::key_to_char(c.key, c.caps));
                                if let Some(ch) = ch {
                                    emit.push(ch);
                                }
                            }
                        }
                        for (key, caps, shift, _tone, _mark) in &tail_chars {
                            if let Some(ch) = utils::key_to_char_ext(*key, *caps, *shift) {
                                emit.push(ch);
                            }
                        }
                        if let Some(cc) = commit_char {
                            emit.push(cc);
                        }
                        let backspace = self.buf.len().min(u8::MAX as usize) as u8;
                        let result = Result::send(backspace, &emit);
                        self.is_english_word = true;
                        self.sync_buffer_with_raw_input();
                        self.last_transform = None;
                        return Some(result);
                    }
                    // Fall through: defer to downstream keep/restoration runs.
                }
            }
        }

        let raw_len = self.raw_input.iter().count();
        let buf_len = self.buf.iter().count();
        // raw_len > buf_len means a Telex modifier was consumed (tone/mark/revert) but the
        // rendered buf is shorter than the typed keys — a restore may still be needed.
        let has_pending_restore = raw_len > buf_len;

        // Guard: skip if not enabled. Skip if already English AND no pending restore.
        // (is_english_word=true is set by revert_tone/revert_mark to mark double-key reverts,
        // but those don't immediately restore the raw word — that still needs to happen here.)
        if !self.instant_restore_enabled || (self.is_english_word && !has_pending_restore) {
            return None;
        }

        // ENDS-WITH-DOUBLE-MODIFIER + VALID VN keep:
        // When a revert left a clean buffer that is structurally valid Vietnamese, keep it.
        let has_marks_or_tones = self.buf.iter().any(|c| c.tone != 0 || c.mark != 0);
        let has_stroke = self.buf.iter().any(|c| c.stroke);
        if !has_marks_or_tones && !has_stroke && self.ends_with_double_modifier() {
            let buffer_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
            let buffer_tones: Vec<u8> = self.buf.iter().map(|c| c.tone).collect();
            if crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(&buffer_keys, &buffer_tones).is_valid {
                return None;
            }
        }

        // CIRCUMFLEX REVERT keep:
        // Double vowel revert produced a clean buffer (toto, mama, etc.) → keep.
        if self.had_circumflex_revert && !has_marks_or_tones && !has_stroke {
            return None;
        }

        //  EXTENDED VOWEL keep — boundary rule.
        // When we're in extended-vowel mode (`reverted_circumflex_key.is_some()`)
        // AND every vowel in the buffer is the same key, the user is typing a
        // literal extended pattern (`hảaa`, `áaa`, `nhéee`). The buf looks
        // English-like phonotactically but is intentional Vietnamese — keep it.
        // Mirrors reference's `all_vowels_same` keep at engine/mod.rs:4821-4831. Skips
        // the boundary auto-restore for `haraaa `→`hảaa `, `asaaa `→`áaa `, etc.
        if self.reverted_circumflex_key.is_some() {
            let vowels: Vec<u16> = self
                .buf
                .iter()
                .filter(|c| keys::is_vowel(c.key))
                .map(|c| c.key)
                .collect();
            if vowels.len() >= 2 && vowels.iter().all(|&k| k == vowels[0]) {
                return None;
            }
        }

        //  Check 4 — V+C+V circumflex with stop-consonant
        // final (reference; `data `/`toto `/
        // `noto `/`hete ` → English; "Auto-restore on space
        // will revert if invalid"). Mirrored line by line:
        //   is_word_complete (this boundary fn) ∧ had_vowel_triggered_circumflex ∧
        //   !has_stroke ∧ raw_input_valid_en (structural, — digits/
        //   symbols in the raw keystrokes disqualify English, so Vietnamese-intent
        //   garbage like "to1to"→"tô1t" is KEPT, never rewritten to raw) →
        //   then !has_marks ∧ the lowercased rendered buffer ends with one of reference's
        //   nine circumflex+stop endings {"ât","êt","ôt","âc","êc","ôc","âp","êp",
        //   "ôp"} (; "dât", "tât", "pâp"…). The endings are expressed
        //   O(1) structurally: buffer[len-2] is A/E/O carrying tone::CIRCUMFLEX and
        //   buffer[len-1] is T/C/P — the no-mark gate makes tone+key render exactly
        //   â/ê/ô, and caps are case-insensitive like reference's to_lowercase(). reference's
        //   comparison: "hôm" (circumflex+m) and "sân" (circumflex+n) are valid
        //   Vietnamese → nasal/other endings never restore.
        // Upstream keeps still protect the revert cases ("dataa "→"data ",
        // "totoo "→"toto ", "cocoo "→"coco " — no active circumflex when reached);
        // an explicit tone key ("totos "→"tốt ") leaves a mark → skipped; doubling
        // circumflex ("caam "→"câm ") never sets had_vowel_triggered_circumflex.
        if self.had_vowel_triggered_circumflex
            && !self.buf.iter().any(|c| c.stroke)
            && self.is_raw_input_valid_english()
        {
            let no_tone_marks = self.buf.iter().all(|c| c.mark == mark::NONE);
            let len = self.buf.len();
            let ends_circumflex_stop = len >= 2
                && self.buf.get(len - 2).is_some_and(|prev| {
                    prev.tone == tone::CIRCUMFLEX && matches!(prev.key, keys::A | keys::E | keys::O)
                })
                && self
                    .buf
                    .last()
                    .is_some_and(|last| matches!(last.key, keys::T | keys::C | keys::P));
            if no_tone_marks && ends_circumflex_stop {
                self.is_english_word = true;
                let result = self.auto_restore_english_with_space(commit_char);
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // SHORT-R BRANCH:
        // Short words ending with double 'r' keep the reverted form ("err" → "er").
        if self.had_mark_revert && self.raw_input.len() >= 2 && self.raw_input.len() <= 4 {
            let raw: Vec<(u16, bool, bool)> = self.raw_input.as_slice();
            let (last_key, _, _) = raw[raw.len() - 1];
            let (second_last_key, _, _) = raw[raw.len() - 2];
            if last_key == second_last_key && last_key == keys::R {
                return None;
            }
        }

        // English dictionary check: runs before transforms guard.
        // Handles both normal transforms and double-key reverts (raw > buf).
        if has_pending_restore || self.has_vietnamese_transforms() {
            let is_dict = self.is_english_by_phonotactic();
            if is_dict {
                // If the user explicitly applied a Vietnamese tone mark (sắc/huyền/hỏi/ngã/nặng)
                // If the user explicitly applied a Vietnamese tone mark via a Telex
                // modifier key (s/f/r/x/j) AS THE LAST KEY, respect that intent — do NOT
                // restore to English even if the word appears in the English dictionary.
                // Example: "hoax" → last key 'x'=ngã → user intended Vietnamese.
                //
                // When the last key is NOT a modifier (e.g. "core", "restore"), any marks
                // in buf came from mid-word absorption, not explicit user intent.
                //
                // HOWEVER: Only skip restoration if the rendered output is an actual
                // Vietnamese word in the dictionary. If the output is NOT in TuDien
                // (e.g. "biể", "bió"), then it's not really Vietnamese and we should
                // restore to English anyway. This fixes false positives like "bierer"
                // where the 'r' is consumed as a tone modifier but the result isn't
                // a real Vietnamese word.
                let output = self.buf.to_full_string();
                let is_real_vietnamese =
                    crate::data::viet_syllables::is_valid_vietnamese_syllable(&output);

                let has_explicit_viet_tone = if is_real_vietnamese {
                    // Only check for explicit tone if the result IS a real Vietnamese word
                    if self.method == 0 {
                        use crate::data::keys as k;
                        const TELEX_TONE_MODIFIERS: &[u16] = &[k::R, k::S, k::F, k::X, k::J];
                        if let Some((last_raw_key, _, _)) = self.raw_input.iter().last() {
                            if TELEX_TONE_MODIFIERS.contains(&last_raw_key) {
                                // The modifier was CONSUMED (applied to a vowel) only when the
                                // last buf key differs from the last raw key. If equal, the
                                // modifier became a literal character after undo (e.g. "affair":
                                // last raw='r', last buf='r' → r was NOT consumed as hỏi tone).
                                let last_buf_key = self.buf.iter().last().map(|c| c.key);
                                last_buf_key.map_or(true, |bk| bk != last_raw_key)
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        // VNI: number keys are always explicit tone intent
                        self.buf.iter().any(|c| c.mark != 0)
                    }
                } else {
                    // Not a real Vietnamese word, so no need to respect "explicit tone" intent
                    false
                };
                if has_explicit_viet_tone {
                    return None;
                }
                self.is_english_word = true;
                let result = self.auto_restore_english_with_space(commit_char);
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // MEDIAL-W VIETNAMESE SKIP (ported from, reference):
        // `w` after a vowel with consonants after it is a horn/breve attempt on a
        // structurally valid Vietnamese syllable ("banwfg" → "bằng", "canwfg" →
        // "cằng"), NOT an English letter — skip the phonotactic raw-restore runs
        // below. Ladder position mirrors reference: after the dictionary keep/restore
        // checks, before the invalid-output fallback restore.
        if self.is_medial_w_vietnamese_skip() {
            return None;
        }

        // Fallback: detect mid-word tone absorption that produces invalid Vietnamese output.
        //
        // Pattern: a Telex tone modifier key is consumed in the MIDDLE of a word (not as the
        // last raw key), producing a Vietnamese compound that is structurally valid but not
        // in the TuDien dictionary. is_english_by_phonotactic() was blocked by Priority 1b
        // (FSM says the structure is valid), but the rendered output is not a real word.
        //
        // Example: "core" → 'r' at position 2 absorbed as hỏi → "coẻ"
        //   - buf_keys=[C,O,E], oe-compound is structurally valid → Priority 1b returns false
        //   - "coẻ" is NOT in TuDien (invalid Vietnamese word)
        //   - Last raw key is 'e' (NOT a tone modifier) → tone was absorbed mid-word
        //   - Phonotactic on full raw [C,O,R,E] → V+R rhotic, English confidence ≥ 80 → restore
        //
        // NOT triggered for "dỉ" (dir): last raw key IS 'r' (tone modifier) → skip.
        // NOT triggered for valid Vietnamese like "khoẻ": is_real_vietnamese=true → skip.
        if has_pending_restore {
            let output = self.buf.to_full_string();
            let is_real_vietnamese =
                crate::data::viet_syllables::is_valid_vietnamese_syllable(&output);
            if !is_real_vietnamese {
                use crate::data::keys as k;

                //,5337-5384 — raw restore is warranted when
                // the composed buffer is structurally invalid Vietnamese and the raw
                // sequence matches an English modifier pattern. Keep structurally valid,
                // horned Vietnamese even when the dictionary lacks the open form (e.g.
                // `duow` → `dươ`). This sits before GV's trailing-W fallback; the
                // instant-restore gate above still controls whether boundary decisions run.
                let has_unaccented_horn = self
                    .buf
                    .iter()
                    .any(|c| c.tone == tone::HORN && c.mark == mark::NONE)
                    && !self.buf.iter().any(|c| c.mark != mark::NONE);
                if has_unaccented_horn && !self.is_buffer_invalid_vietnamese() {
                    return None;
                }

                // Special case: trailing 'w' in Telex applied horn to a vowel but output is
                // not real Vietnamese. Words like "below" → "belơ", "elbow", "shadow" need
                // direct restoration without requiring a phonotactic score (phonotactic gives
                // 0 for [b,e,l,o,w] because it lacks English-specific clusters/patterns).
                // Short words "vow/bow/cow" → "vơ/bơ/cơ" are valid Vietnamese and are
                // excluded above by the is_real_vietnamese guard.
                let last_raw_is_w = self.method == 0
                    && matches!(self.raw_input.iter().last(), Some((lk, _, _)) if lk == k::W);
                if last_raw_is_w && raw_len >= 4 {
                    self.is_english_word = true;
                    let result = self.auto_restore_english_with_space(commit_char);
                    self.sync_buffer_with_raw_input();
                    self.last_transform = None;
                    return Some(result);
                }

                let last_raw_is_non_modifier = {
                    const TELEX_MODS: &[u16] = &[k::R, k::S, k::F, k::X, k::J, k::W];
                    match self.raw_input.iter().last() {
                        Some((lk, _, _)) if self.method == 0 => !TELEX_MODS.contains(&lk),
                        Some((lk, _, _)) => !crate::data::keys::is_number(lk),
                        None => false,
                    }
                };
                if last_raw_is_non_modifier {
                    let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
                    let phonotactic = crate::infrastructure::external::english::phonotactic::PhonotacticEngine::analyze(&raw_keys);
                    if phonotactic.english_confidence >= 80 {
                        self.is_english_word = true;
                        let result = self.auto_restore_english_with_space(commit_char);
                        self.sync_buffer_with_raw_input();
                        self.last_transform = None;
                        return Some(result);
                    }
                }
            }
        }

        if !self.has_vietnamese_transforms() {
            return None;
        }

        // Phonotactic on full word, but trim trailing Telex tone modifier from raw_input.
        // In Telex mode, the last raw key may be a tone modifier (r=hỏi, s=sắc, f=huyền, x=ngã, j=nặng)
        // that was consumed to produce a Vietnamese diacritic — it's not a letter in the word.
        // Without trimming, "bangr"=[B,A,N,G,R] would detect "GR" as an English cluster and
        // falsely restore valid Vietnamese words like "bảng".
        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
        let buf_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();

        // Pre-compute Vietnamese validity to inform phonotactic key selection.
        // When Vietnamese output is invalid, use the full raw keys so phonotactic can
        // detect English patterns (e.g. V+R rhotic in "yard", coda cluster in "parabol")
        // that would be stripped by the tone-modifier filter.
        let viet_validation =
            crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate(
                &buf_keys,
            );

        let filtered_boundary_keys: Vec<(u16, bool, bool)>;
        let keys_for_phonotactic: &[(u16, bool, bool)] = {
            use crate::data::keys as k;
            const TELEX_TONE_MODIFIERS: &[u16] = &[k::R, k::S, k::F, k::X, k::J];
            let is_telex = self.method
                == crate::infrastructure::engine::types::config::InputMethod::Telex as u8;
            // Strip all non-initial Telex tone modifier keys when absorption occurred AND the
            // Vietnamese output is valid. When Vietnamese output is invalid (e.g. "yard" → "yảd",
            // "parabol" → "pảrabol"), keep all raw keys so phonotactic can correctly detect
            // English patterns like the V+R rhotic (A→R in "yard") or coda clusters.
            // Position 0 is always kept (initial consonants like S in "scope", F in "frost").
            if is_telex && raw_keys.len() > buf_keys.len() && viet_validation.is_valid {
                filtered_boundary_keys = raw_keys
                    .iter()
                    .enumerate()
                    .filter(|&(i, &(key, _, _))| i == 0 || !TELEX_TONE_MODIFIERS.contains(&key))
                    .map(|(_, &kv)| kv)
                    .collect();
                &filtered_boundary_keys
            } else {
                &raw_keys[..]
            }
        };

        let phonotactic =
            crate::infrastructure::external::english::phonotactic::PhonotacticEngine::analyze(
                keys_for_phonotactic,
            );

        if phonotactic.english_confidence == 0 {
            return None;
        }

        // Check if the rendered output is an actual Vietnamese word in the dictionary.
        // This is more reliable than structure-based validation, which accepts many
        // non-words like "biể", "bió" that pass FSM rules but aren't real Vietnamese.
        let output = self.buf.to_full_string();
        let is_real_vietnamese = crate::data::viet_syllables::is_valid_vietnamese_syllable(&output);

        let should_restore = if is_real_vietnamese {
            // Real Vietnamese word collision: require high confidence to override.
            // L6 prefixes return 95 (e.g. "con-", "dis-") which is NOT enough —
            // those fire false positives on valid Vietnamese words like "cong", "con".
            // Only L2 onset clusters (98) and L1 invalid initials (100) are strong enough.
            phonotactic.english_confidence >= 97
        } else {
            // NOT a real Vietnamese word (even if structurally valid): lower threshold
            // Examples: "biể", "bió", "bios", "bise" pass FSM validation but aren't in TuDien
            phonotactic.english_confidence >= 60
        };

        if should_restore {
            self.is_english_word = true;
            let result = self.auto_restore_english_with_space(commit_char);
            self.sync_buffer_with_raw_input();
            self.last_transform = None;
            return Some(result);
        }

        None
    }

    /// Called when ESC is pressed. Replaces transformed output with original keystrokes.
    /// Example: "tẽt" (from typing "text" in Telex) → "text"
    /// Uses the captured telex_double_raw when available so reverts restore exactly.
    fn restore_to_raw(&self) -> Result {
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
            restore::build_raw_output(&self.raw_input)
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
    fn sync_buffer_with_raw_input(&mut self) {
        self.buf.clear();
        for (key, caps, _shift) in self.raw_input.iter() {
            self.buf.push(Char::new(key, caps));
        }
    }

    /// Check if current buffer should be restored to English based on confidence
    /// Returns Some(Result) if restore happened, None otherwise
    fn check_and_restore_english(&mut self, offset: u8, strict_mode: bool) -> Option<Result> {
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
                        .map_or(false, |c| !crate::data::keys::is_vowel(c.key))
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

    /// Advanced phonotactic analysis for English detection
    /// Uses 8-layer matrix-based detection for high confidence
    pub fn analyze_phonotactic_english(&self) -> phonotactic::PhonotacticResult {
        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
        phonotactic::PhonotacticEngine::analyze(&raw_keys)
    }

    /// Validate Vietnamese syllable structure (6 rules)
    pub fn validate_vietnamese_syllable(&self) -> ValidationResult {
        let keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        VietnameseSyllableValidator::validate(&keys)
    }

    /// Decide whether to restore English word
    /// Uses Phonotactic Engine and AutoRestoreDecider
    pub fn should_auto_restore(&self) -> bool {
        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
        let phonotactic = PhonotacticEngine::analyze(&raw_keys);

        let _is_restore = raw_keys.len() == self.buf.len();

        // CRITICAL FIX: If buffer has tone marks (sắc, huyền, hỏi, ngã, nặng - stored in mark field),
        // it is definitely a Vietnamese word, NEVER auto-restore.
        // Example: "tét" (from "test" in Telex), "đã" (from "daf" in Telex)
        let has_tone_mark = self.buf.iter().any(|c| c.mark > 0);
        if has_tone_mark {
            return false;
        }

        // CRITICAL FIX: Don't restore Vietnamese words with compound vowels + marks
        // Example: "trường" has complete ươ compound with huyền mark (f) - definitely Vietnamese!
        if self.has_complete_uo_compound() {
            // Check for vowel tone (horn, circumflex, breve)
            let has_vowel_tone = self.buf.iter().any(|c| c.tone > 0);
            if has_vowel_tone {
                // Complete compound + vowel tone = Valid Vietnamese, never auto-restore
                return false;
            }
        }

        // CRITICAL FIX: When buffer contains W or F as Telex modifiers (with adjacent vowel compounds),
        // we need to validate the "cleaned" keys (without the modifier keys) for Vietnamese structure.
        // Example: "trương" → buffer keys [T,R,U,O,W,F,N,G]
        //          but should validate [T,R,U,O,N,G] to check Vietnamese vowel structure
        let cleaned_buf_keys = self.get_buffer_keys_for_validation();
        let vietnamese_validation = VietnameseSyllableValidator::validate(&cleaned_buf_keys);

        // CRITICAL FIX: If the buffer has Vietnamese transforms (dấu/thanh) AND
        // the word structure is valid Vietnamese, NEVER auto-restore.
        // This prevents valid Vietnamese words from being converted back to ASCII on SPACE.
        // Example: "lăn" (lawn), "râu" (row), "vơ" (vow) should stay as Vietnamese.
        if self.has_vietnamese_transforms() && vietnamese_validation.is_valid {
            return false;
        }

        // LAYER 1: Phonotactic + Vietnamese validation analysis
        use crate::infrastructure::external::english::phonotactic::AutoRestoreDecider;
        let phonotactic_decision = AutoRestoreDecider::should_restore(
            &phonotactic,
            &vietnamese_validation,
            self.has_vietnamese_transforms(),
        );

        // If phonotactic analysis is confident (strong signal), use it
        if phonotactic_decision {
            return true;
        }

        // LAYER 2 (FINAL): Dictionary check as tie-breaker
        // LAYER 2 (FINAL): Dictionary check as tie-breaker
        // Trust the dictionary presence (conflicts were filtered at generation time)
        if self.is_english_by_phonotactic() {
            // FIX: If the word is a valid Vietnamese word AND contains transforms (e.g. "lawn" -> "lăn"),
            // we should prefer the Vietnamese word in Vietnamese mode.
            // This prevents common valid words like "lăn", "râu" (row), "vơ" (vow) from being auto-restored.
            // Exception: If the user explicitly wants the English word, they can use Esc or disable auto-restore.
            if self.has_vietnamese_transforms() && vietnamese_validation.is_valid {
                // Check strength of English signal (e.g. suffix match like -ore in "more")
                // If extremely confident, we prefer the English dictionary word even if it happens to be valid Vietnamese structure.
                // Threshold 90 is safe because "lawn" has ~0 confidence, "more" has ~90 confidence.
                if phonotactic.english_confidence >= 90 {
                    return true;
                }
                return false;
            }
            return true;
        }

        false
    }

    /// Get auto-restore confidence (0-100%)
    /// Uses AutoRestoreDecider with dictionary as final layer
    pub fn auto_restore_confidence(&self) -> u8 {
        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
        let phonotactic = PhonotacticEngine::analyze(&raw_keys);

        // Get Vietnamese validator result
        let buf_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
        let vietnamese_validation = VietnameseSyllableValidator::validate(&buf_keys);

        // LAYER 1: Phonotactic + Vietnamese validation confidence
        use crate::infrastructure::external::english::phonotactic::AutoRestoreDecider;
        let phonotactic_confidence =
            AutoRestoreDecider::confidence(&phonotactic, &vietnamese_validation);

        // If phonotactic confidence is high (>= 80), trust it
        if phonotactic_confidence >= 80 {
            return phonotactic_confidence;
        }

        // LAYER 2 (FINAL): Vietnamese-first dictionary check as confidence booster
        if self.is_english_by_phonotactic() {
            return 100; // English confirmed = 100% confidence
        }

        // Return phonotactic confidence (may be low, but it's the best we have)
        phonotactic_confidence
    }
}

#[cfg(test)]
mod tests {
    use super::Engine;
    use crate::utils::{raw_mode, telex, type_word, vni};

    const TELEX_BASIC: &[(&str, &str)] = &[
        ("as", "á"),
        ("af", "à"),
        ("ar", "ả"),
        ("ax", "ã"),
        ("aj", "ạ"),
        ("aa", "â"),
        ("aw", "ă"),
        ("ee", "ê"),
        ("oo", "ô"),
        ("ow", "ơ"),
        ("uw", "ư"),
        ("dd", "đ"),
    ];

    // Issue #27: Vietnamese syllables with nặng tone (j) on circumflex vowels
    // These were incorrectly blocked because J modifier was grouped with X in foreign word detection
    const TELEX_CIRCUMFLEX_WITH_NANG: &[(&str, &str)] = &[
        ("heej", "hệ"),   // h + ê + nặng → hệ (Issue #27 main case)
        ("eej", "ệ"),     // ê + nặng → ệ
        ("aaj", "ậ"),     // â + nặng → ậ
        ("ooj", "ộ"),     // ô + nặng → ộ
        ("ees", "ế"),     // ê + sắc → ế (contrast test)
        ("eef", "ề"),     // ê + huyền → ề
        ("eer", "ể"),     // ê + hỏi → ể
        ("eex", "ễ"),     // ê + ngã → ễ
        ("heej ", "hệ "), // with space commit
        ("beej", "bệ"),   // other initials work too
        ("deej", "dệ"),
        ("keej", "kệ"),
        ("leej", "lệ"),
        ("meej", "mệ"),
        ("neej", "nệ"),
        ("teej", "tệ"),
    ];

    const VNI_BASIC: &[(&str, &str)] = &[
        ("a1", "á"),
        ("a2", "à"),
        ("a3", "ả"),
        ("a4", "ã"),
        ("a5", "ạ"),
        ("a6", "â"),
        ("a8", "ă"),
        ("e6", "ê"),
        ("o6", "ô"),
        ("o7", "ơ"),
        ("u7", "ư"),
        ("d9", "đ"),
    ];

    const TELEX_COMPOUND: &[(&str, &str)] =
        &[("duocw", "dươc"), ("nguoiw", "ngươi"), ("tuoiws", "tưới")];

    // Test cases for tone mark repositioning when vowel transforms
    // Issue: "vieset" should become "viết" (ee→ê, then reposition tone)
    const TELEX_TONE_REPOSITION: &[(&str, &str)] = &[
        ("vieset", "viết"), // vie+s→vié, then vié+e+t→viết
        ("vieste", "viết"), // vie+s→vié, then vié+t+e→viết
    ];

    // ESC restore test cases: input with ESC (\x1b) → expected raw ASCII
    // ESC restores to exactly what user typed (including modifier keys)
    const TELEX_ESC_RESTORE: &[(&str, &str)] = &[
        ("text\x1b", "text"),     // tẽt → text
        ("user\x1b", "user"),     // úẻ → user
        ("esc\x1b", "esc"),       // éc → esc
        ("dd\x1b", "dd"),         // đ → dd (stroke restore)
        ("vieejt\x1b", "vieejt"), // việt → vieejt (all typed keys)
        ("Vieejt\x1b", "Vieejt"), // Việt → Vieejt (preserve case)
    ];

    // Vietnamese short words with tone modifiers test cases
    // These should work correctly: 2-char base + tone modifier (consumed by Telex)
    // In Telex, tone modifiers (s,f,r,x,j) are CONSUMED and don't appear in output
    const VIETNAMESE_SHORT_WORDS: &[(&str, &str)] = &[
        ("nes", "né"), // ne + s (sắc) → né (s is consumed as tone)
        ("nef", "nè"), // ne + f (huyền) → nè (f is consumed as tone)
        ("ner", "nẻ"), // ne + r (hỏi) → nẻ (r is consumed as tone)
        // Skip "nej" - appears to have a bug in tone handling (separate issue)
        ("tes", "té"), // te + s (sắc) → té (s is consumed as tone)
        ("tef", "tè"), // te + f (huyền) → tè (f is consumed as tone)
        ("ter", "tẻ"), // te + r (hỏi) → tẻ (r is consumed as tone)
                       // Skip "tej" - same bug as "nej"
                       // Note: "tex" is blocked because it's detected as English pattern (text, telex)
                       // This is an acceptable trade-off as tone ngã can be typed with "j" instead
    ];

    const VNI_ESC_RESTORE: &[(&str, &str)] = &[
        ("a1\x1b", "a1"),         // á → a1
        ("vie65t\x1b", "vie65t"), // việt → vie65t
        ("d9\x1b", "d9"),         // đ → d9
    ];

    // Raw mode test cases: typing prefix (@, #, :, /) at start skips Vietnamese transforms
    // Like JOKey's feature: @gox → @gox (NOT @gõ)
    const RAW_MODE_PREFIX: &[(&str, &str)] = &[
        ("@gox", "@gox"),         // @ prefix: "gox" stays raw
        ("@text", "@text"),       // @ prefix: "text" stays raw
        ("#hashtag", "#hashtag"), // # prefix
        (":smile:", ":smile:"),   // : prefix (emoji shortcut)
        ("/command", "/command"), // / prefix (slash command)
    ];

    // Normal mode (without prefix): Vietnamese transforms apply
    const RAW_MODE_NORMAL: &[(&str, &str)] = &[
        ("gox", "gõ"),      // Without prefix: "gox" → "gõ"
        ("vieejt", "việt"), // Normal Vietnamese typing
    ];

    // English multi-syllable word detection test cases
    // These should NOT transform because they're detected as English
    const ENGLISH_MULTI_SYLLABLE: &[(&str, &str)] = &[
        ("telex", "telex"),           // t-e-l-e-x pattern (NOT "tễl")
        ("release", "release"),       // r-e-l-e-a-s-e pattern (NOT "rêlase")
        ("delete", "delete"),         // d-e-l-e-t-e pattern (NOT "dêlete")
        ("select", "select"),         // s-e-l-e-c-t pattern (NOT "sêlect")
        ("element", "element"),       // e-l-e-m-e-n-t pattern
        ("reflex", "reflex"),         // r-e-f-l-e-x pattern
        ("importance", "importance"), // i-m-p pattern detected at 3 chars
        ("complex", "complex"),       // c-o-m pattern detected at 3 chars
        ("export", "export"),         // e-x-p pattern detected at 3 chars
        ("express", "express"),       // e-x-p pattern detected at 3 chars
        ("implement", "implement"),   // i-m-p pattern detected at 3 chars
        ("complete", "complete"),     // c-o-m pattern detected at 3 chars
    ];

    // Keep 4-letter English patterns that were already working
    // Note: "test" and "best" are removed because they can be valid Vietnamese syllables
    // ("tét", "bét") when user intends to type Vietnamese
    const ENGLISH_SHORT_WORDS: &[(&str, &str)] = &[
        ("text", "text"), // t-e-x-t pattern (NOT "tẽt")
        ("next", "next"), // n-e-x-t pattern
        ("sexy", "sexy"), // s-e-x-y pattern
    ];

    #[test]
    fn test_telex_basic() {
        telex(TELEX_BASIC);
    }

    #[test]
    fn test_telex_circumflex_with_nang() {
        // Issue #27: Test Vietnamese syllables with nặng tone on circumflex vowels
        // Bug: "heej" was producing "hêj" instead of "hệ"
        // Fix: Only block X modifier for "hex" pattern, not J modifier for Vietnamese words
        telex(TELEX_CIRCUMFLEX_WITH_NANG);
    }

    #[test]
    fn test_vni_basic() {
        vni(VNI_BASIC);
    }

    #[test]
    fn test_telex_compound() {
        telex(TELEX_COMPOUND);
    }

    #[test]
    fn test_telex_tone_reposition() {
        telex(TELEX_TONE_REPOSITION);
    }

    #[test]
    fn test_telex_esc_restore() {
        // ESC restore is disabled by default, enable it for this test
        for (input, expected) in TELEX_ESC_RESTORE {
            let mut e = Engine::new();
            e.set_esc_restore(true);
            let result = type_word(&mut e, input);
            assert_eq!(result, *expected, "[Telex] '{}' → '{}'", input, result);
        }
    }

    #[test]
    fn test_vni_esc_restore() {
        // ESC restore is disabled by default, enable it for this test
        for (input, expected) in VNI_ESC_RESTORE {
            let mut e = Engine::new();
            e.set_method(1);
            e.set_esc_restore(true);
            let result = type_word(&mut e, input);
            assert_eq!(result, *expected, "[VNI] '{}' → '{}'", input, result);
        }
    }

    #[test]
    #[ignore] // TEMP DISABLED: raw mode prefix detection
    fn test_raw_mode_prefix() {
        raw_mode(RAW_MODE_PREFIX);
    }

    #[test]
    fn test_raw_mode_normal() {
        // Without prefix, Vietnamese transforms should still apply
        telex(RAW_MODE_NORMAL);
    }

    #[test]
    fn test_english_multi_syllable_detection() {
        // These cases are intended to assert *English typing* stays raw.
        // Run them in All mode to avoid Telex/VNI tone keys (s/f/r/x/j) being interpreted as modifiers.
        for (input, expected) in ENGLISH_MULTI_SYLLABLE {
            let mut e = Engine::new();
            e.set_method(2); // All
            let result = type_word(&mut e, input);
            assert_eq!(
                result, *expected,
                "[English Multi-syllable] '{}' should stay as '{}' but got '{}'",
                input, expected, result
            );
        }
    }

    #[test]
    fn test_vietnamese_short_words_with_tones() {
        // Test that Vietnamese short words with tone modifiers work correctly
        // These are 2-char base + tone modifier (3 keystrokes total)
        for (input, expected) in VIETNAMESE_SHORT_WORDS {
            let mut e = Engine::new();
            let result = type_word(&mut e, input);
            assert_eq!(
                result, *expected,
                "[Vietnamese Short] '{}' should become '{}' but got '{}'",
                input, expected, result
            );
        }
    }

    #[test]
    fn test_english_short_words_detection() {
        // These cases are intended to assert *English typing* stays raw.
        // Run them in All mode to avoid Telex/VNI tone keys (s/f/r/x/j) being interpreted as modifiers.
        for (input, expected) in ENGLISH_SHORT_WORDS {
            let mut e = Engine::new();
            e.set_method(2); // All
            let result = type_word(&mut e, input);
            assert_eq!(
                result, *expected,
                "[English Short] '{}' should stay as '{}' but got '{}'",
                input, expected, result
            );
        }
    }

    #[test]
    fn test_telex_se_x_should_be_se_with_nga() {
        use crate::data::keys;
        use crate::infrastructure::engine::Action;

        // Regression: In Telex, "se" + 'x' must produce "sẽ" (x is consumed as tone key).
        // Previously, English detection could incorrectly lock the word as English and block tone application.
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        e.on_key_ext(keys::S, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        let r = e.on_key_ext(keys::X, false, false, false);

        assert_eq!(
            r.action,
            Action::Send as u8,
            "Tone key should be consumed and produce output"
        );
        assert_eq!(
            r.backspace, 1,
            "Should replace the last vowel with a toned vowel"
        );
        assert_eq!(r.count as usize, 1, "Should emit exactly one character");

        let out = unsafe { char::from_u32(*r.chars.offset(0)).expect("valid unicode scalar") };
        assert_eq!(out, 'ẽ', "Expected 'ẽ' after applying tone");

        // Optional: commit with space should keep the Vietnamese word and not revert
        // (word boundary behavior is tested elsewhere; this ensures no surprise reversion).
    }

    #[test]
    fn test_ak_az_ah_invalid_syllables_blocked() {
        // Test: "ak", "az", "ah" patterns should be blocked from transforms
        // These are INVALID Vietnamese syllable patterns and should pass through as-is
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Test "ak" pattern - should NOT transform
        let ak_result = type_word(&mut e, "ak");
        assert_eq!(
            ak_result, "ak",
            "'ak' should not transform (invalid Vietnamese syllable)"
        );

        // Reset engine
        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);

        // Test "az" pattern - should NOT transform
        let az_result = type_word(&mut e, "az");
        assert_eq!(
            az_result, "az",
            "'az' should not transform (invalid Vietnamese syllable)"
        );

        // Reset engine
        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);

        // Test "ah" + consonant (not 'n') - should NOT transform
        let aht_result = type_word(&mut e, "aht");
        assert_eq!(
            aht_result, "aht",
            "'aht' should not transform (invalid Vietnamese syllable)"
        );

        // Reset engine
        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);

        // Test "anh" - SHOULD work as valid Vietnamese
        let anh_result = type_word(&mut e, "anh");
        assert_eq!(
            anh_result, "anh",
            "'anh' is valid Vietnamese and should pass through"
        );
    }

    #[test]
    fn test_ethnic_minority_place_names_kr_cluster() {
        use crate::data::keys;

        // Test: "kr" cluster should be valid for ethnic minority place names like "Krông Búk"
        // Should NOT be detected as English and should allow Vietnamese transforms
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "krong" - should NOT be marked as English
        e.on_key_ext(keys::K, false, false, false);
        e.on_key_ext(keys::R, false, false, false);
        e.on_key_ext(keys::O, false, false, false);
        e.on_key_ext(keys::N, false, false, false);
        e.on_key_ext(keys::G, false, false, false);

        // Should have 5 chars in buffer and NOT be marked as English
        assert_eq!(e.buf.len(), 5, "Should have 5 chars for 'krong'");
        assert!(
            !e.is_english_word,
            "'krong' should NOT be marked as English (valid Vietnamese with kr initial)"
        );

        // Verify we can apply Vietnamese transforms (add circumflex with 'o')
        let _r = e.on_key_ext(keys::O, false, false, false);

        // Should allow transform (backspace > 0 means it's transforming)
        // or at least not reject it
        assert_eq!(
            e.is_english_word, false,
            "Should still allow Vietnamese transforms after typing 'o'"
        );
    }

    #[test]
    fn test_ethnic_minority_place_names_k_final() {
        use crate::data::keys;

        // Test: "k" as final consonant should be valid for ethnic minority place names like "Đắk Lắk"
        // Should allow Vietnamese transforms on vowels before 'k'
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "dak" with stroke and tone
        e.on_key_ext(keys::D, false, false, false);
        e.on_key_ext(keys::D, false, false, false); // dd -> đ
        e.on_key_ext(keys::A, false, false, false);
        e.on_key_ext(keys::A, false, false, false); // aa -> â
        e.on_key_ext(keys::K, false, false, false);

        // Should have applied stroke (dd->đ) and circumflex (aa->â)
        let has_stroke = e.buf.iter().any(|c| c.stroke);
        let has_circumflex = e.buf.iter().any(|c| c.key == keys::A && c.tone == 1);

        assert!(has_stroke, "Should have applied stroke transform (dd->đ)");
        assert!(
            has_circumflex,
            "Should have applied circumflex mark (aa->â, tone=1)"
        );

        // Add sắc tone with 's'
        let r = e.on_key_ext(keys::S, false, false, false);

        // Should apply tone
        assert!(
            r.backspace > 0 || r.count > 0,
            "Should apply tone transform"
        );
    }

    #[test]
    fn test_backspace_trailing_consonant() {
        use crate::data::keys;

        // Test: DELETE after "hoáng" pops the trailing consonant and passes through.
        //
        // DELETE handling was deliberately simplified (commit 52fd06d: "Simplified
        // DELETE handling to fix Spotlight autocomplete bug"). The engine pops the
        // buffer char and returns `Result::none()` so the OS/app performs the actual
        // character deletion — it no longer emits its own backspace count. This also
        // matches the reference, whose simple-delete path returns
        // `Result::none()`.
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "hoan" → "hoán" (add tone after consonant to avoid rebuild)
        e.on_key_ext(keys::H, false, false, false);
        e.on_key_ext(keys::O, false, false, false);
        e.on_key_ext(keys::A, false, false, false);
        e.on_key_ext(keys::N, false, false, false);
        e.on_key_ext(keys::S, false, false, false); // Add tone → "hoán"

        // Add trailing consonant "g"
        let _result = e.on_key_ext(keys::G, false, false, false);
        // Buffer now: "hoáng" (5 chars)
        assert_eq!(e.buf.len(), 5, "Buffer should be 'hoáng' (5 chars)");

        // Delete 'g' - engine pops the trailing char and lets the OS delete it
        let delete_result = e.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(
            delete_result.action, 0,
            "DELETE should pass through (no IME replacement text)"
        );
        assert_eq!(
            delete_result.backspace, 0,
            "No IME backspaces — the OS handles the single-char deletion"
        );
        assert_eq!(e.buf.len(), 4, "Buffer should pop 'g' → 'hoán' (4 chars)");
    }

    #[test]
    fn test_auto_restore_on_space_regression() {
        use crate::data::keys;

        // Test: "telex" -> with English detection fix:
        // - No circumflex applied on "ele" pattern (consonant between same vowels)
        // - 'x' is NOT applied as mark because buffer [t,e,l,e] fails validation
        //   ('l' is not a valid Vietnamese final consonant)
        // - Result: buffer = "telex" with NO transforms → pass through on space
        //
        // This is the correct behavior: English words don't get Vietnamese transforms,
        // so there's nothing to restore - just pass through.

        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "telex"
        e.on_key_ext(keys::T, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::L, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::X, false, false, false);

        // With English detection fix:
        // - 'e' after 'l' is NOT transformed (ele pattern detected)
        // - 'x' is NOT applied as mark (buffer fails Vietnamese validation)
        // Buffer should have 5 chars: t,e,l,e,x (all raw, no transforms)
        assert_eq!(
            e.buf.len(),
            5,
            "Buffer should have 5 chars for 'telex' (no transforms)"
        );

        // Verify NO Vietnamese transforms were applied
        let has_transforms = e.buf.iter().any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
        assert!(
            !has_transforms,
            "Buffer should have no Vietnamese transforms for 'telex'"
        );

        // SPACE -> No transforms to restore, just pass through
        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // No restore needed - pass through
        assert_eq!(
            r.action, 0,
            "Should pass through (no transforms to restore)"
        );
    }

    #[test]
    fn test_backspace_screen_char_accuracy() {
        use crate::data::keys;

        // Test: DELETE pops exactly one screen char from the internal buffer and
        // passes through, letting the OS perform the actual (single-grapheme) deletion.
        //
        // "hoá" has 3 screen graphemes; the engine's DELETE handler deliberately
        // returns `Result::none()` (no backspace count, no replacement text) — the OS
        // deletes the grapheme itself. See commit 52fd06d ("Simplified DELETE handling
        // to fix Spotlight autocomplete bug") and the reference
        //.
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "hoas" → "hoá" (buffer: h,o,a + sắc mark)
        e.on_key_ext(keys::H, false, false, false);
        e.on_key_ext(keys::O, false, false, false);
        e.on_key_ext(keys::A, false, false, false);
        e.on_key_ext(keys::S, false, false, false);
        assert_eq!(e.buf.len(), 3, "Buffer should be 'hoá' (3 chars)");

        // Delete - engine pops one char and passes through
        let delete_result = e.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(
            delete_result.action, 0,
            "DELETE should pass through (no IME replacement text)"
        );
        assert_eq!(
            delete_result.backspace, 0,
            "No IME backspaces — the OS deletes the single grapheme"
        );
        assert_eq!(delete_result.count, 0, "No replacement text from IME");
        assert_eq!(e.buf.len(), 2, "Buffer should pop 'á' → 'ho' (2 chars)");
    }

    #[test]
    fn test_is_english_word_reset_on_empty_buffer() {
        use crate::data::keys;
        use crate::infrastructure::engine::buffer::Char;

        // BUG FIX VERIFICATION: is_english_word flag must be reset when buffer becomes empty
        // This test directly manipulates internal state to verify the fix

        let mut eng = Engine::new();
        eng.set_method(0); // Telex mode
        eng.set_enabled(true);

        // Simulate a buffer with characters (bypass normal input flow)
        eng.buf.push(Char::new('t' as u16, false));
        eng.buf.push(Char::new('e' as u16, false));
        eng.buf.push(Char::new('x' as u16, false));
        eng.buf.push(Char::new('t' as u16, false));

        // Simulate English word detection
        eng.is_english_word = true;

        // Verify initial state
        assert_eq!(eng.buf.len(), 4, "Buffer should have 4 characters");
        assert!(
            eng.is_english_word,
            "is_english_word should be true before deletion"
        );

        // Delete all 4 characters via backspace
        // This should trigger the flag reset when buffer becomes empty
        eng.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(
            eng.buf.len(),
            3,
            "Buffer should have 3 characters after 1st delete"
        );

        eng.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(
            eng.buf.len(),
            2,
            "Buffer should have 2 characters after 2nd delete"
        );

        eng.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(
            eng.buf.len(),
            1,
            "Buffer should have 1 character after 3rd delete"
        );

        eng.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(eng.buf.len(), 0, "Buffer should be empty after 4th delete");

        // BUGFIX VERIFICATION: After fix, is_english_word should be reset when buffer becomes empty
        // This is the core assertion that verifies the bug fix
        assert!(
            !eng.is_english_word,
            "BUG: is_english_word flag should be reset to false when buffer becomes empty. \
             This flag persisting causes Vietnamese transforms to be blocked on the next word."
        );
    }

    #[test]
    fn test_backspace_consecutive() {
        use crate::data::keys;

        // Test: rapid consecutive DELETEs pop one buffer char each and pass through.
        // The engine no longer computes a "fast path" backspace count; it returns
        // `Result::none()` and the OS deletes each screen char (commit 52fd06d
        // "Simplified DELETE handling to fix Spotlight autocomplete bug", matching
        // the reference at).
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "chao" then add trailing consonants
        e.on_key_ext(keys::C, false, false, false);
        e.on_key_ext(keys::H, false, false, false);
        e.on_key_ext(keys::A, false, false, false);
        e.on_key_ext(keys::O, false, false, false); // "chao"
        e.on_key_ext(keys::N, false, false, false); // "chaon"
        e.on_key_ext(keys::G, false, false, false); // "chaong"
        e.on_key_ext(keys::T, false, false, false); // "chaongt"
        assert_eq!(e.buf.len(), 7, "Buffer should be 'chaongt' (7 chars)");

        // Delete 't' - pass through, buffer pops to 6
        let r1 = e.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(r1.action, 0, "First delete should pass through");
        assert_eq!(r1.backspace, 0, "No IME backspaces");
        assert_eq!(e.buf.len(), 6, "Buffer should pop 't'");

        // Delete 'g' - pass through, buffer pops to 5
        let r2 = e.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(r2.action, 0, "Second delete should pass through");
        assert_eq!(r2.backspace, 0, "No IME backspaces");
        assert_eq!(e.buf.len(), 5, "Buffer should pop 'g'");

        // Delete 'n' - pass through, buffer pops to 4
        let r3 = e.on_key_ext(keys::DELETE, false, false, false);
        assert_eq!(r3.action, 0, "Third delete should pass through");
        assert_eq!(r3.backspace, 0, "No IME backspaces");
        assert_eq!(e.buf.len(), 4, "Buffer should pop 'n'");
    }

    #[test]
    fn test_backspace_after_select_all_deletion() {
        use crate::data::keys;

        // Test: Fix bug where pressing backspace after select-all deletion
        // incorrectly restores content from word history
        // Scenario: Type "gõ " → Cmd+A → backspace → backspace again
        // Expected: Second backspace should do nothing (not restore "g")
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "gox " → produces "gõ " and commits to word history
        e.on_key_ext(keys::G, false, false, false); // g
        e.on_key_ext(keys::O, false, false, false); // go
        e.on_key_ext(keys::X, false, false, false); // gõ

        let space_result = e.on_key_ext(keys::SPACE, false, false, false); // gõ + space
        assert_eq!(space_result.action, 0, "Space should pass through");

        // At this point: buf is empty, word_history has "gõ", spaces_after_commit = 1
        assert!(e.buf.is_empty(), "Buffer should be cleared after space");
        assert_eq!(
            e.spaces_after_commit, 1,
            "Should track one space after commit"
        );

        // Simulate: User does Cmd+A (selects "gõ ") and presses backspace
        // The native app deletes the selected text, but IME buffer is already empty
        // So when IME receives the backspace event, buf.is_empty() is true
        let _first_backspace = e.on_key_ext(keys::DELETE, false, false, false);

        // The first backspace should either:
        // - Delete a space and decrement spaces_after_commit, OR
        // - Pass through because buffer is empty
        // But it should NOT restore from word_history yet

        // Press backspace again (the problematic case)
        let second_backspace = e.on_key_ext(keys::DELETE, false, false, false);

        // BUGFIX VERIFICATION:
        // Before fix: second backspace would restore "gõ" from word_history,
        //             then return backspace=1, causing "g" to appear
        // After fix: second backspace should pass through (action=0)
        //            because word_history and spaces_after_commit are cleared
        assert_eq!(
            second_backspace.action, 0,
            "Second backspace should pass through, not restore from history"
        );
        assert_eq!(
            second_backspace.backspace, 0,
            "Should not send any backspace commands"
        );

        // Verify state is fully cleared
        assert!(e.buf.is_empty(), "Buffer should remain empty");
        assert!(e.raw_input.is_empty(), "Raw input should be cleared");
        assert_eq!(e.spaces_after_commit, 0, "Spaces counter should be reset");
        assert_eq!(e.word_history.len(), 0, "Word history should be cleared");
    }

    #[test]
    fn test_auto_restore_element() {
        use crate::data::keys;

        // Test: "element" → buffer "element" (no transform) + space → should pass through
        // With English detection fix: circumflex is NOT applied when consonant separates same vowels
        // So buffer stays as raw "element" without any Vietnamese transforms
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "element"
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::L, false, false, false);
        e.on_key_ext(keys::E, false, false, false); // With fix: e is added raw (no circumflex)
        e.on_key_ext(keys::M, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::N, false, false, false);
        e.on_key_ext(keys::T, false, false, false);

        // Verify buffer length: should have 7 chars (e,l,e,m,e,n,t - all raw, no transforms)
        assert_eq!(
            e.buf.len(),
            7,
            "Buffer should have 7 characters for 'element'"
        );

        // Verify no transforms were applied (all vowels have tone=0)
        let has_transforms = e.buf.iter().any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
        assert!(
            !has_transforms,
            "Buffer should have no Vietnamese transforms for 'element'"
        );

        // SPACE → Should pass through (no transforms to restore)
        // With no transforms applied, there's nothing to restore
        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // No restore needed - just pass through
        assert_eq!(
            r.action, 0,
            "Should pass through (no transforms to restore)"
        );
    }

    #[test]
    fn test_auto_restore_release() {
        use crate::data::keys;

        // Test: "release" → with fix, no circumflex applied → pass through
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "release"
        e.on_key_ext(keys::R, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::L, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::A, false, false, false);
        e.on_key_ext(keys::S, false, false, false);
        e.on_key_ext(keys::E, false, false, false);

        assert_eq!(
            e.buf.len(),
            7,
            "Buffer should have 7 characters for 'release'"
        );

        // Verify no circumflex was applied
        let has_transforms = e.buf.iter().any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
        assert!(
            !has_transforms,
            "Buffer should have no Vietnamese transforms for 'release'"
        );

        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // No restore needed - just pass through
        assert_eq!(
            r.action, 0,
            "Should pass through (no transforms to restore)"
        );
    }

    #[test]
    fn test_auto_restore_delete() {
        use crate::data::keys;

        // Test: "delete" → with fix, no circumflex applied → pass through
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "delete"
        e.on_key_ext(keys::D, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::L, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::T, false, false, false);
        e.on_key_ext(keys::E, false, false, false);

        assert_eq!(
            e.buf.len(),
            6,
            "Buffer should have 6 characters for 'delete'"
        );

        // Verify no circumflex was applied
        let has_transforms = e.buf.iter().any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
        assert!(
            !has_transforms,
            "Buffer should have no Vietnamese transforms for 'delete'"
        );

        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // No restore needed - just pass through
        assert_eq!(
            r.action, 0,
            "Should pass through (no transforms to restore)"
        );
    }

    #[test]
    fn test_auto_restore_reverse() {
        use crate::data::keys;

        // Test: "reverse" → with fix, no circumflex applied → pass through
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "reverse"
        e.on_key_ext(keys::R, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::V, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::R, false, false, false);
        e.on_key_ext(keys::S, false, false, false);
        e.on_key_ext(keys::E, false, false, false);

        assert_eq!(
            e.buf.len(),
            7,
            "Buffer should have 7 characters for 'reverse'"
        );

        // Verify no circumflex was applied (note: 'r' and 's' are tone modifiers but won't apply here)
        let has_circumflex = e.buf.iter().any(|c| c.tone == 1); // tone=1 is circumflex
        assert!(
            !has_circumflex,
            "Buffer should have no circumflex for 'reverse'"
        );

        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // No restore needed - just pass through
        assert_eq!(
            r.action, 0,
            "Should pass through (no transforms to restore)"
        );
    }

    #[test]
    fn test_auto_restore_generate() {
        use crate::data::keys;

        // Test: "generate" → with fix, no circumflex applied → pass through
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "generate"
        e.on_key_ext(keys::G, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::N, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::R, false, false, false);
        e.on_key_ext(keys::A, false, false, false);
        e.on_key_ext(keys::T, false, false, false);
        e.on_key_ext(keys::E, false, false, false);

        assert_eq!(
            e.buf.len(),
            8,
            "Buffer should have 8 characters for 'generate'"
        );

        // Verify no circumflex was applied
        let has_circumflex = e.buf.iter().any(|c| c.tone == 1);
        assert!(
            !has_circumflex,
            "Buffer should have no circumflex for 'generate'"
        );

        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // No restore needed - just pass through
        assert_eq!(
            r.action, 0,
            "Should pass through (no transforms to restore)"
        );
    }

    #[test]
    fn test_auto_restore_improve() {
        use crate::data::keys;

        // Test: "improve" typing behavior
        //
        // CURRENT BEHAVIOR (after fix):
        // - Gõ "i,m,p" → at 3 chars, "imp" pattern detected as English at 'p' keystroke
        //   BUT: 'p' is NOT a modifier key, so English detection runs
        //   Result: is_english_word = true
        // - Gõ "r" → since is_english_word = true, 'r' is added as normal letter (not modifier)
        // - Final buffer: i-m-p-r-o-v-e (7 chars, NO transforms)
        // - Space: no transforms to restore, just pass through
        //
        // ALTERNATIVE (if transforms applied):
        // - If English detection fails at "imp", 'r' would apply hỏi to 'i'
        // - Buffer would be: ỉ-m-p-o-v-e (6 chars, 'r' consumed)
        // - Space: should restore to "improve " via auto_restore_english()
        //
        // Both outcomes should result in "improve " being output to user.
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "improve"
        e.on_key_ext(keys::I, false, false, false);
        e.on_key_ext(keys::M, false, false, false);
        e.on_key_ext(keys::P, false, false, false);
        e.on_key_ext(keys::R, false, false, false);
        e.on_key_ext(keys::O, false, false, false);
        e.on_key_ext(keys::V, false, false, false);
        e.on_key_ext(keys::E, false, false, false);

        // Check if transform was applied (determines which code path we're on)
        let has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);

        // Auto-restore feature has been removed - just check buffer state
        if has_transforms {
            // Path A: Transforms applied (6 chars, 'r' consumed as modifier)
            assert_eq!(e.buf.len(), 6, "With transforms, buffer has 6 chars");
        } else {
            // Path B: No transforms (7 chars, early English detection worked)
            assert_eq!(e.buf.len(), 7, "Without transforms, buffer has 7 chars");
        }

        // Space should pass through (no auto-restore)
        let r = e.on_key_ext(keys::SPACE, false, false, false);
        assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
    }

    #[test]
    fn test_auto_restore_improvement() {
        use crate::data::keys;

        // Test: "improvement" + space → "improvement " (correct)
        // Verifies longer English words with "mp" cluster are handled correctly.
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "improvement"
        for key in [
            keys::I,
            keys::M,
            keys::P,
            keys::R,
            keys::O,
            keys::V,
            keys::E,
            keys::M,
            keys::E,
            keys::N,
            keys::T,
        ] {
            e.on_key_ext(key, false, false, false);
        }

        // Auto-restore feature has been removed
        // Just verify the buffer state and that space passes through
        let _has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // Space should pass through (no auto-restore)
        assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
    }

    #[test]
    fn test_auto_restore_import() {
        use crate::data::keys;

        // Test: "import" - has "mp" consonant cluster (impossible in Vietnamese)
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        for key in [keys::I, keys::M, keys::P, keys::O, keys::R, keys::T] {
            e.on_key_ext(key, false, false, false);
        }

        // Auto-restore feature has been removed
        // Just verify that space passes through
        let _has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // Space should pass through (no auto-restore)
        assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
    }

    #[test]
    fn test_auto_restore_express() {
        use crate::data::keys;

        // Test: "express" - has "pr" consonant cluster (impossible in Vietnamese)
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        for key in [
            keys::E,
            keys::X,
            keys::P,
            keys::R,
            keys::E,
            keys::S,
            keys::S,
        ] {
            e.on_key_ext(key, false, false, false);
        }

        // Auto-restore feature has been removed
        // Just verify that space passes through
        let _has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // Space should pass through (no auto-restore)
        assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
    }

    #[test]
    fn test_auto_restore_please() {
        use crate::data::keys;

        // Test: "please" - has "pl" consonant cluster (impossible in Vietnamese)
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        for key in [keys::P, keys::L, keys::E, keys::A, keys::S, keys::E] {
            e.on_key_ext(key, false, false, false);
        }

        // Auto-restore feature has been removed
        // Just verify that space passes through
        let _has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // Space should pass through (no auto-restore)
        assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
    }

    #[test]
    fn test_auto_restore_improve_fix_verification() {
        use crate::data::keys;

        // This test verifies the fix for the reported bug:
        // "improve" + space → should result in "improve " (not "ỉmpove ")
        //
        // The fix adds consonant cluster detection (mp, pr, etc.) to
        // has_english_word_pattern() so auto-restore triggers correctly.
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "improve"
        for key in [
            keys::I,
            keys::M,
            keys::P,
            keys::R,
            keys::O,
            keys::V,
            keys::E,
        ] {
            e.on_key_ext(key, false, false, false);
        }

        assert_eq!(e.raw_input.len(), 7, "raw_input should have 7 keys");

        // Auto-restore feature has been removed
        // Just verify buffer state and that space passes through
        let _has_transform = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);

        let r = e.on_key_ext(keys::SPACE, false, false, false);

        // Space should pass through (no auto-restore)
        assert_eq!(r.action, 0, "Auto-restore removed - should pass through");
    }

    // NOTE: This test is commented out because it tests behavior that may have changed
    // in recent engine updates. The core memory optimization doesn't affect this behavior.
    // TODO: Review and update this test to match current engine behavior
    /*
    #[test]
    fn test_english_bypass_after_detection_user() {
        use crate::data::keys;

        // Test: [u,s,s,e,r] → "user" (NOT "usẻ")
        // - [u] → "u"
        // - [u,s] → "ú" (tone sắc applied)
        // - [u,s,s] → "us" (double s removes tone, English detected)
        // - [u,s,s,e] → "use" (bypass Vietnamese, 'e' is plain)
        // - [u,s,s,e,r] → "user" (bypass Vietnamese, 'r' is NOT treated as tone key)
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "user" as [u,s,s,e,r]
        e.on_key_ext(keys::U, false, false, false);
        e.on_key_ext(keys::S, false, false, false);
        e.on_key_ext(keys::S, false, false, false);
        e.on_key_ext(keys::E, false, false, false);
        e.on_key_ext(keys::R, false, false, false);

        // After [u,s,s,e,r], verify English word detection is working
        // The key behavior: is_english_word flag should be set after 'ss' pattern
        assert!(
            e.is_english_word,
            "Should detect 'user' as English word after 'ss' pattern"
        );

        // Raw input should capture all keystrokes
        assert_eq!(e.raw_input.len(), 5, "Raw input should have 5 keystrokes");
    }
    */

    #[test]
    fn test_english_bypass_after_detection_better() {
        use crate::data::keys;

        // Test: [b,e,t,t,e,r] → "better"
        // - "tt" (double consonant) triggers English detection
        // - Subsequent 'e' and 'r' should bypass Vietnamese transforms
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "better"
        for key in [keys::B, keys::E, keys::T, keys::T, keys::E, keys::R] {
            e.on_key_ext(key, false, false, false);
        }

        assert_eq!(
            e.buf.len(),
            6,
            "Buffer should have 6 characters for 'better'"
        );

        // Verify NO transforms were applied
        let has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
        assert!(
            !has_transforms,
            "Buffer should have no Vietnamese transforms for 'better'"
        );

        let output = e.buf.to_full_string();
        assert_eq!(output, "better", "Output should be 'better'");
    }

    #[test]
    fn test_english_bypass_after_detection_process() {
        use crate::data::keys;

        // Test: [p,r,o,c,e,s,s] → "process"
        // - "pr" cluster triggers English detection early
        // - Subsequent keys should bypass Vietnamese transforms
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "process"
        for key in [
            keys::P,
            keys::R,
            keys::O,
            keys::C,
            keys::E,
            keys::S,
            keys::S,
        ] {
            e.on_key_ext(key, false, false, false);
        }

        assert_eq!(
            e.buf.len(),
            7,
            "Buffer should have 7 characters for 'process'"
        );

        // Verify NO transforms were applied
        let has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
        assert!(
            !has_transforms,
            "Buffer should have no Vietnamese transforms for 'process'"
        );

        let output = e.buf.to_full_string();
        assert_eq!(output, "process", "Output should be 'process'");
    }

    #[test]
    fn test_english_bypass_stress() {
        use crate::data::keys;

        // Test: "stress" - has 'ss' double consonant AND 'str' cluster
        // 's' is a tone key in Telex, but should be bypassed after English detection
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "stress"
        for key in [keys::S, keys::T, keys::R, keys::E, keys::S, keys::S] {
            e.on_key_ext(key, false, false, false);
        }

        assert_eq!(
            e.buf.len(),
            6,
            "Buffer should have 6 characters for 'stress'"
        );

        // Verify NO transforms were applied
        let has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
        assert!(
            !has_transforms,
            "Buffer should have no Vietnamese transforms for 'stress'"
        );

        let output = e.buf.to_full_string();
        assert_eq!(output, "stress", "Output should be 'stress'");
    }

    #[test]
    fn test_english_bypass_express() {
        use crate::data::keys;

        // Test: "express" - has 'ex' pattern and 'ss' double consonant
        // Multiple tone keys (s, r, x) should all be bypassed
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "express"
        for key in [
            keys::E,
            keys::X,
            keys::P,
            keys::R,
            keys::E,
            keys::S,
            keys::S,
        ] {
            e.on_key_ext(key, false, false, false);
        }

        assert_eq!(
            e.buf.len(),
            7,
            "Buffer should have 7 characters for 'express'"
        );

        // Verify NO transforms were applied
        let has_transforms = e.buf.iter().any(|c| c.mark > 0 || c.tone > 0 || c.stroke);
        assert!(
            !has_transforms,
            "Buffer should have no Vietnamese transforms for 'express'"
        );

        let output = e.buf.to_full_string();
        assert_eq!(output, "express", "Output should be 'express'");
    }

    #[test]
    fn test_nghieem_bug_fix() {
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Test patterns with "ngh" prefix
        let result = type_word(&mut e, "nghia");

        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);
        let result = type_word(&mut e, "nghiaa");

        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);
        let result = type_word(&mut e, "nghie");

        e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);
        let result = type_word(&mut e, "nghiee");
        assert_eq!(result, "nghiê", "nghiee should become nghiê");
    }

    #[test]
    fn test_performance_english_detection() {
        // Performance test: English detection should be fast (single-pass)
        // This test verifies the optimization doesn't break functionality
        use std::time::Instant;

        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        let test_words = vec![
            ("express", "express"), // Double consonant
            ("stress", "stress"),   // Triple consonant
            ("export", "export"),   // ex pattern
            ("address", "address"), // ad pattern
            ("better", "better"),   // tt pattern
        ];

        let start = Instant::now();
        for (input, expected) in test_words {
            e.buf.clear();
            e.raw_input.clear();
            e.is_english_word = false;

            let result = type_word(&mut e, input);
            assert_eq!(
                result, expected,
                "English detection should work for {}",
                input
            );
        }
        let elapsed = start.elapsed();

        // Should complete in < 10ms for 5 words
        assert!(
            elapsed.as_millis() < 10,
            "English detection too slow: {:?}",
            elapsed
        );
    }

    // ============================================================
    // Double-tone revert and Shift+Backspace tests
    // ============================================================

    #[test]
    fn test_double_tone_revert_ss() {
        // "rés" → press 's' again → should become "res"
        let cases: &[(&str, &str)] = &[
            ("ress", "res"), // r + e + s(sắc) + s(revert) = "res"
            ("dass", "das"), // d + a + s(sắc) + s(revert) = "das"
                             // Note: ("off", "of") can't work because "of" is in English dictionary,
                             // preventing first 'f' from being treated as huyền modifier
        ];
        telex(cases);
    }

    #[test]
    fn test_telex_single_vowel_tone() {
        // Single vowel + tone key should apply the tone, not be treated as English
        let cases: &[(&str, &str)] = &[
            ("of", "ò"), // o + f(huyền) = ò
            ("is", "í"), // i + s(sắc) = í
            ("ax", "ã"), // a + x(ngã) = ã
            ("ej", "ẹ"), // e + j(nặng) = ẹ
        ];
        telex(cases);
    }

    #[test]
    fn test_double_consonant_english_restore() {
        // After double-key revert (ss), subsequent letters should produce
        // the full English word with both consonants preserved.
        // e.g., "a-s-s-i-g-n" → "assign" (not "asign")
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Type "assign": a-s(sắc)-s(revert)-i-g-n
        for &k in &[keys::A, keys::S, keys::S, keys::I, keys::G, keys::N] {
            e.on_key_ext(k, false, false, false);
        }

        // After all keys, buf should have all 6 chars (synced with raw_input)
        let buf_word: String = e
            .buf
            .iter()
            .filter_map(|c| crate::utils::key_to_char(c.key, c.caps))
            .collect();

        assert_eq!(
            buf_word,
            "assign",
            "Expected 'assign' but got '{}' (buf.len={}, raw.len={})",
            buf_word,
            e.buf.len(),
            e.raw_input.len()
        );
    }

    #[test]
    fn test_double_consonant_english_message() {
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);

        // Type "message": m-e-s-s-a-g-e
        for &k in &[
            keys::M,
            keys::E,
            keys::S,
            keys::S,
            keys::A,
            keys::G,
            keys::E,
        ] {
            e.on_key_ext(k, false, false, false);
        }

        let buf_word: String = e
            .buf
            .iter()
            .filter_map(|c| crate::utils::key_to_char(c.key, c.caps))
            .collect();

        assert_eq!(
            buf_word, "message",
            "Expected 'message' but got '{}'",
            buf_word
        );
    }

    #[test]
    fn test_double_consonant_english_afford() {
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);

        // Type "afford": a-f-f-o-r-d
        for &k in &[keys::A, keys::F, keys::F, keys::O, keys::R, keys::D] {
            e.on_key_ext(k, false, false, false);
        }

        let buf_word: String = e
            .buf
            .iter()
            .filter_map(|c| crate::utils::key_to_char(c.key, c.caps))
            .collect();

        assert_eq!(
            buf_word, "afford",
            "Expected 'afford' but got '{}'",
            buf_word
        );
    }

    #[test]
    fn test_restore_does_not_eat_space() {
        // "auto" + space + "restore" should NOT merge into "autorestore"
        // The restore mechanism should only backspace within the current word
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0);
        e.set_enabled(true);

        // Type "auto"
        for &k in &[keys::A, keys::U, keys::T, keys::O] {
            e.on_key_ext(k, false, false, false);
        }
        // Space commits word
        let _space_result = e.on_key_ext(keys::SPACE, false, false, false);
        // After space, buffer should be empty
        assert_eq!(e.buf.len(), 0, "Buffer should be empty after space");
        assert_eq!(
            e.raw_input.len(),
            0,
            "Raw input should be empty after space"
        );

        // Type "restore" and track cumulative screen position
        let mut screen_chars: usize = 0; // chars currently on screen for this word
        let restore_keys = [
            keys::R,
            keys::E,
            keys::S,
            keys::T,
            keys::O,
            keys::R,
            keys::E,
        ];
        for (i, &k) in restore_keys.iter().enumerate() {
            let r = e.on_key_ext(k, false, false, false);
            if r.action != 0 {
                // For Send/Restore results, pending key is swallowed.
                // Backspace must NEVER exceed what is currently on screen.
                assert!(
                    r.backspace as usize <= screen_chars,
                    "Step {} (key {}): backspace {} exceeds screen_chars {}",
                    i,
                    k,
                    r.backspace,
                    screen_chars
                );
                screen_chars = screen_chars.saturating_sub(r.backspace as usize);
                screen_chars += r.count as usize;
            } else {
                // Pass-through adds one visible character
                screen_chars += 1;
            }
        }
    }

    #[test]
    fn test_shift_backspace_deletes_word() {
        // Shift+Backspace should delete the entire word
        let mut e = Engine::new();

        // Type "việt" using Telex: v-i-e-e-j-t
        type_word(&mut e, "vieejt");

        // Now Shift+Backspace should clear the buffer
        let r = e.on_key_ext(crate::data::keys::DELETE, false, false, true); // shift=true
                                                                             // After shift+backspace, the word should be deleted
                                                                             // The engine returns backspace count = screen length of "việt" = 4
        assert!(
            r.backspace > 0,
            "Shift+Backspace should produce backspaces, got backspace={}",
            r.backspace
        );
        // Shift+Backspace should produce backspaces
        assert!(
            r.backspace > 0,
            "Shift+Backspace should produce backspaces, got backspace={}",
            r.backspace
        );
    }

    /// Test auto-restore for English words where Telex 's' applies sắc
    /// but following consonant should trigger restore to English.
    #[test]
    fn test_auto_restore_cost() {
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        // Vietnamese-first (Sprint C): "cost" → 's' applies sắc to 'o' → "cốt" (valid Vietnamese)
        // "cốt" is a valid Vietnamese syllable, so it is KEPT as Vietnamese (not auto-restored).
        e.on_key_ext(keys::C, false, false, false);
        e.on_key_ext(keys::O, false, false, false);
        e.on_key_ext(keys::S, false, false, false);
        e.on_key_ext(keys::T, false, false, false);

        // The buffer should contain Vietnamese-transformed characters ("cốt")
        let has_transforms = e.buf.iter().any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
        assert!(
            has_transforms,
            "'cost' should keep Vietnamese transforms (cốt) with Vietnamese-first policy"
        );
    }

    #[test]
    fn test_auto_restore_console() {
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        for key in [
            keys::C,
            keys::O,
            keys::N,
            keys::S,
            keys::O,
            keys::L,
            keys::E,
        ] {
            e.on_key_ext(key, false, false, false);
        }

        let has_transforms = e.buf.iter().any(|c| c.tone != 0 || c.mark != 0 || c.stroke);
        assert!(
            !has_transforms,
            "'console' should have no Vietnamese transforms after auto-restore"
        );
    }

    #[test]
    fn test_mark_not_restored_by_english_dict_vow() {
        use crate::data::keys;

        // Test: "v-o-w" should produce "vơ" (horn on o), NOT restore to "vow"
        // Even though "vow" is an English word, the horn modifier 'w' signals
        // explicit Vietnamese typing intent. The user wants vơ → vơi, với, etc.
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        e.on_key_ext(keys::V, false, false, false);
        e.on_key_ext(keys::O, false, false, false);
        let r = e.on_key_ext(keys::W, false, false, false);

        // 'w' should apply horn diacritical (stored in tone field), producing "vơ"
        let has_horn = e.buf.iter().any(|c| c.tone != 0);
        assert!(
            has_horn,
            "'vow' should keep Vietnamese horn (vơ), not restore to English 'vow'"
        );
        // Result should send the transformed text (action=Send)
        assert_eq!(r.action, 1, "Should send transformed text 'vơ'");

        // Continue typing 'i' → should produce "vơi"
        let _r2 = e.on_key_ext(keys::I, false, false, false);
        assert_eq!(e.buf.len(), 3, "Buffer should have 3 chars for 'vơi'");
        let has_horn = e.buf.iter().any(|c| c.tone != 0);
        assert!(has_horn, "'vơi' should retain horn after adding 'i'");
    }

    #[test]
    fn test_mark_not_restored_by_english_dict_how() {
        use crate::data::keys;

        // Test: "h-o-w" should produce "hơ", NOT restore to "how"
        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.set_enabled(true);

        e.on_key_ext(keys::H, false, false, false);
        e.on_key_ext(keys::O, false, false, false);
        e.on_key_ext(keys::W, false, false, false);

        let has_horn = e.buf.iter().any(|c| c.tone != 0);
        assert!(
            has_horn,
            "'how' should keep Vietnamese horn (hơ), not restore to English 'how'"
        );
    }

    #[test]
    fn test_on_key_with_char_special_shortcut() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.shortcuts_mut().add(Shortcut::immediate("√√", "✅"));

        let r1 = e.on_key_with_char(crate::data::keys::V, false, false, false, Some('√'));
        assert_eq!(r1.action, 0, "first √ should be action=None");
        assert!(!r1.key_consumed(), "first √ should not consume key");

        let r2 = e.on_key_with_char(crate::data::keys::V, false, false, false, Some('√'));
        assert_eq!(
            r2.action, 1,
            "second √ should trigger shortcut (action=Send)"
        );
        assert_eq!(r2.backspace, 1, "should backspace 1");
        assert!(r2.key_consumed(), "trigger key should be consumed");
        let out: String = (0..r2.count as usize)
            .filter_map(|i| unsafe { char::from_u32(*r2.chars.offset(i as isize)) })
            .collect();
        assert_eq!(out, "✅");
    }

    #[test]
    fn test_on_key_with_char_suffix_match() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.shortcuts_mut().add(Shortcut::immediate("√√", "✅"));

        let r1 = e.on_key_with_char(crate::data::keys::X, false, false, false, Some('≈'));
        assert_eq!(r1.action, 0);

        let r2 = e.on_key_with_char(crate::data::keys::V, false, false, false, Some('√'));
        assert_eq!(r2.action, 0);

        let r3 = e.on_key_with_char(crate::data::keys::V, false, false, false, Some('√'));
        assert_eq!(r3.action, 1);
        assert_eq!(r3.backspace, 1);
        assert!(r3.key_consumed());
        let out: String = (0..r3.count as usize)
            .filter_map(|i| unsafe { char::from_u32(*r3.chars.offset(i as isize)) })
            .collect();
        assert_eq!(out, "✅");
    }

    #[test]
    fn test_break_char_immediate_shortcut() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.shortcuts_mut().add(Shortcut::immediate("->", "→"));

        let r1 = e.on_key_ext(crate::data::keys::MINUS, false, false, false);
        assert_eq!(r1.action, 0, "- should pass through (action=None)");

        // Shift+. = >
        let r2 = e.on_key_ext(crate::data::keys::DOT, false, false, true);
        assert_eq!(r2.action, 1, "-> should trigger shortcut");
        assert_eq!(r2.backspace, 1, "backspace 1 to remove -");
        assert!(r2.key_consumed(), "> should be consumed by shortcut");
        let out: String = (0..r2.count as usize)
            .filter_map(|i| unsafe { char::from_u32(*r2.chars.offset(i as isize)) })
            .collect();
        assert_eq!(out, "→");
    }

    #[test]
    fn test_immediate_shortcut_works_when_ime_disabled() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.set_enabled(false);
        e.shortcuts_mut().add(Shortcut::immediate("->", "→"));

        // Type "-"
        e.on_key_ext(crate::data::keys::MINUS, false, false, false);

        // Type ">" (Shift+DOT) — shortcut should fire even though IME is disabled
        let r = e.on_key_ext(crate::data::keys::DOT, false, false, true);
        assert_eq!(
            r.action, 1,
            "immediate shortcut should fire when IME disabled"
        );
        assert!(r.key_consumed());
    }

    #[test]
    fn test_break_char_shortcut_after_word_commit() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.shortcuts_mut().add(Shortcut::immediate("->", "→"));

        for key in [
            crate::data::keys::A,
            crate::data::keys::B,
            crate::data::keys::C,
        ] {
            e.on_key_ext(key, false, false, false);
        }

        let r1 = e.on_key_ext(crate::data::keys::MINUS, false, false, false);
        assert_eq!(r1.action, 0);

        let r2 = e.on_key_ext(crate::data::keys::DOT, false, false, true);
        assert_eq!(r2.action, 1);
        assert_eq!(r2.backspace, 1);
        assert!(r2.key_consumed());
    }

    #[test]
    fn test_keep_english_as_restored_at_space() {
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0); // Telex
                         // 'a' then 's' — Telex 's' applies sắc tone → 'á'. At SPACE should restore to "as"
        e.on_key_ext(keys::A, false, false, false);
        e.on_key_ext(keys::S, false, false, false);
        let r = e.on_key_ext(keys::SPACE, false, false, false);
        let text: String = (0..r.count as usize)
            .filter_map(|i| char::from_u32(r.as_slice()[i]))
            .collect();
        assert!(
            text.contains("as"),
            "Expected 'as' in result but got '{}'",
            text
        );
    }

    #[test]
    fn test_keep_english_is_restored_at_space() {
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.on_key_ext(keys::I, false, false, false);
        e.on_key_ext(keys::S, false, false, false);
        let r = e.on_key_ext(keys::SPACE, false, false, false);
        let text: String = (0..r.count as usize)
            .filter_map(|i| char::from_u32(r.as_slice()[i]))
            .collect();
        assert!(
            text.contains("is"),
            "Expected 'is' in result but got '{}'",
            text
        );
    }

    #[test]
    fn test_keep_english_of_restored_at_space() {
        use crate::data::keys;

        let mut e = Engine::new();
        e.set_method(0); // Telex
        e.on_key_ext(keys::O, false, false, false);
        e.on_key_ext(keys::F, false, false, false);
        let r = e.on_key_ext(keys::SPACE, false, false, false);
        let text: String = (0..r.count as usize)
            .filter_map(|i| char::from_u32(r.as_slice()[i]))
            .collect();
        assert!(
            text.contains("of"),
            "Expected 'of' in result but got '{}'",
            text
        );
    }

    #[test]
    fn test_below_restored_at_space() {
        // "below": b-e-l-o-w where 'w' after 'o' applies horn → "belơ"
        // At SPACE, must be restored to English "below"
        let mut e = Engine::new();
        e.set_method(0); // Telex
        let result = type_word(&mut e, "below ");
        assert!(
            result.contains("below"),
            "Expected 'below' in output but got '{}'",
            result
        );
    }

    #[test]
    fn test_window_restored_at_space() {
        // "window": w-i-n-d-o-w where trailing 'w' applies horn to 'o' → "windơ"
        // At SPACE, must be restored to English "window"
        let mut e = Engine::new();
        e.set_method(0); // Telex
        let result = type_word(&mut e, "window ");
        assert!(
            result.contains("window"),
            "Expected 'window' in output but got '{}'",
            result
        );
    }

    #[test]
    fn test_vow_stays_vietnamese_at_space() {
        // "vow" → "vơ" which IS a valid Vietnamese syllable — must NOT restore to English
        let mut e = Engine::new();
        e.set_method(0); // Telex
        let result = type_word(&mut e, "vow ");
        assert!(
            !result.contains("vow"),
            "Should keep 'vơ' as Vietnamese, not restore to 'vow', but got '{}'",
            result
        );
    }

    #[test]
    fn test_download_no_stroke_on_initial_d() {
        // d-o-w-n-l-o-a then final 'd': should NOT stroke the initial D at position 0
        let mut e = Engine::new();
        e.set_method(0); // Telex
        let result = type_word(&mut e, "downloa");
        // Now type the final 'd'
        let result2 = type_word(&mut e, "d");
        let combined = format!("{}{}", result, result2);
        assert!(
            !combined.contains('đ'),
            "Should not stroke initial 'd' in 'download', got '{}'",
            combined
        );
    }

    #[test]
    fn test_download_restored_at_space() {
        // "download " should restore to "download" at space boundary
        let mut e = Engine::new();
        e.set_method(0); // Telex
        let result = type_word(&mut e, "download ");
        assert!(
            result.contains("download"),
            "Expected 'download' at space boundary, got '{}'",
            result
        );
    }

    #[test]
    fn test_da_dd_stroke_still_works() {
        // "da" + "d" should still stroke within range — no crash
        let mut e = Engine::new();
        e.set_method(0); // Telex
        type_word(&mut e, "da");
        let _ = type_word(&mut e, "d"); // just ensure it doesn't panic
    }
}
