//
//  InputPipelineTests.swift
//  goxvietTests
//
//  Pins the keyDown decision order of InputManager.handleEvent (Phase 3, Task 5).
//  Written BEFORE InputPipeline existed; the RED run failed to compile against
//  the missing type, then went GREEN after the pure-move extraction.
//  Real order pinned (InputManager.handleEvent keyDown path):
//    toggle → enabled → source-skip → modifier-bypass → passthrough → esc → nav → engine
//  NOTE: this differs from the brief's shorthand (bypass-modifiers → smart-mode):
//  the enabled + source-skip gates precede the modifier bypass in the code.
//

import XCTest
import ApplicationServices
@testable import goxviet

@MainActor
final class InputPipelineTests: XCTestCase {

    /// Stub pipeline recording predicate invocation order to prove short-circuiting.
    private final class CallBox { var calls: [String] = [] }

    // MARK: - Order pins

    func testToggleWinsOverEverything() {
        let box = CallBox()
        let p = InputPipeline(
            isToggleShortcut: { _, _ in box.calls.append("toggle"); return true },
            isEnabled: { box.calls.append("enabled"); return false },
            shouldSkipSource: { box.calls.append("source"); return true },
            isPassthroughMethod: { box.calls.append("method"); return true }
        )
        XCTAssertEqual(p.handle(keyCode: 0, flags: [.maskCommand]), .toggle)
        XCTAssertEqual(box.calls, ["toggle"], "toggle short-circuits before the enabled gate")
    }

    func testDisabledBeatsModifierBypass() {
        let box = CallBox()
        let p = InputPipeline(
            isToggleShortcut: { _, _ in box.calls.append("toggle"); return false },
            isEnabled: { box.calls.append("enabled"); return false },
            shouldSkipSource: { box.calls.append("source"); return false },
            isPassthroughMethod: { box.calls.append("method"); return false }
        )
        // Cmd held AND disabled: enabled gate comes first → clear+passthrough, not bypass.
        XCTAssertEqual(p.handle(keyCode: 0, flags: .maskCommand), .passthrough(clearAll: true))
        XCTAssertEqual(box.calls, ["toggle", "enabled"])
    }

    func testSourceSkipBeatsModifierBypass() {
        let box = CallBox()
        let p = InputPipeline(
            isToggleShortcut: { _, _ in box.calls.append("toggle"); return false },
            isEnabled: { box.calls.append("enabled"); return true },
            shouldSkipSource: { box.calls.append("source"); return true },
            isPassthroughMethod: { box.calls.append("method"); return false }
        )
        XCTAssertEqual(p.handle(keyCode: 0, flags: .maskAlternate), .passthrough(clearAll: true))
        XCTAssertEqual(box.calls, ["toggle", "enabled", "source"])
    }

    func testModifierBypassBeatsMethodDetection() {
        let box = CallBox()
        let p = InputPipeline(
            isToggleShortcut: { _, _ in box.calls.append("toggle"); return false },
            isEnabled: { box.calls.append("enabled"); return true },
            shouldSkipSource: { box.calls.append("source"); return false },
            isPassthroughMethod: { box.calls.append("method"); return true }
        )
        XCTAssertEqual(p.handle(keyCode: 0, flags: .maskCommand), .modifierBypass)
        XCTAssertFalse(box.calls.contains("method"), "modifier bypass short-circuits method detection")
    }

    func testEachModifierBypasses() {
        for flags: CGEventFlags in [.maskCommand, .maskControl, .maskAlternate,
                                    [.maskCommand, .maskShift]] {
            let box = CallBox()
            let p = InputPipeline(
                isToggleShortcut: { _, _ in false },
                isEnabled: { true },
                shouldSkipSource: { false },
                isPassthroughMethod: { box.calls.append("method"); return false }
            )
            XCTAssertEqual(p.handle(keyCode: 0, flags: flags), .modifierBypass, "flags=\(flags.rawValue)")
            XCTAssertTrue(box.calls.isEmpty)
        }
    }

    func testShiftAloneDoesNotBypass() {
        let p = InputPipeline(
            isToggleShortcut: { _, _ in false },
            isEnabled: { true },
            shouldSkipSource: { false },
            isPassthroughMethod: { false }
        )
        XCTAssertEqual(p.handle(keyCode: 0, flags: .maskShift), .engine)
    }

    func testPassthroughMethodBeatsEsc() {
        let p = InputPipeline(
            isToggleShortcut: { _, _ in false },
            isEnabled: { true },
            shouldSkipSource: { false },
            isPassthroughMethod: { true }
        )
        XCTAssertEqual(p.handle(keyCode: 53, flags: []), .passthrough(clearAll: false))
    }

    func testEscKeyClassified() {
        let p = InputPipeline(
            isToggleShortcut: { _, _ in false },
            isEnabled: { true },
            shouldSkipSource: { false },
            isPassthroughMethod: { false }
        )
        XCTAssertEqual(p.handle(keyCode: 53, flags: []), .esc)
    }

    func testNavigationKeysClassified() {
        let p = InputPipeline(
            isToggleShortcut: { _, _ in false },
            isEnabled: { true },
            shouldSkipSource: { false },
            isPassthroughMethod: { false }
        )
        for key: UInt16 in [36, 76, 48, 123, 124, 125, 126] {
            XCTAssertEqual(p.handle(keyCode: key, flags: []), .navigation, "keyCode=\(key)")
        }
    }

    func testOrdinaryKeyGoesToEngine() {
        let p = InputPipeline(
            isToggleShortcut: { _, _ in false },
            isEnabled: { true },
            shouldSkipSource: { false },
            isPassthroughMethod: { false }
        )
        XCTAssertEqual(p.handle(keyCode: 0, flags: []), .engine) // 'a'
        XCTAssertEqual(p.handle(keyCode: 49, flags: []), .engine) // space
    }
}
