//
//  InjectionCoordinator.swift
//  GoxViet
//
//  Per-app text-injection dispatch extracted from InputManager
//  (Phase 3, Task 5, Step 3). Wraps the kept TextInjector /
//  PerAppProfileStore — no strategy logic was rewritten.
//  The tap-location flag is read live from InputManager via provider.
//

import ApplicationServices

// MARK: - Strategy Resolution

/// An explicit per-app method wins over detection; `.auto` keeps detection.
func injectionMethod(for override: InjectionOverride, detected: InjectionMethod) -> InjectionMethod {
    switch override {
    case .auto: return detected
    case .fast: return .fast
    case .slow: return .slow
    case .charByChar: return .charByChar
    case .selection: return .selection
    case .emptyCharPrefix: return .emptyCharPrefix
    case .syncProxy: return .syncProxy
    }
}

/// Resolve the method and delays to use: method from the profile (unless `.auto`),
/// delays from the profile preset when set, otherwise from detection.
func resolveStrategy(
    profile: PerAppProfile,
    detected: (InjectionMethod, (UInt32, UInt32, UInt32))
) -> (InjectionMethod, (UInt32, UInt32, UInt32)) {
    let method = injectionMethod(for: profile.injectionMethod, detected: detected.0)
    let delays = profile.delayPreset?.delays ?? detected.1
    // Detection reports (0,0,0) for a few apps meaning "no preference". Methods that
    // type text still need the old safety floor; proxy/passthrough post no timed events.
    if method != .syncProxy, method != .passthrough, delays == (0, 0, 0) {
        return (method, DelayPreset.none.delays)
    }
    return (method, delays)
}

/// Owns the injectText → profile → strategy dispatch.
final class InjectionCoordinator {
    /// Live reader for InputManager.useSessionTap (HID vs session tap location).
    var useSessionTap: () -> Bool = { false }

    /// Dispatch text injection to the appropriate strategy based on per-app profile.
    func inject(_ text: String, backspaces: Int, proxy: CGEventTapProxy) {
        let bundleId = PerAppModeManagerEnhanced.shared.currentBundleId ?? ""
        let profile = PerAppProfileStore.shared.profile(for: bundleId)
        let (method, delays) = resolveStrategy(profile: profile, detected: detectMethod())

        switch method {
        case .charByChar:
            injectCharByChar(text, backspaces: backspaces, delays: delays, proxy: proxy)
        case .selection:
            if backspaces == 0 {
                injectFast(text, backspaces: 0, method: .fast, delays: delays, proxy: proxy)
            } else {
                TextInjector.shared.injectViaSelection(bs: backspaces, text: text, delays: delays)
            }
        // .emptyCharPrefix goes through injectSync, which owns the U+202F prefix
        // and its extra backspace.
        case .emptyCharPrefix, .fast, .slow, .syncProxy, .passthrough:
            injectFast(text, backspaces: backspaces, method: method, delays: delays, proxy: proxy)
        }
    }

    /// Fast injection: send backspaces then full text string (existing strategy).
    private func injectFast(
        _ text: String,
        backspaces: Int,
        method: InjectionMethod,
        delays: (UInt32, UInt32, UInt32),
        proxy: CGEventTapProxy
    ) {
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
            injectFast("", backspaces: backspaces, method: .fast, delays: delays, proxy: proxy)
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
