//! reference revert-exactness cluster: /off-ESC, hiss,
//! dict-priority, business/lowpass, buss, memee.
//! References:,:5128-5181;
//! english_auto_restore_test.rs:763-767.
use goxviet_core::data::keys;
use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;

fn telex() -> Engine {
    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);
    e
}

#[test]
fn off_esc_restore() {
    assert_eq!(
        type_word(
            &mut {
                let mut e = telex();
                e.set_esc_restore(true);
                e
            },
            "off\x1b"
        ),
        "off"
    );
}

#[test]
fn bass_esc_restore() {
    assert_eq!(
        type_word(
            &mut {
                let mut e = telex();
                e.set_esc_restore(true);
                e
            },
            "bass\x1b"
        ),
        "bass"
    );
}

#[test]
fn aww_esc_restore() {
    assert_eq!(
        type_word(
            &mut {
                let mut e = telex();
                e.set_esc_restore(true);
                e
            },
            "aww\x1b"
        ),
        "aww"
    );
}

#[test]
fn hiss_space_keeps_his() {
    assert_eq!(type_word(&mut telex(), "hiss "), "his ");
}

#[test]
fn buss_space_keeps_bus() {
    assert_eq!(type_word(&mut telex(), "buss "), "bus ");
}

#[test]
fn loss_space_keeps_los() {
    assert_eq!(type_word(&mut telex(), "loss "), "los ");
}

#[test]
fn memee_space_keeps_meme() {
    assert_eq!(type_word(&mut telex(), "memee "), "meme ");
}

#[test]
fn mass_space_restores() {
    assert_eq!(type_word(&mut telex(), "mass "), "mass ");
}

#[test]
fn business_stays() {
    assert_eq!(type_word(&mut telex(), "business "), "business ");
}

#[test]
fn lowpass_stays() {
    assert_eq!(type_word(&mut telex(), "lowpass "), "lowpass ");
}

#[test]
fn daddy_no_restore_when_auto_restore_disabled() {
    let mut e = telex();
    e.set_english_auto_restore(false);
    // With English auto-restore disabled, the ladder must NOT restore to raw.
    // The third 'd' reverts the stroke, leaving buffer "dady"; SPACE commits it as-is.
    assert_eq!(type_word(&mut e, "daddy "), "dady ");
}

// General telex-doubles whitelist ladder (
// english_auto_restore_test.rs:763-767,:232-243).
#[test]
fn daddy_space_restores() {
    assert_eq!(type_word(&mut telex(), "daddy "), "daddy ");
}

#[test]
fn between_space_restores() {
    assert_eq!(type_word(&mut telex(), "between "), "between ");
}

#[test]
fn deeper_space_restores() {
    assert_eq!(type_word(&mut telex(), "deeper "), "deeper ");
}

#[test]
fn teen_space_keeps_vietnamese() {
    // "teen" is in telex_doubles whitelist but "tên" is valid Vietnamese → keep.
    assert_eq!(type_word(&mut telex(), "teen "), "tên ");
}

#[test]
fn off_space_keeps_displayed_of() {
    // GV's displayed buffer after "off" is "of"; ladder (i) keeps DISPLAYED form.
    //
    assert_eq!(type_word(&mut telex(), "off "), "of ");
}

#[test]
fn iff_space_keeps_displayed_if() {
    //
    assert_eq!(type_word(&mut telex(), "iff "), "if ");
}

#[test]
fn eff_space_keeps_displayed_ef() {
    //
    assert_eq!(type_word(&mut telex(), "eff "), "ef ");
}

#[test]
fn aff_space_keeps_displayed_af() {
    //
    assert_eq!(type_word(&mut telex(), "aff "), "af ");
}

#[test]
fn err_space_keeps_displayed_er() {
    //
    assert_eq!(type_word(&mut telex(), "err "), "er ");
}

// Alternating V-M-V-M / V-M-V-M-V keep (reference).
// `herere`: e(acute)+r + e + r + e → revert ONE r-mark keeps buffer "here".
// `therere`: same pattern over "the" + "r" + "e" → "there".
#[test]
fn herere_keeps_here() {
    assert_eq!(type_word(&mut telex(), "herere "), "here ");
}

#[test]
fn therere_keeps_there() {
    assert_eq!(type_word(&mut telex(), "therere "), "there ");
}

// Round 1 review fix: must be gated by instant_restore_enabled (Task 7 round-2
// ruling). When restore is OFF, the alternating-pattern reconstruction must NOT
// fire — the buf keeps its dirty per-keystroke form (no rewrite to "here").
// Without the gate, the ladder rewrites even when the user disabled auto-restore.
//
// GV per-keystroke of "herere" with auto-restore off leaves the buf as "hểe"
// (the dirty form). SPACE commits "hểe " (the displayed buf + space).
#[test]
fn herere_keeps_dirty_buf_when_instant_restore_disabled() {
    let mut e = telex();
    e.set_english_auto_restore(false);
    // With auto-restore off the alternating-pattern keep must NOT fire, so the
    // engine commits the dirty buf + space — NOT a synthetic "here ".
    assert_eq!(type_word(&mut e, "herere "), "hểe ");
}

// Round 1 review fix (Finding 3a): the alternating-pattern keep must preserve the
// displayed prefix — earlier doubled vowels / transforms / auto-restore restoration
// must not be rebuilt by the tail walker. For `ooherere`, GV's per-keystroke
// auto-restores the prefix to literal `ooh` mid-word (after `r` on `ôhe`), so
// the kept buf at SPACE is `ooherere` (clean). The ladder rebuilds only the
// alternating tail (`ere`), yielding `oohere ` (8 chars total: `ooh` + `ere` + ` `).
#[test]
fn ooherere_preserves_oo_prefix_in_alternating_tail() {
    assert_eq!(type_word(&mut telex(), "ooherere "), "oohere ");
}

// Round 1 review fix (Finding 3b): the tail walker must use shift-aware char
// conversion (`key_to_char_ext`), so capitalisation / Shift+symbol survive the
// alternating-pattern rebuild. For `Herere` (capital H), the prefix buf carries
// the `H` and the tail emits `ere` lowercase → `Here `.
#[test]
fn herere_capital_h_preserved_through_tail_rebuild() {
    assert_eq!(type_word(&mut telex(), "Herere "), "Here ");
}

// Round 2 fix: drive the alternating-tail shift path genuinely. `type_word` caps
// uppercase letters via `caps=true` (utils.rs:269,332), so a letter never reaches
// the engine as `caps=false, shift=true` through the harness — a tail-only
// Shift regression is unguarded by `Herere ` (capital `H` is in the prefix). Use
// `on_key_ext` directly to push the two `r` modifiers in the V-M-V-M-V tail as
// `caps=false, shift=true` (real Shift pressed). The walker must emit them as
// literal chars via `key_to_char_ext` (preserving the shift bit → uppercase `R`),
// NOT via `key_to_char` (which would drop shift → lowercase `r`). If the emit
// at mod.rs:5203 is ever reverted to `key_to_char`, this test goes RED with
// `here ` instead of `heRe `.
#[test]
fn alternating_tail_shift_modifiers_emit_capital_r() {
    let mut e = telex();
    // raw = [h, e, R(shift=true), e, R(shift=true), e]
    e.on_key_ext(keys::H, false, false, false);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::R, false, false, true);
    e.on_key_ext(keys::E, false, false, false);
    e.on_key_ext(keys::R, false, false, true);
    e.on_key_ext(keys::E, false, false, false);
    // SPACE
    let r = e.on_key_ext(keys::SPACE, false, false, false);
    let mut out = String::new();
    if r.action == 1 {
        // Apply backspaces (none in this fresh harness) + chars
        for _ in 0..r.backspace {
            out.pop();
        }
        for i in 0..r.count as usize {
            unsafe {
                if let Some(ch) = char::from_u32(*r.chars.offset(i as isize)) {
                    out.push(ch);
                }
            }
        }
    } else {
        out.push(' ');
    }
    assert_eq!(
        out, "heRe ",
        "alternating-tail rebuild must emit Shift-typed `r` modifiers as \
         literal `R` chars (key_to_char_ext path); dropping shift \
         (key_to_char) collapses `R` → `r` and the test REDs"
    );
}
