//
//  EventTapController.swift
//  GoxViet
//
//  Thin CGEventTap owner extracted from InputManager (Phase 3, Task 5, Step 1).
//  Owns tap install/uninstall on the main run loop and forwards every event
//  (including tap-disabled system events) to InputManager's handler.
//  No policy, no engine calls, no UI work here.
//

import Cocoa
import ApplicationServices

/// Installs a CGEventTap on the current (main) run loop and forwards callbacks.
final class EventTapController {
    /// Return value mirrors the CGEventTap callback contract.
    typealias Handler = (CGEvent, CGEventType, CGEventTapProxy) -> Unmanaged<CGEvent>?

    private var eventTap: CFMachPort?
    private var runLoopSource: CFRunLoopSource?

    var isInstalled: Bool { eventTap != nil }

    /// Install the tap. Must be called on the main thread (main run loop).
    /// - Returns: true when the tap was created and enabled.
    @discardableResult
    func install(useSessionTap: Bool, handler: @escaping Handler) -> Bool {
        guard !isInstalled else { return true }

        let eventMask = (1 << CGEventType.keyDown.rawValue) |
                        (1 << CGEventType.keyUp.rawValue) |
                        (1 << CGEventType.flagsChanged.rawValue)
        let tapLocation: CGEventTapLocation = useSessionTap ? .cgSessionEventTap : .cghidEventTap

        // Box the handler so the C callback can reach it via refcon.
        let box = HandlerBox(handler)
        let refcon = Unmanaged.passUnretained(box).toOpaque()
        // Retained by self for the tap's lifetime; released in uninstall().
        handlerBoxes.append(box)

        guard let tap = CGEvent.tapCreate(
            tap: tapLocation,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: CGEventMask(eventMask),
            callback: { (proxy, type, event, refcon) -> Unmanaged<CGEvent>? in
                guard let refcon else { return Unmanaged.passUnretained(event) }
                let box = Unmanaged<HandlerBox>.fromOpaque(refcon).takeUnretainedValue()
                return box.handler(event, type, proxy)
            },
            userInfo: refcon
        ) else {
            handlerBoxes.removeAll(where: { $0 === box })
            Log.info("Failed to create event tap")
            return false
        }

        eventTap = tap
        runLoopSource = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0)
        CFRunLoopAddSource(CFRunLoopGetCurrent(), runLoopSource, .commonModes)
        CGEvent.tapEnable(tap: tap, enable: true)
        return true
    }

    func uninstall() {
        if let runLoopSource {
            CFRunLoopRemoveSource(CFRunLoopGetCurrent(), runLoopSource, .commonModes)
            self.runLoopSource = nil
        }
        if let eventTap {
            CGEvent.tapEnable(tap: eventTap, enable: false)
            self.eventTap = nil
        }
        handlerBoxes.removeAll()
    }

    /// Re-enable after macOS disables the tap for timeout (0xFFFFFFFE).
    func reenable() {
        guard let eventTap else { return }
        CGEvent.tapEnable(tap: eventTap, enable: true)
    }

    // MARK: - Private

    /// Handler boxes live as long as the tap; the C callback holds an unretained refcon.
    private var handlerBoxes: [HandlerBox] = []
}

/// Reference box so a Swift closure can cross the C callback boundary.
private final class HandlerBox {
    let handler: EventTapController.Handler
    init(_ handler: @escaping EventTapController.Handler) { self.handler = handler }
}
