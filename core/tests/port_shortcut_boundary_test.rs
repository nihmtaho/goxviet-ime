//! reference: word-boundary shortcuts fire on punctuation/Enter, not only Space.
use goxviet_core::engine::Engine;
use goxviet_core::features::shortcut::Shortcut;
use goxviet_core::utils::type_word;

fn engine_with_shortcut(trigger: &str, replacement: &str) -> Engine {
    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);
    // shortcuts_enabled defaults to true — no extra call needed
    let s = Shortcut::new(trigger, replacement); // OnWordBoundary by default
    assert!(e.shortcuts_mut().add(s));
    e
}

#[test]
fn boundary_shortcut_fires_on_period() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko."), "không.");
}

#[test]
fn boundary_shortcut_fires_on_enter() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko\n"), "không\n");
}

#[test]
fn boundary_shortcut_fires_on_enter_with_auto_capitalise() {
    let mut e = engine_with_shortcut("ko", "không");
    e.set_auto_capitalise(true);
    assert_eq!(type_word(&mut e, "ko\n"), "không\n");
}

#[test]
fn space_trigger_still_appends_space() {
    let mut e = engine_with_shortcut("ko", "không");
    assert_eq!(type_word(&mut e, "ko "), "không ");
}
