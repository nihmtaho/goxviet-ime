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
    // Test: ddooongf -> đoòng (per dictionary_vietnamese_test.rs:1029-1031 conventions)
    // Reference: "goòng" encoded as "gooongf" (triple-o for ô + ng + huyền f)
    // "đoòng" = đ + ô + ng + huyền -> dd + ooo + ng + f = ddooongf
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

    println!("ddooongf -> '{}' (expected: 'đoòng ')", result);

    assert_eq!(
        result, "đoòng ",
        "ddooongf should produce 'đoòng ', got '{}'",
        result
    );
}

#[test]
fn test_dictionary_son_doong_compound() {
    // Test compound word "sơn đoòng" - multiword dictionary entry
    // "sơn" = s + o + w + n (ow = ô circumflex) -> sown
    // "đoòng" = đ + ô + ng + huyền -> dd + ooo + ng + f = ddooongf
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
    // Type "sơn" + space + "đoòng"
    let result = type_word(&mut container, "sown ddooongf ");

    println!("sown ddooongf -> '{}' (expected: 'sơn đoòng ')", result);

    // Exact match including trailing space; no fallback acceptance
    assert_eq!(
        result, "sơn đoòng ",
        "sown ddooongf should produce 'sơn đoòng ', got '{}'",
        result
    );
}

#[test]
fn test_lwu_flow() {
    // Test: lwu -> lưu flow
    // In Telex, w before vowel adds horn: l + w + u = l + ư = lưu
    //  reference: has tests for horn-before-vowel patterns (e.g., mua_horn_case)
    // File: ("mwa" -> "mưa")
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

    println!("lwu -> '{}' (expected: 'lưu ')", result);

    // reference anchor:
    assert_eq!(
        result, "lưu ",
        "lwu should produce 'lưu ', got '{}'",
        result
    );
}

#[test]
fn test_moef_huyen_on_oe() {
    // Test: moef -> moè (huyền on oe diphthong)
    // reference at states:
    // "This allows 'moef' -> 'moè', 'boef' -> 'boè' (Vietnamese huyền)"
    // This means moef with 'f' (huyền) should produce "moè" (Vietnamese oe diphthong with huyền)
    // and NOT be auto-restored to English "moef".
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

    println!("moef -> '{}' (expected per reference: 'moè ')", result);

    // reference explicitly allows moef -> moè (Vietnamese huyền on oe)
    assert_eq!(
        result, "moè ",
        "moef should produce 'moè ', got '{}'",
        result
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

    println!("nurses -> '{}' (expected: 'nurses ')", result);

    // Exact match including trailing space; .trim() would incorrectly pass without the boundary space
    assert_eq!(
        result, "nurses ",
        "nurses should auto-restore to 'nurses ', got '{}'",
        result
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

    // Test 1: ddooongf -> đoòng
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "ddooongf ");
        let pass = result == "đoòng ";
        results.insert("ddooongf->đoòng", (pass, format!("got: '{}'", result)));
    }

    // Test 2: sown ddooongf -> sơn đoòng (compound)
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "sown ddooongf ");
        let pass = result == "sơn đoòng ";
        results.insert(
            "sown ddooongf->sơn đoòng",
            (pass, format!("got: '{}'", result)),
        );
    }

    // Test 3: lwu -> lưu
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "lwu ");
        let pass = result == "lưu ";
        results.insert("lwu->lưu", (pass, format!("got: '{}'", result)));
    }

    // Test 4: moef -> moè (comment allows this)
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "moef ");
        let pass = result == "moè ";
        results.insert("moef->moè", (pass, format!("got: '{}'", result)));
    }

    // Test 5: nurses -> nurses (auto-restore on space)
    {
        let mut container = Container::with_config(config.clone());
        let result = type_word(&mut container, "nurses ");
        let pass = result == "nurses ";
        results.insert("nurses->nurses", (pass, format!("got: '{}'", result)));
    }

    println!("\n=== TASK 16 CLASSIFICATION SUMMARY ===");
    for (name, (pass, detail)) in &results {
        let status = if *pass { "DONE" } else { "PORT" };
        println!("  {}: {} - {}", status, name, detail);
    }

    // All five vectors should be DONE
    let all_done = results.values().all(|(p, _)| *p);
    assert!(all_done, "All vectors should be DONE");
}
