import XCTest
@testable import goxviet

final class PerAppBadgeTests: XCTestCase {
    func testCodeEditorDefaultsToSlow() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.microsoft.VSCode").method, .slow)
    }

    func testUnknownAppDefaultsToAuto() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.example.unknown").method, .auto)
    }

    func testFoxitKeepsCharByChar() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.foxit-software.Foxit.PDF.Reader").method, .charByChar)
    }
}
