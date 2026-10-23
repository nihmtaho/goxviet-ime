//
//  KeyboardShortcut.swift
//  GoxViet
//
//  Manages keyboard shortcuts for toggling Gõ Việt input
//  Based on reference implementation
//

import Cocoa

// MARK: - Keyboard Shortcut Structure

struct KeyboardShortcut: Codable, Equatable {
    var keyCode: UInt16
    var modifiers: UInt64  // CGEventFlags raw value

    // Supported modifier flags for matching and display
    static let allowedFlags: CGEventFlags = [
        .maskControl,
        .maskAlternate,
        .maskShift,
        .maskCommand,
        .maskSecondaryFn
    ]
    
    // Default: Control+Space
    static let `default` = KeyboardShortcut(
        keyCode: 0x31,  // Space key
        modifiers: CGEventFlags.maskControl.rawValue
    )
    
    // Alternative shortcuts
    static let commandSpace = KeyboardShortcut(
        keyCode: 0x31,
        modifiers: CGEventFlags.maskCommand.rawValue
    )
    
    static let controlShiftSpace = KeyboardShortcut(
        keyCode: 0x31,
        modifiers: (CGEventFlags.maskControl.rawValue | CGEventFlags.maskShift.rawValue)
    )

    // Default second toggle chord (opt-in): Control+Shift+Space
    static let defaultSecondary = controlShiftSpace
    
    // MARK: - Display
    
    var displayParts: [String] {
        var parts: [String] = []
        let flags = normalizedFlags

        // Add modifiers in standard order: Fn, Control, Option, Shift, Command
        if flags.contains(.maskSecondaryFn) { parts.append("fn") }
        if flags.contains(.maskControl) { parts.append("⌃") }
        if flags.contains(.maskAlternate) { parts.append("⌥") }
        if flags.contains(.maskShift) { parts.append("⇧") }
        if flags.contains(.maskCommand) { parts.append("⌘") }
        
        // Add key name
        let keyStr = keyCodeToString(keyCode)
        if !keyStr.isEmpty { parts.append(keyStr) }
        
        return parts
    }
    
    var displayString: String {
        return displayParts.joined()
    }
    
    // MARK: - Key Code Mapping
    
    private func keyCodeToString(_ code: UInt16) -> String {
        switch code {
        // Special keys
        case 0x31: return "Space"
        case 0x24: return "↩"      // Return
        case 0x30: return "⇥"      // Tab
        case 0x33: return "⌫"      // Backspace
        case 0x35: return "⎋"      // Escape
        case 0x7B: return "←"      // Left arrow
        case 0x7C: return "→"      // Right arrow
        case 0x7D: return "↓"      // Down arrow
        case 0x7E: return "↑"      // Up arrow
        case 0x73: return "↖"      // Home
        case 0x77: return "↘"      // End
        case 0x74: return "⇞"      // PageUp
        case 0x79: return "⇟"      // PageDown
        case 0x75: return "⌦"      // Forward Delete
        case 0x72: return "Help"

        // Function keys
        case 0x7A: return "F1"
        case 0x78: return "F2"
        case 0x63: return "F3"
        case 0x76: return "F4"
        case 0x60: return "F5"
        case 0x61: return "F6"
        case 0x62: return "F7"
        case 0x64: return "F8"
        case 0x65: return "F9"
        case 0x6D: return "F10"
        case 0x67: return "F11"
        case 0x6F: return "F12"
        case 0x69: return "F13"
        case 0x6B: return "F14"
        case 0x71: return "F15"
        case 0x6A: return "F16"
        case 0x40: return "F17"
        case 0x4F: return "F18"
        case 0x50: return "F19"
        case 0x5A: return "F20"

        // Letters
        case 0x00: return "A"
        case 0x01: return "S"
        case 0x02: return "D"
        case 0x03: return "F"
        case 0x04: return "H"
        case 0x05: return "G"
        case 0x06: return "Z"
        case 0x07: return "X"
        case 0x08: return "C"
        case 0x09: return "V"
        case 0x0B: return "B"
        case 0x0C: return "Q"
        case 0x0D: return "W"
        case 0x0E: return "E"
        case 0x0F: return "R"
        case 0x10: return "Y"
        case 0x11: return "T"
        case 0x1F: return "O"
        case 0x20: return "U"
        case 0x22: return "I"
        case 0x23: return "P"
        case 0x25: return "L"
        case 0x26: return "J"
        case 0x28: return "K"
        case 0x2D: return "N"
        case 0x2E: return "M"
        
        // Numbers
        case 0x12: return "1"
        case 0x13: return "2"
        case 0x14: return "3"
        case 0x15: return "4"
        case 0x17: return "5"
        case 0x16: return "6"
        case 0x1A: return "7"
        case 0x1C: return "8"
        case 0x19: return "9"
        case 0x1D: return "0"
        
        // Punctuation
        case 0x18: return "="
        case 0x1B: return "-"
        case 0x1E: return "]"
        case 0x21: return "["
        case 0x27: return "'"
        case 0x29: return ";"
        case 0x2A: return "\\"
        case 0x2B: return ","
        case 0x2C: return "/"
        case 0x2F: return "."
        case 0x32: return "`"
        
        // Modifier-only shortcut (no key)
        case 0xFFFF: return ""
        
        default: return "?"
        }
    }
    
    // MARK: - Persistence
    
    static func load(key: String = SettingsKey.toggleShortcut,
                     fallback: KeyboardShortcut = .default) -> KeyboardShortcut {
        guard let data = UserDefaults.standard.data(forKey: key),
              let shortcut = try? JSONDecoder().decode(KeyboardShortcut.self, from: data) else {
            return fallback
        }
        return shortcut
    }

    /// `notify` is false for the secondary chord: only the primary posts `shortcutChanged`.
    func save(key: String = SettingsKey.toggleShortcut, notify: Bool = true) {
        if let data = try? JSONEncoder().encode(self) {
            UserDefaults.standard.set(data, forKey: key)

            if notify {
                // Notify observers that shortcut changed
                NotificationCenter.default.post(name: NSNotification.Name("shortcutChanged"), object: self)
            }

            Log.info("Shortcut saved: \(displayString)")
        }
    }
    
    // MARK: - Validation
    
    /// Check if this shortcut is modifier-only (no character key)
    var isModifierOnly: Bool {
        return keyCode == 0xFFFF
    }
    
    /// Check if this shortcut is valid
    var isValid: Bool {
        // Must have at least one supported modifier
        let flags = normalizedFlags
        let hasModifier = !flags.intersection(Self.allowedFlags).isEmpty
        
        // Either has a key or is modifier-only
        return hasModifier && (keyCode != 0 || isModifierOnly)
    }
    
    /// Get conflict status and severity (warning, not blocking)
    var conflictInfo: (hasConflict: Bool, level: String, message: String)? {
        let flags = normalizedFlags
        
        // Cmd+Space is Spotlight (can be overridden but warning)
        if keyCode == 0x31 && flags.contains(.maskCommand) && !flags.contains(.maskShift) {
            return (true, "spotlight", "Command+Space conflicts with macOS Spotlight. You can override it, but Spotlight will not work unless disabled in System Settings.")
        }
        
        // Cmd+Tab is app switcher (can be overridden but warning)
        if keyCode == 0x30 && flags.contains(.maskCommand) {
            return (true, "switcher", "Command+Tab conflicts with app switcher. You can override it, but app switching may be affected.")
        }
        
        // Control+Space may conflict with input source switching on some systems
        if keyCode == 0x31 && flags.contains(.maskControl) && !flags.contains(.maskShift) {
            return (true, "inputSource", "Control+Space may conflict with Input Source switching (depending on system settings). Check System Settings → Keyboard → Keyboard Shortcuts → Input Sources if needed.")
        }
        
        return nil
    }
    
    /// Deprecated: use conflictInfo instead
    var hasSystemConflict: Bool {
        return conflictInfo != nil
    }
}

// MARK: - Shortcut Matching

/// True when the event matches the primary toggle chord or the enabled second chord.
/// `secondary == nil` means the second chord is off, so only the primary can match.
/// A modifier-only secondary is ignored: it fires on a flagsChanged prefix of the
/// primary (⌃ vs ⌃Space) and would double-toggle or arm the bare-Control gesture.
func matchesToggleShortcut(primary: KeyboardShortcut,
                           secondary: KeyboardShortcut?,
                           keyCode: UInt16,
                           flags: CGEventFlags) -> Bool {
    if primary.matches(keyCode: keyCode, flags: flags) { return true }
    guard let secondary, secondary.keyCode != 0xFFFF else { return false }
    return secondary.matches(keyCode: keyCode, flags: flags)
}

/// A bare-Control tap arms free-diacritic mode unless it was already consumed
/// as the toggle shortcut for this event.
func shouldToggleFreeDiacritic(pureControl: Bool, matchedToggle: Bool) -> Bool {
    pureControl && !matchedToggle
}

extension KeyboardShortcut {
    /// Match this shortcut against a key event
    func matches(keyCode: UInt16, flags: CGEventFlags) -> Bool {
        let incoming = flags.intersection(Self.allowedFlags)
        let savedFlags = normalizedFlags

        if isModifierOnly {
            // Modifier-only shortcuts should only match on the sentinel keyCode (flagsChanged)
            return keyCode == 0xFFFF && incoming == savedFlags
        }

        // For key-bound shortcuts, keyCode must match and modifiers must match
        guard keyCode == self.keyCode else { return false }
        return incoming == savedFlags
    }
}

// MARK: - Preset Shortcuts

extension KeyboardShortcut {
    static var presets: [KeyboardShortcut] {
        return [
            .default,                           // Control+Space
            commandSpace,                       // Command+Space (may conflict with Spotlight)
            controlShiftSpace,                  // Control+Shift+Space
            KeyboardShortcut(                   // Control+Shift+V
                keyCode: 0x09,
                modifiers: (CGEventFlags.maskControl.rawValue | CGEventFlags.maskShift.rawValue)
            ),
            KeyboardShortcut(                   // Control+Option+Space
                keyCode: 0x31,
                modifiers: (CGEventFlags.maskControl.rawValue | CGEventFlags.maskAlternate.rawValue)
            )
        ]
    }
}

// MARK: - Helpers

extension KeyboardShortcut {
    /// Normalized flags limited to supported modifiers
    var normalizedFlags: CGEventFlags {
        return CGEventFlags(rawValue: modifiers).intersection(Self.allowedFlags)
    }

    /// Build a shortcut from a keyDown NSEvent.
    static func from(event: NSEvent) -> KeyboardShortcut? {
        guard event.type == .keyDown else { return nil }
        let cgFlags = event.cgEvent?.flags ?? CGEventFlags(rawValue: UInt64(event.modifierFlags.rawValue))
        let normalized = cgFlags.intersection(Self.allowedFlags)
        guard !normalized.isEmpty else { return nil }
        return KeyboardShortcut(keyCode: event.keyCode, modifiers: normalized.rawValue)
    }

    /// Build a modifier-only shortcut from flags (no key code).
    static func modifierOnly(from flags: CGEventFlags) -> KeyboardShortcut? {
        let normalized = flags.intersection(Self.allowedFlags)
        guard !normalized.isEmpty else { return nil }
        return KeyboardShortcut(keyCode: 0xFFFF, modifiers: normalized.rawValue)
    }
}
