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
}
