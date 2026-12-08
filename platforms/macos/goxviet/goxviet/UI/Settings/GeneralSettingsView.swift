//
//  GeneralSettingsView.swift
//  GoxViet
//
//  Enhanced General Settings with modern UI components
//

import SwiftUI

struct GeneralSettingsView: View {
    @Binding var inputMethod: Int
    @Binding var modernToneStyle: Bool
    @Binding var freeToneEnabled: Bool
    @Binding var instantRestoreEnabled: Bool
    @Binding var autoDisableForNonLatin: Bool
    @Binding var shiftBackspaceEnabled: Bool
    @Binding var keyRestoreEnabled: Bool
    @Binding var keyRestoreShortcut: KeyboardShortcut
    @Binding var bracketShortcutsEnabled: Bool
    @Binding var foreignConsonantsEnabled: Bool
    @Binding var autoCapitaliseEnabled: Bool
    @Binding var wordHistoryEnabled: Bool
    @Binding var englishPriorityEnabled: Bool
    @Binding var outputEncoding: OutputEncoding
    
    @State private var showResetConfirmation = false
    
    // Shortcut settings
    @State private var currentShortcut: KeyboardShortcut = KeyboardShortcut.load()
    @State private var isRecordingShortcut = false
    @State private var isRecordingSecondaryShortcut = false
    @State private var isRecordingKeyRestore = false
    
    @ObservedObject private var settingsManager = SettingsManager.shared
    @ObservedObject private var launchAtLogin = LaunchAtLoginManager.shared
    @ObservedObject private var secureInput = SecureInputMonitor.shared
    
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                // Keyboard Shortcut Section (first — primary action)
                GroupBox {
                    VStack(spacing: 6) {
                        HStack {
                            VStack(alignment: .leading, spacing: 4) {
                                Text("Toggle Vietnamese Input")
                                    .font(.system(size: 13, weight: .medium))
                                Text("Shortcut to switch between Vietnamese and English")
                                    .font(.system(size: 11))
                                    .foregroundColor(.secondary)
                            }

                            Spacer()

                            // Display current shortcut
                            HStack(spacing: 4) {
                                ForEach(currentShortcut.displayParts, id: \.self) { part in
                                    Text(part)
                                        .font(.system(size: 11, weight: .medium))
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 3)
                                        .background(Color(NSColor.controlBackgroundColor))
                                        .cornerRadius(4)
                                        .overlay(
                                            RoundedRectangle(cornerRadius: 4)
                                                .stroke(Color(NSColor.separatorColor), lineWidth: 0.5)
                                        )
                                }
                            }
                            .padding(.trailing, 8)

                            Button(isRecordingShortcut ? "Recording..." : "Change") {
                                isRecordingShortcut = true
                            }
                            .adaptiveGlassButton()
                            .disabled(isRecordingShortcut)
                        }

                        // Conflict warning (if any)
                        if let conflict = currentShortcut.conflictInfo {
                            HStack(alignment: .top, spacing: 8) {
                                Image(systemName: "exclamationmark.triangle.fill")
                                    .foregroundColor(.orange)
                                    .font(.system(size: 12))
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Warning: Potential Conflict")
                                        .font(.system(size: 11, weight: .semibold))
                                        .foregroundColor(.orange)
                                    Text(conflict.message)
                                        .font(.system(size: 10))
                                        .foregroundColor(.secondary)
                                        .fixedSize(horizontal: false, vertical: true)
                                }
                                Spacer()
                            }
                            .padding(8)
                            .background(Color.orange.opacity(0.1))
                            .cornerRadius(6)
                        }

                        Divider()

                        // Preset shortcuts
                        VStack(alignment: .leading, spacing: 8) {
                            Text("Quick Presets")
                                .font(.system(size: 11, weight: .medium))
                                .foregroundColor(.secondary)

                            HStack(spacing: 8) {
                                ForEach(Array(KeyboardShortcut.presets.enumerated()), id: \.offset) { idx, preset in
                                    Button {
                                        applyShortcut(preset)
                                    } label: {
                                        Text(preset.displayString)
                                            .font(.system(size: 10))
                                    }
                                    .buttonStyle(.plain)
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 6)
                                    .background(
                                        RoundedRectangle(cornerRadius: 6)
                                            .fill(preset == currentShortcut ? Color.accentColor.opacity(0.15) : Color(NSColor.controlBackgroundColor))
                                    )
                                    .overlay(
                                        RoundedRectangle(cornerRadius: 6)
                                            .stroke(preset == currentShortcut ? Color.accentColor : Color(NSColor.separatorColor), lineWidth: preset == currentShortcut ? 1.5 : 0.5)
                                    )
                                }
                            }
                        }

                        Divider()

                        // Optional second toggle shortcut
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Second Toggle Shortcut")
                                    .font(.system(size: 13, weight: .medium))
                                Text("Useful on keyboards without an fn key")
                                    .font(.system(size: 11))
                                    .foregroundColor(.secondary)
                            }

                            Spacer()

                            Toggle("", isOn: $settingsManager.secondaryToggleShortcutEnabled)
                                .toggleStyle(.switch)
                                .labelsHidden()
                                .controlSize(.small)
                        }

                        if settingsManager.secondaryToggleShortcutEnabled {
                            VStack(spacing: 6) {
                                HStack(spacing: 4) {
                                    ForEach(settingsManager.secondaryToggleShortcut.displayParts, id: \.self) { part in
                                        Text(part)
                                            .font(.system(size: 11, weight: .medium))
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 3)
                                            .background(Color(NSColor.controlBackgroundColor))
                                            .cornerRadius(4)
                                            .overlay(
                                                RoundedRectangle(cornerRadius: 4)
                                                    .stroke(Color(NSColor.separatorColor), lineWidth: 0.5)
                                            )
                                    }

                                    Spacer()

                                    Button("Change") {
                                        isRecordingSecondaryShortcut = true
                                    }
                                    .adaptiveGlassButton()
                                }

                                if settingsManager.secondaryToggleShortcut == currentShortcut {
                                    HStack(alignment: .top, spacing: 8) {
                                        Image(systemName: "exclamationmark.triangle.fill")
                                            .foregroundColor(.orange)
                                            .font(.system(size: 12))
                                        Text("This shortcut is the same as the primary toggle shortcut.")
                                            .font(.system(size: 10))
                                            .foregroundColor(.secondary)
                                            .fixedSize(horizontal: false, vertical: true)
                                        Spacer()
                                    }
                                    .padding(8)
                                    .background(Color.orange.opacity(0.1))
                                    .cornerRadius(6)
                                }
                            }
                            .sheet(isPresented: $isRecordingSecondaryShortcut) {
                                ShortcutRecorderSheet(
                                    isRecording: $isRecordingSecondaryShortcut,
                                    onComplete: { newShortcut in
                                        if newShortcut.isValid {
                                            settingsManager.secondaryToggleShortcut = newShortcut
                                        }
                                        isRecordingSecondaryShortcut = false
                                    },
                                    onCancel: {
                                        isRecordingSecondaryShortcut = false
                                    }
                                )
                            }
                        }
                    }
                    .padding(8)
                } label: {
                    Label("Keyboard Shortcut", systemImage: "command.circle")
                        .font(.system(size: 14, weight: .semibold))
                }
                .sheet(isPresented: $isRecordingShortcut) {
                    ShortcutRecorderSheet(
                        isRecording: $isRecordingShortcut,
                        onComplete: { newShortcut in
                            applyShortcut(newShortcut)
                            isRecordingShortcut = false
                        },
                        onCancel: {
                            isRecordingShortcut = false
                        }
                    )
                }

                // Secure Input banner (above the input section)
                if secureInput.isBlocked {
                    HStack(alignment: .top, spacing: 8) {
                        Image(systemName: "lock.fill")
                            .foregroundColor(.orange)
                            .font(.system(size: 12))
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Bộ gõ đang tạm dừng vì \(secureInput.holderName ?? "một ứng dụng") đang bật Secure Input")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundColor(.orange)
                            Text("Tắt Secure Input trong ứng dụng đó để gõ tiếng Việt trở lại.")
                                .font(.system(size: 11))
                                .foregroundColor(.secondary)
                        }
                        Spacer()
                    }
                    .padding(10)
                    .background(Color.orange.opacity(0.12))
                    .cornerRadius(8)
                }

                // Input Method Section
                GroupBox {
                    VStack(spacing: 6) {
                        PickerRow(
                            title: "Input Method",
                            description: "Choose between Telex or VNI typing method",
                            systemImage: "keyboard",
                            selection: $inputMethod,
                            options: [(0, "Telex"), (1, "VNI")]
                        )

                        Divider()

                        // Input Method Preview
                        HStack {
                            VStack(alignment: .leading, spacing: 4) {
                                Text("Preview")
                                    .font(.system(size: 12, weight: .medium))
                                    .foregroundColor(.secondary)

                                if inputMethod == 0 {
                                    Text("viet = việt, hoa = hòa")
                                        .font(.system(size: 13, design: .monospaced))
                                } else {
                                    Text("vie65t = việt, hoa2 = hòa")
                                        .font(.system(size: 13, design: .monospaced))
                                }
                            }
                            Spacer()
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(
                            RoundedRectangle(cornerRadius: 6)
                                .fill(Color(NSColor.textBackgroundColor))
                        )
                    }
                    .padding(8)
                } label: {
                    Label("Input Method", systemImage: "keyboard.fill")
                        .font(.system(size: 14, weight: .semibold))
                }

                // Tone Settings Section
                GroupBox {
                    VStack(spacing: 6) {
                        ToggleRow(
                            title: "Modern Tone Placement",
                            description: "Use modern tone placement rules (hoà vs hòa)",
                            systemImage: "doc.text.magnifyingglass",
                            isOn: $modernToneStyle
                        )

                        Divider()

                        ToggleRow(
                            title: "Free Tone Marking",
                            description: "Allow tone marks on any character",
                            systemImage: "textformat",
                            isOn: $freeToneEnabled
                        )
                    }
                    .padding(8)
                } label: {
                    Label("Tone Settings", systemImage: "textformat.alt")
                        .font(.system(size: 14, weight: .semibold))
                }

                // Output Encoding Section
                GroupBox {
                    VStack(spacing: 6) {
                        SettingRow(
                            title: "Character Encoding",
                            description: "Unicode is the only complete table today; TCVN3, VNI and CP1258 unlock when their mappings are finished.",
                            systemImage: "textformat.abc.dottedunderline"
                        ) {
                            Menu {
                                Button("Unicode (UTF-8)") { outputEncoding = .unicode }
                                Divider()
                                Button("TCVN3 — chưa hỗ trợ") {}.disabled(true)
                                Button("VNI Windows — chưa hỗ trợ") {}.disabled(true)
                                Button("CP1258 — chưa hỗ trợ") {}.disabled(true)
                            } label: {
                                Text(outputEncoding.displayName)
                            }
                            .menuStyle(.borderlessButton)
                            .fixedSize()
                        }
                    }
                    .padding(8)
                } label: {
                    Label("Output Encoding", systemImage: "textformat.abc.dottedunderline")
                        .font(.system(size: 14, weight: .semibold))
                }

                // Smart Features Section (includes Instant Auto-Restore)
                GroupBox {
                    VStack(spacing: 6) {
                        ToggleRow(
                            title: "Instant Auto-Restore",
                            description: "Automatically restore English words",
                            systemImage: "arrow.clockwise",
                            isOn: $instantRestoreEnabled
                        )

                        Divider()

                        SettingRow(
                            title: "Key Restore",
                            description: "Press the chosen key to revert Vietnamese text to the original keystrokes",
                            systemImage: "escape"
                        ) {
                            HStack(spacing: 8) {
                                Button {
                                    isRecordingKeyRestore = true
                                } label: {
                                    HStack(spacing: 4) {
                                        ForEach(keyRestoreShortcut.displayParts, id: \.self) { part in
                                            Text(part)
                                                .font(.system(size: 11, weight: .medium))
                                                .padding(.horizontal, 6)
                                                .padding(.vertical, 3)
                                                .background(Color(NSColor.controlBackgroundColor))
                                                .cornerRadius(4)
                                                .overlay(
                                                    RoundedRectangle(cornerRadius: 4)
                                                        .stroke(Color(NSColor.separatorColor), lineWidth: 0.5)
                                                )
                                        }
                                    }
                                }
                                .buttonStyle(.plain)
                                .disabled(!keyRestoreEnabled)
                                .help("Click to change the restore key")
                                .accessibilityLabel("Restore key: \(keyRestoreShortcut.displayString)")

                                Toggle("", isOn: $keyRestoreEnabled)
                                    .labelsHidden()
                                    .toggleStyle(.switch)
                                    .controlSize(.small)
                                    .accessibilityLabel("Key Restore")
                            }
                        }
                        .sheet(isPresented: $isRecordingKeyRestore) {
                            KeyRestoreRecorderSheet(
                                onSave: { shortcut in
                                    keyRestoreShortcut = shortcut
                                    isRecordingKeyRestore = false
                                },
                                onCancel: {
                                    isRecordingKeyRestore = false
                                }
                            )
                        }

                        Divider()

                        ToggleRow(
                            title: "Auto-Disable for Non-Latin Apps",
                            description: "Automatically disable IME for apps using non-Latin scripts",
                            systemImage: "globe",
                            isOn: $autoDisableForNonLatin
                        )

                    }
                    .padding(8)
                } label: {
                    Label("Smart Features", systemImage: "sparkles")
                        .font(.system(size: 14, weight: .semibold))
                }

                // Editing Section (keyboard editing shortcuts)
                GroupBox {
                    VStack(spacing: 6) {
                        ToggleRowCustomTitle(
                            title: {
                                HStack(spacing: 4) {
                                    Text("Shift+Backspace Delete Word")
                                    Text("(Beta)")
                                        .font(.system(size: 10, weight: .semibold))
                                        .foregroundColor(.orange)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(Capsule().fill(Color.orange.opacity(0.2)))
                                }
                            },
                            description: "Quickly delete entire word with Shift+Backspace",
                            systemImage: "delete.left.fill",
                            isOn: $shiftBackspaceEnabled
                        )
                    }
                    .padding(8)
                } label: {
                    Label("Editing", systemImage: "pencil.and.outline")
                        .font(.system(size: 14, weight: .semibold))
                }

                // Vietnamese Extensions Section (US2–US5)
                GroupBox {
                    VStack(spacing: 6) {
                        ToggleRow(
                            title: "Bracket Shortcuts ([ / ])",
                            description: "In Telex mode, [ inserts ơ and ] inserts ư",
                            systemImage: "square.and.pencil",
                            isOn: $bracketShortcutsEnabled
                        )

                        Divider()

                        ToggleRow(
                            title: "Allow Foreign Consonants (z, w, j, f)",
                            description: "Type z, w, j, f at word start as literal consonants",
                            systemImage: "character.phonetic",
                            isOn: $foreignConsonantsEnabled
                        )

                        Divider()

                        ToggleRow(
                            title: "Auto-Capitalise After Sentence End",
                            description: "Automatically capitalise the first letter after . ! ?",
                            systemImage: "textformat.abc",
                            isOn: $autoCapitaliseEnabled
                        )

                        Divider()

                        ToggleRow(
                            title: "Ưu tiên tiếng Anh khi từ có hai nghĩa",
                            description: "Giữ nguyên từ tiếng Anh khi bản gõ cũng là âm tiết Việt hợp lệ (this, did, was)",
                            systemImage: "character.book.closed",
                            isOn: $englishPriorityEnabled
                        )

                        Divider()

                        ToggleRow(
                            title: "Backspace-After-Space Restore",
                            description: "Press Backspace after Space to restore the last typed word",
                            systemImage: "delete.backward",
                            isOn: $wordHistoryEnabled
                        )

                        Divider()

                        ToggleRow(
                            title: "Âm thanh khi bật/tắt",
                            description: "Phát âm thanh khi bật hoặc tắt bộ gõ",
                            systemImage: "speaker.wave.2",
                            isOn: $settingsManager.soundEnabled
                        )
                    }
                    .padding(8)
                } label: {
                    Label("Vietnamese Extensions", systemImage: "flag")
                        .font(.system(size: 14, weight: .semibold))
                }

                // System Section
                GroupBox {
                    VStack(spacing: 6) {
                        HStack(spacing: 12) {
                            Image(systemName: "power")
                                .font(.system(size: 14))
                                .foregroundColor(.accentColor)
                                .frame(width: 20)

                            VStack(alignment: .leading, spacing: 2) {
                                Text("Launch at Login")
                                    .font(.system(size: 13, weight: .medium))
                                Text("Start GoxViet automatically when you log in to your Mac")
                                    .font(.system(size: 11))
                                    .foregroundColor(.secondary)
                            }

                            Spacer()

                            Toggle("", isOn: Binding(
                                get: { launchAtLogin.isEnabled },
                                set: { enabled in
                                    do {
                                        try launchAtLogin.setEnabled(enabled)
                                    } catch {
                                        Log.warning("Launch at login change failed: \(error.localizedDescription)")
                                    }
                                }
                            ))
                            .toggleStyle(.switch)
                            .labelsHidden()
                            .controlSize(.small)
                        }

                        if launchAtLogin.requiresApproval {
                            HStack(alignment: .top, spacing: 8) {
                                Image(systemName: "exclamationmark.triangle.fill")
                                    .foregroundColor(.orange)
                                    .font(.system(size: 12))
                                VStack(alignment: .leading, spacing: 4) {
                                    Text("Approval required in System Settings")
                                        .font(.system(size: 11, weight: .semibold))
                                        .foregroundColor(.orange)
                                    Button("Open Login Items") {
                                        if let url = URL(string: "x-apple.systempreferences:com.apple.LoginItems-Settings.extension") {
                                            NSWorkspace.shared.open(url)
                                        }
                                    }
                                    .controlSize(.small)
                                }
                                Spacer()
                            }
                            .padding(8)
                            .background(Color.orange.opacity(0.1))
                            .cornerRadius(6)
                        }

                        Divider()

                        ToggleRow(
                            title: "Ẩn khỏi Dock",
                            description: "Chỉ hiện GoxViet trên thanh menu, không hiện trên Dock",
                            systemImage: "menubar.rectangle",
                            isOn: $settingsManager.hideFromDock
                        )
                    }
                    .padding(8)
                } label: {
                    Label("System", systemImage: "gearshape.2")
                        .font(.system(size: 14, weight: .semibold))
                }

                // Quick Actions
                GroupBox {
                    HStack(spacing: 12) {
                        Button {
                            showResetConfirmation = true
                        } label: {
                            Label("Reset to Defaults", systemImage: "arrow.counterclockwise")
                        }
                        .adaptiveGlassButton()
                        .alert(isPresented: $showResetConfirmation) {
                            Alert(
                                title: Text("Reset Settings"),
                                message: Text("This will reset all general settings to their default values. This action cannot be undone."),
                                primaryButton: .destructive(Text("Reset")) { resetToDefaults() },
                                secondaryButton: .cancel(Text("Cancel"))
                            )
                        }

                        Spacer()
                    }
                    .padding(8)
                } label: {
                    Label("Quick Actions", systemImage: "bolt")
                        .font(.system(size: 14, weight: .semibold))
                }

                Spacer()
            }
            .padding(20)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onDisappear {
            // Cleanup to reduce memory footprint
            showResetConfirmation = false
            isRecordingShortcut = false
            isRecordingSecondaryShortcut = false
            isRecordingKeyRestore = false
        }
    }
    
    private func resetToDefaults() {
        inputMethod = 0  // Telex
        modernToneStyle = false
        freeToneEnabled = false
        instantRestoreEnabled = true
        autoDisableForNonLatin = true
        settingsManager.secondaryToggleShortcutEnabled = false
        settingsManager.secondaryToggleShortcut = .defaultSecondary
        keyRestoreEnabled = false
        keyRestoreShortcut = .keyRestoreDefault
        bracketShortcutsEnabled = false
        foreignConsonantsEnabled = false
        autoCapitaliseEnabled = false
        wordHistoryEnabled = false
        englishPriorityEnabled = false
        outputEncoding = .unicode
        settingsManager.soundEnabled = false
        settingsManager.setHideFromDock(true)

        Log.info("General settings reset to defaults")
    }
    
    private func applyShortcut(_ shortcut: KeyboardShortcut) {
        guard shortcut.isValid else {
            Log.warning("Invalid shortcut attempted: \(shortcut)")
            return
        }
        
        currentShortcut = shortcut
        shortcut.save()
        
        // Notify InputManager to update shortcut
        NotificationCenter.default.post(
            name: NSNotification.Name("shortcutChanged"),
            object: shortcut
        )
        
        Log.info("Shortcut changed to: \(shortcut.displayString)")
    }
}

// Notification names
extension Notification.Name {
    static let freeToneChanged = Notification.Name("com.goxviet.freeToneChanged")
    static let instantRestoreChanged = Notification.Name("com.goxviet.instantRestoreChanged")
    static let bracketShortcutsChanged = Notification.Name("com.goxviet.bracketShortcutsChanged")
    static let foreignConsonantsChanged = Notification.Name("com.goxviet.foreignConsonantsChanged")
    static let autoCapitaliseChanged = Notification.Name("com.goxviet.autoCapitaliseChanged")
    static let wordHistoryChanged = Notification.Name("com.goxviet.wordHistoryChanged")
    static let englishPriorityChanged = Notification.Name("com.goxviet.englishPriorityChanged")
    static let outputEncodingChanged = Notification.Name("com.goxviet.outputEncodingChanged")
}

#Preview {
    GeneralSettingsView(
        inputMethod: .constant(0),
        modernToneStyle: .constant(false),
        freeToneEnabled: .constant(false),
        instantRestoreEnabled: .constant(true),
        autoDisableForNonLatin: .constant(true),
        shiftBackspaceEnabled: .constant(true),
        keyRestoreEnabled: .constant(false),
        keyRestoreShortcut: .constant(.keyRestoreDefault),
        bracketShortcutsEnabled: .constant(false),
        foreignConsonantsEnabled: .constant(false),
        autoCapitaliseEnabled: .constant(false),
        wordHistoryEnabled: .constant(false),
        englishPriorityEnabled: .constant(false),
        outputEncoding: .constant(.unicode)
    )
    .frame(width: 700, height: 600)
}
