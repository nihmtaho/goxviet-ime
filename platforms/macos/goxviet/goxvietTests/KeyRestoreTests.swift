//
//  KeyRestoreTests.swift
//  goxvietTests
//
//  Key Restore policy: allowed keys, exact-modifier matching, one-time migration.
//

import XCTest
import ApplicationServices
@testable import goxviet

@MainActor
final class KeyRestoreTests: XCTestCase {
    func testNonCharacterKeysAreAllowed() {
        XCTAssertTrue(isRestorableKey(53))   // ESC
        XCTAssertTrue(isRestorableKey(122))  // F1
        XCTAssertTrue(isRestorableKey(123))  // Left arrow
        XCTAssertTrue(isRestorableKey(48))   // Tab
    }

    func testCharacterAndEditingKeysAreRejected() {
        XCTAssertFalse(isRestorableKey(0))   // A
        XCTAssertFalse(isRestorableKey(18))  // 1
        XCTAssertFalse(isRestorableKey(36))  // Return
        XCTAssertFalse(isRestorableKey(51))  // Backspace
        XCTAssertFalse(isRestorableKey(49))  // Space
    }

    func testMatcherRequiresExactModifiers() {
        let esc = KeyboardShortcut.keyRestoreDefault
        XCTAssertTrue(matchesKeyRestore(esc, keyCode: 53, flags: []))
        XCTAssertFalse(matchesKeyRestore(esc, keyCode: 53, flags: [.maskShift]))
        let cmdF1 = KeyboardShortcut(keyCode: 122,
                                     modifiers: CGEventFlags.maskCommand.rawValue)
        XCTAssertTrue(matchesKeyRestore(cmdF1, keyCode: 122, flags: [.maskCommand]))
        XCTAssertFalse(matchesKeyRestore(cmdF1, keyCode: 122, flags: []))
    }

    func testMigrationKeepsEscToggle() {
        let defaults = UserDefaults(suiteName: UUID().uuidString)!
        defaults.set(true, forKey: SettingsKey.escRestoreEnabled)
        migrateKeyRestoreSettings(defaults: defaults)
        XCTAssertTrue(defaults.bool(forKey: SettingsKey.keyRestoreEnabled))
        XCTAssertEqual(
            decodeKeyRestoreShortcut(defaults: defaults),
            .keyRestoreDefault
        )
    }
}
