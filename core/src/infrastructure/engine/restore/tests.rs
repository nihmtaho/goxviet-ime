use crate::infrastructure::engine::Engine;
use crate::utils::type_word;

// ESC restore test cases: input with ESC (\x1b) → expected raw ASCII
// ESC restores to exactly what user typed (including modifier keys)
const TELEX_ESC_RESTORE: &[(&str, &str)] = &[
    ("text\x1b", "text"),     // tẽt → text
    ("user\x1b", "user"),     // úẻ → user
    ("esc\x1b", "esc"),       // éc → esc
    ("dd\x1b", "dd"),         // đ → dd (stroke restore)
    ("vieejt\x1b", "vieejt"), // việt → vieejt (all typed keys)
    ("Vieejt\x1b", "Vieejt"), // Việt → Vieejt (preserve case)
];

const VNI_ESC_RESTORE: &[(&str, &str)] = &[
    ("a1\x1b", "a1"),         // á → a1
    ("vie65t\x1b", "vie65t"), // việt → vie65t
    ("d9\x1b", "d9"),         // đ → d9
];

#[test]
fn test_telex_esc_restore() {
    // ESC restore is disabled by default, enable it for this test
    for (input, expected) in TELEX_ESC_RESTORE {
        let mut e = Engine::new();
        e.set_esc_restore(true);
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "[Telex] '{}' → '{}'", input, result);
    }
}

#[test]
fn test_vni_esc_restore() {
    // ESC restore is disabled by default, enable it for this test
    for (input, expected) in VNI_ESC_RESTORE {
        let mut e = Engine::new();
        e.set_method(1);
        e.set_esc_restore(true);
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "[VNI] '{}' → '{}'", input, result);
    }
}
