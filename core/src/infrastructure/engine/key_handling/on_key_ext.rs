use super::super::{Action, Char, Engine, Result};
use crate::data::{
    chars::{self, tone},
    keys,
};
use crate::input;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Handle key event with extended parameters
    ///
    /// # Arguments
    /// * `key` - macOS virtual keycode
    /// * `caps` - true if Caps Lock is active (for uppercase letters)
    /// * `ctrl` - true if Cmd/Ctrl/Alt is pressed (bypasses IME)
    /// * `shift` - true if Shift key is pressed (for symbols like @, #, $)
    pub fn on_key_ext(&mut self, key: u16, mut caps: bool, ctrl: bool, shift: bool) -> Result {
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
                !(shift && crate::data::keys::is_number(key))
                    && (m.stroke(key)
                        || m.remove(key)
                        || m.tone(key).is_some()
                        || m.mark(key).is_some())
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

        // Auto-capitalise: the first letter after a sentence boundary is typed as
        // if Shift were held, so it still runs through the normal transform
        // pipeline (`dd` → `đ`, not `D` + `d`). The boundary is consumed by EVERY
        // letter — including one the user typed in caps or with Shift — so a
        // capital the user typed themselves is never capitalised a second time.
        let mut capitalise_next = false;
        if self.auto_capitalise_enabled && self.at_sentence_boundary {
            if keys::is_letter(key) {
                self.at_sentence_boundary = false;
                if !caps && !shift {
                    self.auto_capitalise_used = true;
                    // Clear the word-restore counter: the sentence boundary starts a
                    // new editing context. Without this, the next Backspace would
                    // enter the word-restore path (via spaces_after_commit) and pop
                    // the word committed before the sentence-ending punct — instead
                    // of deleting the capitalised letter. (US4 × US5 interaction bug)
                    self.spaces_after_commit = 0;
                    caps = true;
                    capitalise_next = true;
                }
            } else if key != keys::SPACE && !super::is_neutral_key(key, shift) {
                // Clear the boundary flag ONLY for word-breaking keys (comma,
                // semicolon, etc.). NEUTRAL keys (quotes/parens/brackets/arrows/
                // TAB/ESC) preserve `at_sentence_boundary` so the next letter is
                // still auto-capitalised. Word-breaking sequences like `ok. , v`
                // still reset because `,` is non-neutral.
                self.at_sentence_boundary = false;
            }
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
                // Backspace = 1 to delete the ơ/ư emitted on the first press.
                // The literal replaces the key: the platform must not type it again.
                let mut result = Result::send(1, &[literal]);
                result.flags |= 0x01; // FLAG_KEY_CONSUMED
                return result;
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
                // The released syllable's capitalisation is history; the ơ/ư
                // pushed below already starts a new word.
                self.reset_auto_capitalise(false);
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
            // The engine emits the ơ/ư in place of the bracket: consume the key
            // so the platform does not type the raw `[`/`]` as well.
            let mut result = Result::send(0, &[vowel_char]);
            result.flags |= 0x01; // FLAG_KEY_CONSUMED
            return result;
        }

        // Any key that reaches here is not a bracket shortcut — clear the escape state
        self.last_bracket_key = None;

        // Other break keys (punctuation, arrows, numbers, etc.) just clear buffer
        // Only if NOT a modifier key (to allow VNI number-based modifiers)
        let m = input::get(self.method);
        // Shift+digit types a symbol ("(" from Shift+9): break the word like any
        // punctuation instead of buffering it as a digit or VNI modifier.
        let shifted_symbol = shift && keys::is_number(key);
        let is_modifier = !shifted_symbol
            && (m.stroke(key) || m.remove(key) || m.tone(key).is_some() || m.mark(key).is_some());

        if !is_modifier && keys::is_break(key) && (!keys::is_number(key) || shifted_symbol) {
            // Auto-capitalise: detect sentence-ending punctuation before committing.
            if self.auto_capitalise_enabled {
                if key == keys::DOT && !shift {
                    // DOT key: build the sentence token (context + raw + '.') and check
                    // the abbreviation table. Decimal dots ("3.14") need no special case:
                    // the '.' may set pending, but the following DIGIT reaches the else
                    // branch below and clears it — the same net effect as clearing
                    // pending on numbers. The former `break_after_commit`
                    // guard was dropped with the unified counter.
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
                } else if (key == keys::SLASH || key == keys::N1) && shift {
                    // ! (Shift+1) or ? (Shift+/) – always a sentence-ending punct
                    self.sentence_punct_pending = true;
                    self.pending_punct_context.clear();
                } else if key == keys::RETURN || key == keys::ENTER {
                    // Enter starts a new sentence immediately — no SPACE is needed after it.
                    // update boundary state BEFORE word-boundary shortcut handling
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
            // Word-boundary shortcuts fire on punctuation and Enter too.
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
                    // — a fired word-boundary shortcut ends the editing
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
            // :970-1000 — ONE unified counter:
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
            // The user might delete all new input and still want to
            // restore the previous word. Reset happens only on: break-key commit,
            // ESC, ctrl, or a new word commit.

            // If buffer is already empty, user is deleting content from previous word
            // that we don't track. Mark this to prevent false shortcut matches.
            if self.buf.is_empty() {
                // Deleting into the previous word: the sentence boundary (if any)
                // is not this path's to re-arm.
                self.reset_auto_capitalise(true);
                self.has_non_letter_prefix = true;
                return Result::none();
            }

            // If the display is currently a live double-tone correction of the
            // raw keystrokes, a plain pop would desync it from the history.
            // Re-render the shortened raw form instead.
            if let Some(result) = self.backspace_live_double_tone() {
                return result;
            }

            // Simple delete: just pop from buffer
            self.buf.pop();
            if !self.raw_input.is_empty() {
                self.raw_input.pop();
            }
            self.last_transform = None;
            self.cached_syllable_boundary = None;
            // Backspace resets the
            // circumflex gate on EVERY press, not only when the buffer empties.
            // Without this, a partial-delete path (e.g. `mee<e` leaves buf=`me`,
            // then a fresh 'e' would try to re-trigger `e→ê`) silently absorbed
            // the new vowel into the buf but skipped the transform. Reset both
            // `reverted_circumflex_key` and `had_circumflex_revert` here. NOTE:
            // `had_vowel_triggered_circumflex` is intentionally NOT reset on
            // backspace (it is cleared only at word boundary / ESC, not in the
            // per-key backspace path) — the boundary auto-restore ladder
            // relies on it surviving partial deletes within the
            // same word.
            self.reverted_circumflex_key = None;
            self.had_circumflex_revert = false;

            // Reset flags when buffer becomes empty
            if self.buf.is_empty() {
                // — CHAINED multi-word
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
                    // again (the history is a plain stack with no invalidation;
                    // the chain must pop past it).
                    self.word_history.revive_last();
                    self.spaces_after_commit = 1;
                }
                self.restored_pending_clear = false;
                self.is_english_word = false;
                self.raw_input.clear();
                self.last_transform = None;
                self.has_non_letter_prefix = false;
                // The whole word that started at a sentence boundary is gone, so
                // the cursor is back at that boundary: the next letter capitalises.
                self.reset_auto_capitalise(true);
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

        // Reset `has_non_letter_prefix` when the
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

        // A typed letter must NOT clear `shortcut_prefix` (special-char prefix).
        // The prefix is cleared only on word boundaries, break keys,
        // backspace/ESC/ctrl and in clear() — never in the letter path. Break chars
        // such as `#`
        // (Shift+3) or `(` (Shift+9) accumulate into `shortcut_prefix` while
        // the buffer is empty, and the letters that follow are appended to the
        // buffer by `process()`; the SPACE checkpoint then matches the full
        // `prefix + buffer` trigger (e.g. "#fne"). Clearing here dropped the
        // prefix so only "fne" was matched and the shortcut never fired.

        // Live double-tone English correction: when this keystroke completes a
        // word with a doubled tone-marker consonant (ss/ff/rr/xx/jj), rewrite the
        // display to the corrected word now instead of waiting for SPACE.
        // `self.buf.len()` is the word length currently on screen.
        let displayed = self.buf.len();
        let result = self.process(key, caps, shift);
        let result = self.try_live_double_tone_correction(result, displayed);
        // A plain letter is passed through to the platform, which would echo the
        // key as typed (lowercase). Emit the capitalised character ourselves; the
        // buffer already holds it with `caps = true`, so later transforms render
        // the whole word with the capital intact.
        if capitalise_next && result.action != Action::Send as u8 {
            if let Some(upper_ch) = crate::utils::key_to_char(key, true) {
                return Result::send(0, &[upper_ch]);
            }
        }
        result
    }
}

impl Engine {
    /// Handle key event with extended parameters
    ///
    /// # Arguments
    /// * `key` - macOS virtual keycode
    /// * `caps` - true if Caps Lock is active (for uppercase letters)
    /// * `ctrl` - true if Cmd/Ctrl/Alt is pressed (bypasses IME)
    /// * `shift` - true if Shift key is pressed (for symbols like @, #, $)
    pub fn on_key_ext(&mut self, key: u16, caps: bool, ctrl: bool, shift: bool) -> Result {
        self.state.on_key_ext(key, caps, ctrl, shift)
    }
}
