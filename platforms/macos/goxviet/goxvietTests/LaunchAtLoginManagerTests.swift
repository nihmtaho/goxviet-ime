//
//  LaunchAtLoginManagerTests.swift
//  GoxVietTests
//
//  Unit tests for launch-at-login state handling.
//

import XCTest
import ServiceManagement
@testable import goxviet

@MainActor
final class MockLoginItemService: LoginItemService {
    var status: SMAppService.Status = .notRegistered
    var registerCalls = 0
    var unregisterCalls = 0
    var registerError: Error?
    func register() throws { registerCalls += 1; if let e = registerError { throw e }; status = .enabled }
    func unregister() throws { unregisterCalls += 1; status = .notRegistered }
}

@MainActor
final class LaunchAtLoginManagerTests: XCTestCase {
    func testRequiresApprovalCountsAsEnabled() {
        let service = MockLoginItemService(); service.status = .requiresApproval
        let manager = LaunchAtLoginManager(service: service, defaults: UserDefaults(suiteName: UUID().uuidString)!)
        XCTAssertTrue(manager.isEnabled)
    }
    func testAutoEnableRegistersOnce() {
        let service = MockLoginItemService()
        let manager = LaunchAtLoginManager(service: service, defaults: UserDefaults(suiteName: UUID().uuidString)!)
        manager.applyAutoEnableIfNeeded()
        manager.applyAutoEnableIfNeeded()
        XCTAssertEqual(service.registerCalls, 1)
    }
    func testUserDisabledBlocksAutoEnable() {
        let service = MockLoginItemService()
        let defaults = UserDefaults(suiteName: UUID().uuidString)!
        let manager = LaunchAtLoginManager(service: service, defaults: defaults)
        try? manager.setEnabled(false)
        manager.applyAutoEnableIfNeeded()
        XCTAssertEqual(service.registerCalls, 0)
    }
    func testUnregisterWhenRequiresApproval() throws {
        let service = MockLoginItemService(); service.status = .requiresApproval
        let manager = LaunchAtLoginManager(service: service, defaults: UserDefaults(suiteName: UUID().uuidString)!)
        try manager.setEnabled(false)
        XCTAssertEqual(service.unregisterCalls, 1)
    }

    func testEnableRegistersAndClearsUserDisabled() throws {
        let service = MockLoginItemService()
        let defaults = UserDefaults(suiteName: UUID().uuidString)!
        let manager = LaunchAtLoginManager(service: service, defaults: defaults)
        try manager.setEnabled(false)
        try manager.setEnabled(true)
        XCTAssertEqual(service.registerCalls, 1)
        XCTAssertFalse(defaults.bool(forKey: SettingsKey.launchAtLoginUserDisabled))
        XCTAssertTrue(manager.isEnabled)
    }

    func testRefreshStatusDoesNotRegister() {
        let service = MockLoginItemService()
        let manager = LaunchAtLoginManager(service: service, defaults: UserDefaults(suiteName: UUID().uuidString)!)
        manager.refreshStatus()
        XCTAssertEqual(service.registerCalls, 0)
        XCTAssertFalse(manager.isEnabled)
    }
}
