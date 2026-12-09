//
//  SecureInputMonitor.swift
//  GoxViet
//
//  Detects macOS Secure Input so the IME can stand down and say why.
//

import Foundation
import Combine
import AppKit
import Carbon.HIToolbox

@MainActor
final class SecureInputMonitor: ObservableObject {
    static let shared = SecureInputMonitor()

    @Published private(set) var isBlocked = false
    @Published private(set) var holderName: String?

    private var timer: Timer?
    private var observers: [(NotificationCenter, NSObjectProtocol)] = []
    private var mouseMonitor: Any?

    private init() {}

    func start() {
        guard timer == nil else { return }
        refresh()

        let timer = Timer(timeInterval: 2, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.refresh() }
        }
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer

        let wakeCenter = NSWorkspace.shared.notificationCenter
        let wakeObserver = wakeCenter.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.refresh() }
        }
        observers.append((wakeCenter, wakeObserver))

        let activationObserver = NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.refresh() }
        }
        observers.append((NotificationCenter.default, activationObserver))

        mouseMonitor = NSEvent.addGlobalMonitorForEvents(matching: .leftMouseUp) { [weak self] _ in
            Task { @MainActor in self?.refresh() }
        }
    }

    func stop() {
        timer?.invalidate()
        timer = nil
        observers.forEach { $0.removeObserver($1) }
        observers.removeAll()
        if let mouseMonitor {
            NSEvent.removeMonitor(mouseMonitor)
            self.mouseMonitor = nil
        }
    }

    func refresh() {
        let blocked = IsSecureEventInputEnabled()

        // Re-read while blocked so a new holder (or a late name lookup) is picked up.
        let resolvedName: String? = blocked
            ? Self.secureInputHolderPID().flatMap { NSRunningApplication(processIdentifier: $0)?.localizedName }
            : nil

        let change = Self.change(
            blocked: blocked,
            name: resolvedName,
            previousBlocked: isBlocked,
            previousName: holderName
        )

        // Assign only when changed so the 2 s poll does not churn SwiftUI.
        if change.blockedChanged { isBlocked = blocked }
        if change.nameChanged { holderName = resolvedName }

        guard change.needsPublish else { return }

        if change.blockedChanged {
            if blocked {
                try? RustBridgeV2.shared.resetBuffer()
                Log.warning("Secure input enabled\(resolvedName.map { " by \($0)" } ?? "") — IME paused")
            } else {
                Log.info("Secure input released — IME resumed")
            }
        }
        NotificationCenter.default.post(name: .secureInputChanged, object: blocked)
    }

    // MARK: - Transition

    struct Change: Equatable {
        let blockedChanged: Bool
        let nameChanged: Bool
        var needsPublish: Bool { blockedChanged || nameChanged }
    }

    /// Pure diff of a poll result against the last published state. A resolved (or
    /// changed) holder name must publish too, otherwise the tooltip and banner stay stale.
    static func change(blocked: Bool, name: String?, previousBlocked: Bool, previousName: String?) -> Change {
        Change(blockedChanged: blocked != previousBlocked, nameChanged: name != previousName)
    }

    // MARK: - Holder resolution

    /// Pure parser for the `kCGSSessionSecureInputPID` IORegistry value.
    static func holderPID(fromConsoleUser value: Any?) -> pid_t? {
        guard let number = value as? NSNumber, number.int32Value > 0 else { return nil }
        return pid_t(number.int32Value)
    }

    static func secureInputHolderPID() -> pid_t? {
        // The console-user records live as an array property on the registry root;
        // there is no IOConsoleUsers service to match on current macOS.
        let entry = IORegistryGetRootEntry(kIOMainPortDefault)
        guard entry != 0 else { return nil }
        defer { IOObjectRelease(entry) }

        let value = IORegistryEntryCreateCFProperty(
            entry,
            "IOConsoleUsers" as CFString,
            kCFAllocatorDefault,
            0
        )?.takeRetainedValue()
        guard let users = value as? [[String: Any]] else { return nil }

        for user in users {
            if let pid = holderPID(fromConsoleUser: user["kCGSSessionSecureInputPID"]) { return pid }
        }
        return nil
    }
}
