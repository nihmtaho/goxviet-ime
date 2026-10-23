//
//  KeyRestore.swift
//  GoxViet
//
//  Key Restore policy: which keys may trigger restore-to-raw, the default
//  shortcut, and the one-time migration from the old ESC-only toggle.
//

import Cocoa

/// Keys that do not produce a character, so consuming them while the engine
/// has text to restore never eats a normal keystroke.
private let restorableKeyCodes: Set<UInt16> = [
    53, 48,                                  // Escape, Tab
    123, 124, 125, 126,                      // Left, Right, Down, Up
    115, 119, 116, 121, 117, 114,            // Home, End, PageUp, PageDown, Forward Delete, Help
    122, 120, 99, 118, 96, 97, 98, 100, 101, // F1–F9
    109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90 // F10–F20
]

func isRestorableKey(_ keyCode: UInt16) -> Bool {
    restorableKeyCodes.contains(keyCode)
}

func matchesKeyRestore(_ shortcut: KeyboardShortcut, keyCode: UInt16, flags: CGEventFlags) -> Bool {
    // Stored chords are fn-free; incoming F-keys may carry fn (media-key top row).
    isRestorableKey(keyCode) && shortcut.matches(
        keyCode: keyCode,
        flags: flags.subtracting(.maskSecondaryFn)
    )
}

extension KeyboardShortcut {
    static let keyRestoreDefault = KeyboardShortcut(keyCode: 53, modifiers: 0)
}

/// Builds a Key Restore shortcut from a recorded event, rejecting keys that
/// would swallow typed text.
func recordedKeyRestore(keyCode: UInt16, modifiers: CGEventFlags) -> KeyboardShortcut? {
    guard isRestorableKey(keyCode) else { return nil }
    // F1–F20 arrive with fn held; storing it would make the chord miss the bare key.
    let allowed = modifiers
        .intersection(KeyboardShortcut.allowedFlags)
        .subtracting(.maskSecondaryFn)
    return KeyboardShortcut(keyCode: keyCode, modifiers: allowed.rawValue)
}

// MARK: - Persistence

/// Reads the saved Key Restore shortcut, falling back to the default.
func decodeKeyRestoreShortcut(defaults: UserDefaults) -> KeyboardShortcut {
    guard let data = defaults.data(forKey: SettingsKey.keyRestoreShortcut),
          let shortcut = try? JSONDecoder().decode(KeyboardShortcut.self, from: data),
          isRestorableKey(shortcut.keyCode) else {
        return .keyRestoreDefault
    }
    return shortcut
}

/// One-time migration from the ESC-only toggle. The old key is kept so a
/// rollback to a previous build still sees the user's choice.
func migrateKeyRestoreSettings(defaults: UserDefaults) {
    guard !defaults.bool(forKey: SettingsKey.keyRestoreMigrated) else { return }

    defaults.set(defaults.bool(forKey: SettingsKey.escRestoreEnabled),
                 forKey: SettingsKey.keyRestoreEnabled)

    if defaults.object(forKey: SettingsKey.keyRestoreShortcut) == nil,
       let data = try? JSONEncoder().encode(KeyboardShortcut.keyRestoreDefault) {
        defaults.set(data, forKey: SettingsKey.keyRestoreShortcut)
    }

    defaults.set(true, forKey: SettingsKey.keyRestoreMigrated)
}
