//! Review focus: multi-byte triggers must backspace by chars, not bytes.
use goxviet_core::features::shortcut::{CaseMode, Shortcut, ShortcutTable, TriggerCondition};

#[test]
fn multibyte_trigger_backspaces_by_char_count() {
    let mut table = ShortcutTable::new();
    let mut s = Shortcut::new("dà", "X"); // "dà" = 3 bytes, 2 chars
    s.condition = TriggerCondition::OnWordBoundary;
    s.case_mode = CaseMode::Exact;
    assert!(table.add(s));
    let m = table
        .try_match("dà", Some(' '), true)
        .expect("boundary match");
    assert_eq!(m.backspace_count, 2, "must count chars, not bytes");
    assert_eq!(m.output, "X ");
}

#[test]
fn uppercase_input_matches_lowercase_trigger() {
    let mut table = ShortcutTable::new();
    let mut s = Shortcut::new("vn", "Việt Nam");
    s.condition = TriggerCondition::OnWordBoundary;
    s.case_mode = CaseMode::Exact; // isolate lookup behaviour from case transform
    table.add(s);
    assert!(table.try_match("VN", Some(' '), true).is_some());
    assert!(table.try_match("Vn", Some(' '), true).is_some());
}

#[test]
fn match_case_mode_transforms_output() {
    let mut table = ShortcutTable::new();
    table.add({
        let mut s = Shortcut::new("sig", "Trân trọng");
        s.condition = TriggerCondition::OnWordBoundary;
        s.case_mode = CaseMode::MatchCase;
        s
    });
    assert_eq!(
        table.try_match("SIG", Some(' '), true).unwrap().output,
        "TRÂN TRỌNG "
    );
    assert_eq!(
        table.try_match("Sig", Some(' '), true).unwrap().output,
        "Trân trọng "
    );
    assert_eq!(
        table.try_match("sig", Some(' '), true).unwrap().output,
        "Trân trọng "
    );
}

#[test]
fn immediate_multibyte_trigger_backspaces_by_char_count() {
    let mut table = ShortcutTable::new();
    let mut s = Shortcut::immediate("đc", "được"); // "đc" = 3 bytes, 2 chars
    s.case_mode = CaseMode::Exact;
    assert!(table.add(s));
    let m = table.try_match("đc", None, false).expect("immediate match");
    assert_eq!(m.backspace_count, 2, "must count chars, not bytes");
    assert_eq!(m.output, "được");
}
