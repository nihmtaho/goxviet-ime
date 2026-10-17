use super::super::{Result, Transform};
use crate::data::keys;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Try to apply stroke transformation by scanning buffer
    ///
    /// Issue #51: In Telex mode, only apply stroke when the new 'd' is ADJACENT to
    /// Try to apply stroke transformation (đ)
    pub(in crate::infrastructure::engine) fn try_stroke(
        &mut self,
        key: u16,
        _caps: bool,
    ) -> Option<Result> {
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

            let target_pos = target_pos?;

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
        // Find first un-stroked 'd' anywhere in buffer. When none is left but the last
        // transform was this same stroke key, fall back to the most recent stroked 'd'
        // — the stroke just applied: the revert below then undoes it and emits the digit
        // ("d99" → "d9"). "d9" itself still strokes because its plain 'd' is found here
        // first. `rposition`, not `position`: with two strokes already in the buffer
        // ("đuđ" from "d9ud9") the repeated '9' must undo the last stroke ("đud9"),
        // not the first ("duđ9").
        let pos = self
            .buf
            .iter()
            .position(|c| c.key == keys::D && !c.stroke)
            .or_else(|| {
                matches!(self.last_transform, Some(Transform::Stroke(k)) if k == key)
                    .then(|| self.buf.iter().rposition(|c| c.key == keys::D && c.stroke))
                    .flatten()
            })?;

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
    ///   In backward mode, final consonant at END is ALLOWED
    pub(in crate::infrastructure::engine) fn can_apply_diacritical(
        &self,
        target_pos: usize,
        is_backward_application: bool,
    ) -> bool {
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
                                    self.buf.get(i).is_some_and(|c| keys::is_vowel(c.key))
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
                                && self.buf.get(prev_pos - 1).is_some_and(|c| keys::is_vowel(c.key));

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
}
