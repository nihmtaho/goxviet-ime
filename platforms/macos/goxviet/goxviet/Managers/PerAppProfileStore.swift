import Foundation

final class PerAppProfileStore {
    static let shared = PerAppProfileStore()

    private static let legacyProfilesKey = "perAppInjectionProfiles"
    private static let delayMigrationKey = "com.goxviet.ime.perAppProfilesMigrated"

    /// Cap on remembered enable states; the least recently accessed one is evicted.
    private static let maxModeEntries = 100

    /// Built-in strategy registry: bundle id → injection method used when the user
    /// has not set an explicit profile (Foxit PDF Reader needs char-by-char).
    /// Single source for migration, the per-app UI badge and the store fallback.
    nonisolated static let builtinStrategies: [String: InjectionOverride] = [
        "com.foxit-software.Foxit.PDF.Reader": .charByChar,
    ]

    private let defaults: UserDefaults
    private var profiles: [String: PerAppProfile] = [:]

    /// In-memory LRU access times. Not persisted — rebuilt from usage at runtime.
    private(set) var lastAccess: [String: Date] = [:]

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        load()
    }

    // MARK: - Profile Access

    /// Read-only for apps with no stored profile (the keystroke hot path must not
    /// allocate or mutate state for every app it types in).
    func profile(for bundleId: String) -> PerAppProfile {
        if let stored = profiles[bundleId] {
            lastAccess[bundleId] = Date()
            return stored
        }
        return PerAppProfile(
            bundleId: bundleId,
            injectionMethod: Self.builtinStrategies[bundleId] ?? .auto
        )
    }

    func setProfile(_ profile: PerAppProfile) {
        profiles[profile.bundleId] = profile
        lastAccess[profile.bundleId] = Date()
        save()
    }

    /// Delete an app's row: clears overrides and stops listing it in the Per-App tab.
    func removeApp(_ bundleId: String) {
        profiles.removeValue(forKey: bundleId)
        lastAccess.removeValue(forKey: bundleId)
        var known = knownApps
        known.removeAll { $0 == bundleId }
        defaults.set(known, forKey: SettingsKey.knownApps)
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
        let isNewEntry = profiles[bundleId]?.enabled == nil
        // English is already the effective default for an app with no remembered
        // choice, so don't create a row just to say so.
        guard !(isNewEntry && !enabled) else { return }

        if isNewEntry { enforceModeCapacity() }
        var profile = profile(for: bundleId)
        profile.enabled = enabled
        if enabled { recordKnownApp(bundleId) }
        setProfile(profile)
    }

    // MARK: - Known Apps

    var knownApps: [String] {
        defaults.array(forKey: SettingsKey.knownApps) as? [String] ?? []
    }

    /// Remembered apps mapped to their effective enable state.
    var knownAppsWithStates: [String: Bool] {
        knownApps.reduce(into: [:]) { result, bundleId in
            result[bundleId] = enabledState(for: bundleId)
        }
    }

    private func recordKnownApp(_ bundleId: String) {
        guard !bundleId.isEmpty else { return }
        var known = knownApps
        guard !known.contains(bundleId) else { return }
        guard known.count < Self.maxModeEntries else {
            Log.warning("Known apps at capacity (\(Self.maxModeEntries)). Not recording: \(bundleId)")
            return
        }
        known.append(bundleId)
        defaults.set(known, forKey: SettingsKey.knownApps)
    }

    /// Evict the least recently used remembered mode. Injection-only profiles
    /// (no remembered enable state) are left alone.
    private func enforceModeCapacity() {
        let modeKeys = profiles.keys.filter { profiles[$0]?.enabled != nil }
        guard modeKeys.count >= Self.maxModeEntries,
              let victim = modeKeys.min(by: { lhs, rhs in
                  let lhsDate = lastAccess[lhs] ?? .distantPast
                  let rhsDate = lastAccess[rhs] ?? .distantPast
                  return lhsDate == rhsDate ? lhs < rhs : lhsDate < rhsDate
              })
        else { return }
        // Keep any injection overrides the user configured; only the remembered
        // enable state is evicted.
        profiles[victim]?.enabled = nil
        lastAccess.removeValue(forKey: victim)
        Log.info("Per-app LRU eviction: cleared remembered mode for \(victim)")
    }

    /// Drop every remembered profile and the known-apps list, including legacy
    /// keys that were never migrated away.
    func clearAll() {
        profiles.removeAll()
        lastAccess.removeAll()
        defaults.removeObject(forKey: SettingsKey.perAppProfiles)
        defaults.removeObject(forKey: SettingsKey.perAppModes)
        defaults.removeObject(forKey: Self.legacyProfilesKey)
        defaults.removeObject(forKey: SettingsKey.knownApps)
        notifyChange()
    }

    // MARK: - Persistence

    @discardableResult
    private func save() -> Bool {
        let written = write(profiles)
        notifyChange()
        return written
    }

    /// Same name/payload as the old settings manager so existing observers keep working.
    private func notifyChange() {
        DispatchQueue.main.async {
            NotificationCenter.default.post(name: .perAppModesChanged, object: nil)
        }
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
        var legacyUnreadable = false
        if let data = defaults.data(forKey: Self.legacyProfilesKey) {
            if let decoded = try? JSONDecoder().decode([String: PerAppInjectionProfile].self, from: data) {
                legacy = decoded
            } else {
                // Profiles are optional: migrate the remembered modes anyway and keep
                // the unreadable payload so nothing is silently destroyed.
                legacyUnreadable = true
                Log.warning("per-app: legacy profiles undecodable, migrating modes only")
            }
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
        if !legacyUnreadable {
            defaults.removeObject(forKey: Self.legacyProfilesKey)
        }
        defaults.set(true, forKey: Self.delayMigrationKey)
        Log.info("per-app: migrated \(migrated.count) profiles")
    }
}
