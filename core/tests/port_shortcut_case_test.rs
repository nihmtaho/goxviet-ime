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
