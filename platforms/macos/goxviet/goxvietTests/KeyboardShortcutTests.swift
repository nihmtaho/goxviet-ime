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

    /// A modifier-only secondary fires on a prefix of the primary chord (⌃ then ⌃Space)
    /// and would double-toggle, so it must be ignored.
    func testModifierOnlySecondaryIsIgnored() {
        let primary = KeyboardShortcut.default
        let secondary = KeyboardShortcut(keyCode: 0xFFFF, modifiers: CGEventFlags.maskControl.rawValue | CGEventFlags.maskShift.rawValue)
        XCTAssertFalse(matchesToggleShortcut(primary: primary, secondary: secondary,
                                             keyCode: 0xFFFF,
                                             flags: [.maskControl, .maskShift]))
        // Key-bound secondaries still match.
        XCTAssertTrue(matchesToggleShortcut(primary: primary,
                                            secondary: KeyboardShortcut(keyCode: 0x31, modifiers: CGEventFlags.maskControl.rawValue | CGEventFlags.maskShift.rawValue),
                                            keyCode: 0x31,
                                            flags: [.maskControl, .maskShift]))
    }

    /// A bare-Control tap must not also arm free-diacritic mode when it was
    /// already consumed as the toggle shortcut.
    func testFreeDiacriticSkippedWhenToggleMatched() {
        XCTAssertFalse(shouldToggleFreeDiacritic(pureControl: true, matchedToggle: true))
        XCTAssertTrue(shouldToggleFreeDiacritic(pureControl: true, matchedToggle: false))
        XCTAssertFalse(shouldToggleFreeDiacritic(pureControl: false, matchedToggle: false))
    }
}
