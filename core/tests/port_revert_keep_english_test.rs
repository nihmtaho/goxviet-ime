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
