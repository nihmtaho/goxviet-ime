//
//  InputSourceWatcherTests.swift
//  GoxVietTests
//
//  Unit tests for InputSourceWatcher — auto-disable on Unicode Hex Input.
//

import XCTest
import Carbon
@testable import goxviet

@MainActor
final class InputSourceWatcherTests: XCTestCase {

    var watcher: InputSourceWatcher!

    override func setUpWithError() throws {
        try super.setUpWithError()
        watcher = InputSourceWatcher.shared
    }

    override func tearDownWithError() throws {
        if watcher.isRunning {
            watcher.stop()
        }
        watcher.onCurrentSourceChanged = nil
        try super.tearDownWithError()
    }

    // MARK: - Unicode Hex → disable fires

    func testUnicodeHexSourceFiresDisableCallback() throws {
        var received: [String] = []
        var disableFired = false
        watcher.onCurrentSourceChanged = { sourceID in
            received.append(sourceID)
            if InputSourceWatcher.isUnicodeHexInput(sourceID) {
                disableFired = true
            }
        }

        watcher.handleSourceChanged(sourceID: InputSourceWatcher.unicodeHexInputSourceID)

        XCTAssertTrue(disableFired, "Unicode Hex Input should trigger auto-disable")
        XCTAssertEqual(received, [InputSourceWatcher.unicodeHexInputSourceID])
    }

    // MARK: - Unrelated sources → no fire

    func testUnrelatedSourcesDoNotFireDisable() throws {
        let unrelatedSources = [
            "com.apple.keylayout.ABC",
            "com.apple.keylayout.US",
            "com.apple.inputmethod.VietnameseSimpleTelex"
        ]
        var disableFired = false
        watcher.onCurrentSourceChanged = { sourceID in
            if InputSourceWatcher.isUnicodeHexInput(sourceID) {
                disableFired = true
            }
        }

        for sourceID in unrelatedSources {
            watcher.handleSourceChanged(sourceID: sourceID)
        }

        XCTAssertFalse(disableFired, "Non-Unicode-Hex sources must not trigger auto-disable")
    }

    func testIsUnicodeHexInput() throws {
        XCTAssertTrue(InputSourceWatcher.isUnicodeHexInput("com.apple.keylayout.UnicodeHexInput"))
        XCTAssertFalse(InputSourceWatcher.isUnicodeHexInput("com.apple.keylayout.ABC"))
        XCTAssertFalse(InputSourceWatcher.isUnicodeHexInput("com.apple.keylayout.US"))
        XCTAssertFalse(InputSourceWatcher.isUnicodeHexInput("com.apple.inputmethod.VietnameseSimpleTelex"))
        XCTAssertFalse(InputSourceWatcher.isUnicodeHexInput(""))
    }

    // MARK: - Initial current-source query

    func testInitialCurrentSourceQuery() throws {
        watcher.start()
        XCTAssertTrue(watcher.isRunning)

        let expected = Self.currentSourceIDViaTIS()
        XCTAssertEqual(watcher.currentSourceID, expected,
                       "Watcher initial query must match the live TIS current source")
    }

    func testUnicodeHexInputSourceIDConstant() throws {
        // Verified on this machine via TISCreateInputSourceList:
        // localized name "Unicode Hex Input" → InputSourceID below.
        XCTAssertEqual(InputSourceWatcher.unicodeHexInputSourceID,
                       "com.apple.keylayout.UnicodeHexInput")
    }

    func testUnicodeHexIsClassifiedAsLatinByMonitor() throws {
        // Documents why the watcher is needed: the monitor's own classifier treats
        // every com.apple.keylayout.* ID as Latin, so it can neither disable on
        // Unicode Hex nor (with autoDisableForNonLatin off) re-enable after it.
        let monitor = InputSourceMonitor.shared
        XCTAssertTrue(monitor.isLatinInputSource(InputSourceWatcher.unicodeHexInputSourceID))
        XCTAssertTrue(monitor.isLatinInputSource("com.apple.keylayout.US"))
        XCTAssertFalse(monitor.isLatinInputSource("com.apple.inputmethod.Kotoeri.RomajiTyping"))
    }

    // MARK: - Hex-exit re-enable honors autoDisableForNonLatin (I2)

    func testHexExitReenableHonorsAutoDisableSetting() throws {
        // Drives InputManager's gating logic directly (the seam InputSourceWatcher's
        // callback invokes) — no real DNC or system input source switch involved.
        // RED against the pre-gate shape: hex exit called restoreState()
        // unconditionally, so the "off" assertion below would fail.
        let manager = try XCTUnwrap(InputManager.shared,
                                    "Host app must create InputManager before tests run")
        let monitor = InputSourceMonitor.shared
        let settings = SettingsManager.shared

        let originalAutoDisable = settings.autoDisableForNonLatin
        let originalEnabled = settings.isEnabled
        defer {
            settings.autoDisableForNonLatin = originalAutoDisable
            settings.setEnabledSilently(originalEnabled)
            if monitor.isTemporarilyDisabled { monitor.restoreState() }
        }

        settings.setEnabledSilently(true) // temporarilyDisable() only acts when enabled
        settings.autoDisableForNonLatin = false

        // Hex entry: disable is unconditional
        manager.handleInputSourceChanged(InputSourceWatcher.unicodeHexInputSourceID)
        XCTAssertTrue(monitor.isTemporarilyDisabled, "Hex entry must disable Vietnamese processing")

        // Hex exit with auto-restore OFF: must not silently re-enable
        manager.handleInputSourceChanged("com.apple.keylayout.US")
        XCTAssertTrue(monitor.isTemporarilyDisabled,
                      "Hex exit must not re-enable when autoDisableForNonLatin is off")

        // Hex exit with auto-restore ON: must re-enable
        settings.autoDisableForNonLatin = true
        manager.handleInputSourceChanged("com.apple.keylayout.US")
        XCTAssertFalse(monitor.isTemporarilyDisabled,
                       "Hex exit must re-enable when autoDisableForNonLatin is on")
    }

    // MARK: - Helpers

    private static func currentSourceIDViaTIS() -> String? {
        guard let source = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue(),
              let ptr = TISGetInputSourceProperty(source, kTISPropertyInputSourceID)
        else { return nil }
        return Unmanaged<CFString>.fromOpaque(ptr).takeUnretainedValue() as String
    }
}
