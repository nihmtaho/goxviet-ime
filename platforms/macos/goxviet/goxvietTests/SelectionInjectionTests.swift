import XCTest
@testable import goxviet

final class SelectionInjectionTests: XCTestCase {
    func testEmptyTextDeletesWithBackspaces() {
        XCTAssertEqual(selectionMode(bs: 3, text: ""), .backspaces(3))
    }
    func testReplacementSelectsThenTypes() {
        XCTAssertEqual(selectionMode(bs: 2, text: "việt"), .selectThenType(bs: 2))
    }
    func testNoBackspacesStillTypes() {
        XCTAssertEqual(selectionMode(bs: 0, text: "a"), .selectThenType(bs: 0))
    }
}
