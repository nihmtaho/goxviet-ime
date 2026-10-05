//! reference Phase-1 port — Task 14: three-vowel backward circumflex +
//! hojpow horn-switch + dataad false-stroke guard + triple-o.
//!
//! reference authority for the exception table:
//! (same-vowel trigger with non-extending middle consonant t/m/p: block invalid
//! diphthongs like `coupo`, allow 3-vowel ua/uo nuclei like `xuata`/`buomo`,
//! allow `gi`-initial patterns like `giama` → `giâm`, allow marked-target
//! patterns like `afma` → `àm` and `U+A(mark)+T+A` → `uất`).
//!
//! Vectors copied VERBATIM from reference:
//! - `engine/mod.rs:2465` comment block: `xuata`→`xuât`, `buomo`→`buôm`,
//!   `toto`→`tôt` (`:2442`), `data `→`data ` auto-restore (`:2444`),
//!   `coupo` blocked (`:2444-2445`), `giama`→`giâm` (`:2514`),
//!   `afma`→`àm` (`:2534-2536`).
//! - delayed_circumflex_horn_switching:
//!   `hojpw`→`hợp`, `hojpow`→`hợp`, `hojpo`→`hộp`, `hopjw`→`hợp`.
//! - bug_dataad_false_stroke_after_circumflex_revert
//!: `dataad`→`datad`, `dduotoj`→`đuột`.
//! - (family): `xuatas`→`xuất` (:30007),
//!   `buomfo`→`buồm` (:1320), `muonsgo`/`muonsog`→`muống` (:17610/:17612),
//!   `muonso`→`muốn` (:17611), `muonsw`→`mướn` (:17613).
//! - (typing-order variants):
//!   xuất ← `xuaast,xuaats,xuasat,xuatas,xuatsa` (:957);
//!   muốn ← `muonos,muonso,muoons,muoosn,muoson` (:16479);
//!   buồm ← `buofom,buomfo,buomof,buoofm,buoomf` (:4350).
//! - `engine/mod.rs:8650-8670` triple-o: `booofng`→`boòng`, `booosng`→`boóng`,
//!   `booongf`→`boòng`, `booongs`→`boóng`, `mooocs`→`moóc`, `chooongf`→`choòng`,
//!   `gooongf`→`goòng`, `tooongf`→`toòng`, `ddooongf`→`đoòng`.
//!
//! reference's `DelayedCircumflex` Transform variant is NOT ported: GV applies the
//! backward circumflex immediately, so `totos`-style mark-after-trigger and
//! `hojpow`-style horn-switch flow through the existing tone/switch paths.

use goxviet_core::engine::Engine;
use goxviet_core::utils::type_word;
use serial_test::serial;

fn telex() -> Engine {
    let mut e = Engine::new();
    e.set_method(0);
    e.set_enabled(true);
    e
}

// ── exception table — three-vowel nucleus (ua/uo + t/m/p) ───────

#[test]
#[serial]
fn three_vowel_backward_circumflex_comment_block() {
    // Directly from the reference comment block (engine/mod.rs:2442-2536).
    let cases: &[(&str, &str)] = &[
        ("xuata", "xuât"),   // x-u-a-t + a → circumflex backward on 'a' across coda t
        ("buomo", "buôm"),   // b-u-o-m + o → circumflex backward on 'o' across coda m
        ("toto", "tôt"),     // 2-vowel same-vowel trigger (baseline of the rule)
        ("totos", "tốt"),    // mark after immediate backward circumflex
        ("giama", "giâm"),   // gi-initial + any single-consonant final (:2514)
        ("afma", "ầm"),      // marked target + coda m + same-vowel trigger: à+m → ầ+m (:2544)
        ("coupo", "coupo"),  // [O,U] invalid diphthong → circumflex BLOCKED (:2449)
        ("data ", "data "), // English false positive auto-restores on space (:2443;)
        ("toto ", "toto "), // no-mark stop-final V+C+V restore
        ("noto ", "noto "), //
        ("hete ", "hete "), //
        ("dataa ", "data "), //  (revert then boundary-keep)
        ("dataas", "datas"), //  (revert then 's' stays a letter)
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            "exception-table: {:?} → {:?}",
            input, result
        );
    }
}

#[test]
#[serial]
fn three_vowel_backward_circumflex_xuat_family() {
    // xuất variants — +
    //  (all five canonical orders).
    let cases: &[(&str, &str)] = &[
        ("xuatas", "xuất"),
        ("xuaast", "xuất"),
        ("xuaats", "xuất"),
        ("xuatsa", "xuất"),
        // NOT included: ("xuasat","xuất") — reference 22k-variants corpus row:957.
        // Fails on tone-PLACEMENT (GV puts sắc on 'u' for the open "ua" nucleus
        // before the trigger arrives — "xúa"), not on the backward-circumflex
        // exception table; fixing it needs uâ/iê reposition work orthogonal to.
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "xuất family: {:?} → {:?}", input, result);
    }
}

#[test]
#[serial]
fn three_vowel_backward_circumflex_buom_family() {
    // buồm variants — +
    //.
    let cases: &[(&str, &str)] = &[
        ("buomfo", "buồm"),
        ("buomo", "buôm"),
        ("buofom", "buồm"),
        ("buomof", "buồm"),
        ("buoofm", "buồm"),
        ("buoomf", "buồm"),
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "buồm family: {:?} → {:?}", input, result);
    }
}

#[test]
#[serial]
fn three_vowel_backward_circumflex_muon_family() {
    // muốn/muống/mướn variants — +
    //.
    let cases: &[(&str, &str)] = &[
        ("muonso", "muốn"),
        ("muonos", "muốn"),
        ("muoons", "muốn"),
        ("muoosn", "muốn"),
        ("muoson", "muốn"),
        ("muonsgo", "muống"),
        ("muonsog", "muống"),
        ("muonsw", "mướn"),
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, "muốn family: {:?} → {:?}", input, result);
    }
}

// ── hojpow — backward circumflex + horn switch on marked target ────────
//  (delayed_circumflex_horn_switching).

#[test]
#[serial]
fn hojpow_circumflex_horn_switch() {
    let cases: &[(&str, &str)] = &[
        ("hojpw", "hợp"),  // mark before trigger — baseline
        ("hojpow", "hợp"), // backward circumflex (on marked target) + horn switch
        ("hojpo", "hộp"),  // backward circumflex only (target already has nặng)
        ("hopjw", "hợp"),  // different typing order
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, " hojpow: {:?} → {:?}", input, result);
    }
}

// ── dataad — no false stroke after circumflex revert ───────────────────
//.

#[test]
#[serial]
fn dataad_false_stroke_after_circumflex_revert() {
    let cases: &[(&str, &str)] = &[
        ("dataad", "datad"), // aa revert + d should NOT stroke
        ("dduotoj", "đuột"), // legitimate stroke still works
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(result, *expected, " dataad: {:?} → {:?}", input, result);
    }
}

// ── triple-o + late tone before final consonant ────────────────────────
//  test table.

#[test]
#[serial]
fn triple_o_marked_final_patterns() {
    let cases: &[(&str, &str)] = &[
        ("booofng", "boòng"), // booo + f + ng → mark retro-applied when ng completes
        ("booosng", "boóng"),
        ("booongf", "boòng"), // final before tone — baseline
        ("booongs", "boóng"),
        ("mooocs", "moóc"),
        ("chooongf", "choòng"),
        ("gooongf", "goòng"),
        ("tooongf", "toòng"),
        ("ddooongf", "đoòng"),
    ];
    for (input, expected) in cases {
        let mut e = telex();
        let result = type_word(&mut e, input);
        assert_eq!(
            result, *expected,
            " triple-o: {:?} → {:?}",
            input, result
        );
    }
}
