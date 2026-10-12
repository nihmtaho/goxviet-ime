//
//  InputModePolicyTests.swift
//  goxvietTests
//
//  Pins the per-app input-mode decision matrix (Phase 3, Task 5).
//  Written BEFORE InputModePolicy existed; the RED run failed to compile
//  against the missing type, then went GREEN after the extraction.
//

import XCTest
@testable import goxviet

@MainActor
final class InputModePolicyTests: XCTestCase {

    /// Table-driven gate matrix: (isEnabled, sourceSkip) → shouldProcessInput.
    func testShouldProcessInputMatrix() {
        let cases: [(enabled: Bool, sourceSkip: Bool, expected: Bool)] = [
            (true, false, true),   // normal typing: Vietnamese processes
            (true, true, false),   // non-Latin source: skip even when enabled
            (false, false, false), // IME off: pass through
            (false, true, false),  // off + foreign source: still off
        ]
        for c in cases {
            let policy = InputModePolicy(
                isEnabled: { c.enabled },
                shouldSkipSource: { c.sourceSkip },
                smartModeEnabled: { false },
                setStateForCurrentApp: { _ in XCTFail("gate must not write per-app state") }
            )
            XCTAssertEqual(
                policy.shouldProcessInput(), c.expected,
                "enabled=\(c.enabled) sourceSkip=\(c.sourceSkip)"
            )
        }
    }

    func testNoteEnabledChangeWritesPerAppStateOnlyInSmartMode() {
        // Smart mode ON: enable and disable both persist to the current app.
        for enabled in [true, false] {
            var written: [Bool] = []
            let policy = InputModePolicy(
                isEnabled: { true },
                shouldSkipSource: { false },
                smartModeEnabled: { true },
                setStateForCurrentApp: { written.append($0) }
            )
            policy.noteEnabledChange(enabled)
            XCTAssertEqual(written, [enabled])
        }

        // Smart mode OFF: toggle stays global, no per-app write.
        var written: [Bool] = []
        let policy = InputModePolicy(
            isEnabled: { true },
            shouldSkipSource: { false },
            smartModeEnabled: { false },
            setStateForCurrentApp: { written.append($0) }
        )
        policy.noteEnabledChange(true)
        policy.noteEnabledChange(false)
        XCTAssertTrue(written.isEmpty)
    }
}
