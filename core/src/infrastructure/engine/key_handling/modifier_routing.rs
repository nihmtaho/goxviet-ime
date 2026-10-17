use super::super::{Char, Result, Transform};
use crate::data::{chars::tone, keys};
use crate::input::{Method, ToneType};
use crate::utils;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    pub(super) fn modifier_routing(
        &mut self,
        key: u16,
        caps: bool,
        shift: bool,
        m: &'static dyn Method,
    ) -> Option<Result> {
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
                        return Some(Result::send(bs, &output));
                    }
                    return Some(result);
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
                        return Some(Result::send(bs, &output));
                    }
                    return Some(result);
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
                return Some(self.handle_normal_letter(key, caps, shift));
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
                        return Some(Result::none());
                    }
                }
            }
        }

        // ENGLISH BYPASS: Once a word is identified as English, skip all Vietnamese
        // transforms and treat every subsequent key as raw input.
        // This prevents re-stroking after a revert (e.g., "ddd"→"dd" + 'd'→"ddd" not "dddd")
        // and satisfies the general rule: already-English words stay English character-by-character.
        if self.is_english_word {
            return Some(self.handle_normal_letter(key, caps, shift));
        }

        // 1. Stroke modifier (d → đ)
        if !skip_modifiers && m.stroke(key) {
            if let Some(result) = self.try_stroke(key, caps) {
                // Post-transform check for English word logic that got blocked by validation
                // e.g. "f" -> "à" (valid Viet) but "of" -> "oà" (invalid Viet)
                // If it becomes invalid Vietnamese but is valid English, restore it.
                if let Some(restored) = self.check_and_restore_english(0, false) {
                    return Some(restored);
                }

                // FIX: Return the result directly from try_stroke (which includes revert_stroke)
                // Do NOT call rebuild_output_from_entire_buffer() because it uses buf.len() as backspace
                // which is wrong after revert (e.g., buffer=['d','d'] has len=2 but should backspace=1)
                return Some(result);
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
                        let prev_key_match = self.buf.last().is_some_and(|c| c.key == key);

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
                                    // exception: a vowel-initial V(mark)+C buffer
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
                                    return Some(restore);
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
                                    return Some(restore_result);
                                }

                                // After diacritical is applied (aa→â, ee→ê, oo→ô),
                                // check if the raw input matches an English dictionary word.
                                if self.instant_restore_enabled
                                    && self.has_vietnamese_transforms()
                                    && self.is_english_by_phonotactic()
                                {
                                    self.is_english_word = true;
                                    let restore = self.instant_restore_english();
                                    self.sync_buffer_with_raw_input();
                                    self.last_transform = None;
                                    return Some(restore);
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
                                return Some(restore);
                            }
                        }

                        return Some(result); // Return the result from try_tone with correct backspace
                    } else {
                        // tone() is Some but try_tone failed
                        if keys::is_number(key) {
                            // Fallback: VNI tone number (e.g. 1) failed to apply to vowel.
                            // It should act as a number (break key).
                            return Some(self.commit_and_break_sequence(key, caps, shift));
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
                            let was_tone_attempt = self.buf.last().is_some_and(|c| c.key == key)
                                || (self.buf.len() >= 3
                                    && self.buf.last().is_some_and(|c| !keys::is_vowel(c.key))
                                    && self.buf.get(0).is_some_and(|c| !keys::is_vowel(c.key)));

                            if was_tone_attempt {
                                // FIX: Add the char to buffer to match platform display.
                                // Platform passes through (action=0) so the char IS displayed.
                                // Buffer must track it to avoid buffer-display mismatch.
                                self.buf.push(Char::new(key, caps));
                                return Some(Result::default());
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
                        return Some(restore);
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
                    //
                    // Exception: a repeated mark on a heavily absorbed dictionary word closes
                    // the word ("theses": 3 absorbed keys, buffer "thế"). The final key is a
                    // redundant mark, so without this the valid-Vietnamese guard would keep
                    // "thế" until SPACE. The 3-key gate is the same one the restore branch uses;
                    // `boost`/`roost` (2 absorbed) do not qualify.
                    if self.raw_input.len() >= self.buf.len() + 3
                        && self.raw_input_is_english_word()
                    {
                        if let Some(restored) = self.check_and_restore_english(0, false) {
                            return Some(restored);
                        }
                    }

                    return Some(result); // Return the result from try_mark with correct backspace
                } else if keys::is_number(key) {
                    // Fallback: VNI mark number (e.g. 6) failed to apply.
                    // Act as break key.
                    return Some(self.commit_and_break_sequence(key, caps, shift));
                }
            }
        }

        // 4. Remove modifier
        if !skip_modifiers && m.remove(key) {
            if let Some(result) = self.try_remove() {
                self.is_english_word = false;
                return Some(result);
            } else if keys::is_number(key) {
                // Fallback: VNI remove number (0) failed to remove anything.
                // Act as break key.
                return Some(self.commit_and_break_sequence(key, caps, shift));
            }
        }

        None
    }
}
