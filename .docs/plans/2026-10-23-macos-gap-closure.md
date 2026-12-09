# macOS Gap Closure & Deduplication Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Lấp các gap hành vi và xoá trùng lặp trong tầng Swift macOS mà không đổi UX hiện có.

**Architecture:** Năm lát cắt dọc độc lập (injection → system integration → shell UI → per-app store → infrastructure). Mỗi lát build + test xanh trước khi sang lát sau. Không đụng Rust core hay FFI, trừ việc expose một hàm đã có (`ime_restore_word_v2`).

**Tech Stack:** Swift 6, AppKit + SwiftUI, XCTest, `xcodebuild`.

**Spec:** `.docs/specs/2026-10-23-macos-gap-closure-design.md`

## Global Constraints

- Không có comment, tên file, hay tài liệu nào nhắc tên project tham chiếu. Mô tả hành vi.
- Mọi lời gọi FFI thô chỉ nằm trong `platforms/macos/goxviet/goxviet/Core/RustBridgeV2.swift`.
- Mọi cập nhật UI trên `MainActor`.
- Injection giữ nguyên đồng bộ trên thread của event tap.
- Không đổi tên brand: `GoxViet` / `Gõ Việt` / `goxviet`.
- Key `UserDefaults` mới dùng prefix `com.goxviet.ime.`.
- Test command (chạy từ repo root):
  ```bash
  xcodebuild test -project platforms/macos/goxviet/goxviet.xcodeproj -scheme goxviet \
    -destination 'platform=macOS' CODE_SIGNING_ALLOWED=NO \
    -only-testing:goxvietTests/<TestClass>
  ```
- Commit theo Conventional Commits, scope `macos`.
- Build full trước khi kết thúc mỗi lát:
  ```bash
  xcodebuild build -project platforms/macos/goxviet/goxviet.xcodeproj -scheme goxviet \
    -destination 'platform=macOS' CODE_SIGNING_ALLOWED=NO
  ```

## Review Focus

- **Secure input đang bật** (Terminal `sudo`, 1Password): người dùng gõ tiếng Việt, engine phải không chèn gì, buffer bị xoá, menu bar hiện khoá và tên app giữ khoá.
- **Bàn phím không có `fn` + phím tắt thứ hai bật**: tổ hợp thứ hai phải toggle đúng, và không được kích hoạt khi có thêm modifier lạ.
- **Backspace ngay sau space ở giữa câu** (`"xin chào |bạn"`): không được restore từ "chào"; chỉ restore khi cursor đứng ngay sau đúng một space/dấu câu và từ trước đó là từ tiếng Việt/ASCII.
- **Update đã tải xong rồi người dùng thoát app**: lần mở sau vẫn thấy "Khởi động lại để cập nhật", DMG còn, không tự cài.
- **Migrate per-app với bundle ID không còn cài hoặc key cũ hỏng**: không crash, không mất entry, không ghi đè setting mới.
- **`.selection` trong ô nhập không nhận text**: không được để lại rác trong clipboard người dùng.

---

## Lát 1 — Injection đúng trước

### Task 1: `delayPreset` optional + `resolveStrategy`

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Models/PerAppInjectionProfile.swift`
- Modify: `platforms/macos/goxviet/goxviet/Managers/Input/InjectionCoordinator.swift`
- Test: `platforms/macos/goxviet/goxvietTests/InjectionStrategyTests.swift` (create)

**Interfaces:**
- Consumes: `PerAppInjectionProfile { bundleId: String; delayPreset: DelayPreset?; injectionMethod: InjectionOverride }`
- Produces:
  - `PerAppInjectionProfile.delayPreset: DelayPreset?` (`nil` = auto-detect)
  - `func resolveStrategy(profile: PerAppInjectionProfile, detected: (InjectionMethod, (UInt32, UInt32, UInt32))) -> (InjectionMethod, (UInt32, UInt32, UInt32))`
  - `func injectionMethod(for override: InjectionOverride, detected: InjectionMethod) -> InjectionMethod`

- [ ] **Step 1: Write the failing test**

```swift
// goxvietTests/InjectionStrategyTests.swift
import XCTest
@testable import goxviet

final class InjectionStrategyTests: XCTestCase {
    func testAutoUsesDetectedMethodAndDelays() {
        var profile = PerAppInjectionProfile(bundleId: "a")
        profile.injectionMethod = .auto
        profile.delayPreset = nil
        let detected: (InjectionMethod, (UInt32, UInt32, UInt32)) = (.fast, (100, 500, 100))
        let result = resolveStrategy(profile: profile, detected: detected)
        XCTAssertEqual(result.0, .fast)
        XCTAssertEqual(result.1.0, 100)
        XCTAssertEqual(result.1.1, 500)
        XCTAssertEqual(result.1.2, 100)
    }

    func testExplicitMethodWinsOverDetection() {
        var profile = PerAppInjectionProfile(bundleId: "a")
        profile.injectionMethod = .charByChar
        profile.delayPreset = nil
        let detected: (InjectionMethod, (UInt32, UInt32, UInt32)) = (.fast, (0, 0, 0))
        let result = resolveStrategy(profile: profile, detected: detected)
        XCTAssertEqual(result.0, .charByChar)
        XCTAssertEqual(result.1.1, 0, "delay detected phải được giữ khi preset nil")
    }

    func testProfileDelayWinsWhenSet() {
        var profile = PerAppInjectionProfile(bundleId: "a")
        profile.injectionMethod = .slow
        profile.delayPreset = .high
        let result = resolveStrategy(profile: profile, detected: (.fast, (0, 0, 0)))
        XCTAssertEqual(result.0, .slow)
        XCTAssertEqual(result.1.2, 8000)
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/InjectionStrategyTests`
Expected: FAIL — `cannot find 'resolveStrategy' in scope`.

- [ ] **Step 3: Implement in `InjectionCoordinator.swift`**

- Đổi `PerAppInjectionProfile.delayPreset` thành `DelayPreset?` (default `nil`).
- Thêm ở file scope:

```swift
func injectionMethod(for override: InjectionOverride, detected: InjectionMethod) -> InjectionMethod {
    switch override {
    case .auto: return detected
    case .fast: return .fast
    case .slow: return .slow
    case .charByChar: return .charByChar
    case .selection: return .selection
    case .emptyCharPrefix: return .emptyCharPrefix
    }
}

func resolveStrategy(
    profile: PerAppInjectionProfile,
    detected: (InjectionMethod, (UInt32, UInt32, UInt32))
) -> (InjectionMethod, (UInt32, UInt32, UInt32)) {
    let method = injectionMethod(for: profile.injectionMethod, detected: detected.0)
    let delays = profile.delayPreset?.delays ?? detected.1
    return (method, delays)
}
```

Rewrite `inject(_:backspaces:proxy:)` to call `detectMethod()` once, then `resolveStrategy`, then dispatch on the resolved method. `.selection` with `backspaces == 0` keeps falling back to `.fast`.

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/InjectionStrategyTests`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add platforms/macos/goxviet/goxviet/Managers/Input/InjectionCoordinator.swift \
        platforms/macos/goxviet/goxvietTests/InjectionStrategyTests.swift
git commit -m "fix(macos): let explicit per-app injection method override detection"
```

---

### Task 2: `.selection` không dùng clipboard

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Managers/Injection/TextInjectionHelper.swift:182-221`
- Test: `platforms/macos/goxviet/goxvietTests/SelectionInjectionTests.swift` (create)

**Interfaces:**
- Produces: `enum SelectionMode: Equatable { case backspaces(Int); case selectThenType(bs: Int) }` và `func selectionMode(bs: Int, text: String) -> SelectionMode`

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
@testable import goxviet

final class SelectionInjectionTests: XCTestCase {
    func testEmptyTextDeletesWithBackspaces() {
        XCTAssertEqual(selectionMode(bs: 3, text: ""), .backspaces(3))
    }
    func testReplacementSelectsThenTypes() {
        XCTAssertEqual(selectionMode(bs: 2, text: "việt"), .selectThenType(bs: 2))
    }
    func testNoBackspacesStillTypes() {
        XCTAssertEqual(selectionMode(bs: 0, text: "a"), .selectThenType(bs: 0))
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/SelectionInjectionTests`
Expected: FAIL — `cannot find 'selectionMode'`.

- [ ] **Step 3: Rewrite `injectViaSelection`**

```swift
enum SelectionMode: Equatable {
    case backspaces(Int)
    case selectThenType(bs: Int)
}

func selectionMode(bs: Int, text: String) -> SelectionMode {
    text.isEmpty ? .backspaces(bs) : .selectThenType(bs: bs)
}
```

Trong `injectViaSelection`, theo mode:
- `.backspaces(n)`: post `n` backspace, `usleep(selDelay)` mỗi cái (giữ nguyên như hiện tại).
- `.selectThenType(bs)`: post `bs` lần Shift+← (`selDelay` mỗi lần), `usleep(waitDelay)`, rồi `postText(text, source: src, delay: 2000)` — gõ text thay thế selection.

Xoá toàn bộ `NSPasteboard.general` và `postKey(0x09, flags: .maskCommand)`. Cập nhật doc comment: "Gõ text vào selection, không chạm clipboard."

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/SelectionInjectionTests`
Expected: PASS.

- [ ] **Step 5: Verify no pasteboard left**

Run: `grep -n "NSPasteboard" platforms/macos/goxviet/goxviet/Managers/Injection/TextInjectionHelper.swift`
Expected: no output.

- [ ] **Step 6: Commit**

```bash
git add platforms/macos/goxviet/goxviet/Managers/Injection/TextInjectionHelper.swift \
        platforms/macos/goxviet/goxvietTests/SelectionInjectionTests.swift
git commit -m "fix(macos): stop overwriting the clipboard during selection injection"
```

---

### Task 3: Một ký tự vô hình duy nhất cho `.emptyCharPrefix`

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Managers/Injection/TextInjectionHelper.swift`
- Modify: `platforms/macos/goxviet/goxviet/Managers/Input/InjectionCoordinator.swift:36-37`
- Test: `platforms/macos/goxviet/goxvietTests/EmptyCharPrefixTests.swift` (create)

**Interfaces:**
- Produces: `let emptyCharPrefix: Character = "\u{202F"}` và `func prefixedText(_ text: String, method: InjectionMethod) -> (text: String, extraBackspaces: Int)`

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
@testable import goxviet

final class EmptyCharPrefixTests: XCTestCase {
    func testEmptyCharPrefixAddsOnePrefixAndOneBackspace() {
        let result = prefixedText("việt", method: .emptyCharPrefix)
        XCTAssertEqual(result.text, "\u{202F}việt")
        XCTAssertEqual(result.extraBackspaces, 1)
    }
    func testOtherMethodsAreUntouched() {
        XCTAssertEqual(prefixedText("việt", method: .fast).text, "việt")
        XCTAssertEqual(prefixedText("việt", method: .fast).extraBackspaces, 0)
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/EmptyCharPrefixTests`
Expected: FAIL — `cannot find 'prefixedText'`.

- [ ] **Step 3: Implement and wire**

Thêm `prefixedText` ở file scope trong `TextInjectionHelper.swift`. Trong `injectSync`, bỏ khối U+202F hiện có và thay bằng:

```swift
let (payload, extraBackspaces) = prefixedText(text, method: method)
```
rồi dùng `payload` và `bs + extraBackspaces` cho toàn bộ phần backspace/text.

Trong `InjectionCoordinator.inject`, bỏ `"\u{200B}" + text` → truyền `text` nguyên bản cho `.emptyCharPrefix`.

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/EmptyCharPrefixTests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "fix(macos): send a single invisible prefix for autocomplete fields"
```

---

### Task 4: Migrate delay preset cũ trong manager

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Managers/PerAppInjectionManager.swift`
- Test: `platforms/macos/goxviet/goxvietTests/PerAppInjectionTests.swift`

**Interfaces:**
- Produces: `PerAppInjectionManager.init(defaults: UserDefaults = .standard)`

- [ ] **Step 1: Write the failing test**

Thêm vào `PerAppInjectionTests.swift`:

```swift
func testLegacyZeroDelayMigratesToAuto() throws {
    let suite = UserDefaults(suiteName: "migrate-\(UUID().uuidString)")!
    let legacy = #"{"com.example.app":{"bundleId":"com.example.app","delayPreset":0,"injectionMethod":-1,"isEnabled":true}}"#
    suite.set(Data(legacy.utf8), forKey: "perAppInjectionProfiles")

    let manager = PerAppInjectionManager(defaults: suite)
    XCTAssertNil(manager.profile(for: "com.example.app").delayPreset)
}

func testNonZeroDelayIsPreserved() throws {
    let suite = UserDefaults(suiteName: "migrate-\(UUID().uuidString)")!
    let legacy = #"{"com.example.app":{"bundleId":"com.example.app","delayPreset":3,"injectionMethod":-1,"isEnabled":true}}"#
    suite.set(Data(legacy.utf8), forKey: "perAppInjectionProfiles")

    let manager = PerAppInjectionManager(defaults: suite)
    XCTAssertEqual(manager.profile(for: "com.example.app").delayPreset, .high)
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/PerAppInjectionTests`
Expected: FAIL — `PerAppInjectionManager` không có `init(defaults:)`.

- [ ] **Step 3: Implement**

- `PerAppInjectionManager` giữ `private let defaults: UserDefaults`, `init(defaults: UserDefaults = .standard)`, `shared = PerAppInjectionManager()`.
- `save()`/`load()` dùng `defaults` thay vì `.standard`.
- Trong `load()`, sau decode: `profiles = decoded.mapValues { var p = $0; if p.delayPreset == .none { p.delayPreset = nil }; return p }`, ghi lại ngay, và `Log.info("per-app: migrated legacy delay preset")` một lần.
- `reset(bundleId:)` tạo profile với `delayPreset = .closest(to: detectStrategyForBundle(bundleId).1)` — nếu chưa có hàm đó (Task 15 tạo), để `nil` ở task này.

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/PerAppInjectionTests`
Expected: PASS (bao gồm test cũ).

- [ ] **Step 5: Commit**

```bash
git commit -am "fix(macos): treat an unset per-app delay preset as auto-detect"
```

---

### Task 5: Xoá nhánh AX chết

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Managers/Injection/TextInjectionHelper.swift`
- Modify: `platforms/macos/goxviet/goxviet/Managers/Input/InjectionCoordinator.swift`

- [ ] **Step 1: Delete dead symbols**

Xoá `injectViaAX`, `injectViaAXWithFallback`, `injectViaAutocomplete`, case `.axDirect` trong `InjectionMethod`, và mọi `as!` đi kèm. Grep để chắc không còn tham chiếu:

Run: `grep -rn "axDirect\|injectViaAX\|injectViaAutocomplete" platforms/macos/goxviet/goxviet`
Expected: không còn kết quả.

- [ ] **Step 2: Build**

Run: build command ở Global Constraints.
Expected: `BUILD SUCCEEDED`.

- [ ] **Step 3: Commit**

```bash
git commit -am "refactor(macos): remove unreachable AX injection path"
```

---

## Lát 2 — Tích hợp hệ thống

### Task 6: Launch at login

**Files:**
- Create: `platforms/macos/goxviet/goxviet/Services/LaunchAtLoginManager.swift`
- Modify: `platforms/macos/goxviet/goxviet/Core/SettingsKeys.swift`
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/GeneralSettingsView.swift`
- Modify: `platforms/macos/goxviet/goxviet/App/AppDelegate.swift` (sau khi onboarding xong)
- Test: `platforms/macos/goxviet/goxvietTests/LaunchAtLoginManagerTests.swift` (create)

**Interfaces:**
- Produces:
  ```swift
  protocol LoginItemService {
      var status: SMAppService.Status { get }
      func register() throws
      func unregister() throws
  }
  final class LaunchAtLoginManager: ObservableObject {
      static let shared: LaunchAtLoginManager
      init(service: LoginItemService = SystemLoginItemService(), defaults: UserDefaults = .standard)
      @Published private(set) var isEnabled: Bool
      func setEnabled(_ enabled: Bool) throws
      func applyAutoEnableIfNeeded()
  }
  ```
- Keys: `SettingsKey.launchAtLoginEnabled`, `SettingsKey.launchAtLoginUserDisabled`.

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
import ServiceManagement
@testable import goxviet

final class MockLoginItemService: LoginItemService {
    var status: SMAppService.Status = .notRegistered
    var registerCalls = 0
    var unregisterCalls = 0
    var registerError: Error?
    func register() throws { registerCalls += 1; if let e = registerError { throw e }; status = .enabled }
    func unregister() throws { unregisterCalls += 1; status = .notRegistered }
}

final class LaunchAtLoginManagerTests: XCTestCase {
    func testRequiresApprovalCountsAsEnabled() {
        let service = MockLoginItemService(); service.status = .requiresApproval
        let manager = LaunchAtLoginManager(service: service, defaults: UserDefaults(suiteName: UUID().uuidString)!)
        XCTAssertTrue(manager.isEnabled)
    }
    func testAutoEnableRegistersOnce() {
        let service = MockLoginItemService()
        let manager = LaunchAtLoginManager(service: service, defaults: UserDefaults(suiteName: UUID().uuidString)!)
        manager.applyAutoEnableIfNeeded()
        manager.applyAutoEnableIfNeeded()
        XCTAssertEqual(service.registerCalls, 1)
    }
    func testUserDisabledBlocksAutoEnable() {
        let service = MockLoginItemService()
        let defaults = UserDefaults(suiteName: UUID().uuidString)!
        let manager = LaunchAtLoginManager(service: service, defaults: defaults)
        try? manager.setEnabled(false)
        manager.applyAutoEnableIfNeeded()
        XCTAssertEqual(service.registerCalls, 0)
    }
    func testUnregisterWhenRequiresApproval() throws {
        let service = MockLoginItemService(); service.status = .requiresApproval
        let manager = LaunchAtLoginManager(service: service, defaults: UserDefaults(suiteName: UUID().uuidString)!)
        try manager.setEnabled(false)
        XCTAssertEqual(service.unregisterCalls, 1)
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/LaunchAtLoginManagerTests`
Expected: FAIL — types not found.

- [ ] **Step 3: Implement**

- `SystemLoginItemService` bọc `SMAppService.mainApp`.
- `isEnabled` true khi `.enabled` hoặc `.requiresApproval`.
- `setEnabled(false)` → set `launchAtLoginUserDisabled = true` rồi `unregister()` nếu status là `.enabled`/`.requiresApproval`.
- `setEnabled(true)` → clear `launchAtLoginUserDisabled`, `register()` khi status là `.notRegistered`/`.notFound`.
- `applyAutoEnableIfNeeded()` → return nếu `userDisabled`; register một lần khi `.notRegistered`.
- `AppDelegate`: gọi `applyAutoEnableIfNeeded()` ngay sau khi `hasCompletedOnboarding = true` (chỗ đóng onboarding). Trong `applicationDidBecomeActive` chỉ gọi `refreshStatus()` (cập nhật `isEnabled` từ `service.status`, không register) — người dùng gỡ trong System Settings thì app tôn trọng, không đăng ký lại.
- UI: `Toggle` "Khởi động cùng hệ thống" trong section Hệ thống của General; khi `status == .requiresApproval`, hiện nút "Mở Login Items" → `NSWorkspace.shared.open(URL(string: "x-apple.systempreferences:com.apple.LoginItems-Settings.extension")!)`.

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/LaunchAtLoginManagerTests`
Expected: PASS.

- [ ] **Step 5: Manual verification**

Build app, chạy từ `/Applications`, bật toggle, kiểm trong System Settings → General → Login Items có `GoxViet`; tắt toggle, kiểm nó biến mất.

- [ ] **Step 6: Commit**

```bash
git commit -am "feat(macos): add launch at login"
```

---

### Task 7: Secure input awareness

**Files:**
- Create: `platforms/macos/goxviet/goxviet/Services/SecureInputMonitor.swift`
- Modify: `platforms/macos/goxviet/goxviet/App/AppDelegate.swift` (menu icon + start/stop)
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/GeneralSettingsView.swift` (banner)
- Test: `platforms/macos/goxviet/goxvietTests/SecureInputMonitorTests.swift` (create)

**Interfaces:**
- Produces:
  ```swift
  final class SecureInputMonitor: ObservableObject {
      static let shared: SecureInputMonitor
      @Published private(set) var isBlocked: Bool
      private(set) var holderName: String?
      func start()
      func stop()
      func refresh()
      static func holderPID(fromConsoleUser value: Any?) -> pid_t?
  }
  ```
- Notification: `Notification.Name.secureInputChanged`.

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
@testable import goxviet

final class SecureInputMonitorTests: XCTestCase {
    func testParsesNSNumberPID() {
        XCTAssertEqual(SecureInputMonitor.holderPID(fromConsoleUser: NSNumber(value: 4242)), 4242)
    }
    func testRejectsZeroAndNil() {
        XCTAssertNil(SecureInputMonitor.holderPID(fromConsoleUser: nil))
        XCTAssertNil(SecureInputMonitor.holderPID(fromConsoleUser: NSNumber(value: 0)))
        XCTAssertNil(SecureInputMonitor.holderPID(fromConsoleUser: "not a pid"))
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/SecureInputMonitorTests`
Expected: FAIL — type not found.

- [ ] **Step 3: Implement**

- `refresh()`: `IsSecureEventInputEnabled()`; khi true đọc holder PID từ `IORegistryEntryCreateCFProperty` của `IOConsoleUsers` (`kCGSSessionSecureInputPID`) — tách hàm thuần `holderPID(fromConsoleUser:)`; resolve tên qua `NSRunningApplication(processIdentifier:)?.localizedName`.
- Khi chuyển sang blocked: `try? RustBridgeV2.shared.resetBuffer()`, post `.secureInputChanged`.
- Poll `Timer` 2 s; refresh thêm khi `NSWorkspace.didWakeNotification`, `NSApplication.didBecomeActiveNotification`, `NSEvent.addGlobalMonitorForEvents(matching: .leftMouseUp)`.
- `AppDelegate`: start sau `InputManager.start()`, stop trong `applicationWillTerminate`; quan sát `.secureInputChanged` để đổi `statusItem.button.image` sang `NSImage(systemSymbolName: "lock.fill")` và tooltip "Tạm dừng · Secure Input (<tên>)".
- General: banner màu cam phía trên section Bộ gõ khi `isBlocked`, text "Bộ gõ đang tạm dừng vì <app> đang bật Secure Input".

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/SecureInputMonitorTests`
Expected: PASS.

- [ ] **Step 5: Manual verification**

Mở Terminal, chạy `sudo -v` (secure input bật) rồi gõ: không có ký tự nào được chèn, icon khoá hiện, banner hiện. Thoát `sudo`, gõ lại bình thường.

- [ ] **Step 6: Commit**

```bash
git commit -am "feat(macos): detect secure input and show it in menu bar and settings"
```

---

### Task 8: Update hỏi trước khi cài

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Managers/Update/UpdateManager.swift:440-465`
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/AboutSettingsView.swift`
- Modify: `platforms/macos/goxviet/goxviet/App/AppDelegate.swift`
- Test: `platforms/macos/goxviet/goxvietTests/UpdateFlowTests.swift` (create)

**Interfaces:**
- Produces: `func installPendingUpdate()` — chỉ cài khi `state == .readyToInstall`, ngược lại no-op.

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
@testable import goxviet

@MainActor
final class UpdateFlowTests: XCTestCase {
    func testInstallIsIgnoredWhenNothingIsReady() {
        let manager = UpdateManager.shared
        manager.installPendingUpdate()   // state == .idle
        if case .installing = manager.state {
            XCTFail("must not install without a ready-to-install update")
        }
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/UpdateFlowTests`
Expected: FAIL — method not found.

- [ ] **Step 3: Implement**

- Xoá `DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { self.installDMG(...) }` trong download completion. Chỉ set `state = .readyToInstall`.
- Thêm `func installPendingUpdate()` chứa guard `case .readyToInstall` rồi gọi `installDMG`.
- Xoá `skipVersion` field và mọi chỗ đọc/ghi.
- About: khi `.readyToInstall` hiện release notes (nếu có) + nút "Khởi động lại để cập nhật" gọi `installPendingUpdate()`.
- AppDelegate menu item "Kiểm tra cập nhật…" → nếu ready thì title "Khởi động lại để cập nhật" và gọi `installPendingUpdate()`.

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/UpdateFlowTests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "fix(macos): wait for user confirmation before installing an update"
```

---

### Task 9: Tách notification trạng thái IME khỏi trạng thái update

**Files:**
- Modify: `Core/TypedNotifications.swift`, `Core/SettingsManager.swift`,
  `Managers/PerAppModeManagerEnhanced.swift`, `App/AppDelegate.swift`,
  `UI/MenuBar/SmartModeIndicator.swift`

- [ ] **Step 1: Rename**

`.updateStateChanged` đang được dùng cho cả IME on/off. Đổi các chỗ thuộc IME sang `.imeStateChanged`; giữ `.updateStateChanged` cho `UpdateManager`.

Run: `grep -rn "updateStateChanged\|imeStateChanged" platforms/macos/goxviet/goxviet`
Expected sau khi sửa: `UpdateManager.swift` là nơi duy nhất còn `.updateStateChanged`; các file còn lại dùng `.imeStateChanged`.

- [ ] **Step 2: Build**

Run: build command.
Expected: `BUILD SUCCEEDED`.

- [ ] **Step 3: Commit**

```bash
git commit -am "refactor(macos): separate IME state notification from update state"
```

---

## Lát 3 — Shell UI

### Task 10: Menu bar header, About, update item

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/App/AppDelegate.swift` (`setupMenu`)
- Test: `platforms/macos/goxviet/goxvietTests/MenuBarFormattingTests.swift` (create)

**Interfaces:**
- Produces:
  - `func menuBarSubtitle(enabled: Bool, method: Int, shortcut: KeyboardShortcut) -> String` (file scope trong `UI/MenuBar/MenuBarFormatting.swift`, create)
  - `final class SettingsTabSelection: ObservableObject { static let shared; @Published var tab: Int }` trong `SettingsWindowCoordinator.swift`

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
@testable import goxviet

final class MenuBarFormattingTests: XCTestCase {
    func testEnabledTelex() {
        XCTAssertEqual(
            menuBarSubtitle(enabled: true, method: 0, shortcut: KeyboardShortcut.default),
            "Telex · ⌃ Space"
        )
    }
    func testDisabled() {
        XCTAssertEqual(
            menuBarSubtitle(enabled: false, method: 1, shortcut: KeyboardShortcut.default),
            "Đã tắt · ⌃ Space"
        )
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/MenuBarFormattingTests`
Expected: FAIL — `cannot find 'menuBarSubtitle'`.

- [ ] **Step 3: Implement**

- `menuBarSubtitle` dựng từ `SettingsManager.isEnabled`, `inputMethod`, `KeyboardShortcut.load().displayParts.joined(separator: " ")`.
- Menu: thêm item đầu tiên là `NSMenuItem` với `view` custom: logo 32pt (`NSApp.applicationIconImage`), tên "Gõ Việt" bold, subtitle ở trên, switch bind `SettingsManager.isEnabled` (gọi `InputManager.setEnabled`).
- Tab selection: thêm `SettingsTabSelection` và đổi `@State private var selectedTab` trong `SettingsWindowCoordinator` thành `@ObservedObject private var tabSelection = SettingsTabSelection.shared` bind `$tabSelection.tab`.
- "Giới thiệu": set `SettingsTabSelection.shared.tab = 4` rồi gọi `openSettings()`.
- "Kiểm tra cập nhật…" đổi title theo `UpdateManager.state` (Task 8).

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/MenuBarFormattingTests`
Expected: PASS.

- [ ] **Step 5: Manual verification**

Mở menu: header hiện logo/tên/subtitle đúng kiểu gõ; toggle trong header đổi trạng thái; About mở đúng tab; khi có update ready, item đổi title.

- [ ] **Step 6: Commit**

```bash
git commit -am "feat(macos): richer menu bar with header, about and update actions"
```

---

### Task 11: Phím tắt bật/tắt thứ hai

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Core/SettingsKeys.swift`
- Modify: `platforms/macos/goxviet/goxviet/Core/SettingsManager.swift`
- Modify: `platforms/macos/goxviet/goxviet/Managers/Input/InputManager.swift`
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/GeneralSettingsView.swift`
- Test: `platforms/macos/goxviet/goxvietTests/KeyboardShortcutTests.swift` (create)

**Interfaces:**
- Produces: `SettingsManager.secondaryToggleShortcutEnabled: Bool`, `SettingsManager.secondaryToggleShortcut: KeyboardShortcut`; `func matchesToggleShortcut(primary: KeyboardShortcut, secondary: KeyboardShortcut?, keyCode: UInt16, flags: CGEventFlags) -> Bool`

- [ ] **Step 1: Write the failing test**

Tạo `KeyboardShortcutTests.swift`:

```swift
func testSecondaryToggleAlsoMatches() {
    let primary = KeyboardShortcut.default
    let secondary = KeyboardShortcut(keyCode: 0x31, modifiers: CGEventFlags.maskControl.rawValue | CGEventFlags.maskShift.rawValue)
    XCTAssertTrue(matchesToggleShortcut(primary: primary, secondary: secondary,
                                        keyCode: 0x31,
                                        flags: [.maskControl, .maskShift]))
    XCTAssertFalse(matchesToggleShortcut(primary: primary, secondary: nil,
                                         keyCode: 0x31,
                                         flags: [.maskControl, .maskShift]))
}

func testSecondaryDoesNotMatchExtraModifier() {
    let primary = KeyboardShortcut.default
    let secondary = KeyboardShortcut(keyCode: 0x31, modifiers: CGEventFlags.maskControl.rawValue | CGEventFlags.maskShift.rawValue)
    XCTAssertFalse(matchesToggleShortcut(primary: primary, secondary: secondary,
                                         keyCode: 0x31,
                                         flags: [.maskControl, .maskShift, .maskAlternate]))
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/KeyboardShortcutTests`
Expected: FAIL — `matchesToggleShortcut` not found.

- [ ] **Step 3: Implement**

- Hàm free `matchesToggleShortcut` gọi `primary.matches(...)` trước, sau đó `secondary?.matches(...) == true`.
- Keys: `secondaryToggleShortcutEnabled` (default false), `secondaryToggleShortcut` (default `KeyboardShortcut(keyCode: 0x31, modifiers: ctrl|shift)`).
- `InputManager` thay chỗ so sánh primary bằng `matchesToggleShortcut`.
- General: row "Phím tắt bật/tắt thứ hai" với switch + recorder (dùng `ShortcutRecorderSheet` có sẵn), cảnh báo nếu trùng primary.

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/KeyboardShortcutTests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "feat(macos): optional second toggle shortcut"
```

---

### Task 12: Khôi phục từ sau khi xoá space

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Core/RustBridgeV2.swift`
- Modify: `platforms/macos/goxviet/goxviet/Managers/Input/InputManager.swift:920-945`
- Test: `platforms/macos/goxviet/goxvietTests/WordRestoreTests.swift` (create)

**Interfaces:**
- Produces:
  - `RustBridgeV2.restoreWord(_ word: String) -> Bool`
  - `func wordBeforeCursor(in text: String, at cursor: Int) -> String?` (file scope, `InputManager.swift`)
- Consumes: `ime_restore_word_v2(engine, cString) -> Int32`

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
@testable import goxviet

final class WordRestoreTests: XCTestCase {
    func testRestoresWordBeforeSingleSpace() {
        XCTAssertEqual(wordBeforeCursor(in: "xin chào ", at: 10), "chào")
    }
    func testDoesNotRestoreAcrossTwoSpaces() {
        XCTAssertNil(wordBeforeCursor(in: "xin chào  ", at: 11))
    }
    func testDoesNotRestoreMidWord() {
        XCTAssertNil(wordBeforeCursor(in: "xin chào", at: 9))
    }
    func testRestoresBeforePunctuation() {
        XCTAssertEqual(wordBeforeCursor(in: "hello, ", at: 8), "hello")
    }
    func testEmptyText() {
        XCTAssertNil(wordBeforeCursor(in: "", at: 0))
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/WordRestoreTests`
Expected: FAIL — not found.

- [ ] **Step 3: Implement**

- `RustBridgeV2`: thêm `@_silgen_name("ime_restore_word_v2") func ime_restore_word_v2(_ engine: FfiEnginePtr?, _ word: UnsafePointer<CChar>?) -> Int32`, rồi `func restoreWord(_ word: String) -> Bool` dùng `withCString` và `guard` engine + status `.success`.
- `wordBeforeCursor`: chuyển logic của `getWordToRestoreOnBackspace` (bỏ phần AX) thành hàm thuần; trả `nil` nếu cursor không đứng ngay sau đúng một space/punctuation, hoặc không tìm được từ.
- `handleDeleteKey`: nhánh engine rỗng, `wordHistoryEnabled`, chưa `skipWordRestoreAfterClick`, có `word` → `RustBridgeV2.shared.restoreWord(word)`. Giữ cờ skip cho tới khi có ký tự thật được gõ (đặt lại trong nhánh key thường).

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/WordRestoreTests`
Expected: PASS.

- [ ] **Step 5: Manual verification**

Gõ `xin chào `, xoá space, rồi bấm backspace tiếp: chỉ mất `o` (còn `chà`), không mất cả từ. Với `wordHistoryEnabled` tắt: backspace sau space xoá space rồi dừng như cũ.

- [ ] **Step 6: Commit**

```bash
git commit -am "feat(macos): restore the previous word when deleting its trailing space"
```

---

### Task 13: UI cho âm thanh và ẩn Dock

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/GeneralSettingsView.swift`
- Test: `platforms/macos/goxviet/goxvietTests/SettingsManagerTests.swift`

- [ ] **Step 1: Write the failing test**

```swift
func testSoundAndDockSettingsPersist() {
    let manager = SettingsManager.shared
    manager.soundEnabled = true
    manager.setHideFromDock(true)
    XCTAssertTrue(UserDefaults.standard.bool(forKey: SettingsKey.soundEnabled))
    XCTAssertTrue(UserDefaults.standard.bool(forKey: SettingsKey.hideFromDock))
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/SettingsManagerTests`
Expected: FAIL — `soundEnabled` setter không persist.

- [ ] **Step 3: Implement**

- `SettingsManager.soundEnabled` đổi từ computed đọc-only thành `@Published` có setter ghi `UserDefaults` (giữ key cũ).
- General: toggle "Âm thanh khi bật/tắt" trong section Mở rộng; toggle "Ẩn khỏi Dock" trong section Hệ thống.
- `AppDelegate`/`ActivationPolicyCoordinator` đã phản ứng `hideFromDock`; xác nhận không cần thêm.

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/SettingsManagerTests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "feat(macos): expose sound and dock visibility settings"
```

---

### Task 14: Xoá UI chết

**Files:**
- Delete: `platforms/macos/goxviet/goxviet/UI/CandidateView.swift`
- Delete: `platforms/macos/goxviet/goxviet/UI/MenuBar/SmartModeIndicator.swift`
- Delete: `platforms/macos/goxviet/goxviet/UI/MenuBar/MenuToggleView.swift`
- Modify: `platforms/macos/goxviet/goxviet/App/AppDelegate.swift`
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/AdvancedSettingsView.swift`

- [ ] **Step 1: Confirm no callers**

Run: `grep -rn "CandidateView\|SmartModeIndicator\|SmartModeMenuBarItem\|MenuToggleView" platforms/macos/goxviet/goxviet --include='*.swift'`
Expected: chỉ còn trong chính file định xoá.

- [ ] **Step 2: Delete and build**

Xoá file + mọi khai báo còn lại, xoá `.openSettings` notification không ai observe (nếu chỉ SmartModeIndicator post). Sửa "Open Log File" để gọi `NSWorkspace.shared.open(Log.fileURL)` và "Copy Path" copy đúng đường dẫn file (Task 19 sẽ chuyển phần log; ở đây chỉ cần hết closure rỗng).

Run: build command.
Expected: `BUILD SUCCEEDED`.

- [ ] **Step 3: Commit**

```bash
git commit -am "refactor(macos): remove unused menu and candidate UI"
```

---

## Lát 4 — Một store per-app

### Task 15: Model `PerAppProfile` + migrate hai store

**Files:**
- Create: `platforms/macos/goxviet/goxviet/Models/PerAppProfile.swift`
- Rename: `Managers/PerAppInjectionManager.swift` → `Managers/PerAppProfileStore.swift`
- Modify: `Core/SettingsKeys.swift`
- Test: `platforms/macos/goxviet/goxvietTests/PerAppMigrationTests.swift` (create)

**Interfaces:**
- Produces:
  ```swift
  struct PerAppProfile: Codable, Equatable {
      var bundleId: String
      var enabled: Bool?          // nil = chưa ghi nhớ → English
      var delayPreset: DelayPreset?
      var injectionMethod: InjectionOverride
  }
  final class PerAppProfileStore {
      static let shared: PerAppProfileStore
      init(defaults: UserDefaults = .standard)
      func profile(for bundleId: String) -> PerAppProfile
      func setProfile(_ profile: PerAppProfile)
      func removeProfile(for bundleId: String)
      func reset(bundleId: String)
      var allProfiles: [PerAppProfile] { get }
      func enabledState(for bundleId: String) -> Bool
      func setEnabled(_ enabled: Bool, for bundleId: String)
  }
  static func migratePerAppStores(modes: [String: Bool], legacy: [String: PerAppInjectionProfile]) -> [String: PerAppProfile]
  ```
- Key: `SettingsKey.perAppProfiles = "com.goxviet.ime.perAppProfiles"`.

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
@testable import goxviet

final class PerAppMigrationTests: XCTestCase {
    func testUnionOfBothStores() {
        var legacy = PerAppInjectionProfile(bundleId: "a")
        legacy.delayPreset = .high
        let result = migratePerAppStores(modes: ["a": true, "b": false],
                                         legacy: ["a": legacy])
        XCTAssertEqual(result["a"]?.enabled, true)
        XCTAssertEqual(result["a"]?.delayPreset, .high)
        XCTAssertEqual(result["b"]?.enabled, false)
        XCTAssertNil(result["b"]?.delayPreset)
    }

    func testUnknownAppResolvesToEnglish() {
        let store = PerAppProfileStore(defaults: UserDefaults(suiteName: UUID().uuidString)!)
        XCTAssertFalse(store.enabledState(for: "com.example.unknown"))
        XCTAssertNil(store.profile(for: "com.example.unknown").enabled)
    }

    func testRoundTripPersists() {
        let defaults = UserDefaults(suiteName: UUID().uuidString)!
        let store = PerAppProfileStore(defaults: defaults)
        store.setEnabled(true, for: "com.example.a")
        let reloaded = PerAppProfileStore(defaults: defaults)
        XCTAssertTrue(reloaded.enabledState(for: "com.example.a"))
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `xcodebuild test ... -only-testing:goxvietTests/PerAppMigrationTests`
Expected: FAIL — types not found.

- [ ] **Step 3: Implement**

- `PerAppProfile`: Codable tổng hợp, `enabled` optional.
- `migratePerAppStores`: union key của hai dict; `enabled` từ modes (nil nếu không có); delay/method từ legacy (nil/`.auto` nếu không có).
- `PerAppProfileStore`: đọc `perAppProfiles`; nếu chưa có, đọc hai key cũ, migrate, ghi key mới, **verify đọc lại được**, rồi mới xoá `perAppModes` + `perAppInjectionProfiles`. Log số entry migrate.
- `enabledState(for:)`: `profile.enabled ?? false`.
- `reset(bundleId:)`: `PerAppProfile(bundleId:bundleId, enabled: profile.enabled, delayPreset: nil, injectionMethod: Self.builtinStrategies[bundleId] ?? .auto)`.
- Giữ `builtinStrategies` (Foxit char-by-char).

- [ ] **Step 4: Run test to verify it passes**

Run: `xcodebuild test ... -only-testing:goxvietTests/PerAppMigrationTests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "refactor(macos): unify per-app enable state and injection overrides"
```

---

### Task 16: Route toàn bộ per-app qua store hợp nhất

**Files:**
- Modify: `Managers/PerAppModeManagerEnhanced.swift`
- Modify: `Managers/Input/InjectionCoordinator.swift`
- Modify: `Core/SettingsManager.swift` (`getPerAppMode`/`setPerAppMode` delegate hoặc xoá)

- [ ] **Step 1: Replace call sites**

Run: `grep -rn "PerAppInjectionManager\|getPerAppMode\|setPerAppMode\|clearPerAppMode" platforms/macos/goxviet/goxviet --include='*.swift'`
Sửa từng chỗ sang `PerAppProfileStore.shared` (`profile(for:)`, `enabledState(for:)`, `setEnabled(_:for:)`). Xoá `getAllPerAppModes`, `getPerAppModesCount`, `isPerAppModesAtCapacity` nếu không còn caller.

- `PerAppModeManagerEnhanced`: khi `SettingsManager.smartModeEnabled == false`, không đọc/ghi `PerAppProfileStore` (giữ global state); khi bật lại, app hiện tại lấy `enabledState(for:)` như cũ.

- [ ] **Step 2: Update existing tests**

Run: `xcodebuild test ... -only-testing:goxvietTests/PerAppInjectionTests`
Expected: FAIL nếu còn tham chiếu type cũ. Sửa test sang `PerAppProfileStore`; giữ nguyên assertion hành vi.

- [ ] **Step 3: Run all tests**

Run: `xcodebuild test -project platforms/macos/goxviet/goxviet.xcodeproj -scheme goxviet -destination 'platform=macOS' CODE_SIGNING_ALLOWED=NO`
Expected: PASS toàn bộ.

- [ ] **Step 4: Commit**

```bash
git commit -am "refactor(macos): read and write per-app state through one store"
```

---

### Task 17: Per-app UI đầy đủ trong tab Per-App

**Files:**
- Modify: `UI/Settings/PerAppSettingsView.swift`
- Modify: `UI/Settings/AdvancedSettingsView.swift`
- Modify: `UI/Settings/AppPickerSheet.swift`
- Test: `platforms/macos/goxviet/goxvietTests/PerAppBadgeTests.swift` (create)

**Interfaces:**
- Produces:
  ```swift
  func bundleDefaultMethod(for bundleId: String) -> (method: InjectionOverride, delays: DelayPreset)
  ```
  Chỉ tra theo bundle ID, **không** gọi AX, **không** dùng `DetectionCache`. Dùng cho badge + prefill.

- [ ] **Step 1: Move controls**

- Mỗi row trong `PerAppSettingsView`: thêm slider delay 0…4 (label `nil` → "Tự động", ngược lại `DelayPreset.displayName`), picker `InjectionOverride`, badge `bundleDefaultMethod(for:).method.displayName`, nút reset, nút xoá.
- `AppPickerSheet`: khi thêm, tạo `PerAppProfile` với `delayPreset = nil`, `injectionMethod = .auto`, `enabled = true`.
- Xoá section "Cấu hình inject theo app" khỏi `AdvancedSettingsView`.

- [ ] **Step 2: Add badge test**

```swift
import XCTest
@testable import goxviet

final class PerAppBadgeTests: XCTestCase {
    func testCodeEditorDefaultsToSlow() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.microsoft.VSCode").method, .slow)
    }
    func testUnknownAppDefaultsToAuto() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.example.unknown").method, .auto)
    }
    func testFoxitKeepsCharByChar() {
        XCTAssertEqual(bundleDefaultMethod(for: "com.foxit-software.Foxit.PDF.Reader").method, .charByChar)
    }
}
```

Run: `xcodebuild test ... -only-testing:goxvietTests/PerAppBadgeTests`
Expected: FAIL — `bundleDefaultMethod` not found, then implement it và PASS.

- [ ] **Step 3: Build**

Run: build command.
Expected: `BUILD SUCCEEDED`.

- [ ] **Step 4: Manual verification**

Thêm app từ tab Per-App, đổi delay/method, thoát app, mở lại: giá trị còn; Advanced không còn section trùng; app không có profile hiện "Tự động".

- [ ] **Step 5: Commit**

```bash
git commit -am "feat(macos): manage per-app delay and injection method in one place"
```

---

## Lát 5 — Dọn hạ tầng

### Task 18: Một input-source monitor

**Files:**
- Modify: `Services/InputSourceMonitor.swift`
- Delete: `Services/InputSourceWatcher.swift`
- Modify: `Managers/Input/InputManager.swift:238-270,336-345`
- Rename test: `goxvietTests/InputSourceWatcherTests.swift` → `InputSourceMonitorTests.swift`

- [ ] **Step 1: Move hex handling**

Thêm vào `InputSourceMonitor`:
```swift
static func isUnicodeHexInput(_ sourceID: String?) -> Bool {
    sourceID == "com.apple.keylayout.UnicodeHexInput"
}
```
Trong `handleInputSourceChanged()`: nếu `Self.isUnicodeHexInput(id)` → `temporarilyDisable()` và return (trước khi xét non-Latin); khi rời hex → `restoreState()` nếu `autoDisableForNonLatin`.

- [ ] **Step 2: Delete watcher and rewire**

- Xoá `InputSourceWatcher.swift`, `InputSourceWatcher.shared` trong `InputManager`, và `handleInputSourceChanged` không còn được gọi từ watcher.
- Giữ `shouldSkipSource` dùng `InputSourceMonitor.shared.shouldSkipVietnameseProcessing()`.

- [ ] **Step 3: Run tests**

Run: `xcodebuild test ... -only-testing:goxvietTests/InputSourceMonitorTests`
Expected: PASS (test cũ đã đổi tên, thêm case hex).

Thêm test:
```swift
func testUnicodeHexInputIsBlocked() {
    XCTAssertTrue(InputSourceMonitor.isUnicodeHexInput("com.apple.keylayout.UnicodeHexInput"))
    XCTAssertFalse(InputSourceMonitor.isUnicodeHexInput("com.apple.keylayout.ABC"))
}
```

- [ ] **Step 4: Commit**

```bash
git commit -am "refactor(macos): watch input sources in one place"
```

---

### Task 19: Một hệ logging và một viewer

**Files:**
- Delete: `Services/DebugLogger.swift`, `UI/Settings/DebugLogView.swift`
- Create: `UI/Settings/LogViewerView.swift`
- Modify: `UI/Settings/AdvancedSettingsView.swift`, `Services/Log.swift`

- [ ] **Step 1: Consolidate**

- `Log`: thêm `static var fileURL: URL`, `static func clear()`, `static func readTail(maxLines: Int) -> String`.
- `LogViewerView`: 150pt scroll, monospaced 10pt, refresh 1 s, Copy + Clear, đọc `Log.fileURL`.
- Advanced: một toggle "Ghi log" (`loggingEnabled`), "Mở file log", "Copy đường dẫn", "Xoá log", và `LogViewerView` khi bật.
- Xoá `debugLogEnabled` khỏi Settings, xoá `InlineDebugLogView` trong Advanced.
- Xoá `goxvietTests/DebugLoggerTests.swift` cùng `DebugLogger`.

- [ ] **Step 2: Build**

Run: build command.
Expected: `BUILD SUCCEEDED`.

- [ ] **Step 3: Manual verification**

Bật log, gõ vài phím, viewer cập nhật; Copy lấy nội dung; Clear làm rỗng; "Mở file log" mở đúng `~/Library/Logs/GoxViet/keyboard.log`.

- [ ] **Step 4: Commit**

```bash
git commit -am "refactor(macos): one logging stack and one log viewer"
```

---

### Task 20: Một đường mở Settings, một owner activation policy, bỏ setting chết

**Files:**
- Modify: `UI/Settings/SettingsWindowCoordinator.swift`
- Modify: `Managers/WindowManager.swift`
- Modify: `App/AppDelegate.swift`
- Modify: `UI/Settings/AdvancedSettingsView.swift`, `Core/SettingsManager.swift`, `Core/SettingsKeys.swift`

- [ ] **Step 1: Remove dead setting UI**

- Xoá picker Output Encoding khỏi Advanced và `SettingsManager.outputEncoding` (+ key) nếu không còn caller. Giữ enum `OutputEncoding` trong code. Cập nhật/xoá assertion liên quan trong `SettingsManagerTests`.
- Xoá "Import/Export" placeholder khỏi General và `SettingsManager.exportSettings/importSettings`.

- [ ] **Step 2: Single settings entry**

Run: `grep -rn "showSettingsWindow\|SettingsWindowCoordinator" platforms/macos/goxviet/goxviet --include='*.swift'`
Chỉ giữ một đường: `SettingsWindowCoordinator.open(...)`. Xoá fallback `WindowManager.showSettingsWindow` và `weak var settingsHostingView` nếu không còn caller.

- [ ] **Step 3: Activation policy**

Run: `grep -rn "setActivationPolicy" platforms/macos/goxviet/goxviet --include='*.swift'`
Chỉ `ActivationPolicyCoordinator` được gọi `NSApp.setActivationPolicy`; AppDelegate/WindowManager gọi coordinator.

- [ ] **Step 4: Build + all tests**

Run: build command rồi full test command.
Expected: `BUILD SUCCEEDED`, tất cả test PASS.

- [ ] **Step 5: Commit**

```bash
git commit -am "refactor(macos): single settings entry and activation policy owner"
```

---

## Self-review checklist (cho người thực thi)

- Mỗi lần commit, chạy full test suite, không chỉ test của task.
- Không để lại `shortcut:` comment cho những chỗ đã xử lý trong plan này.
- Nếu một app cụ thể không nhận `.selection` mới, fallback là gõ thường — không quay lại clipboard.
- Sau Task 15, xác nhận `perAppModes` và `perAppInjectionProfiles` đã bị xoá khỏi `UserDefaults` **sau** khi đọc lại được key mới.
