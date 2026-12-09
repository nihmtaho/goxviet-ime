//
//  TextInjectionPolicyTests.swift
//  GoxVietTests
//
//  Unit tests for injection delay-profile / strategy selection policy
//  (spec §6.2: browser medium delays, Foxit char-by-char exception).
//

import XCTest
@testable import goxviet

@MainActor
final class TextInjectionPolicyTests: XCTestCase {

    // MARK: - 4b: browser delay profile selection

    /// spec §6.2: browser contexts (incl. Telegram Web) must select the medium
    /// delay profile instead of zero delays.
    func testBrowserBundleIdsSelectMediumDelayProfile() {
        let browsers = [
            "com.google.Chrome",
            "com.google.Chrome.canary",
            "com.apple.Safari",
            "org.mozilla.firefox",
            "company.thebrowser.Arc",
            "com.microsoft.edgemac",
            "com.brave.Browser",
            "org.chromium.Chromium",
        ]
        let medium = DelayPreset.medium.delays
        for id in browsers {
            let delays = browserDelayProfile(for: id)
            XCTAssertEqual(delays?.0, medium.0, "\(id) backspace delay")
            XCTAssertEqual(delays?.1, medium.1, "\(id) wait delay")
            XCTAssertEqual(delays?.2, medium.2, "\(id) text delay")
        }
    }

    /// Non-browser apps must NOT get the browser profile (they keep their own delays).
    func testNonBrowserBundleIdsGetNoBrowserProfile() {
        XCTAssertNil(browserDelayProfile(for: "com.microsoft.VSCode"))
        XCTAssertNil(browserDelayProfile(for: "com.apple.Terminal"))
        XCTAssertNil(browserDelayProfile(for: "com.example.not-a-browser"))
    }
}
