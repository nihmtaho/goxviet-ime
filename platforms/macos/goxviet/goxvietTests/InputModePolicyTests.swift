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
