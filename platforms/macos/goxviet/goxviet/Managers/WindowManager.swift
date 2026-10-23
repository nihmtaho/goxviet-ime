//
//  WindowManager.swift
//  GoxViet
//
//  Manages application windows (Settings).
//  Phase 3: Aggressive memory cleanup for Settings window
//

import Cocoa
import SwiftUI
import Foundation

class WindowManager: NSObject, NSWindowDelegate {
    static let shared = WindowManager()
    
    // Check if settings window is open
    var isSettingsWindowOpen: Bool { return settingsWindow != nil }
    
    // Use weak reference to allow automatic deallocation
    private weak var settingsWindow: NSWindow?
    
    nonisolated private override init() {
        super.init()
    }
    
    deinit {}
    
    
    // MARK: - Settings Window
    
    /// Closes the Settings window.
    func closeSettingsWindow() {
        settingsWindow?.close()
        // cleanup delegated to windowWillClose via notifications/delegates
        // but explicit nulling is safe here as backup
        if settingsWindow == nil { handleLastWindowClosed() }
    }
    
    // MARK: - Memory Cleanup
    
    /// Aggressive cleanup of Settings window resources
    private func cleanupSettingsWindowResources() {
        Log.info("🧹 Cleaning up Settings window resources...")
        
        // Use autoreleasepool to force immediate deallocation
        autoreleasepool {
            // Force window content view cleanup
            settingsWindow?.contentView = nil
            
            // Clear window delegate to prevent callbacks
            settingsWindow?.delegate = nil
        }
        
        // Force autorelease pool drain on next runloop
        DispatchQueue.main.async { [weak self] in
            // Post notification for other components to cleanup
            NotificationCenter.default.post(name: .settingsWindowDidClose, object: nil)
            
            // Suggest garbage collection
            #if os(macOS)
            // Hint to reduce memory footprint
            self?.suggestMemoryCleanup()
            #endif
            
            Log.info("✅ Settings window resources cleaned up")
        }
    }
    
    /// Suggest system to cleanup memory
    private func suggestMemoryCleanup() {
        // Clear URL cache
        URLCache.shared.removeAllCachedResponses()
        
        // Suggest to compact heap
        // This is a hint to the allocator
        let _ = malloc_size(UnsafeMutableRawPointer(bitPattern: 0x1)!)
        
        Log.info("Memory cleanup suggestions sent to system")
    }
    
    // MARK: - Helper Logic
    
    /// Called after a window closes to check if we need to switch back to background mode.
    /// IMPORTANT: Uses delayed policy change to prevent race conditions with InputManager's event tap.
    private func handleLastWindowClosed() {
        // If settings window is closed, restore background mode policy
        if settingsWindow == nil {
            // DOUBLE CHECK: Ensure no windows are actually visible/key
            if NSApp.windows.contains(where: { $0.isVisible && $0.canBecomeKey }) {
                Log.info("Window closed but others visible, skipping policy change")
                return
            }
            
            let hideFromDock = SettingsManager.shared.hideFromDock
            let policy: NSApplication.ActivationPolicy = hideFromDock ? .accessory : .regular
            
            // Delay policy change to ensure window closing is complete
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { [weak self] in
                guard let self = self, self.settingsWindow == nil else {
                    return
                }
                
                ActivationPolicyCoordinator.shared.request(policy)
                Log.info("Settings window closed. Policy set to: \(hideFromDock ? ".accessory" : ".regular")")
            }
        }
    }
    
    // MARK: - NSWindowDelegate
    
    /// Called BEFORE the window starts closing
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        // Allow all windows to close normally
        return true
    }
    
    /// Called when a window is about to close
    func windowWillClose(_ notification: Notification) {
        guard let window = notification.object as? NSWindow else { return }
        
        // IMPORTANT: Must run on main thread to ensure thread safety
        guard Thread.isMainThread else {
            DispatchQueue.main.async { [weak self] in
                self?.windowWillClose(notification)
            }
            return
        }
        
        // Handle settings window close
        if window === settingsWindow {
            Log.info("✅ Settings window will close")
            
            // Perform aggressive cleanup
            cleanupSettingsWindowResources()
            
            settingsWindow = nil
            handleLastWindowClosed()
        }
    }
    
    // MARK: - Cleanup
    
    private func cleanup() {
        cleanupSettingsWindowResources()
        
        settingsWindow?.delegate = nil
        settingsWindow?.close()
        settingsWindow = nil
        
        Log.info("WindowManager cleaned up")
    }
}

// MARK: - Notification Names

extension Notification.Name {
    static let settingsWindowDidClose = Notification.Name("com.goxviet.settingsWindowDidClose")
}
