# Key Restore Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Gộp hai cơ chế restore-to-raw thành một "Key Restore" với phím tuỳ chọn, mặc định ESC.

**Architecture:** Một nguồn kích hoạt duy nhất ở Swift (`InputManager`), core luôn `esc_restore_enabled = false`. Phím restore lưu dưới dạng `KeyboardShortcut`; chỉ nhận phím không tạo ký tự. UI một row + recorder xác nhận bằng Enter.

**Tech Stack:** Swift 6, AppKit + SwiftUI, XCTest, `xcodebuild`.

**Spec:** `.docs/specs/2026-10-23-key-restore-design.md`

## Global Constraints

- Không comment/tên file/tài liệu nào nhắc tên project tham chiếu.
- Mọi lời gọi FFI thô chỉ trong `Core/RustBridgeV2.swift`.
- UI trên MainActor; injection vẫn đồng bộ trên tap thread.
- Không đổi Rust core, không thêm FFI.
- Không chạm `project.pbxproj` (đang có thay đổi Xcode không liên quan, chưa stage).
- Key `UserDefaults` mới: `com.goxviet.ime.keyRestoreEnabled`, `com.goxviet.ime.keyRestoreShortcut`.
- Test command (repo root):
  ```bash
  xcodebuild test -project platforms/macos/goxviet/goxviet.xcodeproj -scheme goxviet \
    -destination 'platform=macOS' CODE_SIGNING_ALLOWED=NO \
    -only-testing:goxvietTests/<TestClass>
  ```
- Build gate trước mỗi commit:
  ```bash
  xcodebuild build -project platforms/macos/goxviet/goxviet.xcodeproj -scheme goxviet \
    -destination 'platform=macOS' CODE_SIGNING_ALLOWED=NO
  ```

## Review Focus

- **Baseline macOS: bấm ESC khi chưa gõ gì** — ESC phải đi qua như bình thường (đóng autocomplete, thoát chế độ), không bị nuốt.
- **Phím restore trùng phím đang dùng** — nếu người dùng chọn Tab/F1 và bật, phím đó bị dùng cho restore; đây là lựa chọn có chủ đích, nhưng recorder phải từ chối phím chữ/số/Enter/Backspace.
- **Restore khi buffer rỗng** — không được gửi backspace/text rỗng, không được consume phím.
- **Migrate từ bản cũ** — người đang bật ESC restore phải giữ bật; người đang dùng chuỗi ⌥⌥ mất trigger (đúng thiết kế), không crash vì key JSON cũ.
- **Recorder** — ESC phải chọn được làm giá trị; Enter xác nhận; Huỷ không lưu; phím chữ bị từ chối mà không thoát sheet.

---

### Task 1: Policy + settings + migration

**Files:**
- Create: `platforms/macos/goxviet/goxviet/Models/KeyRestore.swift`
- Modify: `platforms/macos/goxviet/goxviet/Core/SettingsKeys.swift`
- Modify: `platforms/macos/goxviet/goxviet/Core/SettingsManager.swift`
- Test: `platforms/macos/goxviet/goxvietTests/KeyRestoreTests.swift` (create)

**Interfaces:**
- Produces:
  - `func isRestorableKey(_ keyCode: UInt16) -> Bool`
  - `func matchesKeyRestore(_ shortcut: KeyboardShortcut, keyCode: UInt16, flags: CGEventFlags) -> Bool`
  - `KeyboardShortcut.keyRestoreDefault` (ESC, no modifiers)
  - `SettingsManager.keyRestoreEnabled: Bool`, `SettingsManager.keyRestoreShortcut: KeyboardShortcut`
  - `SettingsKey.keyRestoreEnabled`, `SettingsKey.keyRestoreShortcut`, `SettingsKey.keyRestoreMigrated`

- [ ] **Step 1: Write the failing test**

```swift
import XCTest
@testable import goxviet

final class KeyRestoreTests: XCTestCase {
    func testNonCharacterKeysAreAllowed() {
        XCTAssertTrue(isRestorableKey(53))   // ESC
        XCTAssertTrue(isRestorableKey(122))  // F1
        XCTAssertTrue(isRestorableKey(123))  // Left arrow
        XCTAssertTrue(isRestorableKey(48))   // Tab
    }

    func testCharacterAndEditingKeysAreRejected() {
        XCTAssertFalse(isRestorableKey(0))   // A
        XCTAssertFalse(isRestorableKey(18))  // 1
        XCTAssertFalse(isRestorableKey(36))  // Return
        XCTAssertFalse(isRestorableKey(51))  // Backspace
        XCTAssertFalse(isRestorableKey(49))  // Space
    }

    func testMatcherRequiresExactModifiers() {
        let esc = KeyboardShortcut.keyRestoreDefault
        XCTAssertTrue(matchesKeyRestore(esc, keyCode: 53, flags: []))
        XCTAssertFalse(matchesKeyRestore(esc, keyCode: 53, flags: [.maskShift]))
        let cmdF1 = KeyboardShortcut(keyCode: 122,
                                     modifiers: CGEventFlags.maskCommand.rawValue)
        XCTAssertTrue(matchesKeyRestore(cmdF1, keyCode: 122, flags: [.maskCommand]))
        XCTAssertFalse(matchesKeyRestore(cmdF1, keyCode: 122, flags: []))
    }

    func testMigrationKeepsEscToggle() {
        let defaults = UserDefaults(suiteName: UUID().uuidString)!
        defaults.set(true, forKey: SettingsKey.escRestoreEnabled)
        migrateKeyRestoreSettings(defaults: defaults)
        XCTAssertTrue(defaults.bool(forKey: SettingsKey.keyRestoreEnabled))
        XCTAssertEqual(
            decodeKeyRestoreShortcut(defaults: defaults),
            .keyRestoreDefault
        )
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: focused `KeyRestoreTests`.
Expected: FAIL — symbols not found.

- [ ] **Step 3: Implement**

- `Models/KeyRestore.swift`: allowed set = `{53, 48, 123, 124, 125, 126, 115, 119, 116, 121, 117, 114}` ∪ F1–F20 `{122,120,99,118,96,97,98,100,101,109,103,111,105,107,113,106,64,79,80,90}`; `isRestorableKey` membership. `KeyboardShortcut.keyRestoreDefault = KeyboardShortcut(keyCode: 53, modifiers: 0)`. `matchesKeyRestore` = `isRestorableKey(keyCode) && shortcut.matches(keyCode:flags:)`.
- `migrateKeyRestoreSettings(defaults:)`: if `keyRestoreMigrated` unset → write `keyRestoreEnabled` from `escRestoreEnabled` (default false), save `keyRestoreDefault` JSON to `keyRestoreShortcut` when absent, set marker. `decodeKeyRestoreShortcut(defaults:)` decodes JSON, falls back to default.
- `SettingsManager`: replace `escRestoreEnabled` with `@Published var keyRestoreEnabled` + `@Published var keyRestoreShortcut`, same persist/notification pattern (`.keyRestoreChanged`), call migration once in `initialize()` before loading.

- [ ] **Step 4: Run test to verify it passes**

Run: focused `KeyRestoreTests`.
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add platforms/macos/goxviet/goxviet/Models/KeyRestore.swift \
        platforms/macos/goxviet/goxviet/Core/SettingsKeys.swift \
        platforms/macos/goxviet/goxviet/Core/SettingsManager.swift \
        platforms/macos/goxviet/goxvietTests/KeyRestoreTests.swift
git commit -m "feat(macos): add configurable key restore policy and settings"
```

---

### Task 2: One restore trigger, remove multi-tap

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/Managers/Input/InputManager.swift`
- Modify: `platforms/macos/goxviet/goxviet/Core/TypedNotifications.swift`
- Delete: `platforms/macos/goxviet/goxviet/Models/RestoreShortcut.swift`
- Modify/Delete: tests referencing `RestoreShortcut` (`goxvietTests/InputModePolicyTests.swift`, `goxvietTests/SettingsManagerTests.swift`)

**Interfaces:**
- Consumes: `SettingsManager.keyRestoreEnabled`, `.keyRestoreShortcut`, `matchesKeyRestore`, `RustBridgeV2.shared.restoreToRaw()`
- Produces: `func keyRestoreShouldAttempt(enabled: Bool, shortcut: KeyboardShortcut, keyCode: UInt16, flags: CGEventFlags) -> Bool` (pure, file scope in `InputManager.swift`)

- [ ] **Step 1: Write the failing test**

Add to `KeyRestoreTests`:

```swift
func testAttemptOnlyWhenEnabledAndMatched() {
    let esc = KeyboardShortcut.keyRestoreDefault
    XCTAssertTrue(keyRestoreShouldAttempt(enabled: true, shortcut: esc,
                                          keyCode: 53, flags: []))
    XCTAssertFalse(keyRestoreShouldAttempt(enabled: false, shortcut: esc,
                                           keyCode: 53, flags: []))
    XCTAssertFalse(keyRestoreShouldAttempt(enabled: true, shortcut: esc,
                                           keyCode: 0, flags: []))
    XCTAssertFalse(keyRestoreShouldAttempt(enabled: true, shortcut: esc,
                                           keyCode: 53, flags: [.maskShift]))
}
```

- [ ] **Step 2: Run test to verify it fails**

Expected: FAIL — `keyRestoreDecision` not found.

- [ ] **Step 3: Implement**

- In `InputManager`, at the start of the keyDown path (before the `.esc` / navigation / engine switch): if `keyRestoreShouldAttempt(...)` is true, call `RustBridgeV2.shared.restoreToRaw()` exactly once. If the result has non-empty `text` or `backspaceCount > 0`, inject and `return nil`; otherwise fall through so the key behaves normally.
- Delete the multi-tap block in `handleFlagsChanged` (`restoreShortcutEnabled` … `restoreTapHistory`) and the `restoreTapHistory` property.
- Remove `ime_esc_restore_v2(...)` calls and the `.escRestoreChanged` observer; the engine flag stays `false`.
- Delete `Models/RestoreShortcut.swift`, `SettingsManager.restoreShortcut`, `.restoreShortcutEnabled`, `.restoreShortcutChanged`, `SettingsKey.restoreShortcut*`.
- Update/remove tests that reference the deleted type. Do not add a payload parameter to the predicate: the attempt is decided by enabled+match, and the payload only decides whether the key is consumed.

- [ ] **Step 4: Run tests**

Run: `-only-testing:goxvietTests/KeyRestoreTests -only-testing:goxvietTests/SettingsManagerTests -only-testing:goxvietTests/InputModePolicyTests`.
Expected: PASS, and `grep -rn "RestoreShortcut\|restoreTapHistory" platforms/macos/goxviet/goxviet` is empty.

- [ ] **Step 5: Commit**

```bash
git commit -am "refactor(macos): make key restore the single restore trigger"
```

---

### Task 3: Recorder UI + settings row

**Files:**
- Create: `platforms/macos/goxviet/goxviet/UI/Settings/KeyRestoreRecorderSheet.swift`
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/GeneralSettingsView.swift`
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/SettingsWindowCoordinator.swift`
- Test: `platforms/macos/goxviet/goxvietTests/KeyRestoreTests.swift`

**Interfaces:**
- Produces: `func recordedKeyRestore(keyCode: UInt16, modifiers: CGEventFlags) -> KeyboardShortcut?` (nil for character/editing keys and for modifier-only presses; pure, in `Models/KeyRestore.swift`)
- Consumes: `isRestorableKey`, `KeyboardShortcut.keyRestoreDefault`

- [ ] **Step 1: Write the failing test**

```swift
func testRecorderRejectsCharacterKeys() {
    XCTAssertNil(recordedKeyRestore(keyCode: 0, modifiers: []))
    XCTAssertNil(recordedKeyRestore(keyCode: 36, modifiers: []))
}

func testRecorderAcceptsEscAndModifiedFunctionKey() {
    XCTAssertEqual(recordedKeyRestore(keyCode: 53, modifiers: []), .keyRestoreDefault)
    XCTAssertEqual(recordedKeyRestore(keyCode: 122, modifiers: [.command]),
                   KeyboardShortcut(keyCode: 122,
                                    modifiers: CGEventFlags.maskCommand.rawValue))
}
```

- [ ] **Step 2: Run test to verify it fails**

Expected: FAIL — `recordedKeyRestore` not found.

- [ ] **Step 3: Implement**

- `recordedKeyRestore(keyCode:modifiers:)` lives in `Models/KeyRestore.swift` (pure, takes `UInt16` + `CGEventFlags`); returns nil unless `isRestorableKey` and the key is not modifier-only.
- `KeyRestoreRecorderSheet`: 380×220 sheet. Local `NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged])`. State `pending: KeyboardShortcut?`. KeyDown with `isRestorableKey` → set `pending`, swallow; Return (36/76) whenever `pending != nil` → save + dismiss; other keys → show inline message "Phím này tạo ký tự, chọn phím khác." and swallow. ESC when `pending == nil` → set pending to ESC (do not cancel). Buttons: "Huỷ" and "Lưu" (Lưu disabled until pending non-nil). Remove monitor in `onDisappear`.
- `GeneralSettingsView`: delete the "ESC Key Restore" row and the whole "Restore to Raw Input" block. Add one row "Key Restore" with toggle bound to `keyRestoreEnabled`, description "Press the chosen key to revert Vietnamese text to the original keystrokes", and a tappable key-cap area showing `keyRestoreShortcut.displayParts` that opens the sheet when enabled. Reset button restores `keyRestoreEnabled = false` and `keyRestoreShortcut = .keyRestoreDefault`.
- `SettingsWindowCoordinator`: replace the `escRestoreEnabled` binding with `keyRestoreEnabled`; drop `restoreShortcutEnabled` / `restoreShortcut` bindings.

- [ ] **Step 4: Run test + build**

Run focused `KeyRestoreTests`, then the build gate.
Expected: PASS + `BUILD SUCCEEDED`.

- [ ] **Step 5: Commit**

```bash
git commit -am "feat(macos): key restore recorder in general settings"
```

---

### Task 4: Cleanup and full suite

**Files:**
- Modify: `platforms/macos/goxviet/goxviet/UI/Settings/GeneralSettingsView.swift` (previews/reset)
- Modify: `platforms/macos/goxviet/goxviet/Core/TypedNotifications.swift`
- Grep-driven leftovers.

- [ ] **Step 1: Remove leftovers**

Run:
```bash
grep -rn "escRestore\|restoreShortcut\|RestoreShortcut\|restoreTapHistory" platforms/macos/goxviet --include='*.swift'
```
Expected: empty. Fix any leftover binding, preview, notification name, comment, or doc mention. Keep `SettingsKey.escRestoreEnabled` only if migration reads it (Task 1 does); that one read is allowed.

- [ ] **Step 2: Full suite**

Run the full `xcodebuild test` command with no `-only-testing`.
Expected: `TEST SUCCEEDED`, no failures, no new warnings.

- [ ] **Step 3: Commit**

```bash
git commit -am "chore(macos): remove key restore leftovers"
```
