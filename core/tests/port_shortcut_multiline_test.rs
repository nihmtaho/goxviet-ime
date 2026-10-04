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
    assert_eq!(
        t.try_match("addr", Some(' '), true).unwrap().output,
        "123 Nguyễn Huệ\nQuận 1\nTP.HCM "
    );
}

#[test]
fn multiline_preserves_newlines() {
    let s = Shortcut::new("sig2", "Dòng 1\nDòng 2\nDòng 3");
    assert!(s.replacement.contains('\n'));
}

#[test]
fn multiline_case_matching_upper() {
    let t = table("sig", "Trân trọng\nNguyễn Văn A");
    assert_eq!(
        t.try_match("SIG", Some(' '), true).unwrap().output,
        "TRÂN TRỌNG\nNGUYỄN VĂN A "
    );
}

#[test]
fn multiline_titlecase_leaves_later_lines() {
    let t = table("sig", "Trân trọng\nNguyễn Văn A");
    assert_eq!(
        t.try_match("Sig", Some(' '), true).unwrap().output,
        "Trân trọng\nNguyễn Văn A "
    );
}

#[test]
fn single_newline_replacement() {
    let t = table("br", "\n");
    assert_eq!(t.try_match("br", Some(' '), true).unwrap().output, "\n ");
}
