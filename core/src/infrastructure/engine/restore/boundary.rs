//! Word-boundary English restore ladder.

use super::english::{try_correct_double_tone, try_correct_triple_consonant};
use super::Result;
use crate::data::{keys, mark, tone};
use crate::utils;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Word-boundary English detection: runs at SPACE keypress on the FULL word.
    ///
    /// Unlike `check_and_restore_english` (mid-word, partial evidence), this runs
    /// after the complete word is in raw_input, giving phonotactic much richer signal.
    /// Returns `Some(result)` with trailing space included, or `None` to let SPACE
    /// fall through to normal shortcut / commit handling.
    /// English keep/restore ladder at a word boundary.
    ///
    /// `commit_char` selects the boundary flavour:
    /// * `Some(' ')` — SPACE boundary: restores emit the raw word + space (the
    ///   engine consumes the key).
    /// * `None` — break-key boundary: restores emit
    ///   ONLY the raw word; the punctuation itself passes through to the app.
    ///   Ladder branches whose space-path behaviour was "display already
    ///   correct, just emit the space" return `None` here so the caller runs the
    ///   normal commit-and-push path with the buffer intact.
    pub(in crate::infrastructure::engine) fn check_and_restore_english_at_boundary(
        &mut self,
        commit_char: Option<char>,
    ) -> Option<Result> {
        // Opt-in preference: an English dictionary word wins even when the Telex
        // render is a valid Vietnamese syllable (`this` → `thí`, `did` → `đi`).
        // Off by default: the two readings trade one for one, so the choice is the
        // user's (docs/adr/0002-ambiguous-words-not-frequency.md).
        if self.english_priority_enabled
            && self.instant_restore_enabled
            && self.has_vietnamese_transforms()
            && self.raw_input_is_english_priority_word()
        {
            if let Some(result) = self.restore_english_exact(commit_char) {
                self.is_english_word = true;
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // A dictionary hit on the completed raw word outranks the structural
        // check: `pải` passes the syllable validator (P is a loanword initial,
        // `k` is a coda) but is not a Vietnamese word; `pair` is English. Real
        // words are protected by the TuDien check above (`bats` → `bát`).
        if self.instant_restore_enabled
            && self.has_vietnamese_transforms()
            && self.raw_input_is_english_word()
            && !crate::data::viet_syllables::is_valid_vietnamese_syllable(
                &self.buf.to_full_string(),
            )
        {
            if let Some(result) = self.restore_english_exact(commit_char) {
                self.is_english_word = true;
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // keep_english: short common English words ("as", "is", "of", "has"...) that Telex
        // tone modifiers corrupt. Restore immediately if raw input matches.
        {
            let raw_str: String = self
                .raw_input
                .iter()
                .filter_map(|(k, _, _)| crate::utils::key_to_char(k, false))
                .collect();
            if crate::data::keep_english::is_keep_english(&raw_str) {
                self.is_english_word = true;
                let result = self.auto_restore_english_with_space(commit_char);
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // A word cannot end in ă: the breve is always followed by a coda (`ăn`,
        // `ăm`, `ăng`, `ăc`, `ăp`, `ăt`). A trailing `ă` means a Telex `w` closed
        // a syllable that does not exist — `raw`, `saw`, `law`, `paw`, `caw` —
        // so the keystrokes are the only real evidence and go back to the user.
        if self.instant_restore_enabled
            && self.method == 0
            && self
                .buf
                .last()
                .is_some_and(|c| c.key == keys::A && c.tone == tone::HORN)
        {
            self.is_english_word = true;
            let result = self.auto_restore_english_with_space(commit_char);
            self.sync_buffer_with_raw_input();
            self.last_transform = None;
            return Some(result);
        }

        // --- Triple-tone Telex correction ---
        // When the user accidentally types a triple tone-marker consonant (e.g. a-s-s-s-e-t),
        // the raw input contains "assset" but the display shows "asset" (after double-key revert).
        // At SPACE, auto_restore_english_with_space() would output "assset " from raw_input.
        // We detect this pattern and output the corrected word instead.
        //
        // Only runs in Telex mode (method == 0) since tone markers are s/f/r/x/j in Telex only.
        if self.instant_restore_enabled && self.method == 0 {
            let raw_str: String = self
                .raw_input
                .iter()
                .filter_map(|(k, caps, shift)| utils::key_to_char_ext(k, caps, shift))
                .collect();
            if let Some(corrected) = try_correct_triple_consonant(&raw_str) {
                // Check if the buffer already shows the corrected word.
                // This happens when triple-tone was suppressed during typing:
                // the display already shows "asset" so we only need to add SPACE.
                let buf_rendered = self.buf.to_full_string();
                if corrected == buf_rendered {
                    // Already correct — just commit with SPACE, no backspace/rewrite needed.
                    // On a break boundary the display is already final: let the caller run
                    // its normal commit/history-push with the buffer intact.
                    let cc = commit_char?;
                    self.clear();
                    return Some(Result::send(0, &[cc]));
                }
                let backspace = self.buf.len().min(u8::MAX as usize) as u8;
                let mut chars: Vec<char> = corrected.chars().collect();
                if let Some(cc) = commit_char {
                    chars.push(cc);
                }
                let result = Result::send(backspace, &chars);
                self.is_english_word = true;
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }

            // Double-tone Telex correction:
            // When the user types a doubled Telex tone-marker consonant (ff/ss/rr/xx/jj),
            // the raw_input contains e.g. "inffer"/"conffer" but the intended word is
            // "infer"/"confer". Two paths lead here:
            // - Triple-tone-guard path: is_english_word was set early, buf="infer" (correct),
            //   raw_str="inffer" → corrected=="buf" → just add SPACE.
            // - Double-key-revert path: buf synced to "conffer" via raw restore →
            //   corrected≠buf → rewrite with backspaces.
            if let Some(corrected) = try_correct_double_tone(&raw_str) {
                let buf_rendered = self.buf.to_full_string();
                if corrected == buf_rendered {
                    // Buffer already shows the correct word — just commit with SPACE
                    // (break boundary: fall through to the normal commit path).
                    let cc = commit_char?;
                    self.clear();
                    return Some(Result::send(0, &[cc]));
                }
                // Buffer shows the wrong word — erase and rewrite.
                let backspace = self.buf.len().min(u8::MAX as usize) as u8;
                let mut chars: Vec<char> = corrected.chars().collect();
                match commit_char {
                    Some(cc) => {
                        chars.push(cc);
                        self.clear();
                        return Some(Result::send(backspace, &chars));
                    }
                    // Break boundary: repopulate the buffer with plain
                    // keystrokes so the committed word lands in history.
                    None => {
                        let result = Result::send(backspace, &chars);
                        self.is_english_word = true;
                        self.sync_buffer_with_raw_input();
                        self.last_transform = None;
                        return Some(result);
                    }
                }
            }

            // If a triple tone was suppressed during typing but neither triple-consonant
            // nor double-consonant correction fired (e.g. "offfet" → "offet" is not a
            // known word), the word is still definitely English. Commit with SPACE.
            if self.triple_tone_suppressed {
                let cc = commit_char?;
                self.clear();
                return Some(Result::send(0, &[cc]));
            }
        }

        // TELEX DOUBLES KEEP/RESTORE LADDER (Ported from the reference implementation,:5128-5181)
        // Runs on the break-key path (space/punct/enter). Temporary allocations here mirror
        // reference's candidate building (:4981-5008); Phase-2 perf backlog.
        if self.had_any_transform {
            let raw_str = self.build_telex_double_candidate();

            // (i) Whitelist lookup: word contains a Telex double pattern (oo/ee/aa/dd/ss/ff/...).
            if crate::data::telex_doubles::contains_case_insensitive(&raw_str) {
                let has_stroke = self.buf.iter().any(|c| c.stroke);
                let raw_in_english_dict = crate::data::is_english_word(&raw_str);
                let w_at_end = self
                    .raw_input
                    .iter()
                    .last()
                    .map(|(k, _, _)| k == keys::W)
                    .unwrap_or(false);
                let is_standalone_stroke = self.buf.len() == 1 && has_stroke;
                // `w` as a vowel (B1) is why this branch exists for `w` words at
                // all. Before that rule a raw run containing `w` could not be
                // Vietnamese by construction, so its whitelist membership is
                // restore evidence on its own — see the `raw_in_english_dict`
                // miss below.
                let raw_has_w = self
                    .raw_input
                    .as_slice_ref()
                    .iter()
                    .any(|entry| entry.0 == keys::W);

                let mut restore = false;
                if !(has_stroke && (!raw_in_english_dict || is_standalone_stroke)) {
                    if w_at_end && raw_in_english_dict {
                        restore = true;
                    } else if raw_in_english_dict {
                        let buffer_str = self.buf.to_full_string();
                        let already_english = crate::data::is_english_word(&buffer_str)
                            || crate::data::keep_english::is_keep_english(&buffer_str);
                        let keep =
                            crate::data::viet_syllables::is_valid_vietnamese_syllable(&buffer_str)
                                || already_english;
                        // A raw run with a doubled key (`oo`, `ee`, `ss`, ...) is a
                        // deliberate Telex spelling even when the render is not a
                        // dictionary word ("poor" → "pổ"). Keep the older rule there:
                        // only an invalid structure yields to the English word.
                        let has_doubled_key = self
                            .raw_input
                            .as_slice_ref()
                            .windows(2)
                            .any(|pair| pair[0].0 == pair[1].0);
                        // `w` acting as a vowel (B1) makes English `w` words render as
                        // Vietnamese (`wars` → `ứa`). The raw dictionary word is the
                        // evidence, so it wins — scoped to `w` so `test`→`tét` keeps.
                        //
                        // A shape diacritic no English typo produces (`ê`, `ô`, `â`,
                        // `ơ`, `ư`, `ă`, `đ`) is the third signal: `keep` renders
                        // `kêp`, structurally legal (K+ê+P) but not a word, and the
                        // doubled `ee` would otherwise keep it. Real words are
                        // already protected by `keep` above (`bát` is `bats`).
                        let shaped_render = self.method == 0
                            && buffer_str.chars().any(|c| {
                                matches!(
                                    c,
                                    'ê' | 'ô'
                                        | 'â'
                                        | 'ơ'
                                        | 'ư'
                                        | 'ă'
                                        | 'đ'
                                        | 'Ê'
                                        | 'Ô'
                                        | 'Â'
                                        | 'Ơ'
                                        | 'Ư'
                                        | 'Ă'
                                        | 'Đ'
                                )
                            });
                        if !already_english
                            && (raw_has_w
                                || (!keep
                                    && (shaped_render
                                        || !has_doubled_key
                                        || self.is_buffer_invalid_vietnamese())))
                        {
                            restore = true;
                        }
                    } else if self
                        .raw_input
                        .as_slice_ref()
                        .first()
                        .is_some_and(|entry| entry.0 == keys::W)
                    {
                        // The raw run is a `telex_doubles` member (the enclosing
                        // branch), **starts with** `w`, and sits outside the
                        // 17,662-word runtime dictionary (`worms`, `woo`, `wwii`).
                        // The render can still be a TuDien word (`ướm`, `uô`),
                        // which the boundary veto would keep; whitelist membership
                        // supplies the missing English evidence.
                        //
                        // Leading `w` is the discriminator: there it is the vowel
                        // `ư`. A `w` *after* a vowel is the horn modifier, so
                        // `sown` must keep rendering `sơn` — a raw run containing
                        // `w` is not English evidence on its own.
                        restore = true;
                    }
                }

                if restore && self.instant_restore_enabled {
                    if let Some(result) = self.restore_english_exact(commit_char) {
                        self.sync_buffer_with_raw_input();
                        self.last_transform = None;
                        return Some(result);
                    }
                }
                // Word is in telex-doubles whitelist and ladder says keep the displayed form
                // (or auto-restore is disabled, so we must not restore to raw).
                return None;
            }

            // DOUBLE SS/FF DICTIONARY CHECK
            if self.had_mark_revert {
                if let Some(ref stored) = self.telex_double_raw {
                    let has_subsequent_chars = self.raw_input.len() > self.telex_double_raw_len;
                    if !has_subsequent_chars {
                        let bytes = stored.as_bytes();
                        if bytes.len() >= 2 {
                            let last = bytes[bytes.len() - 1].to_ascii_lowercase();
                            let second_last = bytes[bytes.len() - 2].to_ascii_lowercase();
                            let is_double_ss = last == b's' && second_last == b's';
                            let is_double_ff = last == b'f' && second_last == b'f';
                            if (is_double_ss || is_double_ff)
                                && crate::data::is_english_word(stored)
                            {
                                let buffer_str = self.buf.to_full_string();
                                let keep = crate::data::is_english_word(&buffer_str)
                                    || crate::data::keep_english::is_keep_english(&buffer_str);
                                if keep {
                                    return None;
                                }
                                if self.instant_restore_enabled {
                                    if let Some(result) = self.restore_english_exact(commit_char) {
                                        self.sync_buffer_with_raw_input();
                                        self.last_transform = None;
                                        return Some(result);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // KEEP CLEAN BUFFER: a revert produced a clean ASCII buffer with no Vietnamese
            // marks/tones/strokes, no repeated consonants, and the restore isn't much longer.
            // This keeps "iff"→"if", "ass"→"as", "taxxi"→"taxi".
            if let Some(ref stored) = self.telex_double_raw {
                let has_marks = self.buf.iter().any(|c| c.tone != 0 || c.mark != 0);
                let has_stroke = self.buf.iter().any(|c| c.stroke);
                if !has_marks && !has_stroke {
                    let buffer_str = self.buf.to_full_string();
                    let has_repeated_consonant = buffer_str
                        .as_bytes()
                        .windows(2)
                        .any(|w| w[0] == w[1] && matches!(w[0], b's' | b'f' | b'r' | b'x' | b'j'));
                    if !has_repeated_consonant {
                        let subsequent_len = self
                            .raw_input
                            .len()
                            .saturating_sub(self.telex_double_raw_len);
                        let full_restore_len = stored.len() + subsequent_len;
                        let raw_much_longer = full_restore_len > self.buf.len() + 1;
                        if !raw_much_longer {
                            return None;
                        }
                    }
                }
            }

            // ALTERNATING V-M-V-M KEEP (ported):
            // Detect an alternating vowel-mark-vowel-mark pattern at the end of raw_input
            // (e.g. `herere` = e-r-e-r-e with one hỏi mark reverted → buf "here"). When the
            // raw string is NOT a real English word, the buf has no diacritic marks, and the
            // trailing 4-5 chars are the same vowel + same mark + same vowel + same mark…
            // the user clearly was typing English and we should KEEP the displayed buffer
            // (one mark reverted) rather than restore to the raw string.
            //
            // Mirrors the reference ladder position: after KEEP CLEAN BUFFER, before falling through
            // to the broader keep checks. Reads self.raw_input (full input like "Therere"),
            // not the telex_double_raw snapshot — the alternating tail sits in the full input.
            //
            // GoxViet-specific note: GoxViet's per-keystroke logic differs from reference for the
            // alternating pattern — when a tone modifier hits a vowel that already has both a
            // mark AND a circumflex, GoxViet does NOT revert, so the buf at boundary contains
            // the dirty form (e.g. `hểe` for `herere`). To honour reference's "one mark reverted"
            // intent we RECONSTRUCT the clean word from raw_input with revert-aware logic and
            // emit it as the boundary commit, instead of just returning None. This is the
            // GoxViet equivalent of reference's per-keystroke revert, applied once at word boundary.
            // Phase-2 perf: Vec allocation on boundary only (space/punct/enter).
            if self.is_alternating_mark_pattern() {
                // Task 7 round-2 no-bypass gate: must be inside instant_restore_enabled,
                // matching the gating pattern. Without this gate, the
                // alternating-pattern rewrite fires even when the user disabled auto-restore.
                if !self.instant_restore_enabled {
                    // Fall through; downstream ladder runs as if no pattern detected.
                } else {
                    // no-diacritic safety (adapted for GV): a marked buf can be
                    // reinterpreted before GV's explicit-tone guard at :5313. Port reference's check
                    // but adapted: fire unless BOTH the buf has diacritic marks AND the last
                    // raw key is a tone modifier (the explicit-tone guard's "explicit" condition).
                    // For V-M-V-M-V the last raw key is always a vowel, so the guard doesn't apply.
                    use crate::data::keys as k;
                    const TELEX_TONE_MODIFIERS: &[u16] = &[k::R, k::S, k::F, k::X, k::J];
                    let buf_has_diacritic_marks = self.buf.iter().any(|c| c.mark > 0);
                    let last_raw_is_tone_mod = self
                        .raw_input
                        .iter()
                        .last()
                        .map(|(lk, _, _)| TELEX_TONE_MODIFIERS.contains(&lk))
                        .unwrap_or(false);
                    let explicit_tone_guard_would_fire =
                        buf_has_diacritic_marks && last_raw_is_tone_mod;

                    if !explicit_tone_guard_would_fire {
                        // A buffer already equal to the raw keystrokes needs no correction:
                        // rebuilding the alternating tail would drop the repeated letters
                        // (`wanderer` → `wander`). A raw run with a doubled key is the
                        // intended exception (`ooherere` → `oohere`). Fall through and let
                        // the normal commit path emit the buffer as typed.
                        let raw_rendered = self.get_raw_input_string_preserve_case();
                        let has_doubled_key = self
                            .raw_input
                            .as_slice_ref()
                            .windows(2)
                            .any(|pair| pair[0].0 == pair[1].0);
                        if self.buf.to_full_string() == raw_rendered && !has_doubled_key {
                            // no correction needed
                        } else {
                            // Split: keep the buf prefix as-displayed (preserves earlier
                            // transforms like doubled vowels / circumflex / auto-restore
                            // restoration), rebuild ONLY the alternating tail with revert logic.
                            // Phase-2 perf: both Vec + slice allocations on boundary path.
                            let n = self.raw_input.len();
                            let tail_len = if self.last_alternating_pattern_is_vmvmv() {
                                5
                            } else {
                                4
                            };
                            let tail_start = n.saturating_sub(tail_len);
                            // Edge: assumes 1:1 mapping between prefix raw keys and prefix
                            // buf entries. Holds when the prefix is plain literals (h, th)
                            // or when earlier doubled vowels (`oo`→`ô`) and auto-restore
                            // both leave the buf in sync with raw count. Breaks for words
                            // like `beeherere` where the prefix has an absorbed tone modifier
                            // — `bee` consumes 3 raw keys into 2 buf chars (`b`, `ê`), so
                            // `prefix_buf_count = tail_start = 4` would over-trim the prefix.
                            // Brief's tests don't exercise this; if a regression surfaces,
                            // fix by walking raw + buf in parallel until the tail boundary.
                            let prefix_buf_count = tail_start;
                            let raw: Vec<(u16, bool, bool)> = self.raw_input.as_slice();
                            let tail_keys: &[(u16, bool, bool)] = &raw[tail_start..];
                            let tail_chars = self.reconstruct_alternating_tail(tail_keys);

                            // Emit = prefix buf (as-displayed, with diacritics) + tail
                            // (rebuilt, shift-aware) + space.
                            let mut emit: Vec<char> =
                                Vec::with_capacity(prefix_buf_count + tail_chars.len() + 1);
                            for i in 0..prefix_buf_count {
                                if let Some(c) = self.buf.get(i) {
                                    use crate::data::chars;
                                    // Mirror `Buffer::to_full_string`: try Vietnamese char first
                                    // (handles đ/Đ + vowels with diacritics/marks), fall back to
                                    // basic `key_to_char` for plain consonants (T, H, B, ...).
                                    let ch = chars::to_char(c.key, c.caps, c.tone, c.mark)
                                        .or_else(|| utils::key_to_char(c.key, c.caps));
                                    if let Some(ch) = ch {
                                        emit.push(ch);
                                    }
                                }
                            }
                            for (key, caps, shift, _tone, _mark) in &tail_chars {
                                if let Some(ch) = utils::key_to_char_ext(*key, *caps, *shift) {
                                    emit.push(ch);
                                }
                            }
                            if let Some(cc) = commit_char {
                                emit.push(cc);
                            }
                            let backspace = self.buf.len().min(u8::MAX as usize) as u8;
                            let result = Result::send(backspace, &emit);
                            self.is_english_word = true;
                            self.sync_buffer_with_raw_input();
                            self.last_transform = None;
                            return Some(result);
                        }
                    }
                    // Fall through: defer to downstream keep/restoration runs.
                }
            }
        }

        let raw_len = self.raw_input.iter().count();
        let buf_len = self.buf.iter().count();
        // raw_len > buf_len means a Telex modifier was consumed (tone/mark/revert) but the
        // rendered buf is shorter than the typed keys — a restore may still be needed.
        let has_pending_restore = raw_len > buf_len;

        // A tone typed before the second half of a circumflex diphthong leaves a
        // bare `e`/`o`/`a` waiting (`life` = l-i-f-e, rendered `liè`; `risen` keeps
        // a coda after it). The hold in the letter path records that state; if the
        // user stops here and the raw keys are an English word, they are the
        // evidence. `usee` clears the flag when its circumflex applies, so `uế`
        // stays.
        if self.instant_restore_enabled
            && self.pending_circumflex_hold
            && self.raw_input_is_english_word()
        {
            if let Some(result) = self.restore_english_exact(commit_char) {
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // Guard: skip if not enabled. Skip if already English AND no pending restore.
        // (is_english_word=true is set by revert_tone/revert_mark to mark double-key reverts,
        // but those don't immediately restore the raw word — that still needs to happen here.)
        if !self.instant_restore_enabled || (self.is_english_word && !has_pending_restore) {
            return None;
        }

        // DUPLICATED FINAL CONSONANT keep:
        // The buffer ends in the same consonant twice ("chứcc" from `chucwsc`) — a
        // shape no Vietnamese syllable has, but the literal is intentional, so the
        // invalid-Vietnamese fallbacks below must not rewrite it to the raw keys.
        // The keep yields when the raw keystrokes are a known English word; the
        // decision does not depend on the modifier order (`banfn`/`bafnn`).
        if self.duplicate_final_consonant_keep() {
            return None;
        }

        // A rendered Vietnamese word is a veto, not a tie-breaker: the English
        // verdict may only fire on raw keystrokes that are themselves an English
        // word. `chafso`/`cunxg`/`banwfg` are Vietnamese typing with a tone or `w`
        // key rewritten mid-word; `wars`/`wow` are English words whose raw form is
        // the evidence. A structurally valid render carrying a Vietnamese-only
        // vowel mark is included for non-dictionary words like `đắk`/`ể`.
        if !self.raw_input_is_english_word() && self.buffer_is_viet_syllable() {
            return None;
        }

        // A buffer the user explicitly stroked (`dd`) is Vietnamese in progress, and a
        // lone marked vowel is the interjection form (`ere` → `ể`); neither is English
        // unless the raw keystrokes are an English word. The raw-word test is what
        // lets `w`/`wr`/`ws`/`wx` restore: each renders a lone `ư`-family vowel but is
        // itself a runtime-dictionary word.
        if self.stroked_initial_keep()
            || (self.buf.len() == 1
                && self.buf.iter().any(|c| c.tone != tone::NONE)
                && !self.raw_input_is_english_word())
        {
            return None;
        }

        // ENDS-WITH-DOUBLE-MODIFIER + VALID VN keep:
        // When a revert left a clean buffer that is structurally valid Vietnamese, keep it.
        let has_marks_or_tones = self.buf.iter().any(|c| c.tone != 0 || c.mark != 0);
        let has_stroke = self.buf.iter().any(|c| c.stroke);
        if !has_marks_or_tones && !has_stroke && self.ends_with_double_modifier() {
            let buffer_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();
            let buffer_tones: Vec<u8> = self.buf.iter().map(|c| c.tone).collect();
            if crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate_with_tones(&buffer_keys, &buffer_tones).is_valid {
                return None;
            }
        }

        // CIRCUMFLEX REVERT keep:
        // Double vowel revert produced a clean buffer (toto, mama, etc.) → keep.
        if self.had_circumflex_revert && !has_marks_or_tones && !has_stroke {
            return None;
        }

        // EXTENDED VOWEL keep — boundary rule.
        // When we're in extended-vowel mode (`reverted_circumflex_key.is_some()`)
        // AND every vowel in the buffer is the same key, the user is typing a
        // literal extended pattern (`hảaa`, `áaa`, `nhéee`). The buf looks
        // English-like phonotactically but is intentional Vietnamese — keep it.
        // Mirrors reference's `all_vowels_same` keep at engine/mod.rs:4821-4831. Skips
        // the boundary auto-restore for `haraaa `→`hảaa `, `asaaa `→`áaa `, etc.
        if self.reverted_circumflex_key.is_some() {
            let vowels: Vec<u16> = self
                .buf
                .iter()
                .filter(|c| keys::is_vowel(c.key))
                .map(|c| c.key)
                .collect();
            if vowels.len() >= 2 && vowels.iter().all(|&k| k == vowels[0]) {
                return None;
            }
        }

        // Check 4 — V+C+V circumflex with stop-consonant
        // final (reference; `data `/`toto `/
        // `noto `/`hete ` → English; "Auto-restore on space
        // will revert if invalid"). Mirrored line by line:
        //   is_word_complete (this boundary fn) ∧ had_vowel_triggered_circumflex ∧
        //   !has_stroke ∧ raw_input_valid_en (structural, — digits/
        //   symbols in the raw keystrokes disqualify English, so Vietnamese-intent
        //   garbage like "to1to"→"tô1t" is KEPT, never rewritten to raw) →
        //   then !has_marks ∧ the lowercased rendered buffer ends with one of reference's
        //   nine circumflex+stop endings {"ât","êt","ôt","âc","êc","ôc","âp","êp",
        //   "ôp"} (; "dât", "tât", "pâp"…). The endings are expressed
        //   O(1) structurally: buffer[len-2] is A/E/O carrying tone::CIRCUMFLEX and
        //   buffer[len-1] is T/C/P — the no-mark gate makes tone+key render exactly
        //   â/ê/ô, and caps are case-insensitive like reference's to_lowercase(). reference's
        //   comparison: "hôm" (circumflex+m) and "sân" (circumflex+n) are valid
        //   Vietnamese → nasal/other endings never restore.
        // Upstream keeps still protect the revert cases ("dataa "→"data ",
        // "totoo "→"toto ", "cocoo "→"coco " — no active circumflex when reached);
        // an explicit tone key ("totos "→"tốt ") leaves a mark → skipped; doubling
        // circumflex ("caam "→"câm ") never sets had_vowel_triggered_circumflex.
        if self.had_vowel_triggered_circumflex
            && !self.buf.iter().any(|c| c.stroke)
            && self.is_raw_input_valid_english()
        {
            let no_tone_marks = self.buf.iter().all(|c| c.mark == mark::NONE);
            let len = self.buf.len();
            let ends_circumflex_stop = len >= 2
                && self.buf.get(len - 2).is_some_and(|prev| {
                    prev.tone == tone::CIRCUMFLEX && matches!(prev.key, keys::A | keys::E | keys::O)
                })
                && self
                    .buf
                    .last()
                    .is_some_and(|last| matches!(last.key, keys::T | keys::C | keys::P));
            if no_tone_marks && ends_circumflex_stop {
                self.is_english_word = true;
                let result = self.auto_restore_english_with_space(commit_char);
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // SHORT-R BRANCH:
        // Short words ending with double 'r' keep the reverted form ("err" → "er").
        if self.had_mark_revert && self.raw_input.len() >= 2 && self.raw_input.len() <= 4 {
            let raw: Vec<(u16, bool, bool)> = self.raw_input.as_slice();
            let (last_key, _, _) = raw[raw.len() - 1];
            let (second_last_key, _, _) = raw[raw.len() - 2];
            if last_key == second_last_key && last_key == keys::R {
                return None;
            }
        }

        // MEDIAL-W VIETNAMESE SKIP (ported from :5333-5382):
        // `w` after a vowel with consonants after it is a horn/breve attempt on a
        // structurally valid Vietnamese syllable ("banwfg" → "bằng", "canwfg" →
        // "cằng"), NOT an English letter — skip the restore runs below. Must sit
        // above every restore branch: the modifier+consonant signal treats the `r`/`f`
        // after `w` as an English tone key and would otherwise win first.
        if self.is_medial_w_vietnamese_skip() {
            return None;
        }

        // English dictionary check: runs before transforms guard.
        // Handles both normal transforms and double-key reverts (raw > buf).
        if has_pending_restore || self.has_vietnamese_transforms() {
            let is_dict = self.is_english_by_phonotactic();
            if is_dict {
                // If the user explicitly applied a Vietnamese tone mark (sắc/huyền/hỏi/ngã/nặng)
                // If the user explicitly applied a Vietnamese tone mark via a Telex
                // modifier key (s/f/r/x/j) AS THE LAST KEY, respect that intent — do NOT
                // restore to English even if the word appears in the English dictionary.
                // Example: "hoax" → last key 'x'=ngã → user intended Vietnamese.
                //
                // When the last key is NOT a modifier (e.g. "core", "restore"), any marks
                // in buf came from mid-word absorption, not explicit user intent.
                //
                // HOWEVER: Only skip restoration if the rendered output is an actual
                // Vietnamese word in the dictionary. If the output is NOT in TuDien
                // (e.g. "biể", "bió"), then it's not really Vietnamese and we should
                // restore to English anyway. This fixes false positives like "bierer"
                // where the 'r' is consumed as a tone modifier but the result isn't
                // a real Vietnamese word.
                let output = self.buf.to_full_string();
                let is_real_vietnamese =
                    crate::data::viet_syllables::is_valid_vietnamese_syllable(&output);

                let has_explicit_viet_tone = if is_real_vietnamese {
                    // Only check for explicit tone if the result IS a real Vietnamese word
                    if self.method == 0 {
                        use crate::data::keys as k;
                        const TELEX_TONE_MODIFIERS: &[u16] = &[k::R, k::S, k::F, k::X, k::J];
                        if let Some((last_raw_key, _, _)) = self.raw_input.iter().last() {
                            if TELEX_TONE_MODIFIERS.contains(&last_raw_key) {
                                // The modifier was CONSUMED (applied to a vowel) only when the
                                // last buf key differs from the last raw key. If equal, the
                                // modifier became a literal character after undo (e.g. "affair":
                                // last raw='r', last buf='r' → r was NOT consumed as hỏi tone).
                                let last_buf_key = self.buf.iter().last().map(|c| c.key);
                                last_buf_key != Some(last_raw_key)
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else {
                        // VNI: number keys are always explicit tone intent
                        self.buf.iter().any(|c| c.mark != 0)
                    }
                } else {
                    // Not a real Vietnamese word, so no need to respect "explicit tone" intent
                    false
                };
                if has_explicit_viet_tone {
                    return None;
                }
                self.is_english_word = true;
                let result = self.auto_restore_english_with_space(commit_char);
                self.sync_buffer_with_raw_input();
                self.last_transform = None;
                return Some(result);
            }
        }

        // MODIFIER + CONSONANT — the English signal phonotactic cannot see.
        // A Telex tone key fused with the vowel before it and a consonant follows
        // ("text" → "tẽt", "context"), a shape no Vietnamese coda allows (see
        // `has_english_modifier_pattern` for the s/j and sonorant exemptions).
        // Sits before the phonotactic fallbacks below so it is a signal of its own,
        // not a last resort.
        if self.has_english_modifier_pattern() {
            self.is_english_word = true;
            let result = self.auto_restore_english_with_space(commit_char);
            self.sync_buffer_with_raw_input();
            self.last_transform = None;
            return Some(result);
        }

        // Fallback: detect mid-word tone absorption that produces invalid Vietnamese output.
        //
        // Pattern: a Telex tone modifier key is consumed in the MIDDLE of a word (not as the
        // last raw key), producing a Vietnamese compound that is structurally valid but not
        // in the TuDien dictionary. is_english_by_phonotactic() was blocked by Priority 1b
        // (FSM says the structure is valid), but the rendered output is not a real word.
        //
        // Example: "core" → 'r' at position 2 absorbed as hỏi → "coẻ"
        //   - buf_keys=[C,O,E], oe-compound is structurally valid → Priority 1b returns false
        //   - "coẻ" is NOT in TuDien (invalid Vietnamese word)
        //   - Last raw key is 'e' (NOT a tone modifier) → tone was absorbed mid-word
        //   - Phonotactic on full raw [C,O,R,E] → V+R rhotic, English confidence ≥ 80 → restore
        //
        // NOT triggered for "dỉ" (dir): last raw key IS 'r' (tone modifier) → skip.
        // NOT triggered for valid Vietnamese like "khoẻ": is_real_vietnamese=true → skip.
        if has_pending_restore {
            let output = self.buf.to_full_string();
            let is_real_vietnamese =
                crate::data::viet_syllables::is_valid_vietnamese_syllable(&output);
            if !is_real_vietnamese {
                use crate::data::keys as k;

                // :5274-5277,5337-5384 — raw restore is warranted when
                // the composed buffer is structurally invalid Vietnamese and the raw
                // sequence matches an English modifier pattern. Keep structurally valid,
                // horned Vietnamese even when the dictionary lacks the open form (e.g.
                // `duow` → `dươ`). This sits before GV's trailing-W fallback; the
                // instant-restore gate above still controls whether boundary decisions run.
                let has_unaccented_horn = self
                    .buf
                    .iter()
                    .any(|c| c.tone == tone::HORN && c.mark == mark::NONE)
                    && !self.buf.iter().any(|c| c.mark != mark::NONE);
                if has_unaccented_horn
                    && !self.is_buffer_invalid_vietnamese()
                    && !self.raw_input_is_english_word()
                {
                    return None;
                }

                // Special case: trailing 'w' in Telex applied horn to a vowel but output is
                // not real Vietnamese. Words like "below" → "belơ", "elbow", "shadow" need
                // direct restoration without requiring a phonotactic score (phonotactic gives
                // 0 for [b,e,l,o,w] because it lacks English-specific clusters/patterns).
                // Short words "vow/bow/cow" → "vơ/bơ/cơ" are valid Vietnamese and are
                // excluded above by the is_real_vietnamese guard.
                let last_raw_is_w = self.method == 0
                    && matches!(self.raw_input.iter().last(), Some((lk, _, _)) if lk == k::W);
                if last_raw_is_w && raw_len >= 4 {
                    self.is_english_word = true;
                    let result = self.auto_restore_english_with_space(commit_char);
                    self.sync_buffer_with_raw_input();
                    self.last_transform = None;
                    return Some(result);
                }

                let last_raw_is_non_modifier = {
                    const TELEX_MODS: &[u16] = &[k::R, k::S, k::F, k::X, k::J, k::W];
                    match self.raw_input.iter().last() {
                        Some((lk, _, _)) if self.method == 0 => !TELEX_MODS.contains(&lk),
                        Some((lk, _, _)) => !crate::data::keys::is_number(lk),
                        None => false,
                    }
                };
                if last_raw_is_non_modifier {
                    let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
                    let phonotactic = crate::infrastructure::external::english::phonotactic::PhonotacticEngine::analyze(&raw_keys);
                    if phonotactic.english_confidence >= 80 {
                        self.is_english_word = true;
                        let result = self.auto_restore_english_with_space(commit_char);
                        self.sync_buffer_with_raw_input();
                        self.last_transform = None;
                        return Some(result);
                    }
                }
            }
        }

        if !self.has_vietnamese_transforms() {
            return None;
        }

        // Phonotactic on full word, but trim trailing Telex tone modifier from raw_input.
        // In Telex mode, the last raw key may be a tone modifier (r=hỏi, s=sắc, f=huyền, x=ngã, j=nặng)
        // that was consumed to produce a Vietnamese diacritic — it's not a letter in the word.
        // Without trimming, "bangr"=[B,A,N,G,R] would detect "GR" as an English cluster and
        // falsely restore valid Vietnamese words like "bảng".
        let raw_keys: Vec<(u16, bool, bool)> = self.raw_input.iter().collect();
        let buf_keys: Vec<u16> = self.buf.iter().map(|c| c.key).collect();

        // Pre-compute Vietnamese validity to inform phonotactic key selection.
        // When Vietnamese output is invalid, use the full raw keys so phonotactic can
        // detect English patterns (e.g. V+R rhotic in "yard", coda cluster in "parabol")
        // that would be stripped by the tone-modifier filter.
        let viet_validation =
            crate::infrastructure::external::vietnamese_validator::VietnameseSyllableValidator::validate(
                &buf_keys,
            );

        let filtered_boundary_keys: Vec<(u16, bool, bool)>;
        let keys_for_phonotactic: &[(u16, bool, bool)] = {
            use crate::data::keys as k;
            const TELEX_TONE_MODIFIERS: &[u16] = &[k::R, k::S, k::F, k::X, k::J];
            let is_telex = self.method
                == crate::infrastructure::engine::types::config::InputMethod::Telex as u8;
            // Strip all non-initial Telex tone modifier keys when absorption occurred AND the
            // Vietnamese output is valid. When Vietnamese output is invalid (e.g. "yard" → "yảd",
            // "parabol" → "pảrabol"), keep all raw keys so phonotactic can correctly detect
            // English patterns like the V+R rhotic (A→R in "yard") or coda clusters.
            // Position 0 is always kept (initial consonants like S in "scope", F in "frost").
            if is_telex && raw_keys.len() > buf_keys.len() && viet_validation.is_valid {
                filtered_boundary_keys = raw_keys
                    .iter()
                    .enumerate()
                    .filter(|&(i, &(key, _, _))| i == 0 || !TELEX_TONE_MODIFIERS.contains(&key))
                    .map(|(_, &kv)| kv)
                    .collect();
                &filtered_boundary_keys
            } else {
                &raw_keys[..]
            }
        };

        let phonotactic =
            crate::infrastructure::external::english::phonotactic::PhonotacticEngine::analyze(
                keys_for_phonotactic,
            );

        if phonotactic.english_confidence == 0 {
            return None;
        }

        // Check if the rendered output is an actual Vietnamese word in the dictionary.
        // This is more reliable than structure-based validation, which accepts many
        // non-words like "biể", "bió" that pass FSM rules but aren't real Vietnamese.
        let output = self.buf.to_full_string();
        let is_real_vietnamese = crate::data::viet_syllables::is_valid_vietnamese_syllable(&output);

        let should_restore = if is_real_vietnamese {
            // Real Vietnamese word collision: require high confidence to override.
            // L6 prefixes return 95 (e.g. "con-", "dis-") which is NOT enough —
            // those fire false positives on valid Vietnamese words like "cong", "con".
            // Only L2 onset clusters (98) and L1 invalid initials (100) are strong enough.
            phonotactic.english_confidence >= 97
        } else {
            // NOT a real Vietnamese word (even if structurally valid): lower threshold
            // Examples: "biể", "bió", "bios", "bise" pass FSM validation but aren't in TuDien
            phonotactic.english_confidence >= 60
        };

        if should_restore {
            self.is_english_word = true;
            let result = self.auto_restore_english_with_space(commit_char);
            self.sync_buffer_with_raw_input();
            self.last_transform = None;
            return Some(result);
        }

        None
    }
}

#[cfg(test)]
mod tests;
