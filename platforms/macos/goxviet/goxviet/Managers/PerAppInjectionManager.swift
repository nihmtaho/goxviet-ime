import Foundation

final class PerAppInjectionManager {
    nonisolated(unsafe) static var shared: PerAppInjectionManager!

    private let key = "perAppInjectionProfiles"
    private static let migratedKey = "com.goxviet.ime.perAppProfilesMigrated"
    private let defaults: UserDefaults
    private var profiles: [String: PerAppInjectionProfile] = [:]

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        load()
    }

    // MARK: - Profile Access

    /// Built-in strategy registry: bundle id → injection method used when the user
    /// has not set an explicit profile (spec §6.2: Foxit PDF Reader char-by-char
    /// exception, ported from reference release v1.0.133).
    private static let builtinStrategies: [String: InjectionOverride] = [
        "com.foxit-software.Foxit.PDF.Reader": .charByChar,
    ]

    func profile(for bundleId: String) -> PerAppInjectionProfile {
        if let stored = profiles[bundleId] { return stored }
        var profile = PerAppInjectionProfile(bundleId: bundleId)
        profile.injectionMethod = Self.builtinStrategies[bundleId] ?? .auto
        return profile
    }

    func setProfile(_ profile: PerAppInjectionProfile) {
        profiles[profile.bundleId] = profile
        save()
    }

    func removeProfile(for bundleId: String) {
        profiles.removeValue(forKey: bundleId)
        save()
    }

    func reset(bundleId: String) {
        // Restore the effective default: builtin registry entries (e.g. Foxit
        // char-by-char) apply here too, otherwise a reset would silently
        // change behavior to .auto for those apps.
        var fresh = PerAppInjectionProfile(bundleId: bundleId)
        fresh.injectionMethod = Self.builtinStrategies[bundleId] ?? .auto
        profiles[bundleId] = fresh
        save()
    }

    var allProfiles: [PerAppInjectionProfile] {
        Array(profiles.values).sorted { $0.bundleId < $1.bundleId }
    }

    // MARK: - Persistence

    @discardableResult
    private func save() -> Bool {
        guard let data = try? JSONEncoder().encode(profiles) else { return false }
        defaults.set(data, forKey: key)
        return true
    }

    private func load() {
        guard let data = defaults.data(forKey: key) else {
            // Nothing legacy to migrate; mark so a later explicit `.none` survives.
            defaults.set(true, forKey: Self.migratedKey)
            return
        }
        guard let decoded = try? JSONDecoder().decode([String: PerAppInjectionProfile].self, from: data)
        else {
            // Undecodable stays undecodable; disarming the migration prevents a later
            // saved `.none` from being rewritten to nil on the next launch.
            defaults.set(true, forKey: Self.migratedKey)
            return
        }
        profiles = decoded

        guard !defaults.bool(forKey: Self.migratedKey) else { return }

        // One-time migration: legacy profiles stored delayPreset 0, which means both
        // "not chosen" and "fastest". Treat it as unset so auto-detected delays apply.
        var migrated = false
        profiles = decoded.mapValues { stored in
            var profile = stored
            if let preset = profile.delayPreset, preset == .none {
                profile.delayPreset = nil
                migrated = true
            }
            return profile
        }

        if migrated {
            guard save() else { return }
            Log.info("per-app: migrated legacy delay preset")
        }
        defaults.set(true, forKey: Self.migratedKey)
    }
}
