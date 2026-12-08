use crate::infrastructure::engine::buffer::raw_input_buffer::RawInputBuffer;
use crate::infrastructure::engine::buffer::Buffer;
use crate::infrastructure::engine::core_types::Transform;
use crate::infrastructure::engine::features::shortcut::ShortcutTable;
use crate::infrastructure::engine::key_handling::AbbrevBuf;
use crate::infrastructure::engine::state::WordHistory;

/// Mutable state owned by the public `Engine` facade.
pub(crate) struct EngineState {
    pub(in crate::infrastructure::engine) buf: Buffer,
    pub(in crate::infrastructure::engine) method: u8,
    pub(in crate::infrastructure::engine) enabled: bool,
    pub(in crate::infrastructure::engine) last_transform: Option<Transform>,
    pub(in crate::infrastructure::engine) shortcuts: ShortcutTable,
    /// Global enable/disable flag for all shortcuts (text expansion feature)
    pub(in crate::infrastructure::engine) shortcuts_enabled: bool,
    /// Raw keystroke history for ESC restore (key, caps)
    /// Uses fixed-size circular buffer for bounded memory usage
    pub(in crate::infrastructure::engine) raw_input: RawInputBuffer,
    /// Raw mode: skip Vietnamese transforms after prefix chars (@ # $ ^ : > ?)
    pub(in crate::infrastructure::engine) raw_mode: bool,
    /// True if current word has non-letter characters before letters
    /// Used to prevent false shortcut matches (e.g., "149k" should not match "k")
    pub(in crate::infrastructure::engine) has_non_letter_prefix: bool,
    /// Skip w→ư shortcut in Telex mode (user preference)
    /// When true, typing 'w' at word start stays as 'w' instead of converting to 'ư'
    pub(in crate::infrastructure::engine) skip_w_shortcut: bool,
    /// Enable ESC key to restore raw ASCII (undo Vietnamese transforms)
    /// When false, ESC key is passed through without restoration
    pub(in crate::infrastructure::engine) esc_restore_enabled: bool,
    /// Enable free tone placement (skip validation)
    /// When true, allows placing diacritics anywhere without spelling validation
    pub(in crate::infrastructure::engine) free_tone_enabled: bool,
    /// Use modern orthography for tone placement (hoà vs hòa)
    /// When true: oà, uý (tone on second vowel)
    /// When false: òa, úy (tone on first vowel - traditional)
    pub(in crate::infrastructure::engine) modern_tone: bool,
    /// Enable instant auto-restore for English words
    /// When true (default), restores English words immediately upon detection
    pub(in crate::infrastructure::engine) instant_restore_enabled: bool,
    /// Prefer the English reading when a word is both an English dictionary word
    /// and a valid Vietnamese syllable (`this`/`thí`). Opt-in: off by default
    /// because the two readings trade one for one (ADR-0002).
    pub(in crate::infrastructure::engine) english_priority_enabled: bool,
    /// Enable bracket shortcuts: `[` → ơ, `]` → ư in Telex mode
    pub(in crate::infrastructure::engine) bracket_shortcuts_enabled: bool,
    /// Tracks the last bracket key pressed for double-press escape:
    /// `[[` → `[`, `]]` → `]`
    pub(in crate::infrastructure::engine) last_bracket_key: Option<u16>,
    /// Enable foreign consonants (z, w, j, f) as valid word-initial consonants
    pub(in crate::infrastructure::engine) foreign_consonants_enabled: bool,
    /// Enable auto-capitalise after sentence-ending punctuation
    pub(in crate::infrastructure::engine) auto_capitalise_enabled: bool,
    /// Enable backspace-after-space word history restore
    pub(in crate::infrastructure::engine) word_history_enabled: bool,
    /// Byte encoding of the text the FFI returns (Unicode by default). The
    /// legacy tables are incomplete, so the app only offers Unicode for now.
    pub(in crate::infrastructure::engine) output_encoding:
        crate::features::encoding::OutputEncoding,
    /// Word history for backspace-after-space feature
    pub(in crate::infrastructure::engine) word_history: WordHistory,
    /// Number of spaces typed after committing a word (for backspace tracking)
    /// When this reaches 0 on backspace, we restore the committed word
    pub(in crate::infrastructure::engine) spaces_after_commit: u8,
    /// A history-restored buffer is pending a keep-or-clear decision on the next letter.
    pub(in crate::infrastructure::engine) restored_pending_clear: bool,
    /// Whether the restored buffer contains only plain ASCII letters.
    pub(in crate::infrastructure::engine) restored_is_ascii: bool,
    /// Deferred u-horn position for a restored `u + ơ` sequence.
    pub(in crate::infrastructure::engine) pending_u_horn_pos: Option<usize>,
    /// Cached syllable boundary position for performance optimization
    /// Avoids re-scanning buffer on every backspace
    pub(in crate::infrastructure::engine) cached_syllable_boundary: Option<usize>,
    /// Track if current buffer is detected as English word
    /// When true and space is pressed, auto-restore to raw input
    pub(in crate::infrastructure::engine) is_english_word: bool,
    /// Tracks if a mark (Telex tone modifier) was reverted in the current word.
    /// Used by the boundary check to keep displayed English forms like "his" / "bus".
    pub(in crate::infrastructure::engine) had_mark_revert: bool,
    /// Tracks if a circumflex vowel pattern (aa/ee/oo) was reverted in the current word.
    pub(in crate::infrastructure::engine) had_circumflex_revert: bool,
    /// A tone was typed before the second half of a circumflex pair (`liè` from
    /// `life`), so the mid-word restore was held one keystroke. The boundary uses
    /// this to restore the raw word when the user never completed the pair; a
    /// successful circumflex application clears it.
    pub(in crate::infrastructure::engine) pending_circumflex_hold: bool,
    /// — Tracks the vowel key that triggered a circumflex revert (e.g. the
    /// 3rd 'o' in `ooo` which reverted `ô` back to `oo`). When `Some(key)`, the
    /// next same-key vowel press skips the circumflex transform in `try_tone`,
    /// appending the vowel raw instead. Cleared on backspace
    /// so a new word can re-trigger circumflex cleanly.
    pub(in crate::infrastructure::engine) reverted_circumflex_key: Option<u16>,
    /// — Tracks if a V+C+V delayed-circumflex pattern was triggered by a
    /// vowel key (e.g. `toto` → 2nd 'o' triggers circumflex on first 'o'). Used
    /// by the boundary auto-restore ladder so e.g. `totoo ` keeps `toto`
    /// instead of restoring to English.
    pub(in crate::infrastructure::engine) had_vowel_triggered_circumflex: bool,
    /// Tracks if any Vietnamese transform was ever applied during the current word,
    /// even if later reverted. Used by ESC restore to decide raw restoration.
    pub(in crate::infrastructure::engine) had_any_transform: bool,
    /// Stores the raw_input string before a Telex double/revert modification.
    /// Ensures ESC and boundary restore output the exact original keystrokes.
    pub(in crate::infrastructure::engine) telex_double_raw: Option<String>,
    /// Length of raw_input at the time telex_double_raw was stored.
    pub(in crate::infrastructure::engine) telex_double_raw_len: usize,
    /// True if the last keystroke was a suppressed triple-tone marker
    pub(in crate::infrastructure::engine) triple_tone_suppressed: bool,
    /// True when the engine is at a sentence boundary (after `.`/`!`/`?` + space)
    /// and the next lowercase letter should be auto-capitalised
    pub(in crate::infrastructure::engine) at_sentence_boundary: bool,
    /// True when a sentence-ending punct (./?/!) has been typed and we are waiting for SPACE
    pub(in crate::infrastructure::engine) sentence_punct_pending: bool,
    /// Accumulated raw token before the last sentence-ending dot (for abbreviation detection)
    /// e.g. "v.v." is built incrementally across multiple DOT break events.
    /// Stack-allocated (32 bytes) — no heap allocation on the hot path.
    pub(in crate::infrastructure::engine) pending_punct_context: AbbrevBuf,
    /// Tracks the immediate auto-capitalized character so Backspace can re-arm the boundary.
    pub(in crate::infrastructure::engine) auto_capitalise_used: bool,
    /// Accumulates break/special chars for multi-char immediate shortcuts (e.g. "->" → "→").
    /// Also accumulates Option-modified chars (√, ≈) for on_key_with_char.
    /// Cleared when a new alphabetic word starts, when a shortcut fires, or on clear_all().
    pub(in crate::infrastructure::engine) shortcut_prefix: String,
}

impl EngineState {
    pub(crate) fn new() -> Self {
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
            english_priority_enabled: false,
            bracket_shortcuts_enabled: false,
            last_bracket_key: None,
            foreign_consonants_enabled: false,
            auto_capitalise_enabled: false,
            word_history_enabled: false,
            output_encoding: crate::features::encoding::OutputEncoding::Unicode,
            word_history: WordHistory::new(),
            spaces_after_commit: 0,
            restored_pending_clear: false,
            restored_is_ascii: false,
            pending_u_horn_pos: None,
            cached_syllable_boundary: None,
            is_english_word: false,
            had_mark_revert: false,
            had_circumflex_revert: false,
            pending_circumflex_hold: false,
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
}
