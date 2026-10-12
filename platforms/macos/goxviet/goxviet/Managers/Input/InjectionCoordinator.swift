//
//  InjectionCoordinator.swift
//  GoxViet
//
//  Per-app text-injection dispatch extracted from InputManager
//  (Phase 3, Task 5, Step 3). Wraps the kept TextInjector /
//  PerAppInjectionManager — no strategy logic was rewritten.
//  The tap-location flag is read live from InputManager via provider.
//

import ApplicationServices

/// Owns the injectText → profile → strategy dispatch.
final class InjectionCoordinator {
    /// Live reader for InputManager.useSessionTap (HID vs session tap location).
    var useSessionTap: () -> Bool = { false }

    /// Dispatch text injection to the appropriate strategy based on per-app profile.
    func inject(_ text: String, backspaces: Int, proxy: CGEventTapProxy) {
        let bundleId = PerAppModeManagerEnhanced.shared.currentBundleId ?? ""
        let profile = PerAppInjectionManager.shared.profile(for: bundleId)

        switch profile.injectionMethod {
        case .auto, .fast:
            injectFast(text, backspaces: backspaces, delays: profile.delayPreset.delays, proxy: proxy)
        case .slow:
            injectFast(text, backspaces: backspaces, delays: DelayPreset.medium.delays, proxy: proxy)
        case .charByChar:
            injectCharByChar(text, backspaces: backspaces, delays: profile.delayPreset.delays, proxy: proxy)
        case .selection:
            if backspaces == 0 {
                injectFast(text, backspaces: 0, delays: profile.delayPreset.delays, proxy: proxy)
            } else {
                TextInjector.shared.injectViaSelection(bs: backspaces, text: text, delays: profile.delayPreset.delays)
            }
        case .emptyCharPrefix:
            injectFast("\u{200B}" + text, backspaces: backspaces, delays: profile.delayPreset.delays, proxy: proxy)
        }
    }

    /// Fast injection: send backspaces then full text string (existing strategy).
    private func injectFast(_ text: String, backspaces: Int, delays: (UInt32, UInt32, UInt32), proxy: CGEventTapProxy) {
        let (method, _) = detectMethod()
        TextInjector.shared.injectSync(
            bs: backspaces,
            text: text,
            method: method,
            delays: delays,
            proxy: proxy
        )
    }

    /// Char-by-char injection: send backspaces first, then each character individually.
    private func injectCharByChar(_ text: String, backspaces: Int, delays: (UInt32, UInt32, UInt32), proxy: CGEventTapProxy) {
        // First clear old text with backspaces (inject empty text to just send bs)
        if backspaces > 0 {
            injectFast("", backspaces: backspaces, delays: delays, proxy: proxy)
        }
        // Then inject each character individually
        for scalar in text.unicodeScalars {
            let source = CGEventSource(stateID: .hidSystemState)
            if let event = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: true) {
                // keyboardSetUnicodeString expects UniChar (UInt16 / UTF-16), not UInt32
                var utf16 = Array(String(scalar).utf16)
                event.keyboardSetUnicodeString(stringLength: utf16.count, unicodeString: &utf16)
                event.setIntegerValueField(.eventSourceUserData, value: kEventMarker)
                let targetTap: CGEventTapLocation = useSessionTap() ? .cgSessionEventTap : .cghidEventTap
                event.post(tap: targetTap)
            }
            usleep(delays.2)
        }
    }
}
