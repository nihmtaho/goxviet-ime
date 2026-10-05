//! reference revert-exactness cluster: /off-ESC, hiss,
//! dict-priority, business/lowpass, buss, memee.
//! References:,:5128-5181;
//! english_auto_restore_test.rs:763-767.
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
