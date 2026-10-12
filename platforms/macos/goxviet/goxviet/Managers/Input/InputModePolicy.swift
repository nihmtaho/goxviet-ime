//
//  InputModePolicy.swift
//  GoxViet
//
//  Per-app input-mode decisions extracted from InputManager
//  (Phase 3, Task 5, Step 4). PerAppModeManagerEnhanced stays the
//  collaborator — this type only owns the decision, never app tracking.
//

/// Decides whether Vietnamese processing applies and where toggle state persists.
struct InputModePolicy {
    var isEnabled: () -> Bool
    var shouldSkipSource: () -> Bool
    var smartModeEnabled: () -> Bool
    var setStateForCurrentApp: (Bool) -> Void

    /// Combined keyDown gate: IME enabled AND current source allows Vietnamese.
    func shouldProcessInput() -> Bool {
        isEnabled() && !shouldSkipSource()
    }

    /// Persist per-app state after a toggle — smart mode only, else global.
    func noteEnabledChange(_ enabled: Bool) {
        if smartModeEnabled() {
            setStateForCurrentApp(enabled)
        }
    }
}
