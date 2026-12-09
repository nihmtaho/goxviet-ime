//! Vietnamese structure and NA-PAC validation helpers for Engine.

use super::Result;
use crate::data::{chars, constants, keys, tone, vowel::is_circumflex_pair, vowel::Vowel};
use crate::infrastructure::engine::syllable;
use crate::infrastructure::engine::types::config::InputMethod;
use crate::utils;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Collect vowels from buffer
    pub(in crate::infrastructure::engine) fn collect_vowels(&self) -> Vec<Vowel> {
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
    pub(in crate::infrastructure::engine) fn na_pac_vowel_cluster(&self) -> String {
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
        if has_gi
            && first_key == Some(keys::I)
            && vowels.len() > 1
            && !syllable_structure_validator::vowel_cluster_allows_coda(&full)
        {
            return vowels[1..]
                .iter()
                .filter_map(|v| char_data::to_char(v.key, false, v.modifier as u8, 0))
                .collect();
        }

        full
    }

    /// Check for final consonant after position
    pub(in crate::infrastructure::engine) fn has_final_consonant(&self, after_pos: usize) -> bool {
        utils::has_final_consonant(&self.buf, after_pos)
    }

    /// Check for qu initial
    pub(in crate::infrastructure::engine) fn has_qu_initial(&self) -> bool {
        utils::has_qu_initial(&self.buf)
    }

    /// Check for gi initial (gi + vowel)
    pub(in crate::infrastructure::engine) fn has_gi_initial(&self) -> bool {
        utils::has_gi_initial(&self.buf)
    }

    /// Check if buffer has valid Vietnamese initial consonants
    /// Returns false if initial consonant cluster is invalid (e.g., cr-, fl-, bl-)
    pub(in crate::infrastructure::engine) fn has_valid_initial(&self) -> bool {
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
    pub(in crate::infrastructure::engine) fn check_vowel_cluster_validity(
        &mut self,
        new_key: u16,
    ) -> Option<Result> {
        if !self.has_vietnamese_transforms() {
            return None;
        }

        // A consonant between the last vowel and the new key is a syllable
        // boundary only when the vowel carries a shape diacritic (`rơ` + `l` +
        // `e` is `rơ-le`). A tone-marked plain vowel (`hẻn` + `i`) keeps the
        // old cross-consonant check, which is what restores English words.
        if !self.buf.last().is_some_and(|c| keys::is_vowel(c.key)) {
            let shape_diacritic = self
                .buf
                .iter()
                .rev()
                .find(|c| keys::is_vowel(c.key))
                .is_some_and(|c| c.tone != tone::NONE);
            if shape_diacritic {
                return None;
            }
        }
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

        // A modifier digit the engine applied intentionally: after `a8`→`ă` (`o7`→`ơ`)
        // the next same-base vowel is a literal continuation the engine keeps building
        // (`a8a8`→`ăă`, `o7o`→`ơo`). Restoring here would emit the digit and drop the
        // transform — the same failure the `triple_o_raw_sync_exempt` exemption guards.
        // The real condition is same-base horn/breve continuation, not a nucleus bound:
        // `u7o7o`→`ươo` and `o7o7o`→`ơơo` take it too. Scoped to VNI (a digit modifier
        // this method applied). Telex `w` words ("always", "cowboy") and every other
        // invalid pair still restore.
        if self.method == InputMethod::Vni as u8
            && last_vowel.tone == tone::HORN
            && last_vowel.key == new_key
        {
            return None;
        }

        // The tone arrived before the second half of a circumflex diphthong
        // (`úe`, `vịe`): the next `e`/`o`/`a` still closes `uê`, `iê`, `uô`, `uâ`.
        // A word that stops here is restored at SPACE as usual.
        if is_circumflex_pair(last_vowel.key, new_key) {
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

    /// — the buffer is a Vietnamese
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
    pub(in crate::infrastructure::engine) fn triple_o_word(&self, pending: Option<u16>) -> bool {
        self.triple_o_word_n(self.buf.len(), pending)
    }

    /// `triple_o_word` over an explicit buffer length (allows "buffer minus the
    /// just-pushed consonant" checks in the raw-sync exemption below).
    pub(in crate::infrastructure::engine) fn triple_o_word_n(
        &self,
        real_len: usize,
        pending: Option<u16>,
    ) -> bool {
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

    /// `is_vietnamese_triple_o_word` — buffer as-is, no pending key.
    pub(in crate::infrastructure::engine) fn is_vietnamese_triple_o_word(&self) -> bool {
        self.triple_o_word(None)
    }

    /// `handle_normal_letter`'s raw-sync (the "asign"→"assign" fix) treats a
    /// raw-input that is longer than the buffer as a reverted-modifier discrepancy and
    /// overwrites the buffer with literal keys. For triple-o patterns the discrepancy is
    /// legitimate — a stroke (dd→đ) or an absorbed double vowel — and syncing would revert
    /// "đoo" + 'n' to literal "ddoon", destroying the explicit stroke (reference keeps the stroke:
    /// its raw-restore gates carry `!is_triple_o_word`).
    pub(in crate::infrastructure::engine) fn triple_o_raw_sync_exempt(&self) -> bool {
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
    pub(in crate::infrastructure::engine) fn check_coda_extension_validity(
        &mut self,
        new_key: u16,
    ) -> Option<Result> {
        if !self.has_vietnamese_transforms() {
            return None;
        }

        // Only check when last char is a consonant (extending existing coda)
        let last = self.buf.last()?;
        if keys::is_vowel(last.key) {
            return None;
        }

        // A complete syllable before the new consonant may be the end of the
        // word so far (`băng`, `căng`, `rơ`), with the consonant starting the
        // next syllable (`băng-ca`, `căng-tin`). Restoring here would erase the
        // first syllable before the user types the second. The check fires
        // again if the next key makes an invalid digraph.
        // Shape diacritics (`ă`, `ơ`, `ô`, `đ` via a vowel) are the Vietnamese
        // signal; a plain-vowel run like `thom` is more likely an English word
        // whose mid-word restore must keep firing.
        if self.buf.iter().any(|c| c.tone != tone::NONE) {
            let complete_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
            let complete_tones: Vec<u8> = self.buf.iter().map(|c| c.tone).collect();
            if crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(&complete_keys, &complete_tones).is_valid {
                return None;
            }
        }

        // A buffer that begins with a stroked `đ` is an explicit Vietnamese
        // transform (`dd` is not an English onset), so a coda extension that would
        // otherwise be invalid must keep the stroke (`đc`, `đt`, `đead`) rather than
        // restore the raw keystrokes. Only a raw English word may restore.
        if self.stroked_initial_keep() {
            return None;
        }

        // Build proposed 2-char coda: existing final consonant + new key
        let last_char = crate::utils::key_to_char(last.key, false)?;
        let new_char = crate::utils::key_to_char(new_key, false)?;
        let proposed_coda = format!("{}{}", last_char, new_char);

        // Only Vietnamese digraph codas (ch, ng, nh) are valid two-consonant endings.
        // Any other two-consonant sequence (pp, pb, nt, lt, etc.) is never valid Vietnamese.
        if !matches!(proposed_coda.as_str(), "ch" | "ng" | "nh") {
            // A duplicated final consonant is the literal the user typed
            // ("chức" + 'c'): keep the buffer rather than rewriting it back to
            // the raw keystrokes. The decision is whether the raw is an English
            // word, not the modifier order (`banfn` and tone-first `bafnn` both
            // keep; `sextet` restores).
            if new_key == last.key && self.duplicate_keep_applies() {
                return None;
            }
            let result = self.instant_restore_to_raw_with_char();
            return Some(result);
        }

        // Build vowel cluster string for NA-PAC validation (excludes gi/qu glides)
        use crate::infrastructure::adapters::validation::syllable_structure_validator;
        let vowel_cluster = self.na_pac_vowel_cluster();
        if vowel_cluster.is_empty() {
            return None;
        }

        // exemption: the literal "oo" nucleus of a triple-o word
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
    pub(in crate::infrastructure::engine) fn check_first_coda_validity(
        &mut self,
        new_key: u16,
    ) -> Option<Result> {
        if !self.has_vietnamese_transforms() {
            return None;
        }

        // Only fires when last char is a vowel (no existing coda)
        let last = self.buf.last()?;
        if !keys::is_vowel(last.key) {
            return None;
        }

        // A stroked `đ` initial is deliberate Vietnamese (`ddead` → `đead`); only a
        // raw English word may restore it.
        if self.stroked_initial_keep() {
            return None;
        }

        // Build vowel cluster string for NA-PAC validation (excludes gi/qu glides)
        use crate::infrastructure::adapters::validation::syllable_structure_validator;
        let vowel_cluster = self.na_pac_vowel_cluster();
        if vowel_cluster.is_empty() {
            return None;
        }

        // exemption: "đoo" + 'n' is the partial triple-o pattern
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
    pub(in crate::infrastructure::engine) fn check_na_pac_after_horn(&mut self) -> Option<Result> {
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
}

#[cfg(test)]
mod tests {
    use crate::infrastructure::engine::Engine;
    use crate::utils::type_word;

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
        assert_eq!(e.state.buf.len(), 5, "Should have 5 chars for 'krong'");
        assert!(
            !e.state.is_english_word,
            "'krong' should NOT be marked as English (valid Vietnamese with kr initial)"
        );

        // Verify we can apply Vietnamese transforms (add circumflex with 'o')
        let _r = e.on_key_ext(keys::O, false, false, false);

        // Should allow transform (backspace > 0 means it's transforming)
        // or at least not reject it
        assert!(
            !e.state.is_english_word,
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
        let has_stroke = e.state.buf.iter().any(|c| c.stroke);
        let has_circumflex = e.state.buf.iter().any(|c| c.key == keys::A && c.tone == 1);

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
}
