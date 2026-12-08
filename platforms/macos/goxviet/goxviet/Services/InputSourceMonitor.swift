//
//  InputSourceMonitor.swift
//  GoxViet
//
//  Monitors keyboard input source changes to automatically disable Vietnamese typing
//  when non-Latin input sources (Japanese, Korean, Chinese, etc.) are active.
//
//  This prevents unintended Vietnamese transformations when typing in other languages.
//

import Foundation
import Carbon
import Cocoa

/// Monitors keyboard input source changes and automatically disables Vietnamese typing
/// when non-Latin input methods are active (e.g., Japanese, Korean, Chinese)
class InputSourceMonitor: LifecycleManaged {
    static let shared = InputSourceMonitor()
    
    // MARK: - Properties
    
    /// Whether the monitor is currently running
    private(set) var isRunning: Bool = false
    
    /// Whether Vietnamese input is temporarily disabled due to non-Latin input source
    private(set) var isTemporarilyDisabled: Bool = false
    
    /// The state before temporary disable (to restore when switching back to Latin)
    private var stateBeforeDisable: Bool = true
    
    /// Current input source ID
    private(set) var currentInputSourceId: String?
    
    /// Character shown on the menu bar for supported non-Vietnamese keyboards.
    /// Nil for Latin sources, where the status menu keeps showing VI/EN.
    private(set) var menuBarDisplay: String?
    
    // MARK: - Input Source Categories
    
    /// Input source IDs that should trigger auto-disable
    /// These are non-Latin IME systems where Vietnamese typing would interfere
    private static let nonLatinInputSourcePrefixes: [String] = [
        // Japanese
        "com.apple.inputmethod.Kotoeri",
        "com.apple.inputmethod.Japanese",
        "jp.sourceforge.inputmethod.aquaskk",
        "com.google.inputmethod.Japanese",
        
        // Korean
        "com.apple.inputmethod.Korean",
        "com.apple.keylayout.2SetKorean",
        "com.apple.keylayout.3SetKorean",
        "com.apple.keylayout.390Sebulshik",
        "com.apple.keylayout.GongjinCheongRomaja",
        
        // Chinese (Simplified)
        "com.apple.inputmethod.SCIM",
        "com.apple.inputmethod.Pinyin",
        "com.apple.inputmethod.ChinaHandwriting",
        "com.sogou.inputmethod",
        "com.baidu.inputmethod",
        "com.iflytek.inputmethod",
        "com.tencent.inputmethod.QQInput",
        
        // Chinese (Traditional)
        "com.apple.inputmethod.TCIM",
        "com.apple.inputmethod.Zhuyin",
        "com.apple.inputmethod.Cangjie",
        "com.apple.inputmethod.TraditionalChinese",
        
        // Thai
        "com.apple.keylayout.Thai",
        "com.apple.inputmethod.Thai",
        
        // Arabic
        "com.apple.keylayout.Arabic",
        "com.apple.inputmethod.Arabic",
        
        // Hebrew
        "com.apple.keylayout.Hebrew",
        
        // Russian and Cyrillic
        "com.apple.keylayout.Russian",
        "com.apple.keylayout.Ukrainian",
        "com.apple.keylayout.Bulgarian",
        
        // Greek
        "com.apple.keylayout.Greek",
        
        // Hindi and Indic
        "com.apple.keylayout.Devanagari",
        "com.apple.inputmethod.Hindi",
        "com.apple.inputmethod.Tamil",
        "com.apple.inputmethod.Telugu",
        "com.apple.inputmethod.Kannada",
        "com.apple.inputmethod.Malayalam",
        "com.apple.inputmethod.Gujarati",
        "com.apple.inputmethod.Punjabi",
        "com.apple.inputmethod.Bengali",
        
        // Other non-Latin
        "com.apple.inputmethod.Georgian",
        "com.apple.inputmethod.Armenian"
    ]
    
    /// Input source IDs that are Latin-based and should NOT trigger auto-disable
    /// When switching to these, Vietnamese will be re-enabled (restored to previous state)
    private static let latinInputSourcePrefixes: [String] = [
        "com.apple.keylayout.ABC",
        "com.apple.keylayout.US",
        "com.apple.keylayout.USExtended",
        "com.apple.keylayout.USInternational",
        "com.apple.keylayout.British",
        "com.apple.keylayout.Australian",
        "com.apple.keylayout.Canadian",
        "com.apple.keylayout.Irish",
        "com.apple.keylayout.French",
        "com.apple.keylayout.German",
        "com.apple.keylayout.Spanish",
        "com.apple.keylayout.Italian",
        "com.apple.keylayout.Portuguese",
        "com.apple.keylayout.Dutch",
        "com.apple.keylayout.Swedish",
        "com.apple.keylayout.Norwegian",
        "com.apple.keylayout.Danish",
        "com.apple.keylayout.Finnish",
        "com.apple.keylayout.Polish",
        "com.apple.keylayout.Czech",
        "com.apple.keylayout.Slovak",
        "com.apple.keylayout.Hungarian",
        "com.apple.keylayout.Romanian",
        "com.apple.keylayout.Croatian",
        "com.apple.keylayout.Slovenian",
        "com.apple.keylayout.Turkish",
        "com.apple.keylayout.Estonian",
        "com.apple.keylayout.Latvian",
        "com.apple.keylayout.Lithuanian",
        "com.apple.keylayout.Vietnamese",
        "com.apple.keylayout.VietnameseSimpleTelex",
        // Generic Latin
        "com.apple.keylayout"
    ]
    
    // MARK: - Initialization
    
    nonisolated private init() {}
    
    deinit {}
    
    // MARK: - Lifecycle
    
    /// Start monitoring input source changes
    func start() {
        guard !isRunning else {
            Log.info("InputSourceMonitor already running")
            return
        }
        
        // Get initial input source
        updateCurrentInputSource()
        applyInitialInputSource(currentInputSourceId)
        NotificationCenter.default.post(name: .inputSourceChanged, object: nil)
        
        // Register for input source change notifications
        // Using DistributedNotificationCenter to receive system-wide notifications
        let observer = DistributedNotificationCenter.default().addObserver(
            forName: NSNotification.Name(kTISNotifySelectedKeyboardInputSourceChanged as String),
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.handleInputSourceChanged()
            }
        }
        
        // Register with ResourceManager for automatic cleanup
        // Note: DistributedNotificationCenter is a subclass of NotificationCenter
        ResourceManager.shared.register(
            observer: observer,
            identifier: "InputSourceMonitor.inputSourceObserver",
            center: DistributedNotificationCenter.default()
        )
        
        isRunning = true
        Log.info("InputSourceMonitor started (current: \(currentInputSourceId ?? "unknown"))")
    }
    
    /// Stop monitoring input source changes
    func stop() {
        guard isRunning else {
            return
        }
        
        // Unregister observer via ResourceManager
        ResourceManager.shared.unregister(
            observerIdentifier: "InputSourceMonitor.inputSourceObserver",
            center: DistributedNotificationCenter.default()
        )
        
        // Restore state if temporarily disabled
        if isTemporarilyDisabled {
            restoreState()
        }
        
        isRunning = false
        currentInputSourceId = nil
        Log.info("InputSourceMonitor stopped")
    }
    
    // MARK: - Input Source Detection
    
    /// Update the current input source ID and its menu bar character
    private func updateCurrentInputSource() {
        guard let inputSource = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue() else {
            Log.warning("Failed to get current keyboard input source")
            return
        }
        
        if let inputSourceIdPtr = TISGetInputSourceProperty(inputSource, kTISPropertyInputSourceID) {
            let inputSourceId = Unmanaged<CFString>.fromOpaque(inputSourceIdPtr).takeUnretainedValue() as String
            currentInputSourceId = inputSourceId
            let language = TISGetInputSourceProperty(inputSource, kTISPropertyInputSourceLanguages)
                .flatMap { Unmanaged<CFArray>.fromOpaque($0).takeUnretainedValue() as? [String] }?
                .first
            menuBarDisplay = Self.menuBarDisplay(inputSourceId: inputSourceId, language: language)
        }
    }
    
    /// Character for the menu bar: Japanese, Korean, Thai and Spanish keyboards.
    /// Nil for Latin sources, which keep the VI/EN indicator.
    static func menuBarDisplay(inputSourceId: String?, language: String?) -> String? {
        let id = inputSourceId ?? ""
        if id.contains("Katakana") || id.contains("HalfWidthKana") {
            return "ア"
        }
        if id.contains("Korean") || id.contains("Hangul") {
            return "한"
        }
        if id.contains("Thai") {
            return "ก"
        }
        if id.contains("Spanish") {
            return "ñ"
        }
        
        let base = (language ?? "").split(separator: "-").first.map(String.init) ?? ""
        switch base {
        case "ja": return "あ"
        case "ko": return "한"
        case "th": return "ก"
        case "es": return "ñ"
        default: return nil
        }
    }
    
    /// Handle input source change notification
    private func handleInputSourceChanged() {
        let previousInputSourceId = currentInputSourceId
        updateCurrentInputSource()
        
        guard let inputSourceId = currentInputSourceId else {
            return
        }
        
        // Only log if actually changed
        guard inputSourceId != previousInputSourceId else {
            return
        }
        
        Log.info("Input source changed: \(inputSourceId)")
        
        applyInputSourceChange(to: inputSourceId)
        NotificationCenter.default.post(name: .inputSourceChanged, object: nil)
    }
    
    /// Apply the source found at launch (or at re-enable).
    /// Only Unicode Hex Input is acted on: launching while hex is selected must
    /// disable immediately, while other initial sources keep their existing behavior.
    /// Internal so tests can exercise it without controlling the system source.
    func applyInitialInputSource(_ sourceID: String?) {
        if Self.isUnicodeHexInput(sourceID), !isTemporarilyDisabled {
            temporarilyDisable()
        }
    }
    
    /// Apply the state rules for a new input source.
    /// Internal so tests can drive transitions without a live TIS switch.
    func applyInputSourceChange(to inputSourceId: String) {
        // Unicode Hex Input makes the IME inoperable, so it disables unconditionally.
        if Self.isUnicodeHexInput(inputSourceId) {
            if !isTemporarilyDisabled {
                temporarilyDisable()
            }
            return
        }
        
        // Check if auto-disable is enabled. This also gates the restore on
        // leaving Unicode Hex: with auto-restore off the user re-enables manually.
        guard SettingsManager.shared.autoDisableForNonLatin else {
            return
        }
        
        // Check if this is a non-Latin input source
        if isNonLatinInputSource(inputSourceId) {
            // Non-Latin input source detected - disable Vietnamese temporarily
            if !isTemporarilyDisabled {
                temporarilyDisable()
            }
        } else if isLatinInputSource(inputSourceId) {
            // Latin input source detected - restore Vietnamese if was temporarily disabled
            if isTemporarilyDisabled {
                restoreState()
            }
        }
        // Note: If input source is neither explicitly non-Latin nor Latin, 
        // we keep the current state (conservative approach)
    }
    
    /// Check if the input source is a non-Latin IME
    private func isNonLatinInputSource(_ inputSourceId: String) -> Bool {
        return Self.nonLatinInputSourcePrefixes.contains { prefix in
            inputSourceId.hasPrefix(prefix)
        }
    }
    
    /// True when the source is Unicode Hex Input (hex code point entry must bypass the IME)
    static func isUnicodeHexInput(_ sourceID: String?) -> Bool {
        sourceID == "com.apple.keylayout.UnicodeHexInput"
    }
    
    /// Check if the input source is Latin-based
    func isLatinInputSource(_ inputSourceId: String) -> Bool {
        // Special case: generic keylayout without specific language is usually Latin
        if inputSourceId.hasPrefix("com.apple.keylayout.") {
            // If not in non-Latin list, assume Latin
            return !isNonLatinInputSource(inputSourceId)
        }
        
        return Self.latinInputSourcePrefixes.contains { prefix in
            inputSourceId.hasPrefix(prefix)
        }
    }
    
    // MARK: - State Management
    
    /// Temporarily disable Vietnamese input
    func temporarilyDisable() {
        // Save current state
        stateBeforeDisable = SettingsManager.shared.isEnabled
        
        // Only disable if currently enabled
        if stateBeforeDisable {
            isTemporarilyDisabled = true
            
            // Update Rust engine but don't change SettingsManager.isEnabled
            // This way the menu bar icon still shows the "intended" state
            ime_enabled_v2(false)
            
            // Clear buffer
            ime_clear_v2()
            
            Log.info("Vietnamese input temporarily disabled (non-Latin input source active)")
            
            // Post notification for UI update - defer to avoid layout recursion
            DispatchQueue.main.async {
                NotificationCenter.default.post(
                    name: .inputSourceAutoDisabled,
                    object: self.currentInputSourceId
                )
            }
        }
    }
    
    /// Restore Vietnamese input state
    func restoreState() {
        guard isTemporarilyDisabled else {
            return
        }
        
        isTemporarilyDisabled = false
        
        // Restore the state that was active before temporary disable
        ime_enabled_v2(stateBeforeDisable)
        
        Log.info("Vietnamese input restored (Latin input source active)")
        
        // Post notification for UI update - defer to avoid layout recursion
        DispatchQueue.main.async {
            NotificationCenter.default.post(
                name: .inputSourceAutoRestored,
                object: nil
            )
        }
    }
    
    // MARK: - Public API
    
    /// Check if Vietnamese processing should be skipped
    /// This is called by InputManager to determine if key processing should happen
    func shouldSkipVietnameseProcessing() -> Bool {
        // Only skip if auto-disable is enabled AND currently temporarily disabled
        return SettingsManager.shared.autoDisableForNonLatin && isTemporarilyDisabled
    }
    
    /// Get display name for current input source
    func getCurrentInputSourceDisplayName() -> String? {
        guard let inputSource = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue() else {
            return nil
        }
        
        if let namePtr = TISGetInputSourceProperty(inputSource, kTISPropertyLocalizedName) {
            return Unmanaged<CFString>.fromOpaque(namePtr).takeUnretainedValue() as String
        }
        
        return currentInputSourceId
    }
    
    /// Force refresh the current state
    func refresh() {
        updateCurrentInputSource()
        guard let inputSourceId = currentInputSourceId else {
            return
        }
        // The change check in handleInputSourceChanged() compares against the ID it
        // just overwrote, so re-apply directly instead.
        applyInputSourceChange(to: inputSourceId)
    }
}

// MARK: - Notification Names

extension Notification.Name {
    /// Posted when Vietnamese input is automatically disabled due to non-Latin input source
    static let inputSourceAutoDisabled = Notification.Name("com.goxviet.ime.inputSourceAutoDisabled")
    
    /// Posted when Vietnamese input is automatically restored after switching back to Latin input source
    static let inputSourceAutoRestored = Notification.Name("com.goxviet.ime.inputSourceAutoRestored")
}