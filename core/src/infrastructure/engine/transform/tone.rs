use super::super::{vowel_compound, Result, Transform};
use crate::data::{
    chars::{mark, tone},
    constants, keys,
    vowel::Phonology,
};
use crate::input::ToneType;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Try to apply tone transformation by scanning buffer for targets
    pub(in crate::infrastructure::engine) fn try_tone(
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

        // After a standalone `w`→`ư` shortcut, a second `w` reverts it. Otherwise the
        // horn target is the `ư` itself and try_tone swallows the key; let
        // try_w_as_vowel's WAsVowel revert branch handle it.
        if self.method == 0
            && key == keys::W
            && matches!(self.last_transform, Some(Transform::WAsVowel))
        {
            return None;
        }

        // Check revert first (same key pressed twice)
        // CRITICAL: Check revert BEFORE English detection to assume explicit user intent
        if let Some(Transform::Tone(last_key, _)) = self.last_transform {
            if last_key == key {
                return Some(self.revert_tone(key, caps));
            }
        }

        // — Extended vowel mode: skip circumflex transform after revert.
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
                        //
                        // The mark may already sit on the doubled vowel itself
                        // (`vies`+e → `viế`); that combining is still only valid when
                        // the pair is a circumflex diphthong — `tofaa` is not one.
                        let allow_target = if last_char.has_mark() {
                            (0..last_buf_idx)
                                .rev()
                                .find_map(|i| self.buf.get(i).filter(|c| keys::is_vowel(c.key)))
                                .is_none_or(|prev| {
                                    crate::data::vowel::is_circumflex_pair(prev.key, last_char.key)
                                })
                        } else {
                            self.circumflex_pair_allowed(last_buf_idx)
                        };
                        let blocked_by_existing_tone = tone_type == ToneType::Circumflex
                            && self.method == 0
                            && !allow_target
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
                                    // + 2444-2449 exception table: a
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
                                        self.buf.get(i).is_some_and(|ch| keys::is_vowel(ch.key))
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
            // Redundant modifier: the nucleus is already fully modified, so there is
            // nothing left to horn/tone. Absorb the keystroke instead of letting the
            // digit through as a literal ("u7o7" → "ươ", not "ươ7").
            // The vowel requirement is load-bearing: without it the "all vowels
            // already carry the mark" check below is vacuously true and a mark key
            // typed after a consonant-only buffer ("b7") would be swallowed.
            //
            // The key requirement is load-bearing too: a Telex mark key is a LETTER
            // (`a`/`e`/`o` circumflex, `s f r x j` tones), so absorbing it eats real
            // word content ("choose" → "chố", "banana" → "bânna"). Only keys that
            // cannot be content are absorbed: VNI digits (not letters), and Telex `w`
            // (not a Vietnamese letter; source of the `aww`/`uwoww` pins).
            let key_can_be_content = keys::is_letter(key) && key != keys::W;
            let has_vowel = self.buf.iter().any(|c| keys::is_vowel(c.key));
            let all_vowels_marked = self
                .buf
                .iter()
                .filter(|c| keys::is_vowel(c.key))
                .all(|c| c.tone == tone_val);
            if has_vowel && all_vowels_marked && !key_can_be_content {
                return Some(Result::send(0, &[]));
            }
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
                        is_uo_context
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
        if tone_type == ToneType::Circumflex {
            self.pending_circumflex_hold = false;
        }
        // — V+C+V delayed circumflex was applied via the vowel-trigger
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
        if !is_horn_or_breve && !keys::is_number(key) && !validation_result.is_valid {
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
        Some(self.rebuild_from(rebuild_pos))
    }
    pub(in crate::infrastructure::engine) fn normalize_ie_compound(&mut self) -> Option<usize> {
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
    pub(in crate::infrastructure::engine) fn normalize_uo_compound(&mut self) -> Option<usize> {
        vowel_compound::normalize_uo_compound(&mut self.buf)
    }
    /// Check for complete ươ compound (both u and o have horn)
    /// Delegates to vowel_compound module.
    pub(in crate::infrastructure::engine) fn has_complete_uo_compound(&self) -> bool {
        vowel_compound::has_complete_uo_compound(&self.buf)
    }
    /// Find target position for horn modifier with switching support
    /// Allows selecting vowels that have a different tone (for switching circumflex ↔ horn)
    pub(in crate::infrastructure::engine) fn find_horn_target_with_switch(
        &self,
        targets: &[u16],
        new_tone: u8,
    ) -> Vec<usize> {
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
    /// True when a circumflex on `target` closes a Vietnamese diphthong with the
    /// vowel before it: `uê`, `iê`, `yê`, `uô`, `uâ`. The tone may already sit on
    /// that earlier vowel — typing the tone first (`vijeet`, `usee`) is normal —
    /// and `reposition_tone_if_needed` moves it onto the new vowel afterwards.
    /// Pairs that are not Vietnamese diphthongs (`tafoo`, `tofaa`) stay blocked.
    pub(in crate::infrastructure::engine) fn circumflex_pair_allowed(&self, target: usize) -> bool {
        let Some(prev) = (0..target)
            .rev()
            .find_map(|i| self.buf.get(i).filter(|c| keys::is_vowel(c.key)))
        else {
            return false;
        };
        let Some(cur) = self.buf.get(target) else {
            return false;
        };
        crate::data::vowel::is_circumflex_pair(prev.key, cur.key)
    }

    /// Reposition tone (sắc/huyền/hỏi/ngã/nặng) after vowel pattern changes
    ///
    /// When user types out-of-order (e.g., "osa" instead of "oas"), the tone may be
    /// placed on wrong vowel. This function moves it to the correct position based
    /// on Vietnamese phonology rules.
    ///
    /// Returns Some((old_pos, new_pos)) if tone was moved, None otherwise.
    pub(in crate::infrastructure::engine) fn reposition_tone_if_needed(
        &mut self,
    ) -> Option<(usize, usize)> {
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
            let new_pos =
                Phonology::find_tone_position(&vowels, has_final, self.modern_tone, has_qu, has_gi);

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
    pub(in crate::infrastructure::engine) fn has_consonant_between(
        &self,
        start: usize,
        end: usize,
    ) -> bool {
        (start + 1..end).any(|i| {
            self.buf
                .get(i)
                .is_some_and(|c| !keys::is_vowel(c.key) && c.key != keys::W)
        })
    }
}
