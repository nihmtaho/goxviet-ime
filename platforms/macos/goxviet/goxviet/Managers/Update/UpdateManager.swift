//
//  UpdateManager.swift
//  GoxViet
//
//  Auto-update checker with DMG-based installer (mount, copy, restart).
//

import Foundation
import AppKit
import Combine

// MARK: - Update State

enum UpdateState: Equatable {
    case idle
    case checking
    case available(UpdateInfo)
    case downloading(progress: Double)
    case readyToInstall
    case installing
    case upToDate
    case error(String)
}

final class UpdateManager: NSObject, ObservableObject, LifecycleManaged, @unchecked Sendable {
    static let shared = UpdateManager()

    @Published private(set) var state: UpdateState = .idle {
        didSet {
            NotificationCenter.default.post(name: .updateStateChanged, object: nil)
        }
    }
    
    // Helper properties for UI binding
    var isChecking: Bool {
        if case .checking = state { return true }
        return false
    }
    

    
    var latestVersion: String? {
        if case .available(let info) = state { return info.version }
        return nil
    }
    
    var statusMessage: String {
        switch state {
        case .idle: return "Not checked yet"
        case .checking: return "Checking for updates..."
        case .available(let info): return "New version available: \(info.version)"
        case .downloading(let progress): return "Downloading: \(Int(progress * 100))%"
        case .readyToInstall: return "Ready to install"
        case .installing: return "Installing..."
        case .upToDate: return "You are up to date"
        case .error(let msg): return msg
        }
    }
    
    var downloadProgress: Double {
        if case .downloading(let progress) = state { return progress }
        return 0.0
    }

    @Published private(set) var lastChecked: Date?

    /// Info for the update currently downloaded and awaiting the user's confirmation.
    @Published private(set) var pendingUpdate: UpdateInfo?
    
    private var downloadSession: URLSession?
    private var downloadTask: URLSessionDownloadTask?
    private var pendingInstallerURL: URL?
    private var downloadingVersion: String?
    private var timer: Timer?
    private(set) var isRunning: Bool = false
    private let defaults: UserDefaults
    private var isUserCancelledDownload: Bool = false
    
    private let autoCheckInterval: TimeInterval = 6 * 60 * 60  // Every 6 hours

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        super.init()
    }
    
    deinit {}

    // MARK: - Public API

    func start() {
        guard !isRunning else { return }
        let timestamp = defaults.double(forKey: SettingsKey.lastUpdateCheck)
        if timestamp > 0 {
            lastChecked = Date(timeIntervalSince1970: timestamp)
        }
        restorePendingUpdate()
        isRunning = true
        refreshSchedule()
    }
    
    func refreshSchedule() {
        DispatchQueue.main.async { [weak self] in
            guard let self = self else { return }
            
            // Invalidate old timer
            ResourceManager.shared.unregister(timerIdentifier: "UpdateManager.checkTimer")
            self.timer = nil

            // Create new timer
            let newTimer = Timer.scheduledTimer(withTimeInterval: self.autoCheckInterval, repeats: true) { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.checkForUpdatesSilently()
                }
            }
            
            ResourceManager.shared.register(timer: newTimer, identifier: "UpdateManager.checkTimer")
            self.timer = newTimer
            
            // Initial check
            self.checkForUpdatesSilently()
        }
    }

    func pauseChecking() {
        if Thread.isMainThread {
            self._pauseCheckingInternal()
        } else {
            DispatchQueue.main.async { [weak self] in
                self?._pauseCheckingInternal()
            }
        }
    }
    
    private func _pauseCheckingInternal() {
        ResourceManager.shared.unregister(timerIdentifier: "UpdateManager.checkTimer")
        self.timer = nil
        Log.info("UpdateManager checking paused")
    }

    func resumeChecking() {
        if isRunning {
            refreshSchedule()
        }
    }

    func stop() {
        DispatchQueue.main.async { [weak self] in
            guard let self = self, self.isRunning else { return }
            
            ResourceManager.shared.unregister(timerIdentifier: "UpdateManager.checkTimer")
            self.timer = nil
            
            self.downloadTask?.cancel()
            self.downloadTask = nil
            
            self.downloadSession?.invalidateAndCancel()
            self.downloadSession = nil
            
            self.state = .idle
            self.isRunning = false
            
            Log.info("UpdateManager stopped")
        }
    }
    
    // MARK: - Update Checks

    func checkForUpdates(userInitiated: Bool) {
        if isChecking { 
            Log.warning("Update check already in progress, skipping")
            return 
        }

        switch state {
        case .readyToInstall, .downloading, .installing:
            Log.info("Update check skipped: an update is already in progress")
            return
        default:
            break
        }

        DispatchQueue.main.async {
            self.state = .checking
        }

        UpdateChecker.shared.checkForUpdates { [weak self] result in
            DispatchQueue.main.async { [weak self] in
                guard let self = self else { return }

                switch self.state {
                case .readyToInstall, .downloading, .installing:
                    Log.info("Update check result ignored: an update is already in progress")
                    return
                default:
                    break
                }

                self.lastChecked = Date()
                self.defaults.set(self.lastChecked!.timeIntervalSince1970, forKey: SettingsKey.lastUpdateCheck)

                switch result {
                case .available(let info):
                    self.state = .available(info)
                    if !userInitiated {
                        // Could show notification here
                        Log.info("New update available in background: \(info.version)")
                    }

                case .upToDate:
                    self.state = .upToDate

                case .error(let message):
                    self.state = .error(message)
                    Log.error("Update check failed: \(message)")
                }
            }
        }
    }
    
    func checkForUpdatesManually() {
        checkForUpdates(userInitiated: true)
    }
    
    func checkForUpdatesSilently() {
        checkForUpdates(userInitiated: false)
    }

    func downloadUpdate() {
        guard case .available(let info) = state else {
             Log.warning("Cannot download: state is not .available")
             return
        }

        pendingUpdate = info
        pendingInstallerURL = nil

        DispatchQueue.main.async {
            self.state = .downloading(progress: 0.0)
        }

        isUserCancelledDownload = false
        downloadingVersion = info.version
        let session = makeDownloadSession()
        downloadTask = session.downloadTask(with: info.downloadURL)
        downloadTask?.resume()
    }

    func cancelDownload() {
        isUserCancelledDownload = true
        downloadTask?.cancel()
        downloadTask = nil
        pendingUpdate = nil
        removePendingInstallerFile()
        pendingInstallerURL = nil
        clearPersistedPendingUpdate()
        
        DispatchQueue.main.async { [weak self] in
            self?.state = .idle
            Log.info("Download cancelled by user")
        }
    }

    // MARK: - Install

    /// Installs only after the download finished and the user asked to restart.
    @MainActor
    func installPendingUpdate() {
        guard case .readyToInstall = state, let dmgURL = pendingInstallerURL else {
            Log.warning("Cannot install: no update is ready")
            return
        }
        state = .installing
        installDMG(at: dmgURL)
    }
    
    // MARK: - Pending Update Persistence

    func persistPendingUpdate(_ info: UpdateInfo, at dmgURL: URL) {
        defaults.set(dmgURL.path, forKey: SettingsKey.pendingUpdatePath)
        defaults.set(info.version, forKey: SettingsKey.pendingUpdateVersion)
        defaults.set(info.releaseNotes, forKey: SettingsKey.pendingUpdateNotes)
    }

    private func restorePendingUpdate() {
        let path = defaults.string(forKey: SettingsKey.pendingUpdatePath)
        let version = defaults.string(forKey: SettingsKey.pendingUpdateVersion)
        let notes = defaults.string(forKey: SettingsKey.pendingUpdateNotes) ?? ""

        guard let path,
              let version,
              FileManager.default.fileExists(atPath: path),
              UpdateManager.isNewerVersion(version, than: currentAppVersion) else {
            clearPersistedPendingUpdate()
            return
        }

        let dmgURL = URL(fileURLWithPath: path)
        pendingInstallerURL = dmgURL
        pendingUpdate = UpdateInfo(version: version, downloadURL: dmgURL, releaseNotes: notes, publishedAt: nil)
        state = .readyToInstall
        Log.info("Restored pending update: \(version)")
    }

    private func clearPersistedPendingUpdate() {
        defaults.removeObject(forKey: SettingsKey.pendingUpdatePath)
        defaults.removeObject(forKey: SettingsKey.pendingUpdateVersion)
        defaults.removeObject(forKey: SettingsKey.pendingUpdateNotes)
    }

    private func removePendingInstallerFile() {
        guard let url = pendingInstallerURL else { return }
        try? FileManager.default.removeItem(at: url)
    }

    private var currentAppVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
    }

    static func isNewerVersion(_ latest: String, than current: String) -> Bool {
        let latestParts = latest.trimmingCharacters(in: CharacterSet(charactersIn: "vV"))
            .split(separator: ".").compactMap { Int($0) }
        let currentParts = current.trimmingCharacters(in: CharacterSet(charactersIn: "vV"))
            .split(separator: ".").compactMap { Int($0) }

        for idx in 0..<max(latestParts.count, currentParts.count) {
            let latestValue = idx < latestParts.count ? latestParts[idx] : 0
            let currentValue = idx < currentParts.count ? currentParts[idx] : 0
            if latestValue > currentValue { return true }
            if latestValue < currentValue { return false }
        }
        return false
    }

    private func installDMG(at dmgURL: URL) {
        DispatchQueue.global(qos: .userInitiated).async {
            let mountPoint = FileManager.default.temporaryDirectory.appendingPathComponent("goxviet-mount-\(UUID().uuidString)")
            try? FileManager.default.createDirectory(at: mountPoint, withIntermediateDirectories: true)

            let attached = self.runShell("hdiutil attach '\(dmgURL.path)' -nobrowse -quiet -mountpoint '\(mountPoint.path)'")
            guard attached.ok else {
                self.finishError("Cannot mount installer")
                DispatchQueue.main.async { NSWorkspace.shared.open(dmgURL) }
                return
            }

            guard let appBundle = self.findAppBundle(in: mountPoint) else {
                self.finishError("Installer missing app bundle")
                _ = self.runShell("hdiutil detach '\(mountPoint.path)' -force -quiet")
                DispatchQueue.main.async { NSWorkspace.shared.open(dmgURL) }
                return
            }

            let tempApp = "/tmp/GoxViet-update-\(UUID().uuidString).app"
            let copyResult = self.runShell("cp -R '\(appBundle.path)' '\(tempApp)'")
            guard copyResult.ok else {
                self.finishError("Cannot prepare update")
                _ = self.runShell("hdiutil detach '\(mountPoint.path)' -force -quiet")
                return
            }

            _ = self.runShell("hdiutil detach '\(mountPoint.path)' -force -quiet")

            // The update is staged and the relaunch is underway; no pending update remains.
            DispatchQueue.main.async {
                self.removePendingInstallerFile()
                self.clearPersistedPendingUpdate()
            }
            self.relaunchWithNewApp(tempApp: tempApp)
        }
    }

    nonisolated private func findAppBundle(in mountPoint: URL) -> URL? {
        let enumerator = FileManager.default.enumerator(at: mountPoint, includingPropertiesForKeys: nil)
        while let item = enumerator?.nextObject() as? URL {
            if item.pathExtension.lowercased() == "app" { return item }
        }
        return nil
    }

    nonisolated private func finishError(_ msg: String) {
        DispatchQueue.main.async {
            // Keep the cached DMG: a failed install can still be recovered manually.
            self.clearPersistedPendingUpdate()
            self.state = .error(msg)
        }
    }

#if DEBUG
    func simulateState(_ newState: UpdateState) {
        if Thread.isMainThread {
            state = newState
        } else {
            DispatchQueue.main.async {
                self.state = newState
            }
        }
    }
#endif
    
    // Kept robust implementation
    nonisolated private func relaunchWithNewApp(tempApp: String) {
        DispatchQueue.main.async {
            self.state = .installing
            InputManager.shared.stop()
        }

        let destApp = Bundle.main.bundlePath
        let logFile = "/tmp/goxviet_update.log"


        let currentPID = ProcessInfo.processInfo.processIdentifier
        
        let debugScript = """
        echo "Starting update at $(date)" > "\(logFile)"
        echo "PID to wait for: \(currentPID)" >> "\(logFile)"
        echo "Temp App: \(tempApp)" >> "\(logFile)"
        echo "Dest App: \(destApp)" >> "\(logFile)"

        is_running() { kill -0 $1 > /dev/null 2>&1; }

        echo "Waiting for PID \(currentPID) to exit..." >> "\(logFile)"
        MAX_RETRIES=100
        COUNT=0
        while is_running \(currentPID); do
            sleep 0.1
            COUNT=$((COUNT+1))
            if [ $COUNT -ge $MAX_RETRIES ]; then
                echo "Timeout waiting for PID \(currentPID)" >> "\(logFile)"
                pkill -P \(currentPID)
                kill -9 \(currentPID)
                break
            fi
        done

        echo "Process terminated (or timeout), proceeding with update..." >> "\(logFile)"

        log() { echo "$1" >> "\(logFile)"; }

        log "Updating app bundle in-place to preserve TCC permissions..."
        UPDATE_SUCCESS=0

        # Strategy 1: rsync in-place (preserves dest directory inode — TCC-friendly)
        if command -v rsync >/dev/null 2>&1; then
            if rsync -a --delete "\(tempApp)/" "\(destApp)/" 2>>"\(logFile)"; then
                rm -rf "\(tempApp)"
                log "rsync in-place update successful (inode preserved)"
                UPDATE_SUCCESS=1
            else
                log "rsync failed (exit $?), falling back..."
            fi
        fi

        # Strategy 2: ditto WITHOUT prior rm -rf (preserves dest directory inode)
        if [ $UPDATE_SUCCESS -eq 0 ]; then
            if ditto "\(tempApp)" "\(destApp)" 2>>"\(logFile)"; then
                rm -rf "\(tempApp)"
                log "ditto in-place copy successful (inode preserved)"
                UPDATE_SUCCESS=1
            else
                log "ditto failed, falling back to destructive replace..."
            fi
        fi

        # Strategy 3: last-resort destructive replace (may revoke TCC permission)
        if [ $UPDATE_SUCCESS -eq 0 ]; then
            rm -rf "\(destApp)"
            if mv "\(tempApp)" "\(destApp)" 2>/dev/null; then
                log "Destructive mv replace succeeded (TCC may be revoked)"
                UPDATE_SUCCESS=1
            else
                log "All update strategies failed"
                exit 1
            fi
        fi

        log "Relaunching app..."
        if open "\(destApp)" --args --post-update; then
            log "App launch successful"
        else
            log "Failed to open app"
        fi
        """
        
        let scriptPath = FileManager.default.temporaryDirectory.appendingPathComponent("goxviet_update.sh").path
        do {
            try debugScript.write(toFile: scriptPath, atomically: true, encoding: .utf8)
            try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: scriptPath)
        } catch {
            DispatchQueue.main.async { Log.error("Failed to create update script: \(error)") }
            return
        }
        
        let command = "nohup /bin/sh \"\(scriptPath)\" > /dev/null 2>&1 &"
        let task = Process()
        task.launchPath = "/bin/sh"
        task.arguments = ["-c", command]
        try? task.run()

        DispatchQueue.main.async { NSApp.terminate(nil) }
    }

    @discardableResult
    nonisolated private func runShell(_ command: String) -> (output: String, ok: Bool) {
        let process = Process()
        let pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: "/bin/bash")
        process.arguments = ["-c", command]
        process.standardOutput = pipe
        process.standardError = pipe
        try? process.run()
        process.waitUntilExit()
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        let output = String(data: data, encoding: .utf8) ?? ""
        return (output.trimmingCharacters(in: .whitespacesAndNewlines), process.terminationStatus == 0)
    }
}

private extension UpdateManager {
    func makeDownloadSession() -> URLSession {
        if let existing = downloadSession { return existing }
        let config = URLSessionConfiguration.default
        config.waitsForConnectivity = true
        config.timeoutIntervalForRequest = 20
        config.timeoutIntervalForResource = 120
        let session = URLSession(configuration: config, delegate: self, delegateQueue: .main)
        downloadSession = session
        return session
    }
}

// MARK: - URLSession Download Delegate

extension UpdateManager: @preconcurrency URLSessionDownloadDelegate {
    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask,
                    didFinishDownloadingTo location: URL) {
        let cacheDir = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("GoxViet", isDirectory: true)
        let version = downloadingVersion ?? "latest"
        let dmgPath = cacheDir.appendingPathComponent("GoxViet-\(version)-unsigned.dmg")

        do {
            try FileManager.default.createDirectory(at: cacheDir, withIntermediateDirectories: true)
            if FileManager.default.fileExists(atPath: dmgPath.path) {
                try FileManager.default.removeItem(at: dmgPath)
            }
            try FileManager.default.copyItem(at: location, to: dmgPath)
            
            let sessionToCleanup = self.downloadSession
            self.downloadSession = nil
            if let session = sessionToCleanup {
                session.finishTasksAndInvalidate()
            }
            
            self.pendingInstallerURL = dmgPath
            if let info = self.pendingUpdate {
                self.persistPendingUpdate(info, at: dmgPath)
            }
            DispatchQueue.main.async {
                self.state = .readyToInstall
                Log.info("Update downloaded; waiting for user confirmation to install")
            }
        } catch {
            pendingUpdate = nil
            pendingInstallerURL = nil
            finishError("Cannot save installer: \(error.localizedDescription)")
        }
    }

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask,
                    didWriteData bytesWritten: Int64, totalBytesWritten: Int64,
                    totalBytesExpectedToWrite: Int64) {
        let progress = Double(totalBytesWritten) / Double(totalBytesExpectedToWrite)
        DispatchQueue.main.async {
            self.state = .downloading(progress: progress)
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        defer {
            let sessionToCleanup = self.downloadSession
            self.downloadSession = nil
            if let session = sessionToCleanup {
                session.finishTasksAndInvalidate()
            }
        }
        
        guard let error = error else { return }
        
        if (error as NSError).code == NSURLErrorCancelled {
            if !isUserCancelledDownload {
                DispatchQueue.main.async {
                    self.state = .idle
                }
            }
            isUserCancelledDownload = false
        } else {
            pendingUpdate = nil
            pendingInstallerURL = nil
            finishError("Download failed: \(error.localizedDescription)")
        }
    }
}


