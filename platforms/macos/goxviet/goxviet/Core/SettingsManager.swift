//
//  SettingsManager.swift
//  GoxViet
//
//  Unified settings manager for centralized state management
//  Synchronizes between AppStorage, AppState, and Rust core
//

import Foundation
import SwiftUI
import Combine

/// Centralized settings management with validation and synchronization
final class SettingsManager: ObservableObject {
    
    // MARK: - Singleton
    
    static let shared = SettingsManager()
    
    // MARK: - Published Settings
    
    @Published var inputMethod: Int = 0 {
        didSet {
            guard inputMethod != oldValue else { return }
            saveToDefaults(SettingsKey.inputMethod, value: inputMethod)
            syncToCore()
            postNotification(.inputMethodChanged, value: inputMethod)
        }
    }
    
    @Published var modernToneStyle: Bool = false {
        didSet {
            guard modernToneStyle != oldValue else { return }
            saveToDefaults(SettingsKey.modernToneStyle, value: modernToneStyle)
            syncToCore()
            postNotification(.toneStyleChanged, value: modernToneStyle)
        }
    }
    
    @Published var restoreShortcutEnabled: Bool = true {
        didSet {
            guard restoreShortcutEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.restoreShortcutEnabled, value: restoreShortcutEnabled)
            syncToCore()
            postNotification(.restoreShortcutChanged, value: restoreShortcutEnabled)
        }
    }
    
    @Published var restoreShortcut: RestoreShortcut = RestoreShortcut.load() {
        didSet {
            guard restoreShortcut != oldValue else { return }
            restoreShortcut.save()
            postNotification(.restoreShortcutChanged, value: restoreShortcutEnabled)
        }
    }

    /// Optional second toggle chord for keyboards without an fn key.
    @Published var secondaryToggleShortcutEnabled: Bool = false {
        didSet {
            guard secondaryToggleShortcutEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.secondaryToggleShortcutEnabled, value: secondaryToggleShortcutEnabled)
            Log.info("Secondary toggle shortcut \(secondaryToggleShortcutEnabled ? "enabled" : "disabled")")
        }
    }

    @Published var secondaryToggleShortcut: KeyboardShortcut =
        KeyboardShortcut.load(key: SettingsKey.secondaryToggleShortcut, fallback: .defaultSecondary) {
        didSet {
            guard secondaryToggleShortcut != oldValue else { return }
            secondaryToggleShortcut.save(key: SettingsKey.secondaryToggleShortcut, notify: false)
        }
    }
    
    @Published var freeToneEnabled: Bool = false {
        didSet {
            guard freeToneEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.freeToneEnabled, value: freeToneEnabled)
            syncToCore()
            postNotification(.freeToneChanged, value: freeToneEnabled)
        }
    }
    
    @Published var instantRestoreEnabled: Bool = true {
        didSet {
            guard instantRestoreEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.instantRestoreEnabled, value: instantRestoreEnabled)
            syncToCore()
            postNotification(.instantRestoreChanged, value: instantRestoreEnabled)
        }
    }
    
    @Published var smartModeEnabled: Bool = true {
        didSet {
            guard smartModeEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.smartModeEnabled, value: smartModeEnabled)
            postNotification(.smartModeChanged, value: smartModeEnabled)
        }
    }
    
    @Published var autoDisableForNonLatin: Bool = true {
        didSet {
            guard autoDisableForNonLatin != oldValue else { return }
            saveToDefaults(SettingsKey.autoDisableForNonLatin, value: autoDisableForNonLatin)
        }
    }
    
    @Published var hideFromDock: Bool = false {
        didSet {
            guard hideFromDock != oldValue else { return }
            saveToDefaults(SettingsKey.hideFromDock, value: hideFromDock)
            // Use legacy notification for now (hideFromDockChanged not in TypedNotifications yet)
            NotificationCenter.default.post(name: NSNotification.Name("hideFromDockChanged"), object: hideFromDock)
        }
    }
    
    // MARK: - Phase 2.9 Settings
    
    @Published var outputEncoding: OutputEncoding = .unicode {
        didSet {
            guard outputEncoding != oldValue else { return }
            saveToDefaults(SettingsKey.outputEncoding, value: outputEncoding.rawValue)
            syncToCore()
            postNotification(.outputEncodingChanged, value: outputEncoding)
            Log.info("Output encoding changed to: \(outputEncoding.shortName)")
        }
    }
    
    @Published var shiftBackspaceEnabled: Bool = false {
        didSet {
            guard shiftBackspaceEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.shiftBackspaceEnabled, value: shiftBackspaceEnabled)
            postNotification(.shiftBackspaceEnabledChanged, value: shiftBackspaceEnabled)
            Log.info("Shift+Backspace \(shiftBackspaceEnabled ? "enabled" : "disabled")")
        }
    }
    
    @Published var textExpansionEnabled: Bool = true {
        didSet {
            guard textExpansionEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.textExpansionEnabled, value: textExpansionEnabled)
            // TODO: v2 API doesn't support shortcuts yet
            // _ = RustBridgeSafe.shared.setShortcutsEnabled(textExpansionEnabled)
            postNotification(.textExpansionEnabledChanged, value: textExpansionEnabled)
            Log.info("Text Expansion \(textExpansionEnabled ? "enabled" : "disabled") (v2 pending)")
        }
    }

    // MARK: - Feature Gap US1–US5 Settings

    @Published var escRestoreEnabled: Bool = false {
        didSet {
            guard escRestoreEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.escRestoreEnabled, value: escRestoreEnabled)
            postNotification(.escRestoreChanged, value: escRestoreEnabled)
        }
    }

    @Published var bracketShortcutsEnabled: Bool = false {
        didSet {
            guard bracketShortcutsEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.bracketShortcutsEnabled, value: bracketShortcutsEnabled)
            postNotification(.bracketShortcutsChanged, value: bracketShortcutsEnabled)
        }
    }

    @Published var foreignConsonantsEnabled: Bool = false {
        didSet {
            guard foreignConsonantsEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.foreignConsonantsEnabled, value: foreignConsonantsEnabled)
            postNotification(.foreignConsonantsChanged, value: foreignConsonantsEnabled)
        }
    }

    @Published var autoCapitaliseEnabled: Bool = false {
        didSet {
            guard autoCapitaliseEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.autoCapitaliseEnabled, value: autoCapitaliseEnabled)
            postNotification(.autoCapitaliseChanged, value: autoCapitaliseEnabled)
        }
    }

    @Published var wordHistoryEnabled: Bool = false {
        didSet {
            guard wordHistoryEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.wordHistoryEnabled, value: wordHistoryEnabled)
            postNotification(.wordHistoryChanged, value: wordHistoryEnabled)
        }
    }
    
    // MARK: - Feedback & Onboarding Settings

    @Published var soundEnabled: Bool = false {
        didSet {
            guard soundEnabled != oldValue else { return }
            saveToDefaults(SettingsKey.soundEnabled, value: soundEnabled)
            Log.info("Sound feedback \(soundEnabled ? "enabled" : "disabled")")
        }
    }

    var remoteDesktopMode: Bool {
        get { UserDefaults.standard.bool(forKey: SettingsKey.remoteDesktopMode) }
        set { UserDefaults.standard.set(newValue, forKey: SettingsKey.remoteDesktopMode) }
    }

    var hasCompletedOnboarding: Bool {
        get { UserDefaults.standard.bool(forKey: SettingsKey.hasCompletedOnboarding) }
        set { UserDefaults.standard.set(newValue, forKey: SettingsKey.hasCompletedOnboarding) }
    }

    var debugLogEnabled: Bool {
        get { UserDefaults.standard.bool(forKey: SettingsKey.debugLogEnabled) }
        set { UserDefaults.standard.set(newValue, forKey: SettingsKey.debugLogEnabled) }
    }

    var disablePanelDetection: Bool {
        get { UserDefaults.standard.bool(forKey: SettingsKey.disablePanelDetection) }
        set { UserDefaults.standard.set(newValue, forKey: SettingsKey.disablePanelDetection) }
    }

    var restartOnClose: Bool {
        get { UserDefaults.standard.bool(forKey: SettingsKey.restartOnClose) }
        set { UserDefaults.standard.set(newValue, forKey: SettingsKey.restartOnClose) }
    }

    // MARK: - Shortcuts (Text Expansion)

    /// Source of truth for shortcuts - stored in UserDefaults and synced to Rust engine
    @Published var shortcuts: [TextShortcutItem] = []
    
    /// Track if shortcuts have been loaded from storage
    @Published var shortcutsLoaded: Bool = false
    
    // MARK: - Runtime State (Persisted)
    
    /// Whether Vietnamese input is currently enabled
    @Published private(set) var isEnabled: Bool = true
    
    /// Debounce work item for setEnabled notifications
    private var setEnabledDebounceWork: DispatchWorkItem?
    
    // MARK: - Private Properties
    
    private let userDefaults = UserDefaults.standard
    private let lock = NSRecursiveLock()
    private var cancellables = Set<AnyCancellable>()
    
    
    // MARK: - Initialization
    
    private init() {}

    /// Must be called once from @MainActor context (AppDelegate) before any settings access.
    func initialize() {
        migrateKeysIfNeeded()
        loadFromDefaults()
        setupObservers()
        Log.info("SettingsManager initialized")
    }

    // MARK: - Key Migration

    /// One-time migration of legacy UserDefaults keys to the com.goxviet.ime.* namespace.
    /// Idempotent: only migrates if the new key is absent and the old key has a value.
    private func migrateKeysIfNeeded() {
        let ud = userDefaults
        let migrations: [(old: String, new: String)] = [
            ("isEnabled",                        SettingsKey.isEnabled),
            ("inputMethod",                      SettingsKey.inputMethod),
            ("modernToneStyle",                  SettingsKey.modernToneStyle),
            ("restoreShortcutEnabled",           SettingsKey.restoreShortcutEnabled),
            ("freeToneEnabled",                  SettingsKey.freeToneEnabled),
            ("instantRestoreEnabled",            SettingsKey.instantRestoreEnabled),
            ("smartModeEnabled",                 SettingsKey.smartModeEnabled),
            ("hasLaunchedBefore",                SettingsKey.hasLaunchedBefore),
            ("GoxViet.permissionGranted",        SettingsKey.permissionGranted),
            ("GoxViet.lastKnownVersion",         SettingsKey.lastKnownVersion),
            ("com.vietnamese.ime.toggleShortcut", SettingsKey.toggleShortcut),
            ("com.goxviet.logging.enabled",      SettingsKey.loggingEnabled),
        ]
        for (old, new) in migrations {
            guard ud.object(forKey: new) == nil,
                  let existing = ud.object(forKey: old) else { continue }
            ud.set(existing, forKey: new)
            ud.removeObject(forKey: old)
        }
    }
    
    // MARK: - Public API
    
    /// Update input method (0 = Telex, 1 = VNI)
    func setInputMethod(_ method: Int) {
        lock.lock()
        defer { lock.unlock() }
        
        guard method == 0 || method == 1 else {
            Log.error("Invalid input method: \(method)")
            return
        }
        
        guard method != inputMethod else { return }
        
        inputMethod = method
        saveToDefaults(SettingsKey.inputMethod, value: method)
        Log.info("Input method changed to: \(method == 0 ? "Telex" : "VNI")")
    }
    
    /// Toggle modern tone style
    func setModernToneStyle(_ modern: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        guard modern != modernToneStyle else { return }
        
        modernToneStyle = modern
        saveToDefaults(SettingsKey.modernToneStyle, value: modern)
        Log.info("Tone style changed to: \(modern ? "Modern" : "Traditional")")
    }
    
    /// Toggle restore shortcut
    func setRestoreShortcutEnabled(_ enabled: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        guard enabled != restoreShortcutEnabled else { return }
        
        restoreShortcutEnabled = enabled
        saveToDefaults(SettingsKey.restoreShortcutEnabled, value: enabled)
    }
    
    /// Update restore shortcut
    func setRestoreShortcut(_ shortcut: RestoreShortcut) {
        lock.lock()
        defer { lock.unlock() }
        
        restoreShortcut = shortcut
    }
    
    /// Toggle free tone marking
    func setFreeToneEnabled(_ enabled: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        guard enabled != freeToneEnabled else { return }
        
        freeToneEnabled = enabled
        saveToDefaults(SettingsKey.freeToneEnabled, value: enabled)
    }
    
    /// Toggle instant auto-restore
    func setInstantRestoreEnabled(_ enabled: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        guard enabled != instantRestoreEnabled else { return }
        
        instantRestoreEnabled = enabled
        saveToDefaults(SettingsKey.instantRestoreEnabled, value: enabled)
    }
    
    /// Toggle smart mode
    func setSmartModeEnabled(_ enabled: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        guard enabled != smartModeEnabled else { return }
        
        smartModeEnabled = enabled
        saveToDefaults(SettingsKey.smartModeEnabled, value: enabled)
    }
    
    /// Toggle auto-disable for non-Latin apps
    func setAutoDisableForNonLatin(_ enabled: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        guard enabled != autoDisableForNonLatin else { return }
        
        autoDisableForNonLatin = enabled
        saveToDefaults(SettingsKey.autoDisableForNonLatin, value: enabled)
    }
    
    /// Toggle hide from dock
    func setHideFromDock(_ hide: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        guard hide != hideFromDock else { return }
        
        hideFromDock = hide
        saveToDefaults(SettingsKey.hideFromDock, value: hide)
        Log.info("Hide from dock: \(hide)")
    }
    
    /// Reset all settings to defaults
    func resetToDefaults() {
        lock.lock()
        defer { lock.unlock() }
        
        inputMethod = 0
        modernToneStyle = false
        restoreShortcutEnabled = true
        restoreShortcut = .default
        secondaryToggleShortcutEnabled = false
        secondaryToggleShortcut = .defaultSecondary
        freeToneEnabled = false
        instantRestoreEnabled = true
        smartModeEnabled = true
        autoDisableForNonLatin = true
        hideFromDock = true  // Default: hide from dock (menubar-only)
        outputEncoding = .unicode
        shiftBackspaceEnabled = false
        textExpansionEnabled = true
        escRestoreEnabled = false
        bracketShortcutsEnabled = false
        foreignConsonantsEnabled = false
        autoCapitaliseEnabled = false
        wordHistoryEnabled = false
        soundEnabled = false
        
        // Save to defaults
        saveAllToDefaults()
        
        Log.info("All settings reset to defaults")
    }
    
    // MARK: - Runtime State Management
    
    /// Set enabled state and notify observers
    /// Debounced to reduce overhead during rapid toggles
    func setEnabled(_ enabled: Bool) {
        let wasChanged: Bool
        lock.lock()
        if enabled == isEnabled {
            lock.unlock()
            return
        }
        isEnabled = enabled

        // Persist to UserDefaults
        userDefaults.set(enabled, forKey: SettingsKey.isEnabled)

        // Cancel pending debounce work
        setEnabledDebounceWork?.cancel()

        // Create new debounced notification (50ms delay)
        let work = DispatchWorkItem {
            // Post notification for UI update
            NotificationCenter.default.post(
                name: .imeStateChanged,
                object: enabled
            )

            Log.info("Gõ Việt input: \(enabled ? "enabled" : "disabled")")
        }

        setEnabledDebounceWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05, execute: work)
        wasChanged = true
        lock.unlock()

        // Sound feedback outside the lock (NSSound must not be called while holding a lock)
        if wasChanged {
            if enabled {
                SoundFeedbackService.shared.playEnable()
            } else {
                SoundFeedbackService.shared.playDisable()
            }
        }
    }
    
    /// Set enabled state without posting notification (used during app switching)
    func setEnabledSilently(_ enabled: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        isEnabled = enabled
        // Note: Not persisted to avoid saving temporary app-specific state
    }
    
    // MARK: - Per-App Mode Management

    /// Maximum number of per-app settings to store (prevents unbounded memory growth)
    private static let MAX_PER_APP_ENTRIES = 100

    /// In-memory LRU access-time tracker for per-app mode entries.
    /// Not persisted — rebuilt from usage at runtime.  Used to evict the
    /// least-recently-used entry when the dictionary reaches MAX_PER_APP_ENTRIES.
    private var perAppLastAccess: [String: Date] = [:]

    /// Get the saved mode for a specific app
    /// Returns false (disabled/English) by default if no specific setting exists
    func getPerAppMode(bundleId: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }

        // Stamp access time for LRU eviction decisions
        perAppLastAccess[bundleId] = Date()

        guard let dict = userDefaults.dictionary(forKey: SettingsKey.perAppModes) as? [String: Bool] else {
            return false  // Default: disabled (English mode)
        }

        return dict[bundleId] ?? false
    }
    
    /// Save the mode for a specific app
    func setPerAppMode(bundleId: String, enabled: Bool) {
        lock.lock()
        defer { lock.unlock() }
        
        var dict = userDefaults.dictionary(forKey: SettingsKey.perAppModes) as? [String: Bool] ?? [:]
        
        let isNewApp = (dict[bundleId] == nil)
        
        // If this is a new app and the user has not enabled Vietnamese yet,
        // do NOT create a tracking entry. Keep default = disabled without persisting.
        if isNewApp && enabled == false {
            Log.info("Per-app skip save (new app, still English): \(bundleId)")
            return
        }
        
        // For a new app with enabled == true, enforce capacity via LRU eviction
        if isNewApp && dict.count >= Self.MAX_PER_APP_ENTRIES {
            // Evict the least-recently-used entry instead of silently dropping the new one
            if let lruKey = perAppLastAccess.min(by: { $0.value < $1.value })?.key {
                dict.removeValue(forKey: lruKey)
                perAppLastAccess.removeValue(forKey: lruKey)
                Log.info("Per-app LRU eviction: removed \(lruKey) to make room for \(bundleId)")
            } else {
                // Fallback: evict the first arbitrary entry if no access history exists
                if let firstKey = dict.keys.first {
                    dict.removeValue(forKey: firstKey)
                    Log.info("Per-app eviction (no history): removed \(firstKey)")
                }
            }
        }

        // Stamp access time for LRU tracking
        perAppLastAccess[bundleId] = Date()
        
        // Store/update the state
        dict[bundleId] = enabled
        
        // Record as known app only when Vietnamese is enabled at least once
        if enabled {
            recordKnownApp(bundleId: bundleId)
        }
        
        userDefaults.set(dict, forKey: SettingsKey.perAppModes)
        
        Log.info("Per-app mode saved: \(bundleId) = \(enabled ? "Vietnamese" : "English")")
        postNotification(.perAppModesChanged, value: nil)
    }
    
    /// Clear per-app settings for a specific app
    func clearPerAppMode(bundleId: String) {
        lock.lock()
        defer { lock.unlock() }
        
        var dict = userDefaults.dictionary(forKey: SettingsKey.perAppModes) as? [String: Bool] ?? [:]
        dict.removeValue(forKey: bundleId)
        userDefaults.set(dict, forKey: SettingsKey.perAppModes)
        
        removeKnownApp(bundleId: bundleId)
        
        Log.info("Per-app mode cleared: \(bundleId)")
        postNotification(.perAppModesChanged, value: nil)
    }
    
    /// Get all per-app settings
    func getAllPerAppModes() -> [String: Bool] {
        lock.lock()
        defer { lock.unlock() }
        
        return userDefaults.dictionary(forKey: SettingsKey.perAppModes) as? [String: Bool] ?? [:]
    }
    
    /// Clear all per-app settings
    func clearAllPerAppModes() {
        lock.lock()
        defer { lock.unlock() }
        
        userDefaults.removeObject(forKey: SettingsKey.perAppModes)
        userDefaults.removeObject(forKey: SettingsKey.knownApps)
        Log.info("All per-app modes cleared")
        postNotification(.perAppModesChanged, value: nil)
    }
    
    /// Get count of stored per-app settings
    func getPerAppModesCount() -> Int {
        lock.lock()
        defer { lock.unlock() }
        
        let dict = userDefaults.dictionary(forKey: SettingsKey.perAppModes) as? [String: Bool] ?? [:]
        return dict.count
    }
    
    /// Check if per-app settings is at capacity
    func isPerAppModesAtCapacity() -> Bool {
        return getPerAppModesCount() >= Self.MAX_PER_APP_ENTRIES
    }
    
    // MARK: - Known Apps Tracking
    
    private func recordKnownApp(bundleId: String) {
        guard !bundleId.isEmpty else { return }
        
        var known = userDefaults.array(forKey: SettingsKey.knownApps) as? [String] ?? []
        
        if known.contains(bundleId) { return }
        
        if known.count >= Self.MAX_PER_APP_ENTRIES {
            Log.warning("Known apps at capacity (\(Self.MAX_PER_APP_ENTRIES)). Not recording: \(bundleId)")
            return
        }
        
        known.append(bundleId)
        userDefaults.set(known, forKey: SettingsKey.knownApps)
        postNotification(.perAppModesChanged, value: nil)
    }
    
    private func removeKnownApp(bundleId: String) {
        var known = userDefaults.array(forKey: SettingsKey.knownApps) as? [String] ?? []
        guard let idx = known.firstIndex(of: bundleId) else { return }
        known.remove(at: idx)
        userDefaults.set(known, forKey: SettingsKey.knownApps)
        postNotification(.perAppModesChanged, value: nil)
    }
    
    /// Get all known apps (bundle IDs)
    func getKnownApps() -> [String] {
        lock.lock()
        defer { lock.unlock() }
        
        return userDefaults.array(forKey: SettingsKey.knownApps) as? [String] ?? []
    }
    
    /// Get a map of known apps -> effective enabled state
    func getKnownAppsWithStates() -> [String: Bool] {
        lock.lock()
        defer { lock.unlock() }
        
        let known = getKnownApps()
        guard !known.isEmpty else { return [:] }
        
        var result: [String: Bool] = [:]
        for bundleId in known {
            result[bundleId] = getPerAppMode(bundleId: bundleId)
        }
        return result
    }
    
    /// Get human-readable app name from bundle ID
    func getAppName(bundleId: String) -> String {
        // Try to get the app name from the running application
        if let app = NSWorkspace.shared.runningApplications.first(where: { $0.bundleIdentifier == bundleId }) {
            return app.localizedName ?? bundleId
        }
        
        // Fallback: try to extract from bundle ID
        let components = bundleId.components(separatedBy: ".")
        if let lastComponent = components.last {
            return lastComponent.capitalized
        }
        
        return bundleId
    }
    
    // MARK: - Shortcuts Management
    
    /// Add a new shortcut
    @discardableResult
    func addShortcut(trigger: String, replacement: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        
        let trimmedTrigger = trigger.trimmingCharacters(in: .whitespaces)
        guard !trimmedTrigger.isEmpty && !replacement.isEmpty else { return false }
        
        // Check for duplicates
        if shortcuts.contains(where: { $0.trigger == trimmedTrigger }) {
            Log.warning("Shortcut '\(trimmedTrigger)' already exists")
            return false
        }
        
        let newShortcut = TextShortcutItem(trigger: trimmedTrigger, replacement: replacement, isEnabled: true)
        shortcuts.append(newShortcut)
        Log.info("Added shortcut: \(trimmedTrigger) → \(replacement)")
        return true
    }
    
    /// Update an existing shortcut
    @discardableResult
    func updateShortcut(oldTrigger: String, newTrigger: String, replacement: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        
        let trimmedNewTrigger = newTrigger.trimmingCharacters(in: .whitespaces)
        guard !trimmedNewTrigger.isEmpty && !replacement.isEmpty else { return false }
        
        // Remove old
        shortcuts.removeAll { $0.trigger == oldTrigger }
        
        // Add new
        let updatedShortcut = TextShortcutItem(trigger: trimmedNewTrigger, replacement: replacement, isEnabled: true)
        shortcuts.append(updatedShortcut)
        Log.info("Updated shortcut: \(oldTrigger) → \(trimmedNewTrigger): \(replacement)")
        return true
    }
    
    /// Remove a shortcut by trigger
    func removeShortcut(trigger: String) {
        lock.lock()
        defer { lock.unlock() }
        
        shortcuts.removeAll { $0.trigger == trigger }
        Log.info("Removed shortcut: \(trigger)")
    }
    
    /// Get all shortcuts as array of tuples for RustBridge
    func getShortcutsForEngine() -> [(key: String, value: String, enabled: Bool)] {
        lock.lock()
        defer { lock.unlock() }
        
        return shortcuts.map { ($0.trigger, $0.replacement, $0.isEnabled) }
    }
    
    /// Sync all enabled shortcuts to Rust engine
    func syncShortcutsToEngine() {
        let enabledShortcuts = getShortcutsForEngine().filter { $0.enabled }
        ime_clear_shortcuts_v2()
        for shortcut in enabledShortcuts {
            _ = ime_add_shortcut_v2(shortcut.key, shortcut.value)
        }
        _ = ime_set_shortcuts_enabled_v2(textExpansionEnabled)
        Log.info("Synced \(enabledShortcuts.count) shortcuts to engine (enabled: \(textExpansionEnabled))")
    }
    
    /// Import shortcuts from custom format
    /// Format: "trigger:replacement" per line, or ";comment" for comments
    func importShortcuts(from content: String) -> Int {
        lock.lock()
        defer { lock.unlock() }
        
        let lines = content.components(separatedBy: .newlines)
        var imported = 0
        
        for line in lines {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            guard !trimmed.isEmpty, !trimmed.hasPrefix(";"),
                  let colonIndex = trimmed.firstIndex(of: ":") else { continue }
            
            let trigger = String(trimmed[..<colonIndex]).trimmingCharacters(in: .whitespaces)
            let replacement = String(trimmed[trimmed.index(after: colonIndex)...]).trimmingCharacters(in: .whitespaces)
            
            guard !trigger.isEmpty else { continue }
            
            // Update existing or add new
            if let idx = shortcuts.firstIndex(where: { $0.trigger == trigger }) {
                shortcuts[idx].replacement = replacement
                shortcuts[idx].isEnabled = true
            } else {
                shortcuts.append(TextShortcutItem(trigger: trigger, replacement: replacement, isEnabled: true))
            }
            imported += 1
        }
        
        Log.info("Imported \(imported) shortcuts")
        return imported
    }
    
    /// Export shortcuts to custom format
    func exportShortcutsToString() -> String {
        lock.lock()
        defer { lock.unlock() }
        
        var lines = [";Gõ Việt - Bảng gõ tắt"]
        for shortcut in shortcuts where !shortcut.trigger.isEmpty {
            lines.append("\(shortcut.trigger):\(shortcut.replacement)")
        }
        return lines.joined(separator: "\n")
    }
    
    // MARK: - Private Shortcuts Helpers
    
    private func loadShortcutsFromDefaults() {
        if let data = userDefaults.data(forKey: SettingsKey.shortcuts),
           let saved = try? JSONDecoder().decode([TextShortcutItem].self, from: data) {
            shortcuts = saved
            Log.info("Loaded \(shortcuts.count) shortcuts from UserDefaults")
        } else {
            // No saved shortcuts - load defaults from core engine and save
            let defaults: [(String, String)] = [
                ("vn", "Việt Nam"),
                ("hcm", "Hồ Chí Minh"),
                ("hn", "Hà Nội"),
                ("dc", "được"),
                ("ko", "không"),
            ]
            shortcuts = defaults.map {
                TextShortcutItem(trigger: $0.0, replacement: $0.1, isEnabled: true)
            }
            // Persist to UserDefaults so they appear in UI
            if let data = try? JSONEncoder().encode(shortcuts) {
                userDefaults.set(data, forKey: SettingsKey.shortcuts)
            }
            Log.info("Loaded \(shortcuts.count) default shortcuts and saved to UserDefaults")
        }
        
        // Sync to engine (will be called again when engine is ready via InputManager)
        syncShortcutsToEngine()
        
        // Mark as loaded
        DispatchQueue.main.async {
            self.shortcutsLoaded = true
        }
    }
    
    private func setupShortcutsObserver() {
        // Auto-save and sync to engine when shortcuts change
        $shortcuts
            .dropFirst() // Skip initial value
            .debounce(for: .milliseconds(300), scheduler: RunLoop.main)
            .sink { [weak self] _ in
                guard let self = self else { return }
                
                // Save to UserDefaults
                if let data = try? JSONEncoder().encode(self.shortcuts) {
                    self.userDefaults.set(data, forKey: SettingsKey.shortcuts)
                }
                
                // Sync to Rust engine
                self.syncShortcutsToEngine()
                
                // Post notification
                DispatchQueue.main.async {
                    NotificationCenter.default.post(name: .didSaveShortcuts, object: Date())
                }
            }
            .store(in: &cancellables)
    }

    // MARK: - Settings Import/Export
    
    /// Export settings to dictionary
    func exportSettings() -> [String: Any] {
        lock.lock()
        defer { lock.unlock() }
        
        return [
            "inputMethod": inputMethod,
            "modernToneStyle": modernToneStyle,
            "restoreShortcutEnabled": restoreShortcutEnabled,
            "freeToneEnabled": freeToneEnabled,
            "instantRestoreEnabled": instantRestoreEnabled,
            "smartModeEnabled": smartModeEnabled,
            "autoDisableForNonLatin": autoDisableForNonLatin,
            "hideFromDock": hideFromDock,
            "outputEncoding": outputEncoding.rawValue,
            "shiftBackspaceEnabled": shiftBackspaceEnabled,
            "exportedAt": ISO8601DateFormatter().string(from: Date())
        ]
    }
    
    /// Import settings from dictionary
    func importSettings(_ settings: [String: Any]) {
        lock.lock()
        defer { lock.unlock() }
        
        if let method = settings["inputMethod"] as? Int {
            inputMethod = method
        }
        if let modern = settings["modernToneStyle"] as? Bool {
            modernToneStyle = modern
        }
        if let enabled = settings["restoreShortcutEnabled"] as? Bool {
            restoreShortcutEnabled = enabled
        }
        if let enabled = settings["freeToneEnabled"] as? Bool {
            freeToneEnabled = enabled
        }
        if let enabled = settings["instantRestoreEnabled"] as? Bool {
            instantRestoreEnabled = enabled
        }
        if let enabled = settings["smartModeEnabled"] as? Bool {
            smartModeEnabled = enabled
        }
        if let enabled = settings["autoDisableForNonLatin"] as? Bool {
            autoDisableForNonLatin = enabled
        }
        if let hide = settings["hideFromDock"] as? Bool {
            hideFromDock = hide
        }
        if let encodingValue = settings["outputEncoding"] as? Int,
           let encoding = OutputEncoding(rawValue: encodingValue) {
            outputEncoding = encoding
        }
        if let enabled = settings["shiftBackspaceEnabled"] as? Bool {
            shiftBackspaceEnabled = enabled
        }
        
        saveAllToDefaults()
        syncToCore()
        
        Log.info("Settings imported successfully")
    }
    
    // MARK: - Private Helpers
    
    private func loadFromDefaults() {
        // Check if this is first launch
        let hasLaunchedBefore = userDefaults.bool(forKey: SettingsKey.hasLaunchedBefore)
        
        if !hasLaunchedBefore {
            // First launch: Register default values without triggering didSet
            let defaults: [String: Any] = [
                SettingsKey.isEnabled: true,
                SettingsKey.inputMethod: 0,
                SettingsKey.modernToneStyle: false,
                SettingsKey.restoreShortcutEnabled: true,
                SettingsKey.freeToneEnabled: false,
                SettingsKey.instantRestoreEnabled: true,
                SettingsKey.smartModeEnabled: true,
                SettingsKey.autoDisableForNonLatin: true,
                SettingsKey.hideFromDock: true,
                SettingsKey.outputEncoding: OutputEncoding.unicode.rawValue,
                SettingsKey.shiftBackspaceEnabled: false,
                SettingsKey.textExpansionEnabled: true,
                SettingsKey.hasLaunchedBefore: true
            ]
            userDefaults.register(defaults: defaults)
            
            // Set values directly without triggering didSet (avoiding double save)
            // This ensures proper initialization on first launch
            Log.info("First launch: registering default settings")
        }
        
        // Load from UserDefaults (will use registered defaults if keys don't exist)
        isEnabled = userDefaults.bool(forKey: SettingsKey.isEnabled)
        inputMethod = userDefaults.integer(forKey: SettingsKey.inputMethod)
        modernToneStyle = userDefaults.bool(forKey: SettingsKey.modernToneStyle)
        restoreShortcutEnabled = userDefaults.bool(forKey: SettingsKey.restoreShortcutEnabled)
        restoreShortcut = RestoreShortcut.load()
        secondaryToggleShortcutEnabled = userDefaults.bool(forKey: SettingsKey.secondaryToggleShortcutEnabled)
        secondaryToggleShortcut = KeyboardShortcut.load(key: SettingsKey.secondaryToggleShortcut, fallback: .defaultSecondary)
        freeToneEnabled = userDefaults.bool(forKey: SettingsKey.freeToneEnabled)
        instantRestoreEnabled = userDefaults.bool(forKey: SettingsKey.instantRestoreEnabled)
        smartModeEnabled = userDefaults.bool(forKey: SettingsKey.smartModeEnabled)
        autoDisableForNonLatin = userDefaults.bool(forKey: SettingsKey.autoDisableForNonLatin)
        hideFromDock = userDefaults.bool(forKey: SettingsKey.hideFromDock)
        
        // Phase 2.9 settings
        if let encoding = OutputEncoding(rawValue: userDefaults.integer(forKey: SettingsKey.outputEncoding)) {
            outputEncoding = encoding
        }
        shiftBackspaceEnabled = userDefaults.bool(forKey: SettingsKey.shiftBackspaceEnabled)
        textExpansionEnabled = userDefaults.bool(forKey: SettingsKey.textExpansionEnabled)

        // Feature Gap US1–US5 settings (all default false)
        escRestoreEnabled = userDefaults.bool(forKey: SettingsKey.escRestoreEnabled)
        bracketShortcutsEnabled = userDefaults.bool(forKey: SettingsKey.bracketShortcutsEnabled)
        foreignConsonantsEnabled = userDefaults.bool(forKey: SettingsKey.foreignConsonantsEnabled)
        autoCapitaliseEnabled = userDefaults.bool(forKey: SettingsKey.autoCapitaliseEnabled)
        wordHistoryEnabled = userDefaults.bool(forKey: SettingsKey.wordHistoryEnabled)
        soundEnabled = userDefaults.bool(forKey: SettingsKey.soundEnabled)

        loadShortcutsFromDefaults()

        // Mark as launched after loading
        if !hasLaunchedBefore {
            userDefaults.set(true, forKey: SettingsKey.hasLaunchedBefore)
            // Explicitly save all loaded defaults to ensure persistence
            saveAllToDefaults()
            Log.info("First launch defaults saved to UserDefaults")
        }
    }
    
    // Pending debounce work items keyed by UserDefaults key.
    // Writes are coalesced within a 300 ms window to keep the hot path
    // (e.g. didSet observers firing during active typing) free of sync I/O.
    private var saveWorkItems: [String: DispatchWorkItem] = [:]

    private func saveToDefaults(_ key: String, value: Any) {
        saveWorkItems[key]?.cancel()
        let item = DispatchWorkItem { [weak self] in
            self?.userDefaults.set(value, forKey: key)
        }
        saveWorkItems[key] = item
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3, execute: item)
    }

    /// Flush all pending debounced writes immediately.
    /// Call from applicationWillTerminate so no settings are lost on quit.
    func flushPendingSaves() {
        // Cancel all pending items to prevent double-writes after the synchronous flush
        saveWorkItems.values.forEach { $0.cancel() }
        saveWorkItems.removeAll()
        // Write the current in-memory state for every key in one shot
        saveAllToDefaults()
        userDefaults.synchronize()
    }
    
    private func saveAllToDefaults() {
        saveToDefaults(SettingsKey.isEnabled, value: isEnabled)
        saveToDefaults(SettingsKey.inputMethod, value: inputMethod)
        saveToDefaults(SettingsKey.modernToneStyle, value: modernToneStyle)
        saveToDefaults(SettingsKey.restoreShortcutEnabled, value: restoreShortcutEnabled)
        saveToDefaults(SettingsKey.secondaryToggleShortcutEnabled, value: secondaryToggleShortcutEnabled)
        if let secondaryData = try? JSONEncoder().encode(secondaryToggleShortcut) {
            saveToDefaults(SettingsKey.secondaryToggleShortcut, value: secondaryData)
        }
        saveToDefaults(SettingsKey.freeToneEnabled, value: freeToneEnabled)
        saveToDefaults(SettingsKey.instantRestoreEnabled, value: instantRestoreEnabled)
        saveToDefaults(SettingsKey.smartModeEnabled, value: smartModeEnabled)
        saveToDefaults(SettingsKey.autoDisableForNonLatin, value: autoDisableForNonLatin)
        saveToDefaults(SettingsKey.hideFromDock, value: hideFromDock)
        saveToDefaults(SettingsKey.outputEncoding, value: outputEncoding.rawValue)
        saveToDefaults(SettingsKey.shiftBackspaceEnabled, value: shiftBackspaceEnabled)
        saveToDefaults(SettingsKey.escRestoreEnabled, value: escRestoreEnabled)
        saveToDefaults(SettingsKey.bracketShortcutsEnabled, value: bracketShortcutsEnabled)
        saveToDefaults(SettingsKey.foreignConsonantsEnabled, value: foreignConsonantsEnabled)
        saveToDefaults(SettingsKey.autoCapitaliseEnabled, value: autoCapitaliseEnabled)
        saveToDefaults(SettingsKey.wordHistoryEnabled, value: wordHistoryEnabled)
        saveToDefaults(SettingsKey.soundEnabled, value: soundEnabled)
    }
    
    private func syncToCore() {
        // TODO: v2 migration - settings are now synced via InputManager.loadSavedSettings()
        // This function is deprecated and no longer needed
        Log.info("syncToCore() deprecated - settings applied via InputManager v2 API")
    }
    
    private func postNotification(_ name: Notification.Name, value: Any?) {
        DispatchQueue.main.async {
            NotificationCenter.default.post(name: name, object: value)
        }
    }
    
    private func setupObservers() {
        // Cancel any existing subscriptions to prevent memory leaks
        // This is critical because SettingsManager is a singleton
        cancellables.removeAll()
        
        // Setup shortcuts auto-save and sync
        setupShortcutsObserver()

        // NOTE: SettingsManager deliberately does NOT observe its own
        // inputMethodChanged/toneStyleChanged/smartModeChanged notifications.
        // It is the sole poster of those three names, and the setters it would
        // re-enter no-op on identical values, so the observers only queued
        // redundant main-thread work (and could stall the main thread under
        // test). External callers invoke the setters directly.
    }
    
    /// Clean up all observers and subscriptions
    /// Call this when app is terminating to prevent memory leaks
    func cleanup() {
        lock.lock()
        defer { lock.unlock() }
        
        // Cancel all Combine subscriptions
        cancellables.removeAll()
        
        // Cancel pending debounce work
        setEnabledDebounceWork?.cancel()
        setEnabledDebounceWork = nil
        
        Log.info("SettingsManager cleaned up")
    }
    
    // MARK: - Memory Cleanup
    
    /// Clear temporary caches to free memory
    /// Call this when settings window closes to reduce memory footprint
    func clearCaches() {
        lock.lock()
        defer { lock.unlock() }
        
        // Remove all cancellables to release observer references
        cancellables.removeAll()
        
        // Re-setup essential observers only
        setupObservers()
        
        // Reset debounce work
        setEnabledDebounceWork?.cancel()
        setEnabledDebounceWork = nil
        
        // Clear any pending notifications
        NotificationCenter.default.removeObserver(self)
        
        Log.info("SettingsManager caches cleared")
    }
}

// MARK: - Text Shortcut Item Model

/// Represents a single text expansion shortcut
struct TextShortcutItem: Identifiable, Codable, Equatable {
    let id: UUID
    var trigger: String
    var replacement: String
    var isEnabled: Bool
    
    init(id: UUID = UUID(), trigger: String, replacement: String, isEnabled: Bool = true) {
        self.id = id
        self.trigger = trigger
        self.replacement = replacement
        self.isEnabled = isEnabled
    }
}

