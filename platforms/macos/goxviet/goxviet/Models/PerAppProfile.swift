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

/// Merge the two legacy stores into one profile per bundle id.
/// Enable state comes from `perAppModes`; injection overrides from the old profile store.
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
                injectionMethod: old?.injectionMethod ?? .auto
            )
        )
    })
}
