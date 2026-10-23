//
//  PerAppMigrationTests.swift
//  GoxVietTests
//
//  One-time merge of the two legacy per-app stores into PerAppProfileStore.
//

import XCTest
@testable import goxviet

@MainActor
final class PerAppMigrationTests: XCTestCase {
    func testUnionOfBothStores() {
        var legacy = PerAppInjectionProfile(bundleId: "a")
        legacy.delayPreset = .high
        let result = migratePerAppStores(modes: ["a": true, "b": false],
                                         legacy: ["a": legacy])
        XCTAssertEqual(result["a"]?.enabled, true)
        XCTAssertEqual(result["a"]?.delayPreset, .high)
        XCTAssertEqual(result["b"]?.enabled, false)
        XCTAssertNil(result["b"]?.delayPreset)
    }

    func testUnknownAppResolvesToEnglish() {
        let store = PerAppProfileStore(defaults: UserDefaults(suiteName: UUID().uuidString)!)
        XCTAssertFalse(store.enabledState(for: "com.example.unknown"))
        XCTAssertNil(store.profile(for: "com.example.unknown").enabled)
    }

    func testRoundTripPersists() {
        let defaults = UserDefaults(suiteName: UUID().uuidString)!
        let store = PerAppProfileStore(defaults: defaults)
        store.setEnabled(true, for: "com.example.a")
        let reloaded = PerAppProfileStore(defaults: defaults)
        XCTAssertTrue(reloaded.enabledState(for: "com.example.a"))
    }

    func testRemoveAppDropsRowAndProfile() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let store = PerAppProfileStore(defaults: defaults)
        store.setEnabled(true, for: "com.test.remove")
        XCTAssertTrue(store.knownApps.contains("com.test.remove"))

        store.removeApp("com.test.remove")

        XCTAssertFalse(store.knownApps.contains("com.test.remove"))
        XCTAssertTrue(store.allProfiles.isEmpty)
    }

    func testProfileOnlyAppStillAppearsAsRow() {
        let profile = PerAppProfile(bundleId: "com.test.profileOnly", delayPreset: .high, injectionMethod: .slow)
        let rows = perAppRowStates(modes: ["com.test.mode": true], profiles: [profile])

        XCTAssertEqual(rows["com.test.profileOnly"], false)
        XCTAssertEqual(rows["com.test.mode"], true)
        XCTAssertEqual(Set(rows.keys), Set(["com.test.profileOnly", "com.test.mode"]))
    }

    func testDelaySliderZeroIsAutomatic() {
        XCTAssertEqual(DelayPreset.sliderValue(for: nil), 0)
        XCTAssertNil(DelayPreset.fromSliderValue(0))
        XCTAssertEqual(DelayPreset.fromSliderValue(1), DelayPreset.none)
    }

    func testDelaySliderRoundTripsEveryPreset() {
        for preset in DelayPreset.allCases {
            XCTAssertEqual(DelayPreset.fromSliderValue(DelayPreset.sliderValue(for: preset)), preset)
        }
        XCTAssertEqual(DelayPreset.sliderValue(for: .veryHigh), 5)
    }

    // MARK: - Capacity and change notification

    /// More than 100 remembered modes keeps the newest ones and drops the
    /// least recently accessed entry.
    func testLRUEvictsOldestModeAtCapacity() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let store = PerAppProfileStore(defaults: defaults)
        for i in 0..<100 {
            store.setEnabled(true, for: "com.test.app\(i)")
            Thread.sleep(forTimeInterval: 0.001)
        }
        XCTAssertEqual(store.allProfiles.filter { $0.enabled != nil }.count, 100)

        store.setEnabled(true, for: "com.test.new")

        XCTAssertEqual(store.allProfiles.filter { $0.enabled != nil }.count, 100)
        XCTAssertNil(store.profile(for: "com.test.app0").enabled,
                     "least recently used entry should be evicted")
        XCTAssertTrue(store.enabledState(for: "com.test.new"))
    }

    func testChangeNotificationFiresOnWrite() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let store = PerAppProfileStore(defaults: defaults)
        let notified = expectation(forNotification: .perAppModesChanged, object: nil)
        store.setEnabled(true, for: "com.test.notify")
        wait(for: [notified], timeout: 1)
    }

    /// Hot path: reading the profile of an app that was never stored must stay
    /// read-only (no LRU stamp, no row).
    func testReadingUnknownProfileDoesNotTrackAccess() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let store = PerAppProfileStore(defaults: defaults)
        _ = store.profile(for: "com.test.unknown")
        _ = store.enabledState(for: "com.test.unknown")

        XCTAssertTrue(store.lastAccess.isEmpty)
        XCTAssertTrue(store.allProfiles.isEmpty)
    }

    /// Writing the default state for an unknown app must not cost a real entry.
    func testEnglishForUnknownAppDoesNotEvict() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let store = PerAppProfileStore(defaults: defaults)
        for i in 0..<100 {
            store.setEnabled(true, for: "com.test.app\(i)")
        }

        store.setEnabled(false, for: "com.test.unknown")

        XCTAssertEqual(store.allProfiles.count, 100)
        XCTAssertTrue(store.enabledState(for: "com.test.app0"))
    }

    /// Without access history every entry ties; the tie-break must be stable.
    func testEvictionTieBreakIsDeterministic() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let writer = PerAppProfileStore(defaults: defaults)
        for i in 0..<100 {
            writer.setEnabled(true, for: "com.test.app\(i)")
        }

        // Fresh instance: `lastAccess` is empty, so all 100 entries tie.
        let reader = PerAppProfileStore(defaults: defaults)
        reader.setEnabled(true, for: "com.test.new")

        XCTAssertNil(reader.profile(for: "com.test.app0").enabled)
        XCTAssertEqual(reader.allProfiles.filter { $0.enabled != nil }.count, 100)
    }

    /// A freshly inserted entry is the newest, not the oldest: the next eviction
    /// must not drop the app that was just enabled.
    func testNewestEntryIsNotTheNextVictim() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let store = PerAppProfileStore(defaults: defaults)
        for i in 0..<100 {
            store.setEnabled(true, for: "com.test.app\(i)")
            _ = store.profile(for: "com.test.app\(i)")
            Thread.sleep(forTimeInterval: 0.001)
        }
        store.setEnabled(true, for: "com.test.new1")
        store.setEnabled(true, for: "com.test.new2")

        XCTAssertTrue(store.enabledState(for: "com.test.new1"),
                      "just-inserted entry must not be the eviction victim")
        XCTAssertNil(store.profile(for: "com.test.app1").enabled)
    }

    /// "Clear all" must also drop legacy keys so an unfinished migration cannot
    /// resurrect old settings.
    func testClearAllRemovesLegacyKeys() throws {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let stored = try JSONEncoder().encode(["com.a": PerAppProfile(bundleId: "com.a", enabled: true)])
        defaults.set(stored, forKey: SettingsKey.perAppProfiles)
        defaults.set(["com.b": true], forKey: SettingsKey.perAppModes)
        defaults.set(Data("{}".utf8), forKey: "perAppInjectionProfiles")
        defaults.set(["com.a"], forKey: SettingsKey.knownApps)

        let store = PerAppProfileStore(defaults: defaults)
        store.clearAll()

        XCTAssertNil(defaults.object(forKey: SettingsKey.perAppProfiles))
        XCTAssertNil(defaults.object(forKey: SettingsKey.perAppModes))
        XCTAssertNil(defaults.object(forKey: "perAppInjectionProfiles"))
        XCTAssertNil(defaults.object(forKey: SettingsKey.knownApps))
        XCTAssertFalse(store.enabledState(for: "com.a"))
    }

    /// A modes-only entry must still inherit the built-in strategy. Before this,
    /// migration wrote `.auto` and the stored profile shadowed Foxit's char-by-char.
    func testModesOnlyFoxitEntryKeepsBuiltinStrategy() {
        let result = migratePerAppStores(modes: ["com.foxit-software.Foxit.PDF.Reader": true], legacy: [:])
        XCTAssertEqual(result["com.foxit-software.Foxit.PDF.Reader"]?.enabled, true)
        XCTAssertEqual(result["com.foxit-software.Foxit.PDF.Reader"]?.injectionMethod, .charByChar)
    }

    /// The same path through the real store: a remembered mode with no legacy profile.
    func testStoreMigrationAppliesBuiltinStrategyForModesOnlyApp() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        defaults.set(["com.foxit-software.Foxit.PDF.Reader": true], forKey: SettingsKey.perAppModes)

        let store = PerAppProfileStore(defaults: defaults)
        XCTAssertTrue(store.enabledState(for: "com.foxit-software.Foxit.PDF.Reader"))
        XCTAssertEqual(store.profile(for: "com.foxit-software.Foxit.PDF.Reader").injectionMethod, .charByChar)
    }

    // MARK: - Migration safety

    private func makeDefaults() -> (UserDefaults, String) {
        let name = "migration-\(UUID().uuidString)"
        return (UserDefaults(suiteName: name)!, name)
    }

    /// Both legacy keys are merged into the new key and then removed, but only
    /// after the new payload can be read back.
    func testMigratesBothStoresAndRemovesLegacyKeys() throws {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        defaults.set(["com.a": true, "com.b": false], forKey: SettingsKey.perAppModes)
        let legacy = #"{"com.a":{"bundleId":"com.a","delayPreset":3,"injectionMethod":1,"isEnabled":true}}"#
        defaults.set(Data(legacy.utf8), forKey: "perAppInjectionProfiles")

        let store = PerAppProfileStore(defaults: defaults)
        XCTAssertEqual(store.profile(for: "com.a").delayPreset, .high)
        XCTAssertEqual(store.profile(for: "com.a").injectionMethod, .slow)
        XCTAssertEqual(store.profile(for: "com.b").enabled, false)

        XCTAssertNotNil(defaults.data(forKey: SettingsKey.perAppProfiles))
        XCTAssertNil(defaults.object(forKey: SettingsKey.perAppModes))
        XCTAssertNil(defaults.object(forKey: "perAppInjectionProfiles"))
    }

    /// A second launch must read the new key and leave it untouched.
    func testSecondLaunchDoesNotRerunMigration() throws {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        defaults.set(["com.a": true], forKey: SettingsKey.perAppModes)
        let first = PerAppProfileStore(defaults: defaults)
        let firstData = try XCTUnwrap(defaults.data(forKey: SettingsKey.perAppProfiles))
        XCTAssertEqual(first.profile(for: "com.a").enabled, true)

        // Any legacy write after migration must be ignored.
        defaults.set(["com.a": false], forKey: SettingsKey.perAppModes)
        let second = PerAppProfileStore(defaults: defaults)
        XCTAssertEqual(second.profile(for: "com.a").enabled, true)
        XCTAssertEqual(try XCTUnwrap(defaults.data(forKey: SettingsKey.perAppProfiles)), firstData)
    }

    /// Upgrading straight from the old delay-preset version still turns a stored
    /// `.none` (0 = both "not chosen" and "fastest") into an unset preset.
    func testLegacyZeroDelayMigratesToNil() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let legacy = #"{"com.a":{"bundleId":"com.a","delayPreset":0,"injectionMethod":-1,"isEnabled":true}}"#
        defaults.set(Data(legacy.utf8), forKey: "perAppInjectionProfiles")

        let store = PerAppProfileStore(defaults: defaults)
        XCTAssertNil(store.profile(for: "com.a").delayPreset)
        XCTAssertTrue(defaults.bool(forKey: "com.goxviet.ime.perAppProfilesMigrated"))
    }

    /// Once that one-time migration has run, an explicit `.none` choice survives.
    func testExplicitNoneSurvivesWhenMigrationAlreadyRan() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        defaults.set(true, forKey: "com.goxviet.ime.perAppProfilesMigrated")
        let legacy = #"{"com.a":{"bundleId":"com.a","delayPreset":0,"injectionMethod":-1,"isEnabled":true}}"#
        defaults.set(Data(legacy.utf8), forKey: "perAppInjectionProfiles")

        let store = PerAppProfileStore(defaults: defaults)
        XCTAssertEqual(store.profile(for: "com.a").delayPreset, DelayPreset.none)
    }

    /// An undecodable new-key payload must never be replaced with an empty dict:
    /// after a completed migration there are no legacy keys to fall back to.
    func testCorruptStoredPayloadIsKept() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let corrupt = Data("not json".utf8)
        defaults.set(corrupt, forKey: SettingsKey.perAppProfiles)

        let store = PerAppProfileStore(defaults: defaults)
        XCTAssertEqual(defaults.data(forKey: SettingsKey.perAppProfiles), corrupt)
        XCTAssertNil(defaults.object(forKey: SettingsKey.perAppModes))
        XCTAssertNil(defaults.object(forKey: "perAppInjectionProfiles"))
        XCTAssertFalse(store.enabledState(for: "com.example.unknown"))
    }

    /// An undecodable legacy payload is left in place rather than deleted, but it
    /// must not block the remembered modes from migrating.
    func testCorruptLegacyPayloadStillMigratesModes() {
        let (defaults, name) = makeDefaults()
        defer { defaults.removePersistentDomain(forName: name) }

        let corrupt = Data("not json".utf8)
        defaults.set(corrupt, forKey: "perAppInjectionProfiles")
        defaults.set(["com.a": true], forKey: SettingsKey.perAppModes)

        let store = PerAppProfileStore(defaults: defaults)
        XCTAssertTrue(store.enabledState(for: "com.a"))
        XCTAssertEqual(defaults.data(forKey: "perAppInjectionProfiles"), corrupt,
                       "unreadable legacy payload must be kept")
        XCTAssertNil(defaults.object(forKey: SettingsKey.perAppModes))
        XCTAssertNotNil(defaults.data(forKey: SettingsKey.perAppProfiles))
    }
}
