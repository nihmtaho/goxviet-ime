//
//  KeyboardShortcutTests.swift
//  goxvietTests
//
//  Toggle shortcut matching with an optional second chord.
//

import XCTest
import ApplicationServices
@testable import goxviet

@MainActor
final class KeyboardShortcutTests: XCTestCase {

    func testSecondaryToggleAlsoMatches() {
        let primary = KeyboardShortcut.default
        let secondary = KeyboardShortcut(keyCode: 0x31, modifiers: CGEventFlags.maskControl.rawValue | CGEventFlags.maskShift.rawValue)
        XCTAssertTrue(matchesToggleShortcut(primary: primary, secondary: secondary,
                                            keyCode: 0x31,
                                            flags: [.maskControl, .maskShift]))
        XCTAssertFalse(matchesToggleShortcut(primary: primary, secondary: nil,
                                             keyCode: 0x31,
                                             flags: [.maskControl, .maskShift]))
    }

    func testSecondaryDoesNotMatchExtraModifier() {
        let primary = KeyboardShortcut.default
        let secondary = KeyboardShortcut(keyCode: 0x31, modifiers: CGEventFlags.maskControl.rawValue | CGEventFlags.maskShift.rawValue)
        XCTAssertFalse(matchesToggleShortcut(primary: primary, secondary: secondary,
                                             keyCode: 0x31,
                                             flags: [.maskControl, .maskShift, .maskAlternate]))
    }
}
