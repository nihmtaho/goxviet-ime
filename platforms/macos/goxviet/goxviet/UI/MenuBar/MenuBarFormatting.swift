//
//  MenuBarFormatting.swift
//  GoxViet
//
//  Status menu header and its subtitle formatting
//

import SwiftUI

/// Subtitle shown under the app name in the status menu header.
func menuBarSubtitle(enabled: Bool, method: Int, shortcut: KeyboardShortcut) -> String {
    let state = enabled ? (method == 1 ? "VNI" : "Telex") : "Đã tắt"
    return "\(state) · \(shortcut.displayParts.joined(separator: " "))"
}

/// Header shown at the top of the status menu: icon, name, subtitle and toggle.
struct MenuBarHeaderView: View {
    @ObservedObject private var settings = SettingsManager.shared
    @State private var shortcut = KeyboardShortcut.load()

    var body: some View {
        HStack(spacing: 10) {
            if let icon = NSApp.applicationIconImage {
                Image(nsImage: icon)
                    .resizable()
                    .frame(width: 32, height: 32)
            }

            VStack(alignment: .leading, spacing: 1) {
                Text("Gõ Việt")
                    .font(.system(size: 13, weight: .semibold))
                Text(menuBarSubtitle(
                    enabled: settings.isEnabled,
                    method: settings.inputMethod,
                    shortcut: shortcut
                ))
                .font(.system(size: 11))
                .foregroundStyle(.secondary)
            }

            Spacer()

            Toggle("", isOn: Binding(
                get: { settings.isEnabled },
                set: { InputManager.shared.setEnabled($0) }
            ))
            .labelsHidden()
            .toggleStyle(.switch)
            .controlSize(.small)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .frame(width: 260)
        .onReceive(NotificationCenter.default.publisher(for: Notification.Name("shortcutChanged"))) { _ in
            shortcut = KeyboardShortcut.load()
        }
    }
}
