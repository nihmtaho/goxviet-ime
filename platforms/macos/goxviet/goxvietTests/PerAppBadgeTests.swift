import XCTest
@testable import goxviet

final class PerAppBadgeTests: XCTestCase {
    func testCodeEditorDefaultsToSlow() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.microsoft.VSCode"), .slow)
    }

    func testUnknownAppDefaultsToAuto() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.example.unknown"), .auto)
    }

    func testFoxitKeepsCharByChar() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.foxit-software.Foxit.PDF.Reader"), .charByChar)
    }
}
