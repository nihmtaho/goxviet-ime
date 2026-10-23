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
        var profile = PerAppProfile(bundleId: "a")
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
        var profile = PerAppProfile(bundleId: "a")
        profile.injectionMethod = .charByChar
        profile.delayPreset = nil
        let detected: (InjectionMethod, (UInt32, UInt32, UInt32)) = (.charByChar, (3000, 8000, 3000))
        let result = resolveStrategy(profile: profile, detected: detected)
        XCTAssertEqual(result.0, .charByChar)
        XCTAssertEqual(result.1.1, 8000, "delay detected phải được giữ khi preset nil")
    }

    func testProfileDelayWinsWhenSet() {
        var profile = PerAppProfile(bundleId: "a")
        profile.injectionMethod = .slow
        profile.delayPreset = .high
        let result = resolveStrategy(profile: profile, detected: (.fast, (0, 0, 0)))
        XCTAssertEqual(result.0, .slow)
        XCTAssertEqual(result.1.2, 8000)
    }

    /// Detection reports (0,0,0) for a few apps; typed methods keep the old
    /// DelayPreset.none floor instead of injecting with no delay at all.
    func testZeroDetectedDelaysGetFloorForTypedMethods() {
        let floor = DelayPreset.none.delays
        for method: InjectionMethod in [.fast, .slow, .charByChar, .emptyCharPrefix, .selection] {
            let result = resolveStrategy(profile: PerAppProfile(bundleId: "a"), detected: (method, (0, 0, 0)))
            XCTAssertEqual(result.0, method)
            XCTAssertEqual(result.1.0, floor.0, "\(method) backspace delay")
            XCTAssertEqual(result.1.1, floor.1, "\(method) wait delay")
            XCTAssertEqual(result.1.2, floor.2, "\(method) text delay")
        }
    }

    /// Proxy/passthrough post no delayed events, so their zeros must survive.
    func testZeroDetectedDelaysKeptForProxyAndPassthrough() {
        for method: InjectionMethod in [.syncProxy, .passthrough] {
            let result = resolveStrategy(profile: PerAppProfile(bundleId: "a"), detected: (method, (0, 0, 0)))
            XCTAssertEqual(result.0, method)
            XCTAssertEqual(result.1.1, 0, "\(method) must keep zero delays")
        }
    }
}
