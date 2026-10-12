//
//  SettingsProviding.swift
//  GoxViet
//
//  Settings seam used by the input path (Phase 3, Task 5, Step 5).
//  Covers exactly the read surface the pipeline/policy and key handling
//  consume; writes and the remaining surface stay on SettingsManager.
//

/// Read surface of SettingsManager consumed on the input path.
protocol SettingsProviding {
    var isEnabled: Bool { get }
    var smartModeEnabled: Bool { get }
    var autoDisableForNonLatin: Bool { get }
    var shiftBackspaceEnabled: Bool { get }
    var instantRestoreEnabled: Bool { get }
}

extension SettingsManager: SettingsProviding {}
