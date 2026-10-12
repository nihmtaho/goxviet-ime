//
//  InputSourceWatcher.swift
//  GoxViet
//
//  Watches the current keyboard input source (TIS) and notifies consumers when it
//  changes. Consumers (InputManager) auto-disable Vietnamese processing while
//  Unicode Hex Input is active so hex code point entry is never transformed.
//

import Foundation
import Carbon

/// Watches the current keyboard input source and fires `onCurrentSourceChanged`
/// on the main actor whenever it changes.
/// Consumers check the source ID (e.g. `isUnicodeHexInput`) to auto-disable.
///
/// Isolation: `@MainActor` is made explicit here rather than relying on the
/// project's `SWIFT_DEFAULT_ACTOR_ISOLATION = MainActor` inference, matching the
/// sibling service `InputSourceMonitor`. It is also what makes the DNC observer
/// closure below safe: that closure is `@Sendable` and hops onto the main actor
/// before touching any state, so `currentSourceID` and `onCurrentSourceChanged`
/// are only ever read or mutated on the main actor.
@MainActor
final class InputSourceWatcher: LifecycleManaged {
    static let shared = InputSourceWatcher()

    /// TIS InputSourceID for the "Unicode Hex Input" keyboard layout.
    /// Verified on this machine via TISCreateInputSourceList:
    /// localized name "Unicode Hex Input" → InputSourceID "com.apple.keylayout.UnicodeHexInput".
    static let unicodeHexInputSourceID = "com.apple.keylayout.UnicodeHexInput"

    /// Consumer callback, invoked on the main queue when the current source changes.
    /// `sourceID` is empty when the current source could not be determined.
    var onCurrentSourceChanged: ((String) -> Void)?

    /// Current input source ID (nil if unknown)
    private(set) var currentSourceID: String?

    private(set) var isRunning = false

    private init() {}

    // MARK: - Lifecycle

    func start() {
        guard !isRunning else {
            Log.info("InputSourceWatcher already running")
            return
        }

        // Query initial source before subscribing
        handleSourceChanged(sourceID: Self.queryCurrentSourceID())

        let observer = DistributedNotificationCenter.default().addObserver(
            forName: NSNotification.Name(kTISNotifySelectedKeyboardInputSourceChanged as String),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            // DNC delivers on an arbitrary thread. Hop to the main actor before
            // touching any watcher state (see the class doc on isolation).
            Task { @MainActor [weak self] in
                self?.handleSourceChanged(sourceID: Self.queryCurrentSourceID())
            }
        }

        ResourceManager.shared.register(
            observer: observer,
            identifier: "InputSourceWatcher.inputSourceObserver",
            center: DistributedNotificationCenter.default()
        )

        isRunning = true
        Log.info("InputSourceWatcher started (current: \(currentSourceID ?? "unknown"))")
    }

    func stop() {
        guard isRunning else {
            return
        }

        ResourceManager.shared.unregister(
            observerIdentifier: "InputSourceWatcher.inputSourceObserver",
            center: DistributedNotificationCenter.default()
        )

        isRunning = false
        Log.info("InputSourceWatcher stopped")
    }

    // MARK: - Source Change Handling

    /// Handle a change of the current input source.
    /// Public so tests can simulate notifications without switching the real
    /// system input source (which Unicode Hex cannot be on every machine).
    func handleSourceChanged(sourceID: String?) {
        let newID = sourceID ?? ""
        guard newID != (currentSourceID ?? "") else {
            return
        }
        currentSourceID = sourceID
        onCurrentSourceChanged?(newID)
    }

    /// True when the source is Unicode Hex Input (hex code point entry must bypass the IME)
    static func isUnicodeHexInput(_ sourceID: String) -> Bool {
        return sourceID == unicodeHexInputSourceID
    }

    // MARK: - TIS Query

    /// Query the current keyboard input source ID via TIS.
    /// Main-actor isolated (default isolation): TIS must run on the main thread.
    private static func queryCurrentSourceID() -> String? {
        guard let source = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue(),
              let ptr = TISGetInputSourceProperty(source, kTISPropertyInputSourceID)
        else {
            Log.warning("Failed to get current keyboard input source")
            return nil
        }
        return Unmanaged<CFString>.fromOpaque(ptr).takeUnretainedValue() as String
    }
}
