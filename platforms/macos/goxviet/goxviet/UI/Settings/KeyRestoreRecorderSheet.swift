//
//  KeyRestoreRecorderSheet.swift
//  GoxViet
//
//  Records the key that reverts Vietnamese text to the original keystrokes.
//

import SwiftUI
import AppKit

struct KeyRestoreRecorderSheet: View {
    let onSave: (KeyboardShortcut) -> Void
    let onCancel: () -> Void

    @State private var pending: KeyboardShortcut?
    @State private var hint: String?
    @State private var monitor: Any?

    var body: some View {
        VStack(spacing: 14) {
            Text("Key Restore")
                .font(.system(size: 16, weight: .semibold))

            Text("Press a key that does not type text, such as Escape, Tab, an arrow, or a function key. Press Return to confirm.")
                .font(.system(size: 11))
                .foregroundColor(.secondary)
                .multilineTextAlignment(.center)

            HStack(spacing: 4) {
                if let pending {
                    ForEach(pending.displayParts, id: \.self) { part in
                        Text(part)
                            .font(.system(size: 13, weight: .medium))
                            .padding(.horizontal, 8)
                            .padding(.vertical, 5)
                            .background(Color(NSColor.controlBackgroundColor))
                            .cornerRadius(5)
                            .overlay(
                                RoundedRectangle(cornerRadius: 5)
                                    .stroke(Color(NSColor.separatorColor), lineWidth: 0.5)
                            )
                    }
                } else {
                    Text("Press a key")
                        .font(.system(size: 12))
                        .foregroundColor(.secondary)
                }
            }
            .frame(minHeight: 32)

            Text(hint ?? " ")
                .font(.system(size: 11))
                .foregroundColor(.orange)

            Spacer()

            HStack {
                Spacer()

                Button("Cancel") {
                    onCancel()
                }
                .adaptiveGlassButton()

                Button("Save") {
                    guard let pending else { return }
                    onSave(pending)
                }
                .adaptiveGlassProminentButton()
                .disabled(pending == nil)
            }
        }
        .padding(20)
        .frame(width: 380, height: 220)
        .onAppear {
            guard monitor == nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged]) { event in
                handle(event)
            }
        }
        .onDisappear {
            if let monitor {
                NSEvent.removeMonitor(monitor)
                self.monitor = nil
            }
        }
    }

    /// Swallows recording keyDowns so typed characters never reach the app
    /// behind the sheet; ESC is stored as a value, Return confirms. Plain
    /// Command chords stay with the window (Cmd+W, Cmd+Q, Cmd+, …).
    private func handle(_ event: NSEvent) -> NSEvent? {
        guard event.type == .keyDown else { return event }

        let flags = event.cgEvent?.flags
            ?? CGEventFlags(rawValue: UInt64(event.modifierFlags.rawValue))
        let restorable = isRestorableKey(event.keyCode)

        if !restorable, flags.contains(.maskCommand) {
            return event
        }

        if let pending, event.keyCode == 36 || event.keyCode == 76 {
            onSave(pending)
            return nil
        }

        if let shortcut = recordedKeyRestore(keyCode: event.keyCode, modifiers: flags) {
            pending = shortcut
            hint = nil
        } else if event.keyCode == 36 || event.keyCode == 76 {
            hint = "Press a key first."
        } else {
            hint = "This key types text. Choose a different key."
        }
        return nil
    }
}
