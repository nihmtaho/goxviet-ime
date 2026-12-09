//
//  PerAppSettingsView.swift
//  GoxViet
//
//  Enhanced Per-App Settings with search, grouping, and app icons
//

import SwiftUI
import AppKit

struct PerAppSettingsView: View {
    @Binding var smartModeEnabled: Bool
    @Binding var perAppModes: [String: Bool]
    @Binding var showClearConfirmation: Bool
    let reloadAction: () -> Void
    
    @State private var searchText = ""
    @State private var sortOption: SortOption = .alphabetical
    @State private var filterOption: FilterOption = .all
    @State private var selectedApps: Set<String> = []
    @State private var showBulkActions = false
    @State private var showAppPicker = false
    
    enum SortOption: String, CaseIterable {
        case alphabetical = "Alphabetical"
        case recentlyUsed = "Recently Used"
        case status = "Status"
    }
    
    enum FilterOption: String, CaseIterable {
        case all = "All Apps"
        case enabled = "Enabled"
        case disabled = "Disabled"
    }
    
    var filteredAndSortedApps: [(String, Bool)] {
        var apps = Array(perAppRowStates(
            modes: perAppModes,
            profiles: PerAppProfileStore.shared.allProfiles
        ))
        
        // Filter by search
        if !searchText.isEmpty {
            apps = apps.filter { bundleId, _ in
                let appName = getAppName(from: bundleId)
                return appName.localizedCaseInsensitiveContains(searchText) ||
                       bundleId.localizedCaseInsensitiveContains(searchText)
            }
        }
        
        // Filter by status
        switch filterOption {
        case .all:
            break
        case .enabled:
            apps = apps.filter { $0.1 == true }
        case .disabled:
            apps = apps.filter { $0.1 == false }
        }
        
        // Sort
        switch sortOption {
        case .alphabetical:
            apps.sort { getAppName(from: $0.0) < getAppName(from: $1.0) }
        case .recentlyUsed:
            // For now, same as alphabetical. Could track usage time later
            apps.sort { getAppName(from: $0.0) < getAppName(from: $1.0) }
        case .status:
            apps.sort { $0.1 && !$1.1 } // Enabled first
        }
        
        return apps
    }
    
    var body: some View {
        VStack(spacing: 0) {
            // Smart Mode Toggle + info banner
            VStack(alignment: .leading, spacing: 16) {
                ToggleRow(
                    title: "Smart Mode",
                    description: "Remember IME state per application",
                    systemImage: "brain.head.profile",
                    isOn: $smartModeEnabled
                )
                // SettingsManager handles notification
                
                if !smartModeEnabled {
                    HStack {
                        Image(systemName: "info.circle")
                            .foregroundColor(.orange)
                        Text("Smart Mode is disabled. Per-app settings will not be applied.")
                            .font(.system(size: 12))
                            .foregroundColor(.secondary)
                    }
                    .padding(12)
                    .background(
                        RoundedRectangle(cornerRadius: 8)
                            .fill(Color.orange.opacity(0.1))
                    )
                }
            }
            .padding(16)
            .background(Color(NSColor.controlBackgroundColor).opacity(0.3))
            
            Divider()
            
            // Toolbar
            if smartModeEnabled {
                HStack(spacing: 12) {
                    // Search
                    HStack {
                        Image(systemName: "magnifyingglass")
                            .foregroundColor(.secondary)
                        TextField("Search apps...", text: $searchText)
                            .textFieldStyle(.plain)
                    }
                    .padding(8)
                    .background(
                        RoundedRectangle(cornerRadius: 8)
                            .fill(Color(NSColor.textBackgroundColor))
                    )
                    
                    Divider()
                        .frame(height: 20)
                    
                    // Filter
                    Picker("Filter", selection: $filterOption) {
                        ForEach(FilterOption.allCases, id: \.self) { option in
                            Text(option.rawValue).tag(option)
                        }
                    }
                    .pickerStyle(.menu)
                    .frame(width: 120)
                    
                    // Sort
                    Picker("Sort", selection: $sortOption) {
                        ForEach(SortOption.allCases, id: \.self) { option in
                            Text(option.rawValue).tag(option)
                        }
                    }
                    .pickerStyle(.menu)
                    .frame(width: 140)
                    
                    Spacer()
                    
                    // Bulk Actions
                    if !selectedApps.isEmpty {
                        Menu {
                            Button("Enable Selected") {
                                bulkAction(enable: true)
                            }
                            Button("Disable Selected") {
                                bulkAction(enable: false)
                            }
                            Divider()
                            Button("Deselect All") {
                                selectedApps.removeAll()
                            }
                        } label: {
                            Label("\(selectedApps.count) selected", systemImage: "checkmark.circle")
                        }
                    }
                    
                    // Clear All
                    Button {
                        showClearConfirmation = true
                    } label: {
                        Label("Clear All", systemImage: "trash")
                    }
                    .buttonStyle(.bordered)
                    .alert(isPresented: $showClearConfirmation) {
                        Alert(
                            title: Text("Clear All Settings"),
                            message: Text("This will remove all per-app settings. This action cannot be undone."),
                            primaryButton: .destructive(Text("Clear")) { clearAllSettings() },
                            secondaryButton: .cancel(Text("Cancel"))
                        )
                    }

                    // Add App
                    Button {
                        showAppPicker = true
                    } label: {
                        Label("Add App", systemImage: "plus")
                    }
                    .buttonStyle(.bordered)
                    .sheet(isPresented: $showAppPicker) {
                        AppPickerSheet(isPresented: $showAppPicker) { bundleId, _ in
                            let store = PerAppProfileStore.shared
                            if store.allProfiles.contains(where: { $0.bundleId == bundleId }) {
                                // Already configured: keep its remembered state and overrides.
                            } else {
                                // Seed the built-in strategy (e.g. Foxit char-by-char);
                                // delay stays automatic so "auto" cannot turn into a preset.
                                store.setProfile(
                                    PerAppProfile(
                                        bundleId: bundleId,
                                        enabled: true,
                                        delayPreset: nil,
                                        injectionMethod: bundleDefaultMethod(for: bundleId)
                                    )
                                )
                                store.setEnabled(true, for: bundleId)
                            }
                            reloadAction()
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
                .background(Color(NSColor.controlBackgroundColor).opacity(0.2))
            }
            
            Divider()
            
            // App List
            if smartModeEnabled {
                if filteredAndSortedApps.isEmpty {
                    VStack(spacing: 12) {
                        Image(systemName: searchText.isEmpty ? "app.badge" : "magnifyingglass")
                            .font(.system(size: 48))
                            .foregroundColor(.secondary)
                        Text(searchText.isEmpty ? "No apps configured yet" : "No apps found")
                            .font(.title3)
                        Text(searchText.isEmpty ? "Start typing in apps to save their IME state" : "Try a different search term")
                            .font(.caption)
                            .foregroundColor(.secondary)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    ScrollView {
                        LazyVStack(spacing: 4) {
                            ForEach(filteredAndSortedApps, id: \.0) { bundleId, enabled in
                                AppRow(
                                    bundleId: bundleId,
                                    enabled: enabled,
                                    isSelected: selectedApps.contains(bundleId),
                                    onToggle: {
                                        toggleApp(bundleId)
                                    },
                                    onSelect: {
                                        if selectedApps.contains(bundleId) {
                                            selectedApps.remove(bundleId)
                                        } else {
                                            selectedApps.insert(bundleId)
                                        }
                                    },
                                    onRemove: {
                                        removeApp(bundleId)
                                    }
                                )
                            }
                        }
                        .padding(16)
                    }
                }
            } else {
                Spacer()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
    
    private func getAppName(from bundleId: String) -> String {
        return PerAppModeManagerEnhanced.shared.getAppName(bundleId)
    }
    
    private func toggleApp(_ bundleId: String) {
        let next = !PerAppProfileStore.shared.enabledState(for: bundleId)
        perAppModes[bundleId] = next
        PerAppModeManagerEnhanced.shared.setPerAppMode(bundleId: bundleId, enabled: next)
        reloadAction()
    }
    
    private func bulkAction(enable: Bool) {
        for bundleId in selectedApps {
            perAppModes[bundleId] = enable
            PerAppModeManagerEnhanced.shared.setPerAppMode(bundleId: bundleId, enabled: enable)
        }
        selectedApps.removeAll()
        reloadAction()
    }
    
    private func clearAllSettings() {
        PerAppModeManagerEnhanced.shared.clearAllPerAppModes()
        perAppModes.removeAll()
        selectedApps.removeAll()
        reloadAction()
    }

    private func removeApp(_ bundleId: String) {
        PerAppProfileStore.shared.removeApp(bundleId)
        selectedApps.remove(bundleId)
        reloadAction()
    }
}

// App Row Component
struct AppRow: View {
    let bundleId: String
    let enabled: Bool
    let isSelected: Bool
    let onToggle: () -> Void
    let onSelect: () -> Void
    let onRemove: () -> Void

    @State private var appIcon: NSImage?
    @State private var appName: String = ""
    @State private var profile: PerAppProfile
    @State private var resetHovered = false
    @State private var deleteHovered = false

    init(
        bundleId: String,
        enabled: Bool,
        isSelected: Bool,
        onToggle: @escaping () -> Void,
        onSelect: @escaping () -> Void,
        onRemove: @escaping () -> Void
    ) {
        self.bundleId = bundleId
        self.enabled = enabled
        self.isSelected = isSelected
        self.onToggle = onToggle
        self.onSelect = onSelect
        self.onRemove = onRemove
        _profile = State(initialValue: PerAppProfileStore.shared.profile(for: bundleId))
    }

    private var delayBinding: Binding<Double> {
        Binding(
            get: { DelayPreset.sliderValue(for: profile.delayPreset) },
            set: { value in
                var updated = profile
                updated.delayPreset = DelayPreset.fromSliderValue(value)
                update(updated)
            }
        )
    }

    private var methodBinding: Binding<InjectionOverride> {
        Binding(
            get: { profile.injectionMethod },
            set: { method in
                var updated = profile
                updated.injectionMethod = method
                update(updated)
            }
        )
    }

    private var detectedMethod: InjectionOverride {
        bundleDefaultMethod(for: bundleId)
    }

    var body: some View {
        VStack(spacing: 6) {
            HStack(spacing: 10) {
                // Selection checkbox
                Button {
                    onSelect()
                } label: {
                    Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                        .foregroundColor(isSelected ? .accentColor : .secondary)
                }
                .buttonStyle(.plain)

                // App Icon
                if let icon = appIcon {
                    Image(nsImage: icon)
                        .resizable()
                        .frame(width: 28, height: 28)
                } else {
                    Image(systemName: "app")
                        .font(.system(size: 20))
                        .foregroundColor(.secondary)
                        .frame(width: 28, height: 28)
                }

                // App Info
                VStack(alignment: .leading, spacing: 1) {
                    Text(appName.isEmpty ? bundleId : appName)
                        .font(.system(size: 13, weight: .medium))

                    if !appName.isEmpty {
                        Text(bundleId)
                            .font(.system(size: 11))
                            .foregroundColor(.secondary)
                    }
                }

                Spacer()

                // Status Badge
                HStack(spacing: 4) {
                    Circle()
                        .fill(enabled ? Color.green : Color.gray)
                        .frame(width: 7, height: 7)
                    Text(enabled ? "Enabled" : "Disabled")
                        .font(.system(size: 11))
                        .foregroundColor(.secondary)
                }
                .padding(.horizontal, 7)
                .padding(.vertical, 3)
                .background(
                    Capsule()
                        .fill(Color(NSColor.controlBackgroundColor))
                )

                // Toggle
                Toggle("", isOn: Binding(
                    get: { enabled },
                    set: { _ in
                        onToggle()
                        profile = PerAppProfileStore.shared.profile(for: bundleId)
                    }
                ))
                .labelsHidden()
                .toggleStyle(.switch)
                .controlSize(.small)
            }
            .contentShape(Rectangle())
            .onTapGesture {
                onSelect()
            }

            // Delay: auto when no preset is stored
            HStack(spacing: 8) {
                Text("Delay")
                    .font(.system(size: 10))
                    .foregroundColor(.secondary)
                    .frame(width: 60, alignment: .leading)
                Slider(value: delayBinding, in: 0...5, step: 1)
                Text(profile.delayPreset?.displayName ?? "Tự động")
                    .font(.system(size: 10, weight: .medium))
                    .foregroundColor(profile.delayPreset?.color ?? .secondary)
                    .frame(width: 52, alignment: .trailing)
            }

            HStack(spacing: 8) {
                Text("Kiểu inject")
                    .font(.system(size: 10))
                    .foregroundColor(.secondary)
                    .frame(width: 60, alignment: .leading)
                Picker("", selection: methodBinding) {
                    ForEach(InjectionOverride.allCases, id: \.self) { method in
                        Text(method.displayName).tag(method)
                    }
                }
                .labelsHidden()
                .frame(width: 130)

                Label(detectedMethod.displayName, systemImage: "wand.and.stars")
                    .font(.system(size: 10))
                    .foregroundColor(.secondary)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(Capsule().fill(Color(NSColor.controlBackgroundColor)))
                    .help("Phương thức mặc định cho app này")

                Spacer()

                Button {
                    resetProfile()
                } label: {
                    Image(systemName: "arrow.counterclockwise.circle.fill")
                        .font(.system(size: 14))
                        .foregroundColor(resetHovered ? .accentColor : Color(NSColor.quaternaryLabelColor))
                }
                .buttonStyle(.plain)
                .onHover { resetHovered = $0 }
                .help("Đặt lại delay và kiểu inject về mặc định")

                Button(action: onRemove) {
                    Image(systemName: "xmark.circle.fill")
                        .font(.system(size: 14))
                        .foregroundColor(deleteHovered ? .red : Color(NSColor.quaternaryLabelColor))
                }
                .buttonStyle(.plain)
                .onHover { deleteHovered = $0 }
                .help("Xoá app khỏi danh sách")
            }
        }
        .padding(.vertical, 7)
        .padding(.horizontal, 10)
        .background(
            RoundedRectangle(cornerRadius: 8)
                .fill(isSelected ? Color.accentColor.opacity(0.1) : Color(NSColor.controlBackgroundColor).opacity(0.5))
        )
        .onAppear {
            loadAppInfo()
            profile = PerAppProfileStore.shared.profile(for: bundleId)
        }
    }

    private func update(_ changed: PerAppProfile) {
        // Carry the store's current enable state: the row's copy can lag behind a
        // toggle, and writing it back would erase the remembered Vietnamese/English choice.
        var updated = changed
        updated.enabled = PerAppProfileStore.shared.profile(for: bundleId).enabled
        profile = updated
        PerAppProfileStore.shared.setProfile(updated)
        Log.info("per-app: \(bundleId) delay=\(updated.delayPreset?.displayName ?? "Tự động") method=\(updated.injectionMethod.displayName)")
    }

    private func resetProfile() {
        PerAppProfileStore.shared.reset(bundleId: bundleId)
        profile = PerAppProfileStore.shared.profile(for: bundleId)
        Log.info("per-app: reset \(bundleId) to detected defaults")
    }

    private func loadAppInfo() {
        if let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleId) {
            appIcon = NSWorkspace.shared.icon(forFile: url.path)
            
            if let bundle = Bundle(url: url),
               let name = bundle.object(forInfoDictionaryKey: "CFBundleName") as? String {
                appName = name
            } else {
                appName = url.deletingPathExtension().lastPathComponent
            }
        }
    }
}

#Preview {
    PerAppSettingsView(
        smartModeEnabled: .constant(true),
        perAppModes: .constant([
            "com.apple.Safari": true,
            "com.microsoft.VSCode": false,
            "com.google.Chrome": true
        ]),
        showClearConfirmation: .constant(false),
        reloadAction: { }
    )
    .frame(width: 700, height: 600)
}
