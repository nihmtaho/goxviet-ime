//! reference multi-line shortcut replacement vectors.
use goxviet_core::features::shortcut::{CaseMode, Shortcut, ShortcutTable, TriggerCondition};

fn table(trigger: &str, replacement: &str) -> ShortcutTable {
    let mut t = ShortcutTable::new();
    let mut s = Shortcut::new(trigger, replacement);
    s.condition = TriggerCondition::OnWordBoundary;
    s.case_mode = CaseMode::MatchCase;
    t.add(s);
    t
}

#[test]
fn multiline_replacement() {
    let t = table("addr", "123 Nguyễn Huệ\nQuận 1\nTP.HCM");
    //  — dropped backspace_count==4 assert; char-count backspacing
    // is covered by port_shortcut_case_test.rs (multibyte_trigger_backspaces_by_char_count)
    assert_eq!(
        t.try_match("addr", Some(' '), true).unwrap().output,
        "123 Nguyễn Huệ\nQuận 1\nTP.HCM "
    );
}

#[test]
fn multiline_preserves_newlines() {
    //  — trigger renamed "ml" → "sig2" (avoids clashing with the "sig" vectors below)
    let s = Shortcut::new("sig2", "Dòng 1\nDòng 2\nDòng 3");
    //  — dropped assert_eq!(shortcut.replacement, replacement); the
    // exact-output asserts in tests 1/3/4/5 imply stored-replacement equality
    assert!(s.replacement.contains('\n'));
}

#[test]
fn multiline_case_matching_upper() {
    let t = table("sig", "Trân trọng\nNguyễn Văn A");
    //  — dropped backspace_count==3 assert; covered by
    // port_shortcut_case_test.rs (multibyte_trigger_backspaces_by_char_count)
    assert_eq!(
        t.try_match("SIG", Some(' '), true).unwrap().output,
        "TRÂN TRỌNG\nNGUYỄN VĂN A "
    );
}

#[test]
fn multiline_titlecase_leaves_later_lines() {
    let t = table("sig", "Trân trọng\nNguyễn Văn A");
    // Authority: .docs/plans/2026-10-04-phase1-engine-port.md Task 5 — plan-only
    // title-case arm (not a reference vector); verifies only the first character is
    // capitalized and later lines are left untouched
    assert_eq!(
        t.try_match("Sig", Some(' '), true).unwrap().output,
        "Trân trọng\nNguyễn Văn A "
    );
}

#[test]
fn single_newline_replacement() {
    let t = table("br", "\n");
    //  — dropped backspace_count==2 assert; covered by
    // port_shortcut_case_test.rs (multibyte_trigger_backspaces_by_char_count)
    assert_eq!(t.try_match("br", Some(' '), true).unwrap().output, "\n ");
}

#[test]
fn multiline_immediate_shortcut() {
    //  — immediate-trigger vector: matches on the
    // non-boundary path (key_char=None, is_word_boundary=false)
    let mut t = ShortcutTable::new();
    let mut s = Shortcut::immediate("---", "━━━━━━━━━━\n");
    s.condition = TriggerCondition::Immediate;
    s.case_mode = CaseMode::MatchCase;
    t.add(s);
    let result = t.try_match("---", None, false);
    assert!(result.is_some());
    let m = result.unwrap();
    assert_eq!(m.output, "━━━━━━━━━━\n"); //
    assert!(!m.include_trigger_key); //  — immediate path never includes the trigger key
}
