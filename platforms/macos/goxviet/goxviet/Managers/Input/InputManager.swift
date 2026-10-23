//
//  InputManager.swift
//  GoxViet
//
//  Updated to use new Rust core API (ime_init, ime_key, etc.)
//

import Cocoa
import ApplicationServices

// MARK: - Break Key Detection

/// Check if key is a break key (space, punctuation, arrows, etc.)
/// When shift=true, also treat number keys as break (they produce !@#$%^&*())
@inline(__always)
private func isBreakKey(_ keyCode: CGKeyCode, shift: Bool) -> Bool {
    // Standard break keys: space, tab, return, arrows, punctuation
    if KeyCodeSets.breakKeys.contains(keyCode) { return true }

    // Shifted number keys produce symbols: !@#$%^&*()
    if shift {
        return KeyCodeSets.numbers.contains(keyCode)
    }

    return false
}

// MARK: - Input Manager

class InputManager: LifecycleManaged {
    nonisolated(unsafe) static var shared: InputManager!
    
    // OPTIMIZATION: String pool for common Vietnamese characters (reduces allocations)
    // Reduces 64B malloc overhead by reusing String objects for frequent chars
    private static let commonCharPool: [Character: String] = {
        var pool: [Character: String] = [:]
        let chars = "aăâeêioôơuưyáàảãạắằẳẵặấầẩẫậéèẻẽẹếềểễệíìỉĩịóòỏõọốồổỗộớờởỡợúùủũụứừửữựýỳỷỹỵ" +
                    "AĂÂEÊIOÔƠUƯYÁÀẢÃẠẮẰẲẴẶẤẦẨẪẬÉÈẺẼẸẾỀỂỄỆÍÌỈĨỊÓÒỎÕỌỐỒỔỖỘỚỜỞỠỢÚÙỦŨỤỨỪỬỮỰÝỲỶỸỴ" +
                    "bcdđghklmnpqrstvxzBCDĐGHKLMNPQRSTVXZ0123456789"
        for char in chars {
            pool[char] = String(char)
        }
        return pool
    }()
    
    /// Tap lifecycle owner. Install/uninstall stays on the main run loop;
    /// every callback is forwarded to handleEvent below.
    private let tapController = EventTapController()

    /// Per-app injection dispatch (wraps kept TextInjector; strategies untouched).
    private let injectionCoordinator = InjectionCoordinator()

    // Injected collaborators (composition root: AppDelegate).
    private let engine: KeyboardEngine
    private let settings: SettingsProviding

    /// Per-app mode decisions (kept PerAppModeManagerEnhanced collaborates).
    private lazy var modePolicy = InputModePolicy(
        isEnabled: { [weak self] in self?.settings.isEnabled ?? false },
        shouldSkipSource: { InputSourceMonitor.shared.shouldSkipVietnameseProcessing() },
        smartModeEnabled: { [weak self] in self?.settings.smartModeEnabled ?? false },
        setStateForCurrentApp: { PerAppModeManagerEnhanced.shared.setStateForCurrentApp($0) }
    )

    /// Pure keyDown decision chain (order unit-pinned in InputPipelineTests).
    private lazy var pipeline = InputPipeline(
        isToggleShortcut: { [weak self] keyCode, flags in
            guard let self else { return false }
            return matchesToggleShortcut(
                primary: self.currentShortcut,
                secondary: self.currentSecondaryShortcut,
                keyCode: keyCode,
                flags: flags
            )
        },
        isEnabled: { [weak self] in self?.modePolicy.isEnabled() ?? false },
        shouldSkipSource: { [weak self] in self?.modePolicy.shouldSkipSource() ?? false },
        isPassthroughMethod: { detectMethod().0 == .passthrough }
    )
    private var mouseMonitor: Any?  // NSEvent monitor for mouse clicks

    // Running state for LifecycleManaged protocol
    private(set) var isRunning: Bool = false

    // Remote desktop mode: use cgSessionEventTap instead of cgHIDEventTap
    var useSessionTap: Bool = false {
        didSet {
            guard oldValue != useSessionTap, isRunning else { return }
            stop()
            start()
        }
    }
    
    // Shortcut configuration
    private var currentShortcut: KeyboardShortcut

    /// Second toggle chord, only while the feature is on; read live so UI edits apply at once.
    private var currentSecondaryShortcut: KeyboardShortcut? {
        let settings = SettingsManager.shared
        return settings.secondaryToggleShortcutEnabled ? settings.secondaryToggleShortcut : nil
    }
    
    // Previous key for detecting double-tap shortcuts
    private var previousKeyCode: UInt16?
    private var previousKeyTimestamp: TimeInterval = 0
    
    // Restore shortcut detection
    private var restoreShortcut: RestoreShortcut = SettingsManager.shared.restoreShortcut
    private var restoreShortcutEnabled: Bool = SettingsManager.shared.restoreShortcutEnabled
    private var restoreTapHistory: [(flags: UInt64, time: TimeInterval)] = []

    // After a mouse click the buffer is cleared and the on-screen word before the
    // cursor is unknown, so word restore stays off until a real key is typed.
    private var skipWordRestoreAfterClick = false

    // Free diacritic mode: toggled by tapping Control alone.
    // While active, instant auto-restore is disabled so diacritics apply freely.
    private var freeDiacriticMode = false

    
    init(engine: KeyboardEngine = DefaultKeyboardEngine(),
         settings: SettingsProviding = SettingsManager.shared) {
        self.engine = engine
        self.settings = settings

        // Initialize Rust bridge v2
        ime_init_v2()

        // Load shortcut configuration
        self.currentShortcut = KeyboardShortcut.load()
        Log.info("Toggle shortcut loaded: \(currentShortcut.displayString)")

        // Load and apply saved settings from SettingsManager
        loadSavedSettings()

        // Sync shortcuts to engine after initialization
        settings.syncShortcutsToEngine()

        // Coordinator reads the live tap-location flag (remote-desktop toggle restarts the tap).
        injectionCoordinator.useSessionTap = { [weak self] in self?.useSessionTap ?? false }

        // Setup observers for configuration changes
        setupObservers()
    }
    
    deinit {
        // deinit is nonisolated in Swift 6 — schedule cleanup on MainActor.
        // Capture identifier strings (Sendable) rather than self.
        let ids: [String] = [
            "InputManager.toggleObserver",
            "InputManager.shortcutObserver",
            "InputManager.inputMethodObserver",
            "InputManager.toneStyleObserver",
            "InputManager.restoreShortcutObserver",
            "InputManager.instantRestoreObserver",
            "InputManager.textExpansionObserver",
            "InputManager.escRestoreObserver",
            "InputManager.bracketShortcutsObserver",
            "InputManager.foreignConsonantsObserver",
            "InputManager.autoCapitaliseObserver",
            "InputManager.wordHistoryObserver",
        ]
        Task { @MainActor in
            for id in ids {
                ResourceManager.shared.unregister(observerIdentifier: id)
            }
        }
    }
    
    private func loadSavedSettings() {
        let settings = SettingsManager.shared
        
        // Apply saved input method
        ime_method_v2(UInt8(settings.inputMethod))
        Log.info("Loaded input method: \(settings.inputMethod == 0 ? "Telex" : "VNI")")

        // Sprint D (T6.3): also load data-driven config so Rust core has full mapping
        let ffiMethod: FfiInputMethod = settings.inputMethod == 1 ? .vni : .telex
        let configJson = InputMethodDefinition.json(for: ffiMethod)
        do {
            try RustBridgeV2.shared.loadInputConfig(configJson)
        } catch {
            Log.warning("loadInputConfig (init) failed: \(error.localizedDescription)")
        }
        
        // Apply saved tone style
        ime_modern_v2(settings.modernToneStyle)
        Log.info("Loaded tone style: \(settings.modernToneStyle ? "Modern" : "Traditional")")
        
        // Apply restore shortcut settings
        restoreShortcutEnabled = settings.restoreShortcutEnabled
        restoreShortcut = settings.restoreShortcut
        Log.info("Loaded restore shortcut: \(restoreShortcutEnabled ? "enabled" : "disabled") — \(restoreShortcut.displayString)")
        
        // Apply saved free tone setting
        ime_free_tone_v2(settings.freeToneEnabled)
        Log.info("Loaded free tone: \(settings.freeToneEnabled ? "enabled" : "disabled")")
        
        // Apply saved instant restore setting
        ime_instant_restore_v2(settings.instantRestoreEnabled)
        Log.info("Loaded instant restore: \(settings.instantRestoreEnabled ? "enabled" : "disabled")")

        // Feature Gap US1–US5 settings
        ime_esc_restore_v2(settings.escRestoreEnabled)
        ime_bracket_shortcuts_v2(settings.bracketShortcutsEnabled)
        ime_foreign_consonants_v2(settings.foreignConsonantsEnabled)
        ime_auto_capitalise_v2(settings.autoCapitaliseEnabled)
        ime_word_history_v2(settings.wordHistoryEnabled)
        Log.info("Feature Gap settings loaded")
        
        // Load remote desktop mode (determines CGEventTap location)
        useSessionTap = settings.remoteDesktopMode
        Log.info("Remote desktop mode: \(useSessionTap ? "enabled (session tap)" : "disabled (HID tap)")")

        // Apply saved text expansion and sync shortcuts
        _ = ime_set_shortcuts_enabled_v2(settings.textExpansionEnabled)
        if settings.textExpansionEnabled {
            reloadShortcuts()
        }
        Log.info("Text expansion: \(settings.textExpansionEnabled ? "enabled" : "disabled")")
        
        // Set initial enabled state (will be overridden by per-app mode if enabled)
        ime_enabled_v2(settings.isEnabled)
        Log.info("Initial Gõ Việt input state: \(settings.isEnabled ? "enabled" : "disabled")")
    }
    
    // MARK: - Lifecycle
    
    func start() {
        guard !isRunning else {
            Log.info("InputManager already running")
            return
        }
        
        // Note: Accessibility permission is checked in AppDelegate before calling start()
        // No need to check again here to avoid priority inversion issues

        let installed = tapController.install(useSessionTap: useSessionTap) { [weak self] event, type, proxy in
            guard let self else { return Unmanaged.passUnretained(event) }
            return self.handleEvent(event: event, type: type, proxy: proxy)
        }
        guard installed else { return }

        isRunning = true
        Log.info("InputManager started")
        
        // Start NSEvent global monitor for mouse events
        startMouseMonitor()
        
        // Start per-app mode manager
        PerAppModeManagerEnhanced.shared.start()
        
        // Start input source monitor (auto-disable for non-Latin keyboards)
        InputSourceMonitor.shared.start()

        // Start Unicode Hex Input watcher (auto-disable while hex entry is active).
        // Must start after InputSourceMonitor: DNC delivers observers in
        // registration order, so the monitor sees the transition first.
        // The callback is installed before start() so a launch that happens while
        // Unicode Hex Input is already the current source is handled too.
        InputSourceWatcher.shared.onCurrentSourceChanged = { [weak self] sourceID in
            self?.handleInputSourceChanged(sourceID)
        }
        InputSourceWatcher.shared.start()
    }
    
    func stop() {
        guard isRunning else {
            Log.info("InputManager already stopped")
            return
        }
        
        tapController.uninstall()
        
        // NOTE: Observers are intentionally NOT unregistered here — see deinit for explanation.
        // Observers must persist across stop()/start() cycles (e.g. remote desktop mode toggle).

        // Stop mouse monitor
        if let monitor = mouseMonitor {
            NSEvent.removeMonitor(monitor)
            mouseMonitor = nil
        }
        
        PerAppModeManagerEnhanced.shared.stop()
        InputSourceMonitor.shared.stop()
        InputSourceWatcher.shared.stop()

        isRunning = false
        Log.info("InputManager stopped")
    }
    
    // MARK: - Mouse Monitoring
    
    /// Track if focused element is text input (AXTextField, AXTextArea, AXComboBox)
    private var isFocusedOnTextInput: Bool = false
    
    /// Check if current focused element is a text input field.
    /// Must be called on the main thread; apply a short timeout so a sluggish
    /// AX server never hangs the caller.
    private func checkFocusedElementIsTextInput() -> Bool {
        let systemWide = AXUIElementCreateSystemWide()
        AXUIElementSetMessagingTimeout(systemWide, 0.05) // 50 ms — prevents indefinite hang
        var focusedRef: CFTypeRef?
        guard AXUIElementCopyAttributeValue(systemWide, kAXFocusedUIElementAttribute as CFString, &focusedRef) == .success,
              let element = focusedRef else {
            return false
        }
        
        let axEl = element as! AXUIElement
        
        // Use resolveRole from TextInjectionHelper (now accessible)
        guard let role = resolveRole(axEl: axEl) else {
            return false
        }
        
        let textInputRoles = ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"]
        return textInputRoles.contains(role)
    }
    
    /// Start NSEvent global monitor for mouse events
    /// Only clears buffers when click is on text input field
    private func startMouseMonitor() {
        // Monitor both mouseDown and mouseUp to catch clicks and drag-selects
        mouseMonitor = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .leftMouseUp]) { [weak self] _ in
            guard let self = self else { return }

            // Any click can move the caret into unknown text; hold word restore
            // off until the next real key press.
            self.skipWordRestoreAfterClick = true

            // Only clear buffers if currently focused on text input
            if self.isFocusedOnTextInput {
                engine.clearAll()
                TextInjector.shared.clearSessionBuffer()
                Log.info("Mouse click on text input - cleared all buffers")
            } else {
                Log.info("Mouse click outside text input - ignored")
            }
        }
    }
    
    /// Update focus state - call this periodically or on focus change
    func updateFocusState() {
        let wasFocused = isFocusedOnTextInput
        isFocusedOnTextInput = checkFocusedElementIsTextInput()
        
        if wasFocused && !isFocusedOnTextInput {
            Log.info("Focus moved OUT of text input")
        } else if !wasFocused && isFocusedOnTextInput {
            Log.info("Focus moved INTO text input")
        }
    }

    // MARK: - Input Source Watching

    /// Handle input source changes from InputSourceWatcher.
    /// Vietnamese processing is disabled while Unicode Hex Input is active, and
    /// re-enabled when the user switches to a Latin source again.
    /// Reuses InputSourceMonitor's temporary-disable machinery (no new state store).
    /// Internal (not private) so InputSourceWatcherTests can drive the gating logic.
    func handleInputSourceChanged(_ sourceID: String) {
        if InputSourceWatcher.isUnicodeHexInput(sourceID) {
            InputSourceMonitor.shared.temporarilyDisable()
        } else if InputSourceMonitor.shared.isLatinInputSource(sourceID) {
            // Exit path: only re-enable if the user has auto-restore (autoDisableForNonLatin)
            // on. Hex-entry disable stays unconditional (Unicode Hex makes the IME
            // inoperable), but users who turned auto-restore off expect to re-enable
            // manually, so we must not silently re-enable them here.
            if settings.autoDisableForNonLatin {
                InputSourceMonitor.shared.restoreState()
            }
        }
    }

    // MARK: - Configuration
    
    private func setupObservers() {
        // Add observer for Vietnamese toggle
        let toggleObserver = NotificationCenter.default.addObserver(
            forName: .toggleVietnamese,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            let enabled = notification.object as? Bool
            Task { @MainActor [weak self] in
                if let enabled = enabled {
                    self?.setEnabled(enabled)
                } else {
                    self?.toggleEnabled()
                }
            }
        }
        ResourceManager.shared.register(observer: toggleObserver, identifier: "InputManager.toggleObserver")
        
        // Add observer for input method changes (Telex/VNI)
        let inputMethodObserver = NotificationCenter.default.addObserver(
            forName: .inputMethodChanged,
            object: nil,
            queue: .main
        ) { notification in
            let methodValue = notification.object as? Int ?? notification.userInfo?["method"] as? Int
            Task { @MainActor in
                let method = methodValue ?? SettingsManager.shared.inputMethod
                ime_method_v2(UInt8(method))
                Log.info("Input method changed via notification: \(method == 0 ? "Telex" : "VNI")")
            }
        }
        ResourceManager.shared.register(observer: inputMethodObserver, identifier: "InputManager.inputMethodObserver")
        
        // Add observer for tone style changes (Modern/Traditional)
        let toneStyleObserver = NotificationCenter.default.addObserver(
            forName: .toneStyleChanged,
            object: nil,
            queue: .main
        ) { notification in
            let modernValue = notification.object as? Bool ?? notification.userInfo?["isModern"] as? Bool
            Task { @MainActor in
                let modern = modernValue ?? SettingsManager.shared.modernToneStyle
                ime_modern_v2(modern)
                Log.info("Tone style changed via notification: \(modern ? "Modern" : "Traditional")")
            }
        }
        ResourceManager.shared.register(observer: toneStyleObserver, identifier: "InputManager.toneStyleObserver")
        
        // Add observer for restore shortcut changes
        let restoreShortcutObserver = NotificationCenter.default.addObserver(
            forName: .restoreShortcutChanged,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            Task { @MainActor [weak self] in
                guard let self = self else { return }
                let settings = SettingsManager.shared
                self.restoreShortcutEnabled = settings.restoreShortcutEnabled
                self.restoreShortcut = settings.restoreShortcut
                self.restoreTapHistory.removeAll()
                Log.info("Restore shortcut changed: \(self.restoreShortcutEnabled ? "enabled" : "disabled") — \(self.restoreShortcut.displayString)")
            }
        }
        ResourceManager.shared.register(observer: restoreShortcutObserver, identifier: "InputManager.restoreShortcutObserver")
        
        // Add observer for instant restore changes
        let instantRestoreObserver = NotificationCenter.default.addObserver(
            forName: .instantRestoreChanged,
            object: nil,
            queue: .main
        ) { notification in
            let enabledValue = notification.object as? Bool ?? notification.userInfo?["enabled"] as? Bool
            Task { @MainActor in
                let enabled = enabledValue ?? SettingsManager.shared.instantRestoreEnabled
                ime_instant_restore_v2(enabled)
                Log.info("Instant restore changed via notification: \(enabled ? "enabled" : "disabled")")
            }
        }
        ResourceManager.shared.register(observer: instantRestoreObserver, identifier: "InputManager.instantRestoreObserver")

        // Feature Gap US1–US5 observers
        let escRestoreObserver = NotificationCenter.default.addObserver(
            forName: .escRestoreChanged, object: nil, queue: .main
        ) { notification in
            let fromObject = notification.object as? Bool
            Task { @MainActor in ime_esc_restore_v2(fromObject ?? SettingsManager.shared.escRestoreEnabled) }
        }
        ResourceManager.shared.register(observer: escRestoreObserver, identifier: "InputManager.escRestoreObserver")

        let bracketShortcutsObserver = NotificationCenter.default.addObserver(
            forName: .bracketShortcutsChanged, object: nil, queue: .main
        ) { notification in
            let fromObject = notification.object as? Bool
            Task { @MainActor in ime_bracket_shortcuts_v2(fromObject ?? SettingsManager.shared.bracketShortcutsEnabled) }
        }
        ResourceManager.shared.register(observer: bracketShortcutsObserver, identifier: "InputManager.bracketShortcutsObserver")

        let foreignConsonantsObserver = NotificationCenter.default.addObserver(
            forName: .foreignConsonantsChanged, object: nil, queue: .main
        ) { notification in
            let fromObject = notification.object as? Bool
            Task { @MainActor in ime_foreign_consonants_v2(fromObject ?? SettingsManager.shared.foreignConsonantsEnabled) }
        }
        ResourceManager.shared.register(observer: foreignConsonantsObserver, identifier: "InputManager.foreignConsonantsObserver")

        let autoCapitaliseObserver = NotificationCenter.default.addObserver(
            forName: .autoCapitaliseChanged, object: nil, queue: .main
        ) { notification in
            let fromObject = notification.object as? Bool
            Task { @MainActor in ime_auto_capitalise_v2(fromObject ?? SettingsManager.shared.autoCapitaliseEnabled) }
        }
        ResourceManager.shared.register(observer: autoCapitaliseObserver, identifier: "InputManager.autoCapitaliseObserver")

        let wordHistoryObserver = NotificationCenter.default.addObserver(
            forName: .wordHistoryChanged, object: nil, queue: .main
        ) { notification in
            let fromObject = notification.object as? Bool
            Task { @MainActor in ime_word_history_v2(fromObject ?? SettingsManager.shared.wordHistoryEnabled) }
        }
        ResourceManager.shared.register(observer: wordHistoryObserver, identifier: "InputManager.wordHistoryObserver")

        // Add observer for shortcut changes
        let shortcutObserver = NotificationCenter.default.addObserver(
            forName: NSNotification.Name("shortcutChanged"),
            object: nil,
            queue: .main
        ) { [weak self] notification in
            let shortcut = notification.object as? KeyboardShortcut
            Task { @MainActor [weak self] in
                // Reload toggle shortcut configuration
                if let shortcut = shortcut {
                    self?.currentShortcut = shortcut
                    Log.info("Toggle shortcut updated: \(shortcut.displayString)")
                } else {
                    self?.currentShortcut = KeyboardShortcut.load()
                    let shortcutName = self?.currentShortcut.displayString ?? "unknown"
                    Log.info("Toggle shortcut reloaded: \(shortcutName)")
                }

                // Also reload text expansion shortcuts
                self?.reloadShortcuts()
            }
        }
        ResourceManager.shared.register(observer: shortcutObserver, identifier: "InputManager.shortcutObserver")
        
        // Add observer for text expansion enabled/disabled
        let textExpansionObserver = NotificationCenter.default.addObserver(
            forName: .textExpansionEnabledChanged,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            let enabledValue = notification.object as? Bool ?? notification.userInfo?["enabled"] as? Bool
            Task { @MainActor [weak self] in
                let enabled = enabledValue ?? SettingsManager.shared.textExpansionEnabled
                _ = ime_set_shortcuts_enabled_v2(enabled)
                if enabled {
                    self?.reloadShortcuts()
                }
                Log.info("Text expansion \(enabled ? "enabled" : "disabled") via notification")
            }
        }
        ResourceManager.shared.register(observer: textExpansionObserver, identifier: "InputManager.textExpansionObserver")
    }
    
    func setEnabled(_ enabled: Bool) {
        // Exit free diacritic mode when IME is disabled
        if !enabled && freeDiacriticMode {
            freeDiacriticMode = false
            ime_instant_restore_v2(settings.instantRestoreEnabled)
            engine.clearAll()
        }

        // Persist via the injected seam (never SettingsManager.shared here)
        settings.setEnabled(enabled)

        // Update Rust engine
        ime_enabled_v2(enabled)
        
        // Clear buffer when toggling (only if InputManager is running)
        if isRunning {
            engine.clearBuffer()
        }
        
        Log.info("IME \(enabled ? "enabled" : "disabled")")
        
        // Update per-app state if smart mode is enabled
        modePolicy.noteEnabledChange(enabled)
    }
    
    func toggleEnabled() {
        setEnabled(!settings.isEnabled)
    }
    
    func setInputMethod(_ method: Int) {
        guard method == 0 || method == 1 else {
            Log.error("Invalid input method: \(method)")
            return
        }
        settings.setInputMethod(method)
        ime_method_v2(UInt8(method))

        // Sprint D (T6.3): load data-driven InputMethodConfig via new FFI endpoint
        let ffiMethod: FfiInputMethod = method == 1 ? .vni : .telex
        let configJson = InputMethodDefinition.json(for: ffiMethod)
        do {
            try RustBridgeV2.shared.loadInputConfig(configJson)
        } catch {
            Log.warning("loadInputConfig failed: \(error.localizedDescription)")
        }

        Log.info("Input method changed: \(method == 0 ? "Telex" : "VNI")")
    }
    
    func setModernToneStyle(_ modern: Bool) {
        settings.setModernToneStyle(modern)
        ime_modern_v2(modern)
        Log.info("Modern tone style: \(modern ? "enabled" : "disabled")")
    }
    
    func setInstantRestore(_ enabled: Bool) {
        settings.setInstantRestoreEnabled(enabled)
        ime_instant_restore_v2(enabled)
        Log.info("Instant auto-restore: \(enabled ? "enabled" : "disabled")")
    }
    
    func reloadShortcuts() {
        // Sync all shortcuts from SettingsManager to the engine
        settings.syncShortcutsToEngine()
        Log.info("Shortcuts reloaded via SettingsManager sync")
    }
    
    // MARK: - Event Handling
    
    private func handleEvent(event: CGEvent, type: CGEventType, proxy: CGEventTapProxy) -> Unmanaged<CGEvent>? {
        // 1. Handle CGEventTap system events — must be first, before marker check
        // tapDisabledByTimeout (0xFFFFFFFE): macOS disabled tap because callback was too slow.
        // Re-enable immediately to resume key capture.
        if type.rawValue == 0xFFFFFFFE {
            tapController.reenable()
            Log.warning("CGEventTap disabled by timeout — re-enabled")
            return nil
        }
        // tapDisabledByUserInput (0xFFFFFFFF): accessibility permission was revoked.
        // Mark as stopped and let AppDelegate handle re-requesting permission.
        if type.rawValue == 0xFFFFFFFF {
            Log.warning("CGEventTap disabled by system (accessibility revoked)")
            isRunning = false
            DispatchQueue.main.async {
                NotificationCenter.default.post(name: .accessibilityPermissionRevoked, object: nil)
            }
            return nil
        }

        // 2. Ignore our own injected events
        let marker = event.getIntegerValueField(.eventSourceUserData)
        if marker == kEventMarker { // "GOXV"
            return Unmanaged.passUnretained(event)
        }

        // 3. Handle flags changed (for modifier-only shortcuts)
        if type == .flagsChanged {
            return handleFlagsChanged(event: event, proxy: proxy)
        }

        // 4. Only process key down events
        guard type == .keyDown else {
            return Unmanaged.passUnretained(event)
        }
        
        // Dispatch AX-based checks to the main thread so they never block the IOKit
        // event tap callback. Both functions read/write @MainActor state only.
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            PerAppModeManagerEnhanced.shared.checkSpotlightOnce()
            self.updateFocusState()
        }

        let keyCode = UInt16(event.getIntegerValueField(.keyboardEventKeycode))
        let flags = event.flags

        // KeyDown decision order lives in InputPipeline (pure, unit-pinned);
        // side effects stay here so behavior is unchanged.
        switch pipeline.handle(keyCode: keyCode, flags: flags) {
        case .toggle:
            toggleEnabled()
            Log.info("Toggle shortcut triggered: \(currentShortcut.displayString)")
            return nil // Swallow event
        case .passthrough(let clearAll):
            if clearAll {
                engine.clearAll()
            }
            return Unmanaged.passUnretained(event)
        case .modifierBypass:
            // Clear ALL state on modifier shortcuts (selection-delete, Cmd+A, Cmd+V, etc.)
            // This prevents stale buffer content from appearing after selection operations
            if freeDiacriticMode {
                freeDiacriticMode = false
                ime_instant_restore_v2(settings.instantRestoreEnabled)
            }
            engine.clearAll()

            // Cmd+Space (Spotlight) or Option+Space (Raycast/Alfred):
            // Spotlight/Raycast opens on keyDown — by the time this async block runs on the
            // main thread, macOS has already processed the shortcut and the panel has focus.
            if keyCode == 49 /* Space */ &&
               (flags.contains(.maskCommand) || flags.contains(.maskAlternate)) {
                PerAppModeManagerEnhanced.shared.resetSpotlightCache()
                clearDetectionCache() // Ensure next keystroke in panel gets fresh method detection
                DispatchQueue.main.async {
                    PerAppModeManagerEnhanced.shared.checkSpotlightOnce(force: true)
                }
            }

            return Unmanaged.passUnretained(event)
        case .esc:
            let (text, backspace, consumed) = engine.processKey(UInt16(keyCode), caps: false, ctrl: false)
            if consumed {
                injectText(text, backspaces: backspace, proxy: proxy)
                return nil
            }
            // Unconsumed ESC is not a navigation key (53 ∉ navigationKeys),
            // so it always goes to the engine.
            return processKeyWithEngine(keyCode: keyCode, flags: flags, proxy: proxy, event: event)
        case .navigation:
            if freeDiacriticMode {
                freeDiacriticMode = false
                ime_instant_restore_v2(settings.instantRestoreEnabled)
            }
            engine.clearAll()
            return Unmanaged.passUnretained(event)
        case .engine:
            return processKeyWithEngine(keyCode: keyCode, flags: flags, proxy: proxy, event: event)
        }
    }
    
    private func handleFlagsChanged(event: CGEvent, proxy: CGEventTapProxy) -> Unmanaged<CGEvent>? {
        let flags = event.flags
        let keyCode: UInt16 = 0xFFFF // Sentinel for modifier-only shortcuts
        let now = ProcessInfo.processInfo.systemUptime

        // Configurable restore shortcut detection
        if restoreShortcutEnabled {
            let modifiers = flags.intersection(RestoreHotkey.allowedModifiers)
            if !modifiers.isEmpty {
                // Record this modifier tap
                restoreTapHistory.append((flags: modifiers.rawValue, time: now))
                
                // Trim old taps beyond the interval
                let interval = restoreShortcut.tapInterval
                restoreTapHistory = restoreTapHistory.filter { now - $0.time < interval * Double(restoreShortcut.tapCount) }
                
                // Check if the last N taps match the shortcut
                let needed = restoreShortcut.keys
                if restoreTapHistory.count >= needed.count {
                    let recent = restoreTapHistory.suffix(needed.count)
                    let matches = zip(recent, needed).allSatisfy { tap, key in
                        tap.flags == key.flags
                    }
                    // Check timing: consecutive taps within interval
                    let timingOk: Bool
                    if recent.count > 1 {
                        let times = Array(recent.map(\.time))
                        timingOk = zip(times.dropFirst(), times).allSatisfy { $0 - $1 < interval }
                    } else {
                        timingOk = true
                    }
                    
                    if matches && timingOk {
                        restoreTapHistory.removeAll()
                        performRestoreToRaw(proxy: proxy)
                        return nil // Swallow event
                    }
                }
            } else {
                // Modifier released — keep history for multi-tap detection
            }
        }

        // Ignore if no supported modifier is active
        if flags.intersection(KeyboardShortcut.allowedFlags).isEmpty {
            return Unmanaged.passUnretained(event)
        }

        // Trigger toggle when the primary or second shortcut is modifier-only and matches flags
        if matchesToggleShortcut(primary: currentShortcut, secondary: currentSecondaryShortcut,
                                 keyCode: keyCode, flags: flags),
           currentShortcut.isModifierOnly || (currentSecondaryShortcut?.isModifierOnly ?? false) {
            toggleEnabled()
            Log.info("Toggle shortcut (modifier-only) triggered")
            return nil // Swallow event
        }

        // Free diacritic mode toggle: detect a bare Control tap (no Cmd/Opt mixed in).
        let pureControl = flags.contains(.maskControl)
            && !flags.contains(.maskCommand)
            && !flags.contains(.maskAlternate)
        if pureControl {
            freeDiacriticMode.toggle()
            if freeDiacriticMode {
                ime_instant_restore_v2(false)
                Log.info("Free diacritic mode ON")
            } else {
                ime_instant_restore_v2(settings.instantRestoreEnabled)
                engine.clearAll()
                Log.info("Free diacritic mode OFF")
            }
        } else if flags.contains(.maskCommand) || flags.contains(.maskAlternate) {
            if freeDiacriticMode {
                freeDiacriticMode = false
                ime_instant_restore_v2(settings.instantRestoreEnabled)
                engine.clearAll()
                Log.info("Free diacritic mode cancelled by Cmd/Opt")
            }
        }

        return Unmanaged.passUnretained(event)
    }
    
    /// Perform restore-to-raw: replace current Vietnamese text with raw ASCII input
    private func performRestoreToRaw(proxy: CGEventTapProxy) {
        do {
            let result = try RustBridgeV2.shared.restoreToRaw()
            if !result.text.isEmpty || result.backspaceCount > 0 {
                injectText(result.text, backspaces: result.backspaceCount, proxy: proxy)
                Log.info("Restore shortcut triggered: bs=\(result.backspaceCount), text='\(result.text)'")
            }
        } catch {
            Log.error("Restore to raw failed: \(error)")
        }
    }

    
    private func processKeyWithEngine(keyCode: UInt16, flags: CGEventFlags, proxy: CGEventTapProxy, event: CGEvent) -> Unmanaged<CGEvent>? {
        // IMPORTANT:
        // - `caps` here should represent "uppercase intent" for letters.
        // - On macOS, uppercase is typically (Shift XOR CapsLock).
        // - We still pass `shift` separately to Rust so it can decide when to skip modifiers (e.g., Shift+number).
        let capsLock = flags.contains(.maskAlphaShift)
        let shiftFlag = flags.contains(.maskShift)
        // Robust shift detection: sometimes non-printing key events (like backspace)
        // may not include the Shift flag. Also check physical key state for left/right shift.
        let leftShift: CGKeyCode = 56
        let rightShift: CGKeyCode = 60
        let leftDown = CGEventSource.keyState(.combinedSessionState, key: leftShift)
        let rightDown = CGEventSource.keyState(.combinedSessionState, key: rightShift)
        
        // FIX: The original code `shift = shiftFlag || leftDown || rightDown` caused
        // intermittent auto-capitalization issues because it overrode the OS event flags 
        // for normal typing if the global key state was stale (stuck key).
        // We now enforce that for normal keys, we trust the event flags.
        // We only fallback to physical key state for Backspace where robust Shift detection
        // is critical for the Shift+Backspace (Word Delete) feature.
        let isBackspace = (keyCode == 51)
        let physicalShift = leftDown || rightDown
        let shift = shiftFlag || (isBackspace && physicalShift)
        
        let caps = capsLock != shift
        
        let ctrl = flags.contains(.maskCommand) || flags.contains(.maskControl) || flags.contains(.maskAlternate)

        // Only a real typing key ends the post-click word-restore hold-off. Backspace,
        // forward-delete, arrows and shortcut chords must leave it set so the next
        // Backspace still skips (the hold-off is not about text being present).
        if shouldResetWordRestoreSkip(keyCode: keyCode, hasShortcutModifier: ctrl) {
            skipWordRestoreAfterClick = false
        }

        Log.key(keyCode, "Processing")
        
        // Special handling for backspace: coalesce rapid deletes to fix flicker
        if keyCode == 51 && !ctrl { // 51 = backspace
            handleDeleteKey(caps: caps, shift: shift, ctrl: ctrl, proxy: proxy, event: event)
            return nil // Swallow DELETE key - engine handles it
        }
        
        // Cancel any pending coalesced deletes when non-delete key is pressed
        // Clear engine buffer on non-DELETE keys
        
        // Call Rust engine for other keys (use extended API to preserve Shift state)
        // Respect SettingsManager: only treat Shift as special for engine when user enabled Shift+Backspace
        // Only let the Rust engine treat Shift specially when the user enabled Shift+Backspace.
        let useShiftForEngine = (shift && settings.shiftBackspaceEnabled)
        let (text, backspace, consumed) = engine.processKeyExt(UInt16(keyCode), caps: caps, ctrl: ctrl, shift: useShiftForEngine)
        
        // Check if engine consumed the key
        if !consumed {
            // Break keys (space, punctuation) always reset composition context even when
            // the engine didn't transform them — prevents stale "d" causing "dd"→"đ" on
            // the next word. Bracket keys are excluded (double-press detection needs state).
            let isBracketKey = (keyCode == KeyCodes.lbracket || keyCode == KeyCodes.rbracket)
            if keyCode.isBreakKey && !isBracketKey {
                engine.clearBuffer()
            }
            Log.skip()
            return Unmanaged.passUnretained(event)
        }
        
        // Engine transformed the key
        if text.isEmpty && backspace == 0 {
            Log.skip()
            return Unmanaged.passUnretained(event)
        }
        
        Log.transform(backspace, text)

        // Inject replacement text using per-app injection dispatch
        Log.info("DEBUG: injecting bs=\(backspace), text='\(text)'")
        injectText(text, backspaces: backspace, proxy: proxy)
        
        // FIX: Clear buffer after break keys (punctuation) to prevent issues like "d-d" -> "dđ"
        // Break keys reset composition context, so buffer should be cleared.
        // EXCEPTION: bracket keys ([, ]) must NOT clear when handled as shortcuts — the engine
        // stores `last_bracket_key` to detect double-press ([[ → [, ]] → ]). Calling
        // engine.clearBuffer() after the first [ would wipe that state before the second [ arrives.
        let isBracketKey = (keyCode == KeyCodes.lbracket || keyCode == KeyCodes.rbracket)
        if keyCode.isBreakKey && !isBracketKey {
            engine.clearBuffer()
            Log.info("Cleared buffer after break key: \(keyCode)")
        }
        
        // NOTE: Do NOT clear buffer after emptyCharPrefix injection.
        // The engine must retain composition state for multi-keystroke words (e.g., "dd"→"đ", "viets"→"viết").
        
        // Swallow the original event
        return nil
    }
    
    // MARK: - Injection Dispatch

    /// Dispatch text injection to the appropriate strategy based on per-app profile.
    /// Call sites should prefer this over calling TextInjector directly for transform output.
    private func injectText(_ text: String, backspaces: Int, proxy: CGEventTapProxy) {
        injectionCoordinator.inject(text, backspaces: backspaces, proxy: proxy)
    }

    // MARK: - DELETE Key Handling
    
    /// Handle DELETE key - process immediately through engine (no batching)
    /// Each DELETE is processed individually to maintain correct state
    private func handleDeleteKey(caps: Bool, shift: Bool, ctrl: Bool, proxy: CGEventTapProxy, event: CGEvent) {
        // Special case: Shift+Backspace deletes entire word (configurable)
        // Use native macOS shortcut (Option+Backspace) for consistent behavior
        // Robust shift detection: also consider physical key state in case event flags omitted it.
        let leftShiftKey: CGKeyCode = 56
        let rightShiftKey: CGKeyCode = 60
        let leftIsDown = CGEventSource.keyState(.combinedSessionState, key: leftShiftKey)
        let rightIsDown = CGEventSource.keyState(.combinedSessionState, key: rightShiftKey)
        let shiftActive = shift || leftIsDown || rightIsDown

        if shiftActive && settings.shiftBackspaceEnabled {
            guard let src = CGEventSource(stateID: .privateState) else { return }
            
            // Clear engine buffer since we're deleting the entire word
            engine.clearAll()
            
            // Send Option+Backspace (native macOS word delete)
            TextInjector.shared.postKey(51, source: src, flags: .maskAlternate, proxy: proxy)
            Log.info("Shift+DELETE: sent Option+Backspace to delete word")
            return
        }
        
        // Process DELETE through Rust engine (use extended API to preserve Shift state)
        // When processing DELETE, ensure engine sees Shift only if feature enabled
        let useShiftForEngine = (shiftActive && settings.shiftBackspaceEnabled)
        let (text, backspace, consumed) = engine.processKeyExt(51, caps: caps, ctrl: ctrl, shift: useShiftForEngine)
        
        // Check if engine consumed and has content to replace
        if consumed {
            if !text.isEmpty || backspace > 0 {
                // Inject transformation via per-app dispatch
                injectText(text, backspaces: backspace, proxy: proxy)
                Log.info("DELETE processed: bs=\(backspace), text='\(text)'")
                return
            } else if backspace > 0 {
                // Engine wants to delete but has no replacement text
                // This happens when deleting the last character in buffer
                guard let src = CGEventSource(stateID: .privateState) else { return }
                for _ in 0..<backspace {
                    TextInjector.shared.postKey(51, source: src, proxy: proxy)
                }
                Log.info("DELETE: posted \(backspace) raw backspaces")
                return
            }
        }
        
        // Engine has no content. If word history is on and the cursor sits right
        // after a single space/punctuation, re-parse the previous word into the
        // engine so the next backspace edits that word instead of the raw text.
        if settings.wordHistoryEnabled, !skipWordRestoreAfterClick,
           let word = getWordToRestoreOnBackspace(),
           RustBridgeV2.shared.restoreWord(word) {
            Log.info("DELETE: restored word '\(word)' into engine")
        }

        // Pass through single backspace
        guard let src = CGEventSource(stateID: .privateState) else { return }
        TextInjector.shared.postKey(51, source: src, proxy: proxy)
        Log.info("DELETE: passthrough (engine empty)")
    }

    
    
    private func getCharFromEvent(event: CGEvent, keyCode: UInt16, caps: Bool) -> Character? {
        // Try to get the character from the event
        var length = 0
        event.keyboardGetUnicodeString(maxStringLength: 1, actualStringLength: &length, unicodeString: nil)
        
        if length > 0 {
            var chars = [UniChar](repeating: 0, count: length)
            event.keyboardGetUnicodeString(maxStringLength: length, actualStringLength: &length, unicodeString: &chars)
            if let string = String(utf16CodeUnits: chars, count: length).first {
                return string
            }
        }
        
        // Fallback: map keycode to character
        return keycodeToChar(keyCode: keyCode, caps: caps)
    }
    
    private func keycodeToChar(keyCode: UInt16, caps: Bool) -> Character? {
        let lowerMap: [UInt16: Character] = [
            0: "a", 1: "s", 2: "d", 3: "f", 4: "h", 5: "g", 6: "z", 7: "x", 8: "c", 9: "v",
            11: "b", 12: "q", 13: "w", 14: "e", 15: "r", 16: "y", 17: "t",
            31: "o", 32: "u", 34: "i", 35: "p", 37: "l", 38: "j", 40: "k", 45: "n", 46: "m",
            18: "1", 19: "2", 20: "3", 21: "4", 23: "5", 22: "6", 26: "7", 28: "8", 25: "9", 29: "0"
        ]
        
        if let char = lowerMap[keyCode] {
            return caps ? Character(char.uppercased()) : char
        }
        
        return nil
    }
}

// MARK: - Public API Extensions

extension InputManager {
    func getCurrentState() -> Bool {
        return settings.isEnabled
    }
    
    func clearComposition() {
        engine.clearBuffer()
    }
    
    func getCurrentShortcut() -> KeyboardShortcut {
        return currentShortcut
    }
    
    func setShortcut(_ shortcut: KeyboardShortcut) {
        currentShortcut = shortcut
        shortcut.save()
    }
    
    func setRestoreShortcutEnabled(_ enabled: Bool) {
        settings.setRestoreShortcutEnabled(enabled)
        restoreShortcutEnabled = enabled
    }
    
    func setFreeTone(_ enabled: Bool) {
        settings.setFreeToneEnabled(enabled)
        ime_free_tone_v2(enabled)
    }
}

// MARK: - Word Restore Extraction

/// Whether a key press ends the post-click hold-off on word restore.
///
/// Only keys that type a character (letters, digits, punctuation, space) count.
/// Deletions, arrows/navigation, function keys and shortcut chords do not.
func shouldResetWordRestoreSkip(keyCode: UInt16, hasShortcutModifier: Bool) -> Bool {
    guard !hasShortcutModifier else { return false }
    let code = CGKeyCode(keyCode)
    return code.isNumber || code.isPunctuation
        || code == KeyCodes.space
        || KeyCodeSets.letters.contains(code)
}

/// Extract the word whose trailing separator (space/punctuation) is about to be
/// deleted. Pure: no accessibility calls, so it can be unit-tested.
///
/// `at` is the 1-based accessibility insertion point, so the character directly
/// before the cursor is `text[at - 2]`. Returns nil unless the cursor sits right
/// after a single separator and the preceding run looks Vietnamese.
nonisolated func wordBeforeCursor(in text: String, at cursor: Int) -> String? {
    let chars = Array(text)
    guard cursor >= 2, cursor - 1 <= chars.count else { return nil }

    let beforeCursor = chars[cursor - 2]
    guard beforeCursor.isWhitespace || beforeCursor.isPunctuation else { return nil }

    // Step back over punctuation (e.g. "hello, ") but stop at the word.
    var wordEnd = cursor - 2
    while wordEnd > 0 && chars[wordEnd - 1].isPunctuation {
        wordEnd -= 1
    }
    // A second separator before the word (e.g. two trailing spaces) means the
    // cursor is not at the word boundary.
    guard wordEnd > 0, !chars[wordEnd - 1].isWhitespace else { return nil }

    var wordStart = wordEnd
    while wordStart > 0 && !chars[wordStart - 1].isWhitespace && !chars[wordStart - 1].isPunctuation {
        wordStart -= 1
    }

    let word = String(chars[wordStart..<wordEnd])
    guard !word.isEmpty else { return nil }

    let hasVietnameseDiacritics = word.contains { c in
        c.unicodeScalars.first.map { $0.value >= 0x00C0 && $0.value <= 0x1EF9 } ?? false
    }
    let isPureASCIILetters = word.allSatisfy { $0.isLetter && $0.isASCII }

    guard hasVietnameseDiacritics || isPureASCIILetters else { return nil }
    return word
}
