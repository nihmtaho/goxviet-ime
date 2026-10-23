//
//  PerAppInjectionTests.swift
//  GoxVietTests
//
//  Unit tests for PerAppInjectionManager and related model types
//

import XCTest
@testable import goxviet

@MainActor
final class PerAppInjectionTests: XCTestCase {

    var manager: PerAppInjectionManager!

    override func setUp() {
        super.setUp()
        UserDefaults.standard.removeObject(forKey: "perAppInjectionProfiles")
        UserDefaults.standard.removeObject(forKey: "com.goxviet.ime.perAppProfilesMigrated")
        if PerAppInjectionManager.shared == nil {
            PerAppInjectionManager.shared = PerAppInjectionManager()
        }
        manager = PerAppInjectionManager.shared
        // Clear any persisted profiles for a clean slate
        for profile in manager.allProfiles {
            manager.removeProfile(for: profile.bundleId)
        }
    }

    func testDefaultProfileIsAuto() {
        let profile = manager.profile(for: "com.example.test.auto")
        XCTAssertEqual(profile.injectionMethod, .auto)
        XCTAssertNil(profile.delayPreset)
        XCTAssertTrue(profile.isEnabled)
    }

    func testSetAndGetProfile() {
        var p = PerAppInjectionProfile(bundleId: "com.test.app")
        p.injectionMethod = .slow
        p.delayPreset = .medium
        manager.setProfile(p)

        let retrieved = manager.profile(for: "com.test.app")
        XCTAssertEqual(retrieved.injectionMethod, .slow)
        XCTAssertEqual(retrieved.delayPreset, .medium)
    }

    func testDelayPresetValues() {
        XCTAssertEqual(DelayPreset.none.delays.0, 200)
        XCTAssertEqual(DelayPreset.none.delays.1, 800)
        XCTAssertEqual(DelayPreset.medium.delays.1, 8000)
        XCTAssertEqual(DelayPreset.veryHigh.delays.0, 12000)
    }

    func testDelayPresetClosest() {
        let preset = DelayPreset.closest(to: (3000, 8000, 3000))
        XCTAssertEqual(preset, .medium)
    }

    func testRemoveProfile() {
        manager.setProfile(PerAppInjectionProfile(bundleId: "com.remove.me"))
        manager.removeProfile(for: "com.remove.me")
        let all = manager.allProfiles
        XCTAssertFalse(all.contains(where: { $0.bundleId == "com.remove.me" }))
    }

    // MARK: - Built-in strategy registry (spec §6.2)

    static let foxitBundleId = "com.foxit-software.Foxit.PDF.Reader"

    /// spec §6.2: Foxit PDF Reader must map to the existing .charByChar strategy
    /// (reference release v1.0.133) without any user-configured profile.
    func testFoxitPDFReaderMapsToCharByChar() {
        let profile = manager.profile(for: Self.foxitBundleId)
        XCTAssertEqual(profile.injectionMethod, .charByChar)
    }

    /// An explicit user profile must win over the built-in registry entry.
    func testExplicitProfileOverridesFoxitRegistryEntry() {
        var p = PerAppInjectionProfile(bundleId: Self.foxitBundleId)
        p.injectionMethod = .fast
        manager.setProfile(p)
        XCTAssertEqual(manager.profile(for: Self.foxitBundleId).injectionMethod, .fast)
    }

    /// Reset must restore the effective default — the builtin entry for
    /// registry apps, .auto otherwise — not a blank profile.
    func testResetRestoresBuiltinForFoxit() {
        var p = PerAppInjectionProfile(bundleId: Self.foxitBundleId)
        p.injectionMethod = .fast
        manager.setProfile(p)
        manager.reset(bundleId: Self.foxitBundleId)
        XCTAssertEqual(manager.profile(for: Self.foxitBundleId).injectionMethod, .charByChar)
    }

    /// Apps without a registry entry keep the default .auto behavior.
    func testUnknownAppKeepsAutoStrategy() {
        XCTAssertEqual(manager.profile(for: "com.example.no.registry").injectionMethod, .auto)
    }

    // MARK: - Legacy delay preset migration (spec S1.2)

    func testLegacyZeroDelayMigratesToAuto() throws {
        let name = "migrate-\(UUID().uuidString)"
        let suite = UserDefaults(suiteName: name)!
        defer { suite.removePersistentDomain(forName: name) }
        let legacy = #"{"com.example.app":{"bundleId":"com.example.app","delayPreset":0,"injectionMethod":-1,"isEnabled":true}}"#
        suite.set(Data(legacy.utf8), forKey: "perAppInjectionProfiles")

        let manager = PerAppInjectionManager(defaults: suite)
        XCTAssertNil(manager.profile(for: "com.example.app").delayPreset)
        XCTAssertTrue(suite.bool(forKey: "com.goxviet.ime.perAppProfilesMigrated"))

        // Migration must be persisted through the injected defaults.
        let stored = try XCTUnwrap(suite.data(forKey: "perAppInjectionProfiles"))
        let decoded = try JSONDecoder().decode([String: PerAppInjectionProfile].self, from: stored)
        XCTAssertNil(decoded["com.example.app"]?.delayPreset)
    }

    /// Once the one-time migration has run, an explicit `.none` ("Không") choice
    /// is a real user preference and must survive a reload.
    func testExplicitNoneDelaySurvivesWhenMigrationAlreadyRan() throws {
        let name = "migrate-\(UUID().uuidString)"
        let suite = UserDefaults(suiteName: name)!
        defer { suite.removePersistentDomain(forName: name) }
        let legacy = #"{"com.example.app":{"bundleId":"com.example.app","delayPreset":0,"injectionMethod":-1,"isEnabled":true}}"#
        suite.set(Data(legacy.utf8), forKey: "perAppInjectionProfiles")
        suite.set(true, forKey: "com.goxviet.ime.perAppProfilesMigrated")

        let manager = PerAppInjectionManager(defaults: suite)
        XCTAssertEqual(manager.profile(for: "com.example.app").delayPreset, DelayPreset.none)
    }

    /// A fresh install with no stored profiles has nothing legacy to migrate, so the
    /// marker must be set before the user can pick an explicit `.none` delay.
    func testMarkerSetWhenThereIsNothingToMigrate() {
        let name = "migrate-\(UUID().uuidString)"
        let suite = UserDefaults(suiteName: name)!
        defer { suite.removePersistentDomain(forName: name) }

        _ = PerAppInjectionManager(defaults: suite)
        XCTAssertTrue(suite.bool(forKey: "com.goxviet.ime.perAppProfilesMigrated"))
    }

    /// An undecodable payload must disarm the migration too, otherwise the next
    /// save would write `.none` and the following launch would rewrite it to nil.
    func testCorruptPayloadDisarmsMigration() throws {
        let name = "migrate-\(UUID().uuidString)"
        let suite = UserDefaults(suiteName: name)!
        defer { suite.removePersistentDomain(forName: name) }
        suite.set(Data("not json".utf8), forKey: "perAppInjectionProfiles")

        _ = PerAppInjectionManager(defaults: suite)
        XCTAssertTrue(suite.bool(forKey: "com.goxviet.ime.perAppProfilesMigrated"))

        var profile = PerAppInjectionProfile(bundleId: "com.example.app")
        profile.delayPreset = DelayPreset.none
        PerAppInjectionManager(defaults: suite).setProfile(profile)

        let reloaded = PerAppInjectionManager(defaults: suite)
        XCTAssertEqual(reloaded.profile(for: "com.example.app").delayPreset, DelayPreset.none)
    }

    func testNonZeroDelayIsPreserved() throws {
        let name = "migrate-\(UUID().uuidString)"
        let suite = UserDefaults(suiteName: name)!
        defer { suite.removePersistentDomain(forName: name) }
        let legacy = #"{"com.example.app":{"bundleId":"com.example.app","delayPreset":3,"injectionMethod":-1,"isEnabled":true}}"#
        suite.set(Data(legacy.utf8), forKey: "perAppInjectionProfiles")

        let manager = PerAppInjectionManager(defaults: suite)
        XCTAssertEqual(manager.profile(for: "com.example.app").delayPreset, .high)
    }
}
