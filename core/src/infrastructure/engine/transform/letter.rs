use super::super::{vowel_compound, Char, Result, Transform};
use crate::data::{
    chars::{self, mark, tone},
    keys,
};

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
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
    pub(in crate::infrastructure::engine) fn try_w_as_vowel(
        &mut self,
        caps: bool,
    ) -> Option<Result> {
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
        if !self.buf.is_empty() {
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
        // — unconditional suppression: skip applies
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
    /// Handle normal letter input
    pub(in crate::infrastructure::engine) fn handle_normal_letter(
        &mut self,
        key: u16,
        caps: bool,
        _shift: bool,
    ) -> Result {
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
        let mut pending_circumflex = false;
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

            // A tone typed before the second half of a circumflex diphthong leaves
            // the buffer temporarily invalid (`úe`, `vịe`). Record it so the
            // mid-word restore is held one keystroke (the next `e`/`o`/`a` still
            // closes `uê`, `iê`, `uô`, `uâ`) and the boundary can restore an
            // English word that stops here (`life`, `risen`).
            pending_circumflex = {
                let last = self.buf.len().saturating_sub(1);
                self.buf.get(last).is_some_and(|c| keys::is_vowel(c.key))
                    && self.circumflex_pair_allowed(last)
                    && self
                        .buf
                        .iter()
                        .filter(|c| keys::is_vowel(c.key))
                        .any(|c| c.has_tone() || c.has_mark())
            };
            if pending_circumflex && self.reverted_circumflex_key != Some(key) {
                self.pending_circumflex_hold = true;
            }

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
            // — Skip reposition when we're in extended-vowel mode (after a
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
            } else if !self.stroked_initial_keep()
                && (self.is_english_by_phonotactic() || self.has_definite_english_pattern())
            {
                self.is_english_word = true;
            }
        } else if keys::is_number(key) {
            // Digits are ordinary word content, not word terminators: buffering them lets a
            // numeric shortcut trigger match on the boundary (e.g. "f1") and makes Backspace
            // cost exactly one character. `Buffer::to_full_string` already renders them via
            // its `utils::key_to_char` fallback, and `raw_input` already receives them at
            // on_key_ext.rs:632, so no other plumbing is needed.
            self.buf.push(Char::new(key, caps));
            return Result::none();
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
        // — skip the confidence restore while we're in extended-vowel mode
        // (post circumflex revert). The new char is a literal append (`aaaa→aaa`),
        // and the buf (e.g. `hảaa`) intentionally looks like English phonotactically
        // — every literal vowel extension past 3 of a kind triggers the L2 cluster
        // restore. Let the user keep typing; the boundary check on SPACE will
        // make the final English/Vietnamese decision.
        // A tone typed before the second half of a circumflex diphthong leaves
        // the buffer temporarily invalid (`úe`, `vịe`). The hold flag was set
        // above; skip the restore for this keystroke. A word that stops here is
        // restored at SPACE as usual.
        if self.reverted_circumflex_key != Some(key) && !pending_circumflex {
            if let Some(restored) = self.check_and_restore_english(1, false) {
                return restored;
            }
        }

        Result::none()
    }
    /// Check if buffer has w-as-vowel transform (standalone w→ư at start)
    /// This is different from w-as-tone which adds horn to existing vowels
    pub(in crate::infrastructure::engine) fn has_w_as_vowel_transform(&self) -> bool {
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
    pub(in crate::infrastructure::engine) fn revert_w_as_vowel_transforms(&mut self) -> Result {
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
}
