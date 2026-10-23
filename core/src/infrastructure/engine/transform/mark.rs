use super::super::{vietnamese, Result, Transform};
use crate::data::{
    chars::{mark, tone},
    keys,
    vowel::Phonology,
};
use crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Try to apply mark transformation (circumflex, breve, horn)
    pub(in crate::infrastructure::engine) fn try_mark(
        &mut self,
        key: u16,
        caps: bool,
        mark_val: u8,
    ) -> Option<Result> {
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

        // A stop coda (p/t/c/ch/k) may only carry sắc or nặng. Returning None lets
        // the key fall through and print literally, which is the expected raw form.
        if !matches!(mark_val, mark::SAC | mark::NANG) {
            let coda_is_stop = match self.buf.len() - last_vowel_pos - 1 {
                1 => self
                    .buf
                    .get(last_vowel_pos + 1)
                    .is_some_and(|c| matches!(c.key, keys::P | keys::T | keys::C | keys::K)),
                2 => {
                    self.buf
                        .get(last_vowel_pos + 1)
                        .is_some_and(|c| c.key == keys::C)
                        && self
                            .buf
                            .get(last_vowel_pos + 2)
                            .is_some_and(|c| c.key == keys::H)
                }
                _ => false,
            };
            if coda_is_stop {
                return None;
            }
        }

        // Limit tone movement to valid range
        let pos =
            Phonology::find_tone_position(&vowels, has_final, self.modern_tone, has_qu, has_gi);

        // DO NOT validate tone placement here using mark_val.
        // mark_val is an ACCENT (Sắc, Huyền...), but is_valid_tone_placement
        // checks HAT/HORN validity (tone::HORN, tone::CIRCUMFLEX).
        // Passing mark_val (e.g. HUYEN=2) into simulated_tones causes it to be
        // misinterpreted as HORN (2), causing false validation failures (e.g. a+Huyen -> a+Horn=Breve).

        // Only check if the EXISTING buffer structure is valid before applying accent.
        // A VNI tone digit is applied as soon as a vowel exists: the syllable may still
        // be incomplete ("Ka" + 5 → "Kạ", then 'n' completes "Kạn"), and the boundary
        // restore decides whether the finished syllable is a valid word. The placement
        // rules describe a finished nucleus, so they cannot judge a digit typed between
        // two vowel keys ("o6a2" → "ồa").
        let is_vni_tone_digit = keys::is_number(key);
        let buffer_keys: Vec<u16> = self.buf.iter().map(|ch| ch.key).collect();
        let current_tones: Vec<u8> = self.buf.iter().map(|ch| ch.tone).collect();

        if !is_vni_tone_digit
            && !vietnamese::validation::is_valid_tone_placement(&buffer_keys, &current_tones)
        {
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
        // A tone digit only relaxes the c/k distribution rule, which a proper name
        // deliberately breaks ("Ka5n" → "Kạn", "Ko6ng" → "Kông"). Any other invalid
        // structure still refuses the digit and prints it ("abc1").
        let ck_excused = is_vni_tone_digit
            && VietnameseSyllableValidator::violates_ck_distribution(&simulated_keys);
        if !ck_excused && !validation_result.is_valid {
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
        Some(result)
    }
}
