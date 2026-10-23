//
//  WordRestoreTests.swift
//  GoxVietTests
//
//  Pure extraction of the word to restore after deleting its trailing space.
//

import XCTest
@testable import goxviet

final class WordRestoreTests: XCTestCase {
    func testRestoresWordBeforeSingleSpace() {
        XCTAssertEqual(wordBeforeCursor(in: "xin chào ", at: 10), "chào")
    }
    func testDoesNotRestoreAcrossTwoSpaces() {
        XCTAssertNil(wordBeforeCursor(in: "xin chào  ", at: 11))
    }
    func testDoesNotRestoreMidWord() {
        XCTAssertNil(wordBeforeCursor(in: "xin chào", at: 9))
    }
    func testRestoresBeforePunctuation() {
        XCTAssertEqual(wordBeforeCursor(in: "hello, ", at: 8), "hello")
    }
    func testEmptyText() {
        XCTAssertNil(wordBeforeCursor(in: "", at: 0))
    }

    // MARK: - Post-click skip decision

    @MainActor
    func testSkipNotResetOnBackspace() {
        XCTAssertFalse(shouldResetWordRestoreSkip(keyCode: KeyCodes.backspace, hasShortcutModifier: false))
    }
    @MainActor
    func testSkipNotResetOnForwardDelete() {
        XCTAssertFalse(shouldResetWordRestoreSkip(keyCode: KeyCodes.forwardDelete, hasShortcutModifier: false))
    }
    @MainActor
    func testSkipResetOnLetter() {
        XCTAssertTrue(shouldResetWordRestoreSkip(keyCode: KeyCodes.a, hasShortcutModifier: false))
    }
    @MainActor
    func testSkipResetOnNumberAndPunctuationAndSpace() {
        XCTAssertTrue(shouldResetWordRestoreSkip(keyCode: KeyCodes.n1, hasShortcutModifier: false))
        XCTAssertTrue(shouldResetWordRestoreSkip(keyCode: KeyCodes.comma, hasShortcutModifier: false))
        XCTAssertTrue(shouldResetWordRestoreSkip(keyCode: KeyCodes.space, hasShortcutModifier: false))
    }
    @MainActor
    func testSkipNotResetOnArrow() {
        XCTAssertFalse(shouldResetWordRestoreSkip(keyCode: KeyCodes.leftArrow, hasShortcutModifier: false))
    }
    @MainActor
    func testSkipNotResetOnShortcutChord() {
        XCTAssertFalse(shouldResetWordRestoreSkip(keyCode: KeyCodes.a, hasShortcutModifier: true))
    }
}
