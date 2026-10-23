//
//  SettingsProviding.swift
//  GoxViet
//
//  Settings seam used by the input path (Phase 3, Task 5, Step 5;
//  write surface completed in the fix round).
//
//  BOUNDARY (explicit): this protocol is the ONLY settings surface
//  InputManager may touch. Reads/writes outside it (input method, tone
//  style, shortcuts, observers, persistence) stay on SettingsManager.shared
//  intentionally — app-wide config, not input-path state. A test stub
//  implementing this protocol therefore fully determines InputManager's
//  settings behavior; no stub can silently diverge from shared writes
//  because InputManager performs no shared writes.
//

/// Read + write surface of SettingsManager consumed on the input path.
protocol SettingsProviding {
    // Reads
    var isEnabled: Bool { get }
    var smartModeEnabled: Bool { get }
    var autoDisableForNonLatin: Bool { get }
    var shiftBackspaceEnabled: Bool { get }
    var instantRestoreEnabled: Bool { get }
    var wordHistoryEnabled: Bool { get }

    // Writes (actually performed by InputManager)
    func setEnabled(_ enabled: Bool)
    func setInputMethod(_ method: Int)
    func setModernToneStyle(_ modern: Bool)
    func setInstantRestoreEnabled(_ enabled: Bool)
    func setFreeToneEnabled(_ enabled: Bool)
    func setRestoreShortcutEnabled(_ enabled: Bool)
    func syncShortcutsToEngine()
}

extension SettingsManager: SettingsProviding {}
