import Foundation

// MARK: - Unified Per-App Profile

/// One entry per app: Vietnamese on/off plus the injection overrides.
/// `enabled == nil` means the app has no remembered choice and resolves to English.
struct PerAppProfile: Codable, Equatable {
    var bundleId: String
    var enabled: Bool?
    var delayPreset: DelayPreset?
    var injectionMethod: InjectionOverride

    init(
        bundleId: String,
        enabled: Bool? = nil,
        delayPreset: DelayPreset? = nil,
        injectionMethod: InjectionOverride = .auto
    ) {
        self.bundleId = bundleId
        self.enabled = enabled
        self.delayPreset = delayPreset
        self.injectionMethod = injectionMethod
    }
}

/// Rows shown in the Per-App tab: remembered modes plus profile-only apps.
/// A profile can exist without a known-apps entry (the old Advanced section
/// created those), so the list must be the union of both sources.
func perAppRowStates(modes: [String: Bool], profiles: [PerAppProfile]) -> [String: Bool] {
    profiles.reduce(into: modes) { rows, profile in
        if rows[profile.bundleId] == nil {
            rows[profile.bundleId] = profile.enabled ?? false
        }
    }
}

/// Merge the two legacy stores into one profile per bundle id.
/// Enable state comes from `perAppModes`; injection overrides from the old profile store.
/// An app that only had a mode still gets the built-in strategy, otherwise the stored
/// `.auto` would shadow it forever.
func migratePerAppStores(
    modes: [String: Bool],
    legacy: [String: PerAppInjectionProfile]
) -> [String: PerAppProfile] {
    let bundleIds = Set(modes.keys).union(legacy.keys)
    return Dictionary(uniqueKeysWithValues: bundleIds.map { bundleId in
        let old = legacy[bundleId]
        return (
            bundleId,
            PerAppProfile(
                bundleId: bundleId,
                enabled: modes[bundleId],
                delayPreset: old?.delayPreset,
                injectionMethod: old?.injectionMethod
                    ?? PerAppProfileStore.builtinStrategies[bundleId]
                    ?? .auto
            )
        )
    })
}
