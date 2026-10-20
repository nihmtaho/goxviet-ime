use super::super::{Char, Transform};
use super::PreTransformOutcome;
use crate::data::{
    chars::{mark, tone},
    keys,
};
use crate::input;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    pub(super) fn pre_transform(
        &mut self,
        key: u16,
        caps: bool,
        shift: bool,
    ) -> PreTransformOutcome {
        // :4232-4286: RETROACTIVE TRIPLE-O MARK.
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
                        return PreTransformOutcome::Complete(self.rebuild_from(o_pos));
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
            && !self.raw_input.is_empty()
            && keys::is_letter(key)
            && !_is_modifier
        {
            // LAYER 0: Words starting with F, J, Z are ALWAYS English
            // W is not in this set: in Telex it is the vowel ư, and try_w_as_vowel
            // already rejects the cases where it cannot apply.
            // Exception: when foreign_consonants_enabled, z/j/f/w are valid Vietnamese initials
            if self.raw_input.len() == 1 && !self.foreign_consonants_enabled {
                let first_key = self.raw_input.iter().next().map(|(k, _, _)| k).unwrap_or(0);
                if matches!(first_key, keys::F | keys::J | keys::Z) {
                    self.is_english_word = true;
                    return PreTransformOutcome::Complete(
                        self.handle_normal_letter(key, caps, shift),
                    );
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
                        && self.buf.last().is_some_and(|last_c| {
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
                        return PreTransformOutcome::Complete(
                            self.handle_normal_letter(key, caps, shift),
                        );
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
                            && self.buf.last().is_some_and(|last_c| {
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
                        // exemption: Vietnamese triple-o partial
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
                            return PreTransformOutcome::Complete(result);
                        }
                        return PreTransformOutcome::Complete(
                            self.handle_normal_letter(key, caps, shift),
                        );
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
                                && self.buf.last().is_some_and(|last_c| {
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
                                return PreTransformOutcome::Complete(result);
                            }

                            return PreTransformOutcome::Complete(
                                self.handle_normal_letter(key, caps, shift),
                            );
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
                                && self.buf.last().is_some_and(|last_c| {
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
                                return PreTransformOutcome::Complete(result);
                            }

                            return PreTransformOutcome::Complete(
                                self.handle_normal_letter(key, caps, shift),
                            );
                        }
                    }
                }
            }
        }

        // Raw mode: hard bypass (no Vietnamese transforms at all)
        if self.raw_mode {
            return PreTransformOutcome::Complete(self.handle_normal_letter(key, caps, shift));
        }

        // In All mode, do NOT apply Vietnamese tone/mark/stroke/remove or w-shortcut modifiers.
        // This preserves English typing behavior and prevents accidental transforms when the user
        // intends plain Latin input.
        // intends plain Latin input.
        if self.method != 0 && self.method != 1 {
            return PreTransformOutcome::Complete(self.handle_normal_letter(key, caps, shift));
        }

        // DEBUG: Trace raw_input
        // println!("DEBUG: Process key={}, raw_input len={}", key, self.raw_input.len());
        // We can't print easily here before handling.

        // ... switch to END of function or insert prints at return points.
        // Actually, let's insert a print in `check_and_restore_english` since that's where restore happens.
        // And maybe in `try_tone` successful return.

        PreTransformOutcome::Continue(m)
    }
}
