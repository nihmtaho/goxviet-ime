//! Port verification tests for Task 16: Dictionary data — `đoòng`/`sơn đoòng` + verify `lwu`/`moef`/`nurses`
//!
//! These tests verify the dictionary additions and specific behavioral vectors
//! from the reference engine (reference).

use goxviet_core::application::dto::EngineConfig;
use goxviet_core::domain::entities::key_event::{Action, KeyEvent};
use goxviet_core::domain::ports::input::InputMethodId;
use goxviet_core::domain::ports::transformation::ToneStrategy;
use goxviet_core::presentation::di::Container;
use std::collections::HashMap;

/// Helper function to simulate typing using v2 Container API
fn type_word(container: &mut Container, input: &str) -> String {
    let mut screen = String::new();

    for ch in input.chars() {
        // Convert character to macOS virtual keycode (not Unicode!)
        let keycode = goxviet_core::utils::char_to_key(ch);
        let is_shift = ch.is_uppercase();

        // Create KeyEvent with virtual keycode
        let key_event = KeyEvent::new(
            keycode, is_shift, // shift
            false,    // ctrl
            false,    // alt
            false,    // meta
        );

        // Process key via container's processor service
        let process_result = {
            let processor_arc = container.processor_service();
            let mut processor_guard = processor_arc.lock().unwrap();
            processor_guard.process_key(key_event)
        };

        match process_result {
            Ok(result) => {
                let backspace = result.backspace_count();
                let new_text = result.new_text().as_str();
                let action = result.action();

                // Check if Engine returned text (action=Replace or Insert)
                let has_transformation = matches!(action, Action::Replace { .. } | Action::Insert);

                // Apply backspaces
                for _ in 0..backspace {
                    screen.pop();
                }

                // Append new text or original character
                if !new_text.is_empty() {
                    // Engine returned transformed text
                    screen.push_str(new_text);
                } else if ch == ' ' {
                    // Space doesn't return text but should be added to screen
                    screen.push(' ');
                } else if !has_transformation {
                    // No transformation - pass through original character
                    screen.push(ch);
                }
            }
            Err(e) => {
                eprintln!("ERROR processing '{}': {:?}", ch, e);
                // On error, just append the original character
                screen.push(ch);
            }
        }
    }

    screen
}

/// Check if two words match (simple string comparison for now)
fn matches_either_style(expected: &str, actual: &str) -> bool {
    expected == actual
}

#[test]
fn test_dictionary_doong_compound() {
    // Test: ddooongf -> doan (per dictionary_vietnamese_test.rs:1029-1031 conventions)
    // Reference: "goong" encoded as "gooongf" (triple-o for o-circumflex + ng + huyen f)
    // "doan" = d + o-circumflex + ng + huyen -> dd + ooo + ng + f = ddooongf
    let config = EngineConfig {
        input_method: InputMethodId::Telex,
        tone_strategy: ToneStrategy::Modern,
        enabled: true,
        smart_mode: true,
        spell_check: false,
        auto_correct: false,
        max_history_size: 100,
        buffer_timeout_ms: 1000,
        use_modern_tone_placement: true,
        enable_shortcuts: false,
        instant_restore_enabled: true,
        esc_restore_enabled: true,
        ..Default::default()
    };
    let mut container = Container::with_config(config);
    let result = type_word(&mut container, "ddooongf ");

    println!("ddooongf -> '{}' (expected: 'doan ')", result.trim());

    assert!(
        matches_either_style("đoòng", result.trim()),
        "ddooongf should produce 'đoòng', got '{}'",
        result.trim()
    );
}

#[test]
fn test_dictionary_son_doong_compound() {
    // Test compound word "son doan" - multiword dictionary entry
    // "son" = s + o-circumflex + n (ngang/no tone) -> s + oo + n = soon
    // "doan" = d + o-circumflex + ng + huyen -> dd + ooo + ng + f = ddooongf
    let config = EngineConfig {
        input_method: InputMethodId::Telex,
        tone_strategy: ToneStrategy::Modern,
        enabled: true,
        smart_mode: true,
        spell_check: false,
        auto_correct: false,
        max_history_size: 100,
        buffer_timeout_ms: 1000,
        use_modern_tone_placement: true,
        enable_shortcuts: false,
        instant_restore_enabled: true,
        esc_restore_enabled: true,
        ..Default::default()
    };
    let mut container = Container::with_config(config);
    // Type "son" + space + "doan"
    let result = type_word(&mut container, "soon ddooongf ");

    println!(
        "soon ddooongf -> '{}' (expected: 'son doan ')",
        result.trim()
    );

    // This may need dictionary lookup for multi-word entries
    // "sơn" = s + ô + n (U+00F4), "đoòng" = đ + ô + ò + ng
    assert!(
        matches_either_style("s\u{00f4}n \u{111}o\u{00f2}ng", result.trim())
            || result.trim().contains("s\u{00f4}n") && result.trim().contains("\u{111}o\u{00f2}ng"),
        "soon ddooongf should produce 'sơn đoòng', got '{}'",
        result.trim()
    );
}

#[test]
fn test_lwu_flow() {
    // Test: lwu -> luu flow
    // In Telex, w before vowel adds horn: l + w + u = l + u-horn = luu
    //  reference: has tests for horn-before-vowel patterns (e.g., mua_horn_case)
    // File: ("mwa" -> "mua")
    let config = EngineConfig {
        input_method: InputMethodId::Telex,
        tone_strategy: ToneStrategy::Modern,
        enabled: true,
        smart_mode: true,
        spell_check: false,
        auto_correct: false,
        max_history_size: 100,
        buffer_timeout_ms: 1000,
        use_modern_tone_placement: true,
        enable_shortcuts: false,
        instant_restore_enabled: true,
        esc_restore_enabled: true,
        ..Default::default()
    };
    let mut container = Container::with_config(config);
    let result = type_word(&mut container, "lwu ");

    println!("lwu -> '{}' (expected: 'luu ')", result.trim());

    // reference anchor:
    assert!(
        matches_either_style("lưu", result.trim()),
        "lwu should produce 'lưu', got '{}'",
        result.trim()
    );
}

#[test]
fn test_moef_huyen_on_oe() {
    // Test: moef -> huyen-on-oe case
    // reference commit test at
    // Comment: "This allows 'moef' -> 'moe', 'boef' -> 'boe' (Vietnamese huyen)"
    // This means moef with 'f' (huyen) should produce "moe" (Vietnamese oe diphthong with huyen)
    // and NOT be auto-restored to English "moef".
    //
    // reference file:line authority:
    let config = EngineConfig {
        input_method: InputMethodId::Telex,
        tone_strategy: ToneStrategy::Modern,
        enabled: true,
        smart_mode: true,
        spell_check: false,
        auto_correct: false,
        max_history_size: 100,
        buffer_timeout_ms: 1000,
        use_modern_tone_placement: true,
        enable_shortcuts: false,
        instant_restore_enabled: true,
        esc_restore_enabled: true,
        ..Default::default()
    };
    let mut container = Container::with_config(config);
    let result = type_word(&mut container, "moef ");

    println!("moef -> '{}' (expected per reference: 'moe ')", result.trim());

    // reference explicitly allows moef -> moe (Vietnamese huyen on oe)
    assert!(
        matches_either_style("moè", result.trim()),
        "moef should produce 'moè', got '{}'",
        result.trim()
    );
}

#[test]
fn test_nurses_auto_restore_telex() {
    // Test: nurses stays nurses in Telex (auto-restore path)
    //  region + auto-restore - "nurses" has r and s as tone modifiers
    // but should be detected as English and restored.
    // Reference: has "nurses"
    // Reference test:
    // tests "nurses" in All mode (mode 2) to avoid tone modifier interference.
    // In Telex mode (mode 0), auto-restore should kick in on space.
    let config = EngineConfig {
        input_method: InputMethodId::Telex,
        tone_strategy: ToneStrategy::Modern,
        enabled: true,
        smart_mode: true,
        spell_check: false,
        auto_correct: false,
        max_history_size: 100,
        buffer_timeout_ms: 1000,
        use_modern_tone_placement: true,
        enable_shortcuts: false,
        instant_restore_enabled: true,
        esc_restore_enabled: true,
        ..Default::default()
    };
    let mut container = Container::with_config(config);
    let result = type_word(&mut container, "nurses ");

    println!("nurses -> '{}' (expected: 'nurses ')", result.trim());

    // Should auto-restore to English "nurses" on space
    assert_eq!(
        result.trim(),
        "nurses",
        "nurses should auto-restore to 'nurses', got '{}'",
        result.trim()
    );
}

#[test]
fn test_classification_summary() {
    // This test runs all vectors and prints classification summary
    // Run with --nocapture to see the DONE/PORT classification

    let config = EngineConfig {
        input_method: InputMethodId::Telex,
        tone_strategy: ToneStrategy::Modern,
        enabled: true,
        smart_mode: true,
        spell_check: false,
        auto_correct: false,
        max_history_size: 100,
        buffer_timeout_ms: 1000,
        use_modern_tone_placement: true,
        enable_shortcuts: false,
        instant_restore_enabled: true,
        esc_restore_enabled: true,
        ..Default::default()
    };

    let mut results = HashMap::new();

    // Test 1: ddooongf -> doan
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "ddooongf ");
        let pass = matches_either_style("đoòng", result.trim());
        results.insert(
            "ddooongf->doan",
            (pass, format!("got: '{}'", result.trim())),
        );
    }

    // Test 2: lwu -> luu
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "lwu ");
        let pass = matches_either_style("lưu", result.trim());
        results.insert("lwu->luu", (pass, format!("got: '{}'", result.trim())));
    }

    // Test 3: moef -> moe
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "moef ");
        let pass = matches_either_style("moè", result.trim());
        results.insert("moef->moe", (pass, format!("got: '{}'", result.trim())));
    }

    // Test 4: soon ddooongf -> son doan (compound)
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "soon ddooongf ");
        let pass = matches_either_style("s\u{00f4}n \u{111}o\u{00f2}ng", result.trim());
        results.insert(
            "soon ddooongf->son doan",
            (pass, format!("got: '{}'", result.trim())),
        );
    }

    println!("\n=== TASK 16 CLASSIFICATION SUMMARY ===");
    for (name, (pass, detail)) in &results {
        let status = if *pass { "DONE" } else { "PORT" };
        println!("  {}: {} - {}", status, name, detail);
    }

    // This test always passes; it's for reporting classification
    assert!(true);
}
