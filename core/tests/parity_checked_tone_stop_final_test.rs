//! A stop-final syllable may only carry sắc or nặng.
//!
//! Rule: syllables ending in `p`, `t`, `c`, `ch` (and `k`) reject hỏi (`r`),
//! huyền (`f`) and ngã (`x`). The modifier key stays a literal character, so
//! the output equals the raw input. Sắc (`s`) and nặng (`j`) keep working.
//!
//! Motivating case: `otr` must stay `otr`, not become `ỏt`, which is not a
//! Vietnamese syllable.

mod common;
use common::telex;

const CASES: &[(&str, &str)] = &[
    // hỏi
    ("otr", "otr"),
    ("atr", "atr"),
    ("itr", "itr"),
    ("ocr", "ocr"),
    ("opr", "opr"),
    ("achr", "achr"),
    ("ichr", "ichr"),
    ("hotr", "hotr"),
    ("matr", "matr"),
    // huyền
    ("otf", "otf"),
    ("atf", "atf"),
    ("ocf", "ocf"),
    ("opf", "opf"),
    ("echf", "echf"),
    ("matf", "matf"),
    ("hotf", "hotf"),
    // ngã
    ("otx", "otx"),
    ("itx", "itx"),
    ("ocx", "ocx"),
    ("opx", "opx"),
    ("ichx", "ichx"),
    ("hotx", "hotx"),
];

#[test]
fn question_grave_and_tilde_are_rejected_on_stop_finals() {
    telex(CASES);
}
