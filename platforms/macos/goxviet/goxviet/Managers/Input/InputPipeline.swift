//
//  InputPipeline.swift
//  GoxViet
//
//  Pure keyDown decision order extracted from InputManager.handleEvent
//  (Phase 3, Task 5, Step 2). No CGEvent, no engine, no side effects:
//  the caller executes the returned action. Order (unchanged from the code):
//    toggle → enabled → source-skip → modifier-bypass → passthrough → esc → nav → engine
//

import ApplicationServices

/// What the caller must do with a keyDown event. Pure data, no side effects.
enum KeyAction: Equatable {
    case toggle
    case passthrough(clearAll: Bool)
    case modifierBypass // caller clears all + Spotlight-space handling, then passes through
    case esc
    case navigation
    case engine
}

/// Pure classifier over the keyDown decision chain. Predicates are injected so
/// unit tests pin the ordering with stubs; production wires singletons.
struct InputPipeline {
    var isToggleShortcut: (UInt16, CGEventFlags) -> Bool
    var isEnabled: () -> Bool
    var shouldSkipSource: () -> Bool
    var isPassthroughMethod: () -> Bool

    static let navigationKeys: Set<UInt16> = [36, 76, 48, 123, 124, 125, 126]

    func handle(keyCode: UInt16, flags: CGEventFlags) -> KeyAction {
        if isToggleShortcut(keyCode, flags) { return .toggle }
        guard isEnabled() else { return .passthrough(clearAll: true) }
        if shouldSkipSource() { return .passthrough(clearAll: true) }
        if flags.contains(.maskCommand) || flags.contains(.maskControl) || flags.contains(.maskAlternate) {
            return .modifierBypass
        }
        if isPassthroughMethod() { return .passthrough(clearAll: false) }
        if keyCode == 53 { return .esc }
        if Self.navigationKeys.contains(keyCode) { return .navigation }
        return .engine
    }
}
