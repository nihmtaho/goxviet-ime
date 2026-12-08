//
//  InputSourceMonitorTests.swift
//  GoxVietTests
//
//  Unit tests for InputSourceMonitor — auto-disable on Unicode Hex Input and
//  on non-Latin input sources.
//

import XCTest
@testable import goxviet

@MainActor
final class InputSourceMonitorTests: XCTestCase {

    private static let hexID = "com.apple.keylayout.UnicodeHexInput"
    private static let latinID = "com.apple.keylayout.US"
    private static let nonLatinID = "com.apple.inputmethod.Kotoeri.RomajiTyping"

    func testUnicodeHexInputIsBlocked() {
        XCTAssertTrue(InputSourceMonitor.isUnicodeHexInput("com.apple.keylayout.UnicodeHexInput"))
        XCTAssertFalse(InputSourceMonitor.isUnicodeHexInput("com.apple.keylayout.ABC"))
    }

    func testUnicodeHexInputMatchingIsExact() {
        XCTAssertFalse(InputSourceMonitor.isUnicodeHexInput("com.apple.keylayout.UnicodeHexInput.foo"))
        XCTAssertFalse(InputSourceMonitor.isUnicodeHexInput(""))
        XCTAssertFalse(InputSourceMonitor.isUnicodeHexInput(nil))
    }

    // MARK: - Unicode Hex → disable

    func testEnteringUnicodeHexDisablesProcessing() throws {
        let monitor = InputSourceMonitor.shared
        let settings = SettingsManager.shared
        let originalAutoDisable = settings.autoDisableForNonLatin
        let originalEnabled = settings.isEnabled
        defer { restore(settings: settings, monitor: monitor,
                        autoDisable: originalAutoDisable, enabled: originalEnabled) }

        settings.setEnabledSilently(true) // temporarilyDisable() only acts when enabled
        settings.autoDisableForNonLatin = false // hex disable must be unconditional

        monitor.applyInputSourceChange(to: Self.hexID)

        XCTAssertTrue(monitor.isTemporarilyDisabled, "Unicode Hex Input must disable Vietnamese processing")
    }

    // MARK: - Hex exit honors autoDisableForNonLatin

    func testHexExitRestoresOnlyWhenSettingOn() throws {
        let monitor = InputSourceMonitor.shared
        let settings = SettingsManager.shared
        let originalAutoDisable = settings.autoDisableForNonLatin
        let originalEnabled = settings.isEnabled
        defer { restore(settings: settings, monitor: monitor,
                        autoDisable: originalAutoDisable, enabled: originalEnabled) }

        settings.setEnabledSilently(true)
        settings.autoDisableForNonLatin = false

        monitor.applyInputSourceChange(to: Self.hexID)
        XCTAssertTrue(monitor.isTemporarilyDisabled)

        monitor.applyInputSourceChange(to: Self.latinID)
        XCTAssertTrue(monitor.isTemporarilyDisabled,
                      "Hex exit must not re-enable when autoDisableForNonLatin is off")

        settings.autoDisableForNonLatin = true
        monitor.applyInputSourceChange(to: Self.hexID)
        XCTAssertTrue(monitor.isTemporarilyDisabled)

        monitor.applyInputSourceChange(to: Self.latinID)
        XCTAssertFalse(monitor.isTemporarilyDisabled,
                       "Hex exit must re-enable when autoDisableForNonLatin is on")
    }

    // MARK: - Non-Latin behavior unchanged

    func testNonLatinDisablesAndLatinRestores() throws {
        let monitor = InputSourceMonitor.shared
        let settings = SettingsManager.shared
        let originalAutoDisable = settings.autoDisableForNonLatin
        let originalEnabled = settings.isEnabled
        defer { restore(settings: settings, monitor: monitor,
                        autoDisable: originalAutoDisable, enabled: originalEnabled) }

        settings.setEnabledSilently(true)
        settings.autoDisableForNonLatin = true

        monitor.applyInputSourceChange(to: Self.nonLatinID)
        XCTAssertTrue(monitor.isTemporarilyDisabled)
        XCTAssertTrue(monitor.shouldSkipVietnameseProcessing())

        monitor.applyInputSourceChange(to: Self.latinID)
        XCTAssertFalse(monitor.isTemporarilyDisabled)
        XCTAssertFalse(monitor.shouldSkipVietnameseProcessing())
    }

    func testNonLatinIsIgnoredWhenSettingOff() throws {
        let monitor = InputSourceMonitor.shared
        let settings = SettingsManager.shared
        let originalAutoDisable = settings.autoDisableForNonLatin
        let originalEnabled = settings.isEnabled
        defer { restore(settings: settings, monitor: monitor,
                        autoDisable: originalAutoDisable, enabled: originalEnabled) }

        settings.setEnabledSilently(true)
        settings.autoDisableForNonLatin = false

        monitor.applyInputSourceChange(to: Self.nonLatinID)
        XCTAssertFalse(monitor.isTemporarilyDisabled)
    }

    // MARK: - Launch behavior

    func testLaunchWithUnicodeHexDisablesProcessing() throws {
        let monitor = InputSourceMonitor.shared
        let settings = SettingsManager.shared
        let originalAutoDisable = settings.autoDisableForNonLatin
        let originalEnabled = settings.isEnabled
        defer { restore(settings: settings, monitor: monitor,
                        autoDisable: originalAutoDisable, enabled: originalEnabled) }

        settings.setEnabledSilently(true)

        monitor.applyInitialInputSource(Self.hexID)
        XCTAssertTrue(monitor.isTemporarilyDisabled,
                      "Launching with Unicode Hex Input selected must disable processing")
    }

    func testLaunchWithOtherSourcesLeavesStateAlone() throws {
        let monitor = InputSourceMonitor.shared
        let settings = SettingsManager.shared
        let originalAutoDisable = settings.autoDisableForNonLatin
        let originalEnabled = settings.isEnabled
        defer { restore(settings: settings, monitor: monitor,
                        autoDisable: originalAutoDisable, enabled: originalEnabled) }

        settings.setEnabledSilently(true)
        settings.autoDisableForNonLatin = true

        // Launch behavior for non-hex sources is unchanged: no initial disable.
        monitor.applyInitialInputSource(Self.nonLatinID)
        XCTAssertFalse(monitor.isTemporarilyDisabled)
        monitor.applyInitialInputSource(Self.latinID)
        XCTAssertFalse(monitor.isTemporarilyDisabled)
    }

    // MARK: - Non-Latin → hex → Latin

    func testNonLatinToHexToLatinKeepsDisabledUntilLatin() throws {
        let monitor = InputSourceMonitor.shared
        let settings = SettingsManager.shared
        let originalAutoDisable = settings.autoDisableForNonLatin
        let originalEnabled = settings.isEnabled
        defer { restore(settings: settings, monitor: monitor,
                        autoDisable: originalAutoDisable, enabled: originalEnabled) }

        settings.setEnabledSilently(true)
        settings.autoDisableForNonLatin = true

        monitor.applyInputSourceChange(to: Self.nonLatinID)
        XCTAssertTrue(monitor.isTemporarilyDisabled)

        monitor.applyInputSourceChange(to: Self.hexID)
        XCTAssertTrue(monitor.isTemporarilyDisabled, "Hex entry after non-Latin keeps it disabled")

        monitor.applyInputSourceChange(to: Self.latinID)
        XCTAssertFalse(monitor.isTemporarilyDisabled)

        // Restoring again must be a no-op (no second restore for the same disable).
        monitor.applyInputSourceChange(to: Self.latinID)
        XCTAssertFalse(monitor.isTemporarilyDisabled)
    }

    // MARK: - Classification

    func testUnicodeHexIsClassifiedAsLatin() throws {
        // The generic keylayout rule classifies hex as Latin, which is why the
        // explicit isUnicodeHexInput check must run first.
        XCTAssertTrue(InputSourceMonitor.shared.isLatinInputSource(Self.hexID))
        XCTAssertFalse(InputSourceMonitor.shared.isLatinInputSource(Self.nonLatinID))
    }

    // MARK: - Menu bar indicator

    func testMenuBarDisplayForSupportedKeyboards() {
        XCTAssertEqual(InputSourceMonitor.menuBarDisplay(
            inputSourceId: "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese", language: "ja"), "あ")
        XCTAssertEqual(InputSourceMonitor.menuBarDisplay(
            inputSourceId: "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese.Katakana", language: "ja"), "ア")
        XCTAssertEqual(InputSourceMonitor.menuBarDisplay(
            inputSourceId: "com.apple.inputmethod.Korean", language: "ko"), "한")
        XCTAssertEqual(InputSourceMonitor.menuBarDisplay(
            inputSourceId: "com.apple.keylayout.390Hangul", language: ""), "한")
        XCTAssertEqual(InputSourceMonitor.menuBarDisplay(
            inputSourceId: "com.apple.keylayout.Thai", language: "th"), "ก")
        XCTAssertEqual(InputSourceMonitor.menuBarDisplay(
            inputSourceId: "com.apple.keylayout.Spanish", language: "es"), "ñ")
    }

    func testMenuBarDisplayNilForLatin() {
        XCTAssertNil(InputSourceMonitor.menuBarDisplay(inputSourceId: "com.apple.keylayout.US", language: "en"))
        XCTAssertNil(InputSourceMonitor.menuBarDisplay(inputSourceId: "com.apple.keylayout.ABC", language: "en"))
        XCTAssertNil(InputSourceMonitor.menuBarDisplay(inputSourceId: nil, language: nil))
    }

    // MARK: - Helpers

    private func restore(settings: SettingsManager,
                         monitor: InputSourceMonitor,
                         autoDisable: Bool,
                         enabled: Bool) {
        settings.autoDisableForNonLatin = autoDisable
        settings.setEnabledSilently(enabled)
        if monitor.isTemporarilyDisabled { monitor.restoreState() }
    }
}
