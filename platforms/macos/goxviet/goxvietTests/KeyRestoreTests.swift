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

    func testAllowedKeySetIsComplete() {
        let specialKeys: [UInt16] = [53, 48, 123, 124, 125, 126, 115, 119, 116, 121, 117, 114]
        let functionKeys: [UInt16] = [122, 120, 99, 118, 96, 97, 98, 100, 101,
                                      109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90]
        for keyCode in specialKeys + functionKeys {
            XCTAssertTrue(isRestorableKey(keyCode), "keyCode \(keyCode) must be restorable")
        }
    }

    func testDecodeRejectsNonRestorableKey() {
        let suiteName = UUID().uuidString
        let defaults = UserDefaults(suiteName: suiteName)!
        defer { defaults.removePersistentDomain(forName: suiteName) }

        defaults.set(try! JSONEncoder().encode(KeyboardShortcut(keyCode: 0, modifiers: 0)),
                     forKey: SettingsKey.keyRestoreShortcut)
        XCTAssertEqual(decodeKeyRestoreShortcut(defaults: defaults), .keyRestoreDefault)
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

    /// Boundary restores leave the break key to the platform; shortcuts consume it.
    func testBreakKeyPostedOnlyForUnconsumedRestore() {
        XCTAssertTrue(shouldPostBreakKey(KeyCodes.dot, shift: false, keyConsumed: false))
        XCTAssertTrue(shouldPostBreakKey(KeyCodes.comma, shift: false, keyConsumed: false))
        XCTAssertTrue(shouldPostBreakKey(KeyCodes.n9, shift: true, keyConsumed: false)) // "("
        XCTAssertTrue(shouldPostBreakKey(KeyCodes.returnKey, shift: false, keyConsumed: false))
        XCTAssertTrue(shouldPostBreakKey(KeyCodes.tab, shift: false, keyConsumed: false))

        XCTAssertFalse(shouldPostBreakKey(KeyCodes.dot, shift: false, keyConsumed: true))
        XCTAssertFalse(shouldPostBreakKey(KeyCodes.space, shift: false, keyConsumed: false))
        XCTAssertFalse(shouldPostBreakKey(KeyCodes.esc, shift: false, keyConsumed: false))
        XCTAssertFalse(shouldPostBreakKey(KeyCodes.a, shift: false, keyConsumed: false))
    }

    func testAttemptOnlyWhenEnabledAndMatched() {
        let esc = KeyboardShortcut.keyRestoreDefault
        XCTAssertTrue(keyRestoreShouldAttempt(enabled: true, shortcut: esc,
                                              keyCode: 53, flags: []))
        XCTAssertFalse(keyRestoreShouldAttempt(enabled: false, shortcut: esc,
                                               keyCode: 53, flags: []))
        XCTAssertFalse(keyRestoreShouldAttempt(enabled: true, shortcut: esc,
                                               keyCode: 0, flags: []))
        XCTAssertFalse(keyRestoreShouldAttempt(enabled: true, shortcut: esc,
                                               keyCode: 53, flags: [.maskShift]))
    }

    func testRecorderRejectsCharacterKeys() {
        XCTAssertNil(recordedKeyRestore(keyCode: 0, modifiers: []))
        XCTAssertNil(recordedKeyRestore(keyCode: 36, modifiers: []))
    }

    func testRecorderAcceptsEscAndModifiedFunctionKey() {
        XCTAssertEqual(recordedKeyRestore(keyCode: 53, modifiers: []), .keyRestoreDefault)
        XCTAssertEqual(recordedKeyRestore(keyCode: 122,
                                          modifiers: [.maskCommand]),
                       KeyboardShortcut(keyCode: 122,
                                        modifiers: CGEventFlags.maskCommand.rawValue))
    }

    func testRecorderKeepsOnlyAllowedModifiers() {
        XCTAssertEqual(recordedKeyRestore(keyCode: 53,
                                          modifiers: [.maskCommand, .maskNonCoalesced]),
                       KeyboardShortcut(keyCode: 53,
                                        modifiers: CGEventFlags.maskCommand.rawValue))
    }

    func testRecorderStripsFnFromFunctionKeys() {
        XCTAssertEqual(recordedKeyRestore(keyCode: 122,
                                          modifiers: [.maskSecondaryFn]),
                       KeyboardShortcut(keyCode: 122, modifiers: 0))
        XCTAssertEqual(recordedKeyRestore(keyCode: 122,
                                          modifiers: [.maskSecondaryFn, .maskCommand]),
                       KeyboardShortcut(keyCode: 122,
                                        modifiers: CGEventFlags.maskCommand.rawValue))
    }

    func testRestoreMatchesFnHeldKeydownRegardlessOfRecording() {
        let recordedWithFn = recordedKeyRestore(keyCode: 122, modifiers: [.maskSecondaryFn])!
        let recordedWithoutFn = recordedKeyRestore(keyCode: 122, modifiers: [])!
        XCTAssertTrue(matchesKeyRestore(recordedWithFn, keyCode: 122,
                                        flags: [.maskSecondaryFn]))
        XCTAssertTrue(matchesKeyRestore(recordedWithoutFn, keyCode: 122,
                                        flags: [.maskSecondaryFn]))
        XCTAssertTrue(matchesKeyRestore(recordedWithoutFn, keyCode: 122, flags: []))
        XCTAssertFalse(matchesKeyRestore(recordedWithoutFn, keyCode: 122,
                                         flags: [.maskSecondaryFn, .maskCommand]))
    }

    func testRestoreConsumesOnlyWhenPayloadExists() {
        XCTAssertFalse(restoreShouldConsume(text: "", backspaceCount: 0))
        XCTAssertTrue(restoreShouldConsume(text: "xin chào", backspaceCount: 0))
        XCTAssertTrue(restoreShouldConsume(text: "", backspaceCount: 3))
    }

    func testEveryRestorableKeyHasDisplayName() {
        let keys: [UInt16] = [53, 48, 123, 124, 125, 126, 115, 119, 116, 121, 117, 114,
                              122, 120, 99, 118, 96, 97, 98, 100, 101,
                              109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90]
        for keyCode in keys {
            let display = KeyboardShortcut(keyCode: keyCode, modifiers: 0).displayString
            XCTAssertNotEqual(display, "?", "keyCode \(keyCode) has no display name")
            XCTAssertFalse(display.isEmpty, "keyCode \(keyCode) has an empty display name")
        }
    }

    func testMigrationKeepsEscToggle() {
        let suiteName = UUID().uuidString
        let defaults = UserDefaults(suiteName: suiteName)!
        defer { defaults.removePersistentDomain(forName: suiteName) }

        defaults.set(true, forKey: SettingsKey.escRestoreEnabled)
        migrateKeyRestoreSettings(defaults: defaults)
        XCTAssertTrue(defaults.bool(forKey: SettingsKey.keyRestoreEnabled))
        XCTAssertEqual(
            decodeKeyRestoreShortcut(defaults: defaults),
            .keyRestoreDefault
        )
    }
}
