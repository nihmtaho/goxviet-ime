//
//  InjectionStrategyTests.swift
//  GoxVietTests
//
//  Pure strategy resolution: explicit per-app method wins, delay preset optional.
//

import XCTest
@testable import goxviet

@MainActor
final class InjectionStrategyTests: XCTestCase {
    func testAutoUsesDetectedMethodAndDelays() {
        var profile = PerAppInjectionProfile(bundleId: "a")
        profile.injectionMethod = .auto
        profile.delayPreset = nil
        let detected: (InjectionMethod, (UInt32, UInt32, UInt32)) = (.fast, (100, 500, 100))
        let result = resolveStrategy(profile: profile, detected: detected)
        XCTAssertEqual(result.0, .fast)
        XCTAssertEqual(result.1.0, 100)
        XCTAssertEqual(result.1.1, 500)
        XCTAssertEqual(result.1.2, 100)
    }

    func testExplicitMethodWinsOverDetection() {
        var profile = PerAppInjectionProfile(bundleId: "a")
        profile.injectionMethod = .charByChar
        profile.delayPreset = nil
        let detected: (InjectionMethod, (UInt32, UInt32, UInt32)) = (.fast, (0, 0, 0))
        let result = resolveStrategy(profile: profile, detected: detected)
        XCTAssertEqual(result.0, .charByChar)
        XCTAssertEqual(result.1.1, 0, "delay detected phải được giữ khi preset nil")
    }

    func testProfileDelayWinsWhenSet() {
        var profile = PerAppInjectionProfile(bundleId: "a")
        profile.injectionMethod = .slow
        profile.delayPreset = .high
        let result = resolveStrategy(profile: profile, detected: (.fast, (0, 0, 0)))
        XCTAssertEqual(result.0, .slow)
        XCTAssertEqual(result.1.2, 8000)
    }
}
