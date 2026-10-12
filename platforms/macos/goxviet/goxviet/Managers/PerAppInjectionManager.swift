import Foundation

final class PerAppInjectionManager {
    nonisolated(unsafe) static var shared: PerAppInjectionManager!

    private let key = "perAppInjectionProfiles"
    private var profiles: [String: PerAppInjectionProfile] = [:]

    init() {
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

    private func save() {
        guard let data = try? JSONEncoder().encode(profiles) else { return }
        UserDefaults.standard.set(data, forKey: key)
    }

    private func load() {
        guard let data = UserDefaults.standard.data(forKey: key),
              let decoded = try? JSONDecoder().decode([String: PerAppInjectionProfile].self, from: data)
        else { return }
        profiles = decoded
    }
}
