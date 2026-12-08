//
//  AppDelegate.swift
//  GoxViet
//
//  Enhanced with toggle functionality and state management
//

import Cocoa
import SwiftUI

class AppDelegate: NSObject, NSApplicationDelegate {
    
    var statusItem: NSStatusItem!
    
    // Termination flag to prevent new operations during shutdown
    private var isTerminating = false
    
    // Flag to track if permission was granted while modal was showing
    private var permissionGrantedWhileModalActive = false
    private var isModalAlertActive = false

    // Retained reference to the onboarding window to prevent deallocation
    private var onboardingWindow: NSWindow?

    // Flag: app was launched right after an auto-update
    private var isPostUpdateLaunch: Bool = false
    private let notificationCenter = NotificationCenter.default

    private enum ObserverKey {
        static let imeState = "AppDelegate.imeStateObserver"
        static let updateManagerState = "AppDelegate.updateManagerStateObserver"
        static let toggleVietnamese = "AppDelegate.toggleObserver"
        static let shortcutChanged = "AppDelegate.shortcutObserver"
        static let appActivation = "AppDelegate.activationObserver"
        static let inputMethod = "AppDelegate.inputMethodObserver"
        static let settingsClose = "AppDelegate.settingsCloseObserver"
        static let settingsCleanup = "AppDelegate.settingsCleanupObserver"
        static let accessibilityRevoked = "AppDelegate.accessibilityRevokedObserver"
        static let showOnboarding = "AppDelegate.showOnboardingObserver"
        static let secureInput = "AppDelegate.secureInputObserver"
        static let inputSource = "AppDelegate.inputSourceObserver"
        static let hideFromDock = "AppDelegate.hideFromDockObserver"
    }
    
    var isEnabled: Bool {
        return SettingsManager.shared.isEnabled
    }

    private func applyActivationPolicyFromPreference() {
        // Use SettingsManager instead of direct UserDefaults access
        let hide = SettingsManager.shared.hideFromDock
        let policy: NSApplication.ActivationPolicy = hide ? .accessory : .regular

        // Delegate to coordinator to coalesce and apply outside layout passes
        ActivationPolicyCoordinator.shared.request(policy)
    }
    
    func applicationDidFinishLaunching(_ aNotification: Notification) {
        // Logging is disabled by default - can be enabled in Advanced Settings
        // This reduces memory footprint and improves performance
        #if DEBUG
        if Log.isEnabled {
            Log.info("GoxViet starting in DEBUG mode (logging enabled)")
        }
        #endif

        // Start checking for /tmp/goxviet_debug.log trigger file (every 5s)
        Log.startDebugTriggerCheck()
        
        // Disable automatic window restoration to avoid className errors
        UserDefaults.standard.register(defaults: ["NSQuitAlwaysKeepsWindows": false])

        // Initialize settings — must happen before InputManager is created
        SettingsManager.shared.initialize()

        // Initialize service singletons that depend on MainActor
        SoundFeedbackService.shared = SoundFeedbackService()

        // Create InputManager singleton on main actor (init has @MainActor dependencies).
        // Composition root: engine + settings collaborators are wired explicitly.
        InputManager.shared = InputManager(engine: DefaultKeyboardEngine(),
                                            settings: SettingsManager.shared)

        // Apply Dock visibility from user preference
        applyActivationPolicyFromPreference()

        // Show first-launch onboarding wizard if not yet completed
        if !SettingsManager.shared.hasCompletedOnboarding {
            showOnboarding()
        }

        // Create Status Bar Item first (before permission check)
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)

        // Install hidden SwiftUI host to capture openSettingsAction
        SettingsActionBridge.shared.installIfNeeded()
        
        updateStatusIcon()
        
        setupMenu()
        setupObservers()
        
        // Detect post-update launch: explicit flag OR version change since last run
        isPostUpdateLaunch = CommandLine.arguments.contains("--post-update")
        if !isPostUpdateLaunch {
            let currentVersion = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
            let lastVersion = UserDefaults.standard.string(forKey: SettingsKey.lastKnownVersion) ?? ""
            if !lastVersion.isEmpty && lastVersion != currentVersion {
                isPostUpdateLaunch = true
                Log.info("Version changed \(lastVersion) → \(currentVersion): treating as post-update launch")
            }
            UserDefaults.standard.set(currentVersion, forKey: SettingsKey.lastKnownVersion)
        }
        if isPostUpdateLaunch {
            Log.info("Post-update launch detected")
        }

        // Check and request Accessibility Permission
        // InputManager will only start if permission is granted
        // Delay slightly on post-update launches to let macOS TCC settle
        let delay: TimeInterval = (isPostUpdateLaunch || UserDefaults.standard.bool(forKey: SettingsKey.permissionGranted)) ? 1.5 : 0.0
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in
            self?.checkAccessibilityPermission()
        }

        // Start background update checks
        UpdateManager.shared.start()
        
        Log.info("Application launched successfully")
    }
    
    // Settings window is now managed by macOS Settings scene
    // Accessed via Cmd+, or "Settings..." menu item
    
    // MARK: - Accessibility Permission

    func checkAccessibilityPermission(retryCount: Int = 0) {
        // Check WITHOUT showing system prompt (no duplicate dialogs)
        let accessEnabled = AXIsProcessTrusted()

        if !accessEnabled {
            // On post-update launches macOS TCC may need a moment to recognise the
            // new binary as the previously-trusted app. Also retry patiently if the
            // user previously had permission (hadPermissionBefore) — covers manual
            // revocation/re-grant and update-triggered TCC resets.
            let hadPermissionBefore = UserDefaults.standard.bool(forKey: SettingsKey.permissionGranted)
            let shouldRetryPatiently = isPostUpdateLaunch || hadPermissionBefore
            let maxRetries = shouldRetryPatiently ? 8 : 0
            let retryInterval: TimeInterval = 0.75
            if retryCount < maxRetries {
                Log.info("Accessibility not yet granted, retrying (\(retryCount + 1)/\(maxRetries))…")
                DispatchQueue.main.asyncAfter(deadline: .now() + retryInterval) { [weak self] in
                    self?.checkAccessibilityPermission(retryCount: retryCount + 1)
                }
                return
            }

            Log.warning("Accessibility permission not granted")

            // Show only our custom alert (not system prompt)
            DispatchQueue.main.async { [weak self] in
                self?.showAccessibilityAlert()
            }
        } else {
            Log.info("Accessibility permission granted")

            UserDefaults.standard.set(true, forKey: SettingsKey.permissionGranted)

            // Start InputManager only after permission is confirmed
            InputManager.shared.start()
            SecureInputMonitor.shared.start()
        }
    }
    
    func onAccessibilityGranted() {
        // Ensure we're on main thread
        guard Thread.isMainThread else {
            DispatchQueue.main.async { [weak self] in
                self?.onAccessibilityGranted()
            }
            return
        }

        Log.info("Accessibility permission granted - starting InputManager")
        UserDefaults.standard.set(true, forKey: SettingsKey.permissionGranted)
        InputManager.shared.start()
        SecureInputMonitor.shared.start()
    }
    
    func showAccessibilityAlert() {
        // Reset flag
        permissionGrantedWhileModalActive = false
        
        isModalAlertActive = true
        
        let alert = NSAlert()
        if isPostUpdateLaunch {
            alert.messageText = "🔄 Re-enable Accessibility After Update"
            alert.informativeText = """
            GoxViet was just updated. macOS requires you to re-enable Accessibility permission for the new version.

            📝 Quick re-enable (takes ~10 seconds):

            1️⃣ Click "Open System Settings" below
            2️⃣ Find "GoxViet" in the list — toggle it OFF, then back ON
            3️⃣ That's it! Permission will be auto-detected

            ⚠️ If GoxViet is not in the list, click + to add it.
            """
        } else {
            alert.messageText = "🔐 Accessibility Permission Required"
            alert.informativeText = """
            GoxViet needs Accessibility permission to capture keyboard input for Vietnamese typing.
            📝 Quick Setup (one-time only):

            1️⃣ Click "Open System Settings" below
            2️⃣ Find "GoxViet" in the list and toggle it ON
            3️⃣ That's it! Permission will be auto-detected

            💡 The permission is remembered - you won't need to do this again after rebuilding the app.

            ⚠️ If GoxViet is not in the list:
               • Click the + button to add it manually
               • Or drag GoxViet.app into the list
            """
        }
        alert.alertStyle = .warning
        alert.addButton(withTitle: "Open System Settings")
        alert.addButton(withTitle: "Quit")
        
        // Add accessory view with status indicator
        let statusLabel = NSTextField(labelWithString: "⏳ Waiting for permission... (auto-detecting)")
        statusLabel.font = NSFont.systemFont(ofSize: 11)
        statusLabel.textColor = .secondaryLabelColor
        alert.accessoryView = statusLabel
        
        let response = alert.runModal()
        
        isModalAlertActive = false
        
        // Check if permission was granted while modal was showing
        if permissionGrantedWhileModalActive {
            Log.info("Permission was granted while modal was active - starting InputManager")
            onAccessibilityGranted()
            return
        }
        
        switch response {
        case .alertFirstButtonReturn:
            // Open System Settings - Privacy & Security > Accessibility
            let prefpaneUrl = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")!
            NSWorkspace.shared.open(prefpaneUrl)
            
            // Auto-detect on next activation (didBecomeActiveNotification) or via the retry below
            Log.info("Opened System Settings, waiting for user to grant permission...")
            
            // Check again after a delay in case user already granted permission
            DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) { [weak self] in
                self?.checkAndShowAlertIfNeeded()
            }
            
        case .alertSecondButtonReturn:
            // Quit
            NSApplication.shared.terminate(self)
            
        default:
            break
        }
    }
    
    func checkAndShowAlertIfNeeded() {
        let accessEnabled = AXIsProcessTrusted()
        if accessEnabled {
            onAccessibilityGranted()
        } else {
            // Show alert again if permission still not granted
            showAccessibilityAlert()
        }
    }
    
    func recheckAccessibilityPermission() {
        let accessEnabled = AXIsProcessTrusted()
        
        if !accessEnabled {
            Log.warning("Accessibility permission still not granted - showing alert again")
            
            // Delay before showing alert again to give user time
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
                self?.showAccessibilityAlert()
            }
        } else {
            onAccessibilityGranted()
        }
    }
    
    func setupMenu() {
        NSLog("[GoxViet] setupMenu() called")
        let menu = NSMenu()
        // Custom-view items are auto-disabled by NSMenu validation; keep the header clickable.
        menu.autoenablesItems = false

        // Header: logo, name, subtitle, toggle. Toggle uses the same write path as the menu item.
        let headerItem = NSMenuItem()
        headerItem.isEnabled = true
        let headerView = NSHostingView(rootView: MenuBarHeaderView { [weak self] enabled in
            self?.handleToggleChanged(enabled)
        })
        headerView.frame = NSRect(x: 0, y: 0, width: MenuBarHeaderView.width, height: 48)
        headerItem.view = headerView
        menu.addItem(headerItem)
        menu.addItem(NSMenuItem.separator())
        
        // Vietnamese Input Toggle - using menu item with checkmark
        let toggleItem = NSMenuItem(
            title: "Vietnamese Input",
            action: #selector(toggleVietnamese),
            keyEquivalent: ""
        )
        toggleItem.tag = 100
        toggleItem.target = self
        menu.addItem(toggleItem)
        
        menu.addItem(NSMenuItem.separator())

        // Input Method Selection
        let telexItem = NSMenuItem(title: "Input Method: Telex", action: #selector(selectTelex), keyEquivalent: "")
        telexItem.tag = 200
        menu.addItem(telexItem)

        let vniItem = NSMenuItem(title: "Input Method: VNI", action: #selector(selectVNI), keyEquivalent: "")
        vniItem.tag = 201
        menu.addItem(vniItem)
        
        menu.addItem(NSMenuItem.separator())
        
        // Software update: becomes "Restart to Update" once a download is waiting
        let updateItem = NSMenuItem(
            title: "Check for Updates…",
            action: #selector(checkForUpdatesMenuItem),
            keyEquivalent: ""
        )
        updateItem.tag = 300
        updateItem.target = self
        menu.addItem(updateItem)
        
        menu.addItem(NSMenuItem.separator())
        
        // Settings - opens macOS standard Settings window
        let settingsMenuItem = NSMenuItem(
            title: "Settings...",
            action: #selector(AppDelegate.openSettings),
            keyEquivalent: ","
        )
        settingsMenuItem.target = self
        NSLog("[GoxViet] Added Settings menu item")
        menu.addItem(settingsMenuItem)

        // About - opens the About tab of Settings
        let aboutItem = NSMenuItem(
            title: "Giới thiệu",
            action: #selector(showAbout),
            keyEquivalent: ""
        )
        aboutItem.target = self
        menu.addItem(aboutItem)

        // Quit
        menu.addItem(NSMenuItem.separator())
        menu.addItem(NSMenuItem(
            title: "Quit",
            action: #selector(quitApp),
            keyEquivalent: "q"
        ))
        
        statusItem.menu = menu
        
        // Update all menu states
        updateMenuStates()
    }
    
    func updateMenuStates() {
        DispatchQueue.main.async { [weak self] in
            guard let self = self, let menu = self.statusItem.menu else { return }
            
            // Update Vietnamese Input state
            if let toggleItem = menu.item(withTag: 100) {
                toggleItem.state = SettingsManager.shared.isEnabled ? .on : .off
            }
            
            // Update Input Method state
            let currentMethod = SettingsManager.shared.inputMethod
            if let telexItem = menu.item(withTag: 200) {
                telexItem.state = (currentMethod == 0) ? .on : .off
            }
            if let vniItem = menu.item(withTag: 201) {
                vniItem.state = (currentMethod == 1) ? .on : .off
            }
            
            // Update item reflects the update state
            if let updateItem = menu.item(withTag: 300) {
                switch UpdateManager.shared.state {
                case .readyToInstall:
                    updateItem.title = "Restart to Update"
                    updateItem.isEnabled = true
                case .installing:
                    updateItem.title = "Installing Update…"
                    updateItem.isEnabled = false
                default:
                    updateItem.title = "Check for Updates…"
                    updateItem.isEnabled = true
                }
            }
        }
    }


    
    // MARK: - Onboarding

    private func showOnboarding() {
        let view = OnboardingView {
            LaunchAtLoginManager.shared.applyAutoEnableIfNeeded()
            self.onboardingWindow?.close()
            self.onboardingWindow = nil
        }
        let controller = NSHostingController(rootView: view)
        let window = NSWindow(contentViewController: controller)
        window.title = "Chào mừng"
        window.styleMask = [.titled, .closable]
        window.center()
        window.makeKeyAndOrderFront(nil)
        self.onboardingWindow = window
    }

    // MARK: - Settings Window

    @objc func openSettings() {
        // Prevent opening settings during termination
        guard !isTerminating else {
            Log.warning("Cannot open settings - application is terminating")
            return
        }
        
        NSLog("[GoxViet] openSettings() called")

        // Always elevate to regular to show Settings and bring it forward
        ActivationPolicyCoordinator.shared.request(.regular)
        NSApp.activate(ignoringOtherApps: true)

        registerSettingsCloseObserverForSystemSettings()

        // Prefer SwiftUI openSettingsAction when available
        if SettingsActionBridge.shared.open() {
            NSLog("[GoxViet] openSettingsAction handled")
            focusSettingsWindow()
            return
        }

        // The captured action is nil until the hidden installer view appears, which is
        // possible in the first moments after launch. The legacy responder selector is
        // the only other way to reach the SwiftUI Settings scene.
        NSLog("[GoxViet] openSettingsAction unavailable, asking Settings scene directly")
        let handled = NSApp.sendAction(Selector(("showSettingsWindow:")), to: nil, from: nil)
        if !handled {
            Log.error("Could not open Settings: openSettingsAction unavailable and showSettingsWindow: was not handled")
            NSLog("[GoxViet] Settings could not be opened")
        }

        focusSettingsWindow()
    }

    @objc func showAbout() {
        guard !isTerminating else { return }
        SettingsTabSelection.shared.tab = 4
        openSettings()
    }

    /// Ensure Settings window is key and visible after being opened.
    private func focusSettingsWindow() {
        // Multiple attempts with increasing delays to catch Settings window
        for delay in [0.1, 0.2, 0.3] {
            DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
                ActivationPolicyCoordinator.shared.request(.regular)
                NSApp.activate(ignoringOtherApps: true)
                
                if let window = NSApplication.shared.windows.first(where: { window in
                    window.title == "Settings" || 
                    window.className.contains("Settings") ||
                    window.identifier?.rawValue.contains("settings") ?? false
                }) {
                    NSLog("[GoxViet] Found Settings window at delay \(delay), bringing to front")
                    window.level = .floating
                    window.makeKeyAndOrderFront(nil)
                    window.orderFrontRegardless()
                    NSApp.activate(ignoringOtherApps: true)
                    window.level = .normal
                }
            }
        }
    }

    /// Restore Dock visibility to user preference when system Settings window closes.
    private func registerSettingsCloseObserverForSystemSettings() {
        ResourceManager.shared.unregister(observerIdentifier: ObserverKey.settingsClose, center: notificationCenter)

        let observer = notificationCenter.addObserver(
            forName: NSWindow.willCloseNotification,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            Task { @MainActor [weak self] in
                guard let self = self else { return }
                // Restore Dock policy whenever any window closes; we will check if a Settings window remains.
                self.restoreDockPolicyIfNoSettingsWindow()
                ResourceManager.shared.unregister(observerIdentifier: ObserverKey.settingsClose, center: self.notificationCenter)
            }
        }

        ResourceManager.shared.register(observer: observer, identifier: ObserverKey.settingsClose, center: notificationCenter)
    }

    /// Apply user preference for Dock visibility when no Settings window remains.
    private func restoreDockPolicyIfNoSettingsWindow() {
        // Delay check to allow window to fully close
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) {
            let hasSettingsWindow = NSApplication.shared.windows.contains { window in
                if window.isVisible == false { return false }
                let identifierMatch = window.identifier?.rawValue.lowercased().contains("settings") ?? false
                return identifierMatch || window.className.contains("Settings") || window.title == "Settings"
            }

            guard !hasSettingsWindow else { return }

            // Read current user preference (may have been changed in Settings UI)
            let hideFromDock = SettingsManager.shared.hideFromDock
            let policy: NSApplication.ActivationPolicy = hideFromDock ? .accessory : .regular
            
            NSLog("[GoxViet] Restoring Dock policy: hideFromDock=\(hideFromDock), policy=\(policy == .accessory ? "accessory" : "regular")")
            
            ActivationPolicyCoordinator.shared.request(policy)
        }
    }
    
    func setupObservers() {
        // Clear any existing observers first to prevent duplicates
        cleanupObservers()
        
        // Listen for IME state changes
        let stateToken = notificationCenter.addObserver(
            forName: .imeStateChanged,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.updateStatusIcon()
                self?.updateMenuStates()
            }
        }
        ResourceManager.shared.register(observer: stateToken, identifier: ObserverKey.imeState, center: notificationCenter)

        // Listen for update lifecycle changes (menu item title/enabled state)
        let updateManagerToken = notificationCenter.addObserver(
            forName: .updateStateChanged,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.updateMenuStates()
            }
        }
        ResourceManager.shared.register(observer: updateManagerToken, identifier: ObserverKey.updateManagerState, center: notificationCenter)
        
        // Listen for toggle requests
        let toggleToken = notificationCenter.addObserver(
            forName: .toggleVietnamese,
            object: nil,
            queue: .main
        ) { [weak self] notification in
            guard notification.object as? Bool != nil else { return }
            Task { @MainActor [weak self] in
                self?.updateStatusIcon()
                self?.updateMenuStates()
            }
        }
        ResourceManager.shared.register(observer: toggleToken, identifier: ObserverKey.toggleVietnamese, center: notificationCenter)
        
        // Listen for shortcut changes
        let shortcutToken = notificationCenter.addObserver(
            forName: NSNotification.Name("shortcutChanged"),
            object: nil,
            queue: .main
        ) { _ in
            Task { @MainActor in
                // Shortcut display is only in Settings, no menu update needed
                Log.info("Shortcut changed")
            }
        }
        ResourceManager.shared.register(observer: shortcutToken, identifier: ObserverKey.shortcutChanged, center: notificationCenter)

        // Listen for input method changes
        let inputMethodToken = notificationCenter.addObserver(
            forName: .inputMethodChanged,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.updateMenuStates()
            }
        }
        ResourceManager.shared.register(observer: inputMethodToken, identifier: ObserverKey.inputMethod, center: notificationCenter)
        
        // Listen for app becoming active (detect permission changes)
        let activateToken = notificationCenter.addObserver(
            forName: NSApplication.didBecomeActiveNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.checkPermissionOnActivate()
            }
        }
        ResourceManager.shared.register(observer: activateToken, identifier: ObserverKey.appActivation, center: notificationCenter)
        
        // Listen for settings window cleanup notification
        let cleanupToken = notificationCenter.addObserver(
            forName: NSNotification.Name("settingsWindowCleanup"),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.handleSettingsWindowCleanup()
            }
        }
        ResourceManager.shared.register(observer: cleanupToken, identifier: ObserverKey.settingsCleanup, center: notificationCenter)

        // Listen for CGEventTap being disabled by accessibility revocation
        let revokedToken = notificationCenter.addObserver(
            forName: .accessibilityPermissionRevoked,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                guard let self = self else { return }
                Log.warning("Accessibility permission revoked — prompting user to re-grant")
                // Mark as post-update so the alert message instructs toggle OFF/ON
                self.isPostUpdateLaunch = true
                self.checkAccessibilityPermission()
            }
        }
        ResourceManager.shared.register(observer: revokedToken, identifier: ObserverKey.accessibilityRevoked, center: notificationCenter)

        // Listen for onboarding replay requests from Settings
        let onboardingToken = notificationCenter.addObserver(
            forName: Notification.Name("ShowOnboarding"),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.showOnboarding()
            }
        }
        ResourceManager.shared.register(observer: onboardingToken, identifier: ObserverKey.showOnboarding, center: notificationCenter)

        // Listen for Secure Input transitions (engine paused by the system)
        let secureInputToken = notificationCenter.addObserver(
            forName: .secureInputChanged,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.updateStatusIcon()
            }
        }
        ResourceManager.shared.register(observer: secureInputToken, identifier: ObserverKey.secureInput, center: notificationCenter)

        // Listen for macOS input source changes (menu bar keyboard character)
        let inputSourceToken = notificationCenter.addObserver(
            forName: .inputSourceChanged,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.updateStatusIcon()
            }
        }
        ResourceManager.shared.register(observer: inputSourceToken, identifier: ObserverKey.inputSource, center: notificationCenter)

        // Listen for Dock visibility preference changes (apply policy immediately)
        let hideFromDockToken = notificationCenter.addObserver(
            forName: NSNotification.Name("hideFromDockChanged"),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.applyActivationPolicyFromPreference()
            }
        }
        ResourceManager.shared.register(observer: hideFromDockToken, identifier: ObserverKey.hideFromDock, center: notificationCenter)

    }
    
    private func cleanupObservers() {
        let identifiers = [
            ObserverKey.imeState,
            ObserverKey.updateManagerState,
            ObserverKey.toggleVietnamese,
            ObserverKey.shortcutChanged,
            ObserverKey.appActivation,
            ObserverKey.inputMethod,
            ObserverKey.settingsClose,
            ObserverKey.settingsCleanup,
            ObserverKey.accessibilityRevoked,
            ObserverKey.showOnboarding,
            ObserverKey.secureInput,
            ObserverKey.inputSource,
            ObserverKey.hideFromDock
        ]
        identifiers.forEach { identifier in
            ResourceManager.shared.unregister(observerIdentifier: identifier, center: notificationCenter)
        }
    }
    
    deinit {}
    
    /// Action for an activation-time accessibility permission refresh (spec §6.2).
    /// Replaces the former 1-second `AXIsProcessTrusted()` polling timer: the refresh
    /// now runs from `didBecomeActiveNotification`, i.e. right when the user returns
    /// from System Settings after granting the permission.
    enum PermissionRefreshAction: Equatable {
        case none           // not granted, or InputManager already running
        case deferToModal   // granted while the permission alert is open — flag it
        case grant          // granted and idle — run the grant flow
    }

    static func permissionRefreshAction(
        granted: Bool,
        isModalActive: Bool,
        isInputManagerRunning: Bool
    ) -> PermissionRefreshAction {
        guard granted else { return .none }
        if isModalActive { return .deferToModal }
        return isInputManagerRunning ? .none : .grant
    }

    func checkPermissionOnActivate() {
        switch AppDelegate.permissionRefreshAction(
            granted: AXIsProcessTrusted(),
            isModalActive: isModalAlertActive,
            isInputManagerRunning: InputManager.shared.isRunning
        ) {
        case .none:
            break
        case .deferToModal:
            permissionGrantedWhileModalActive = true
            Log.info("Permission granted while modal active - will handle after modal closes")
        case .grant:
            onAccessibilityGranted()
        }
    }
    
    func updateStatusIcon() {
        if let button = statusItem.button {
            if let keyboard = InputSourceMonitor.shared.menuBarDisplay {
                button.title = keyboard
                button.toolTip = "Bàn phím: \(keyboard)"
            } else {
                button.title = isEnabled ? "VI" : "EN"
                button.toolTip = isEnabled ? "Gõ Việt (Enabled)" : "Gõ Việt (Disabled)"
            }
        }
        applySecureInputIcon()
    }

    /// Lock overlay for Secure Input. Kept separate so menu-header work preserves it:
    /// call this after any title/header update.
    private func applySecureInputIcon() {
        guard let button = statusItem.button else { return }
        let monitor = SecureInputMonitor.shared
        if monitor.isBlocked {
            button.title = ""
            button.image = NSImage(systemSymbolName: "lock.fill", accessibilityDescription: "Secure Input")
            button.imagePosition = .imageOnly
            button.toolTip = "Tạm dừng · Secure Input (\(monitor.holderName ?? "?"))"
        } else {
            button.image = nil
            button.imagePosition = .noImage
        }
    }
    
    // MARK: - Toggle Handlers
    
    func handleToggleChanged(_ newState: Bool) {
        InputManager.shared.setEnabled(newState)
        updateStatusIcon()
        updateMenuStates()
        
        Log.info("Toggle Vietnamese: \(newState ? "ON" : "OFF")")
    }
    
    // MARK: - Menu Actions
    
    @objc func checkForUpdatesMenuItem() {
        guard !isTerminating else { return }
        
        if case .readyToInstall = UpdateManager.shared.state {
            UpdateManager.shared.installPendingUpdate()
        } else {
            UpdateManager.shared.checkForUpdatesManually()
        }
    }
    
    @objc func toggleVietnamese(_ sender: Any?) {
        // Prevent actions during termination
        guard !isTerminating else { return }
        
        // Toggle state
        let newState = !SettingsManager.shared.isEnabled
        handleToggleChanged(newState)
    }
    
    @objc func selectTelex() {
        guard !isTerminating else { return }
        
        SettingsManager.shared.setInputMethod(0)
        InputManager.shared.setInputMethod(0)
        updateMenuStates()
        Log.info("Input method: Telex (selected from Menu)")
    }
    
    @objc func selectVNI() {
        guard !isTerminating else { return }
        
        SettingsManager.shared.setInputMethod(1)
        InputManager.shared.setInputMethod(1)
        updateMenuStates()
        Log.info("Input method: VNI (selected from Menu)")
    }
    
    @objc func selectModernTone() {
        InputManager.shared.setModernToneStyle(true)
        Log.info("Tone style: Modern (changed in Settings)")
    }
    
    @objc func selectOldTone() {
        InputManager.shared.setModernToneStyle(false)
        Log.info("Tone style: Traditional (changed in Settings)")
    }
    
//    @objc func checkForUpdates() {
//        // Open Settings window to About tab where update UI is now located
//        openSettings()
//        // Update check is auto-triggered when About tab appears
//    }
    
//    @objc func showAbout() {
//        let shortcut = InputManager.shared.getCurrentShortcut()
//        let alert = NSAlert()
//        alert.messageText = "GoxViet - Gõ Việt"
//        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "?"
//        let build = Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "?"
//        alert.informativeText = """
//        A high-performance Vietnamese IME powered by Rust.
//
//        Version: \(version) (Build \(build))
//
//        Features:
//        • Native macOS integration via Accessibility API
//        • Ultra-low latency input processing (< 5ms)
//        • Smart text injection (app-aware)
//        • Per-app Vietnamese mode memory
//        • Telex and VNI input methods
//        • Modern and traditional tone styles
//
//        Toggle Shortcut: \(shortcut.displayString)
//        (Use \(shortcut.displayString) to switch between Gõ Việt and English)
//
//        Built with ❤️ using Rust + Swift
//        """
//        alert.alertStyle = .informational
//        alert.addButton(withTitle: "OK")
//        alert.runModal()
//    }
    
    @objc func quitApp() {
        // Prevent double termination
        guard !isTerminating else { return }
        
        isTerminating = true
        Log.info("Application quitting via menu")
        
        // Stop input processing immediately
        InputManager.shared.stop()
        
        // Remove menu to prevent further interactions
        statusItem.menu = nil
        
        // Request termination
        NSApplication.shared.terminate(self)
    }
    
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        Log.info("Termination approved")
        return .terminateNow
    }
    
    func applicationWillTerminate(_ aNotification: Notification) {
        Log.info("Application terminating - starting cleanup...")
        
        // Set termination flag to prevent new operations
        isTerminating = true
        
        // Stop event tap immediately to prevent new keyboard events
        InputManager.shared.stop()
        SecureInputMonitor.shared.stop()

        // Flush any debounced UserDefaults writes so no settings are lost on quit
        SettingsManager.shared.flushPendingSaves()

        // Cancel all pending operations
        NSObject.cancelPreviousPerformRequests(withTarget: self)
        
        // Close all windows
        NSApp.windows.forEach { window in
            window.close()
        }
        
        // Remove status item immediately
        if let item = statusItem {
            NSStatusBar.system.removeStatusItem(item)
            statusItem = nil
        }
        
        // Stop all managers
        UpdateManager.shared.stop()
        
        // Cleanup observers
        cleanupObservers()
        
        // Cleanup ResourceManager
        ResourceManager.shared.cleanup()
        
        // Cleanup SettingsManager
        SettingsManager.shared.cleanup()
        
        // Force release of any remaining objects
        autoreleasepool {
            // Additional cleanup in autorelease pool
        }
        
        Log.info("Application cleanup completed - ready to terminate")
    }
    
    // MARK: - Application Lifecycle

    func applicationDidBecomeActive(_ notification: Notification) {
        // The user may have changed the login item in System Settings; reflect it, never re-register.
        LaunchAtLoginManager.shared.refreshStatus()
    }
    
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        // When user clicks app icon, open Settings window
        openSettings()
        return false
    }
    
    // MARK: - Memory Cleanup Handler
    
    @objc private func handleSettingsWindowCleanup() {
        // Clear SettingsManager caches when settings window closes
        SettingsManager.shared.clearCaches()
        
        // Force autorelease pool
        autoreleasepool {
            // Additional cleanup
        }
        
        // Log memory after cleanup
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
            _ = self // suppress unused warning
            #if DEBUG
            NSLog("[GoxViet] Settings cleanup complete")
            #endif
        }
    }
}

