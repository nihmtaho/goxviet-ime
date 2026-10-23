//
//  LaunchAtLoginManager.swift
//  GoxViet
//
//  Launch-at-login state backed by SMAppService, with a one-time auto-enable.
//

import Foundation
import Combine
import ServiceManagement

protocol LoginItemService {
    var status: SMAppService.Status { get }
    func register() throws
    func unregister() throws
}

struct SystemLoginItemService: LoginItemService {
    var status: SMAppService.Status { SMAppService.mainApp.status }
    func register() throws { try SMAppService.mainApp.register() }
    func unregister() throws { try SMAppService.mainApp.unregister() }
}

final class LaunchAtLoginManager: ObservableObject {
    static let shared = LaunchAtLoginManager()

    @Published private(set) var isEnabled: Bool
    @Published private(set) var requiresApproval: Bool

    private let service: LoginItemService
    private let defaults: UserDefaults

    init(service: LoginItemService = SystemLoginItemService(), defaults: UserDefaults = .standard) {
        self.service = service
        self.defaults = defaults
        self.isEnabled = Self.isEnabled(service.status)
        self.requiresApproval = service.status == .requiresApproval
        defaults.set(isEnabled, forKey: SettingsKey.launchAtLoginEnabled)
    }

    /// Reads the current system state without registering anything.
    func refreshStatus() {
        let enabled = Self.isEnabled(service.status)
        let approval = service.status == .requiresApproval
        if isEnabled != enabled {
            isEnabled = enabled
            defaults.set(enabled, forKey: SettingsKey.launchAtLoginEnabled)
        }
        if requiresApproval != approval {
            requiresApproval = approval
        }
    }

    func setEnabled(_ enabled: Bool) throws {
        defer { refreshStatus() }
        if enabled {
            defaults.set(false, forKey: SettingsKey.launchAtLoginUserDisabled)
            if service.status == .notRegistered || service.status == .notFound {
                try service.register()
            }
        } else {
            // Record the opt-out first: even if unregister fails, we must not auto-enable next launch.
            defaults.set(true, forKey: SettingsKey.launchAtLoginUserDisabled)
            if service.status == .enabled || service.status == .requiresApproval {
                try service.unregister()
            }
        }
    }

    /// Enables launch at login once after onboarding, unless the user opted out.
    func applyAutoEnableIfNeeded() {
        guard !defaults.bool(forKey: SettingsKey.launchAtLoginUserDisabled) else { return }
        // Status is the source of truth after the first launch: a user who removed the
        // item in System Settings must not have it silently re-registered.
        guard service.status == .notRegistered else { return }
        try? service.register()
        refreshStatus()
    }

    private static func isEnabled(_ status: SMAppService.Status) -> Bool {
        status == .enabled || status == .requiresApproval
    }
}
