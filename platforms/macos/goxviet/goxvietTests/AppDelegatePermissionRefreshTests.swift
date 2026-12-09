//
//  AppDelegatePermissionRefreshTests.swift
//  GoxVietTests
//
//  Unit tests for the activation-driven accessibility permission refresh
//  (spec §6.2: didBecomeActiveNotification replaces 1 s polling).
//

import XCTest
@testable import goxviet

@MainActor
final class AppDelegatePermissionRefreshTests: XCTestCase {

    /// Table-driven: (granted, isModalActive, isInputManagerRunning) → expected action.
    /// The old code re-checked AXIsProcessTrusted() every second while waiting for
    /// permission; the refresh function decides what an activation-time check does.
    func testPermissionRefreshActionTable() {
        let cases: [(granted: Bool,
                     modal: Bool,
                     running: Bool,
                     expected: AppDelegate.PermissionRefreshAction)] = [
            // Granted, nothing running → run the grant flow
            (granted: true, modal: false, running: false, expected: .grant),
            // Granted while the permission alert is open → flag it, handle after modal closes
            (granted: true, modal: true, running: false, expected: .deferToModal),
            (granted: true, modal: true, running: true, expected: .deferToModal),
            // Granted and InputManager already running → nothing to do (no re-grant on every activation)
            (granted: true, modal: false, running: true, expected: .none),
            // Not granted → nothing to do (launch-time retry + alert flow own the prompt)
            (granted: false, modal: false, running: false, expected: .none),
            (granted: false, modal: true, running: false, expected: .none),
            (granted: false, modal: false, running: true, expected: .none),
        ]

        for c in cases {
            let action = AppDelegate.permissionRefreshAction(
                granted: c.granted,
                isModalActive: c.modal,
                isInputManagerRunning: c.running
            )
            XCTAssertEqual(
                action, c.expected,
                "granted=\(c.granted) modal=\(c.modal) running=\(c.running)"
            )
        }
    }
}
