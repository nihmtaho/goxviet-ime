import Foundation

final class PerAppProfileStore {
    nonisolated(unsafe) static var shared: PerAppProfileStore!

    private static let legacyProfilesKey = "perAppInjectionProfiles"
    private static let delayMigrationKey = "com.goxviet.ime.perAppProfilesMigrated"

    /// Built-in strategy registry: bundle id → injection method used when the user
    /// has not set an explicit profile (Foxit PDF Reader needs char-by-char).
    private static let builtinStrategies: [String: InjectionOverride] = [
        "com.foxit-software.Foxit.PDF.Reader": .charByChar,
    ]

    private let defaults: UserDefaults
    private var profiles: [String: PerAppProfile] = [:]

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        load()
    }

    // MARK: - Profile Access

    func profile(for bundleId: String) -> PerAppProfile {
        if let stored = profiles[bundleId] { return stored }
        return PerAppProfile(
            bundleId: bundleId,
            injectionMethod: Self.builtinStrategies[bundleId] ?? .auto
        )
    }

    func setProfile(_ profile: PerAppProfile) {
        profiles[profile.bundleId] = profile
        save()
    }

    func removeProfile(for bundleId: String) {
        profiles.removeValue(forKey: bundleId)
        save()
    }

    /// Restore the effective default while keeping the remembered enable state.
    /// Built-in registry entries (Foxit char-by-char) apply here too.
    func reset(bundleId: String) {
        profiles[bundleId] = PerAppProfile(
            bundleId: bundleId,
            enabled: profiles[bundleId]?.enabled,
            delayPreset: nil,
            injectionMethod: Self.builtinStrategies[bundleId] ?? .auto
        )
        save()
    }

    var allProfiles: [PerAppProfile] {
        profiles.values.sorted { $0.bundleId < $1.bundleId }
    }

    func enabledState(for bundleId: String) -> Bool {
        profile(for: bundleId).enabled ?? false
    }

    func setEnabled(_ enabled: Bool, for bundleId: String) {
        var profile = profile(for: bundleId)
        profile.enabled = enabled
        setProfile(profile)
    }

    // MARK: - Persistence

    @discardableResult
    private func save() -> Bool {
        write(profiles)
    }

    private func write(_ profiles: [String: PerAppProfile]) -> Bool {
        guard let data = try? JSONEncoder().encode(profiles) else { return false }
        defaults.set(data, forKey: SettingsKey.perAppProfiles)
        return true
    }

    private func verify(_ expected: [String: PerAppProfile]) -> Bool {
        guard let data = defaults.data(forKey: SettingsKey.perAppProfiles),
              let decoded = try? JSONDecoder().decode([String: PerAppProfile].self, from: data)
        else { return false }
        return decoded == expected
    }

    private func load() {
        if let data = defaults.data(forKey: SettingsKey.perAppProfiles) {
            guard let decoded = try? JSONDecoder().decode([String: PerAppProfile].self, from: data)
            else {
                // Never overwrite an unreadable payload: the legacy keys are already
                // gone after a successful migration, so replacing it would lose data.
                Log.warning("per-app: stored profiles undecodable, keeping payload untouched")
                return
            }
            profiles = decoded
            // The merged store exists, so the one-time legacy migrations are done.
            if !defaults.bool(forKey: Self.delayMigrationKey) {
                defaults.set(true, forKey: Self.delayMigrationKey)
            }
            return
        }
        migrateLegacyStores()
    }

    /// One-time merge of `perAppModes` + `perAppInjectionProfiles`.
    /// Order is write-new → verify-readback → delete-old, so a crash in between
    /// leaves the legacy keys intact and the next launch reads the new key instead
    /// of migrating again.
    private func migrateLegacyStores() {
        let modes = defaults.dictionary(forKey: SettingsKey.perAppModes) as? [String: Bool] ?? [:]
        var legacy: [String: PerAppInjectionProfile] = [:]
        if let data = defaults.data(forKey: Self.legacyProfilesKey) {
            guard let decoded = try? JSONDecoder().decode([String: PerAppInjectionProfile].self, from: data)
            else {
                Log.warning("per-app: legacy profiles undecodable, keeping legacy keys")
                defaults.set(true, forKey: Self.delayMigrationKey)
                return
            }
            legacy = decoded
        }

        var migrated = migratePerAppStores(modes: modes, legacy: legacy)

        // One-time delay fix: 0 used to mean both "not chosen" and "fastest".
        let delayAlreadyMigrated = defaults.bool(forKey: Self.delayMigrationKey)
        if !delayAlreadyMigrated {
            migrated = migrated.mapValues { profile in
                var profile = profile
                if profile.delayPreset == DelayPreset.none { profile.delayPreset = nil }
                return profile
            }
        }

        guard write(migrated) else {
            Log.warning("per-app: migration write failed, keeping legacy keys")
            profiles = migrated
            return
        }
        guard verify(migrated) else {
            Log.warning("per-app: migration verify failed, keeping legacy keys")
            profiles = migrated
            return
        }

        profiles = migrated
        defaults.removeObject(forKey: SettingsKey.perAppModes)
        defaults.removeObject(forKey: Self.legacyProfilesKey)
        defaults.set(true, forKey: Self.delayMigrationKey)
        Log.info("per-app: migrated \(migrated.count) profiles")
    }
}
