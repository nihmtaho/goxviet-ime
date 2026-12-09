//! English detection and processing
//!
//! Using engine_v2 for optimized performance.

pub use crate::infrastructure::external::english::phonotactic::PhonotacticEngine;

use super::{phonotactic, Engine, ValidationResult, VietnameseSyllableValidator};
use crate::data::keys;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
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
    pub(in crate::infrastructure::engine) fn has_english_word_pattern(&self) -> bool {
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

    /// :6065-6091 (`is_raw_input_valid_english`) — structural English
    /// qualification of the raw keystrokes for the unified auto-restore ladder: every
    /// key must be a letter (consonant or vowel) and, for inputs longer than 2 keys,
    /// at least one vowel is required. Consumed by the boundary restores that gate on
    /// it (Check 4 and siblings at :5193/:5275/:5285) — raw containing
    /// digits/symbols can NEVER be English-qualified, so Vietnamese-intent garbage
    /// like "to1to" keeps its transform instead of being rewritten to raw.
    pub(in crate::infrastructure::engine) fn is_raw_input_valid_english(&self) -> bool {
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
    pub(in crate::infrastructure::engine) fn is_english_by_phonotactic(&self) -> bool {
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

        // Priority 1c: positive English evidence from the raw keystrokes.
        //
        // Everything above reads the *rendered* buffer, and a render carrying a
        // Vietnamese diacritic never looks English: `keep` renders `kêp`, `looks`
        // renders `lốk`, neither is a syllable any validator or phonotactic score
        // accepts, so 600 of our own dictionary words died here. The raw run is
        // what the user actually typed, and a dictionary hit there is evidence the
        // render cannot overrule.
        //
        // It sits *below* both Vietnamese checks on purpose: the Telex keys of a
        // real Vietnamese word are often an English word too — `bát` is typed
        // "bats", `cúp` is "cups", `ban` is "ban" — so a structurally valid render
        // keeps winning those. What is left for this rule is the shape where the
        // render is not Vietnamese at all (`kêp`, `thíng`, `pải`).
        // Telex only: VNI spells diacritics with digits, so a VNI raw run is not
        // an English word and restoring it would paste the digit back (`Kong6`).
        let ascii_letters_only =
            self.method == 0 && self.raw_input.iter().all(|(k, _, _)| !keys::is_number(k));
        if self.raw_input.len() >= 3 && ascii_letters_only && self.is_raw_input_valid_english() {
            let raw: String = self
                .raw_input
                .iter()
                .filter_map(|(k, _, _)| crate::utils::key_to_char(k, false))
                .collect();
            if crate::data::is_english_word(&raw) {
                return true;
            }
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
mod tests;

impl Engine {
    /// Advanced phonotactic analysis for English detection
    /// Uses 8-layer matrix-based detection for high confidence
    pub fn analyze_phonotactic_english(&self) -> phonotactic::PhonotacticResult {
        self.state.analyze_phonotactic_english()
    }
    /// Validate Vietnamese syllable structure (6 rules)
    pub fn validate_vietnamese_syllable(&self) -> ValidationResult {
        self.state.validate_vietnamese_syllable()
    }
    /// Decide whether to restore English word
    /// Uses Phonotactic Engine and AutoRestoreDecider
    pub fn should_auto_restore(&self) -> bool {
        self.state.should_auto_restore()
    }
    /// Get auto-restore confidence (0-100%)
    /// Uses AutoRestoreDecider with dictionary as final layer
    pub fn auto_restore_confidence(&self) -> u8 {
        self.state.auto_restore_confidence()
    }
}
