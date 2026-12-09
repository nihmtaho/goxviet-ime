//
//  MenuBarFormattingTests.swift
//  GoxVietTests
//

import XCTest
@testable import goxviet

@MainActor
final class MenuBarFormattingTests: XCTestCase {
    func testEnabledTelex() {
        XCTAssertEqual(
            menuBarSubtitle(enabled: true, method: 0, shortcut: KeyboardShortcut.default),
            "Telex · ⌃ Space"
        )
    }
    func testDisabled() {
        XCTAssertEqual(
            menuBarSubtitle(enabled: false, method: 1, shortcut: KeyboardShortcut.default),
            "Đã tắt · ⌃ Space"
        )
    }
}
