import XCTest
@testable import goxviet

final class EmptyCharPrefixTests: XCTestCase {
    func testEmptyCharPrefixAddsOnePrefixAndOneBackspace() {
        let result = prefixedText("việt", method: .emptyCharPrefix)
        XCTAssertEqual(result.text, "\u{202F}việt")
        XCTAssertEqual(result.extraBackspaces, 1)
    }
    func testOtherMethodsAreUntouched() {
        XCTAssertEqual(prefixedText("việt", method: .fast).text, "việt")
        XCTAssertEqual(prefixedText("việt", method: .fast).extraBackspaces, 0)
    }
}
