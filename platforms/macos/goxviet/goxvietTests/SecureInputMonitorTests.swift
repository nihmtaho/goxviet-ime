//
//  SecureInputMonitorTests.swift
//  GoxVietTests
//
//  Unit tests for secure-input holder parsing.
//

import XCTest
import Carbon.HIToolbox
@testable import goxviet

@MainActor
final class SecureInputMonitorTests: XCTestCase {
    func testParsesNSNumberPID() {
        XCTAssertEqual(SecureInputMonitor.holderPID(fromConsoleUser: NSNumber(value: 4242)), 4242)
    }

    func testRejectsZeroAndNil() {
        XCTAssertNil(SecureInputMonitor.holderPID(fromConsoleUser: nil))
        XCTAssertNil(SecureInputMonitor.holderPID(fromConsoleUser: NSNumber(value: 0)))
        XCTAssertNil(SecureInputMonitor.holderPID(fromConsoleUser: "not a pid"))
    }

    func testRejectsNegativePID() {
        XCTAssertNil(SecureInputMonitor.holderPID(fromConsoleUser: NSNumber(value: -1)))
    }

    /// Exercises the real registry read (no mocking): with secure input off the
    /// console-user record carries no holder.
    func testRegistryReadHasNoHolderWhenSecureInputInactive() throws {
        guard !IsSecureEventInputEnabled() else {
            throw XCTSkip("Secure input is active on this machine")
        }
        XCTAssertNil(SecureInputMonitor.secureInputHolderPID())
    }

    // MARK: - Transition diff

    func testNoChangeDoesNotPublish() {
        let change = SecureInputMonitor.change(blocked: true, name: "Terminal", previousBlocked: true, previousName: "Terminal")
        XCTAssertFalse(change.needsPublish)
    }

    func testLateHolderNamePublishesWhileStillBlocked() {
        let change = SecureInputMonitor.change(blocked: true, name: "sudo", previousBlocked: true, previousName: nil)
        XCTAssertTrue(change.nameChanged)
        XCTAssertFalse(change.blockedChanged)
        XCTAssertTrue(change.needsPublish)
    }

    func testNewHolderPublishesWhileStillBlocked() {
        let change = SecureInputMonitor.change(blocked: true, name: "Safari", previousBlocked: true, previousName: "Terminal")
        XCTAssertTrue(change.needsPublish)
    }

    func testUnblockClearsNameAndPublishes() {
        let change = SecureInputMonitor.change(blocked: false, name: nil, previousBlocked: true, previousName: "Terminal")
        XCTAssertTrue(change.blockedChanged)
        XCTAssertTrue(change.nameChanged)
        XCTAssertTrue(change.needsPublish)
    }
}
