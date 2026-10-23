//
//  GoxVietApp.swift
//  GoxViet
//
//  SwiftUI App lifecycle for menu bar application
//

import SwiftUI

@main
struct GoxVietApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var appDelegate
    
    var body: some Scene {
        // Settings scene - app is menu bar only; opened via SettingsActionBridge
        Settings {
            SettingsRootView()
        }
    }
}

// Empty scene to satisfy SwiftUI Scene requirement
struct EmptyScene: Scene {
    var body: some Scene {
        WindowGroup("Dummy", id: "dummy") {
            EmptyView()
        }
    }
}


