# macOS: lấp gap + dọn trùng lặp

**Ngày:** 2026-10-23
**Phạm vi:** `platforms/macos/goxviet/` (Swift layer). Không đổi Rust core, không đổi FFI.
**Cách tiếp cận:** lát cắt dọc (C) — mỗi lát vừa lấp gap vừa dọn trùng trong đúng vùng đó.

## 1. Ý định

GoxViet giữ nguyên UX hiện tại (5 tab Settings, text expansion, restore bằng chuỗi
modifier tap, glass UI). Công việc là:

- Lấp các gap hành vi người dùng thấy được mà bản tham chiếu đã có.
- Xoá phần trùng lặp/dead code đang làm hai đường code cùng tồn tại.
- Sửa các lỗi đúng đắn trong injection phát hiện khi đối chiếu.

Không phải port 1:1. Không đổi bố cục Settings, không đổi tên brand, không thêm
tính năng mới ngoài danh sách dưới đây.

## 2. Goals

1. `.selection` không còn ghi đè clipboard người dùng.
2. Delay auto-detect theo app không bị profile ghi đè khi người dùng chưa chọn delay.
3. Có "Khởi động cùng hệ thống" (`SMAppService`).
4. Có nhận biết Secure Input: icon khoá ở menu bar + banner trong Settings + clear buffer.
5. Update tải xong thì **hỏi** người dùng, không tự cài.
6. Menu bar có header (logo/tên/switch), About, "Kiểm tra cập nhật" đổi title theo state.
7. Phím tắt bật/tắt thứ hai (tuỳ chọn) cho bàn phím không có `fn`.
8. Khôi phục từ sau khi xoá space hoạt động thật (hiện chỉ được tính rồi log).
9. `soundEnabled` và `hideFromDock` có UI.
10. Per-app còn **một** store: enabled + delay + method, có badge method auto-detect,
    prefill và reset-về-detected.
11. Chỉ còn **một** input-source watcher, **một** hệ logging, **một** log viewer,
    **một** đường mở Settings, **một** owner activation policy.

## 3. Non-goals

- Không đổi bố cục 5 tab, không chuyển sang sidebar.
- Không thêm injection method mới; giữ bộ `fast/slow/charByChar/selection/emptyCharPrefix/syncProxy/passthrough`.
- Không đổi `RestoreShortcut` (chuỗi modifier tap) sang kiểu hotkey đơn.
- Không đổi core Rust, không đổi schema FFI.
- Không thêm i18n, không thêm telemetry.

## 4. Anti-goals

- Thêm setting mà không nối vào hành vi (kiểu output encoding hiện nay) → nếu không
  làm được trong phạm vi này thì gỡ khỏi UI, không để lại nút chết.
- Đổi hành vi injection im lặng: mọi thay đổi delay/method phải có log line và test.
- Refactor "big bang": mỗi lát phải build + test xanh trước khi sang lát sau.

## 5. Ràng buộc

- `Core/RustBridgeV2.swift` vẫn là nơi duy nhất gọi FFI thô.
- Không comment/tài liệu nào nhắc tên project tham chiếu; chỉ mô tả hành vi.
- Không phá key `UserDefaults` cũ: mọi đổi schema phải migrate khi load, giữ key cũ
  đọc-một-lần rồi ghi key mới.
- Test hiện có trong `goxvietTests/` phải tiếp tục pass, trừ test khẳng định hành vi
  được sửa (khi đó cập nhật test cùng PR).
- Mọi thao tác UI trên `MainActor`; injection vẫn đồng bộ trên tap thread (giữ thứ tự
  event), chỉ sửa comment gây hiểu sai.

## 6. Các lát cắt

### S1 — Injection đúng trước (rủi ro dữ liệu)

Chạm: `Managers/Input/InjectionCoordinator.swift`,
`Managers/Injection/TextInjectionHelper.swift`, `Managers/PerAppInjectionManager.swift`,
`Models/PerAppInjectionProfile.swift`.

1. `.selection`: bỏ `NSPasteboard` + ⌘V. Chọn `bs` ký tự bằng Shift+←, chờ, rồi gõ text
   (text gõ vào selection sẽ thay thế nó). `text.isEmpty` vẫn dùng backspace thật.
   → không còn chạm clipboard.
2. Delay precedence: `PerAppInjectionProfile.delayPreset` thành optional. `nil` = dùng
   delay auto-detect. Migrate: mọi giá trị cũ `0` → `nil` (0 vừa là "chưa chọn" vừa là
   "nhanh nhất"; không phân biệt được). Ai từng cố ý chọn "Không" sẽ phải chọn lại.
   Ghi một dòng log một lần khi migrate. Profile mới tạo được prefill từ detected.
3. `.slow` dùng delay auto-detect thay vì hardcode `DelayPreset.medium`.
4. `.emptyCharPrefix` chỉ gửi **một** ký tự vô hình (giữ U+202F ở `TextInjector`, bỏ
   U+200B ở coordinator) và chỉ +1 backspace một lần.
5. Xoá `injectViaAX`, `injectViaAXWithFallback`, `injectViaAutocomplete`, case `.axDirect`
   (không đường nào trả về `.axDirect`; có force-cast `as!` là đường crash tiềm năng).
6. Tách hàm thuần `resolveStrategy(profile:detected:) -> (method, delays)` để test được
   mà không cần event tap. Ngữ nghĩa: `.auto` = method + delay auto-detect; method chỉ
   định rõ thì **thắng** detection (chỉ delay lấy từ profile nếu có, ngược lại lấy delay
   auto-detect). Đây là sửa lỗi nhãn UI đang nói dối, không phải đổi ngầm.

Test: `InjectionStrategyTests` — delay auto khi preset nil, preset thắng khi có, `.slow`
giữ delay detected, emptyCharPrefix không double prefix, selection không gọi pasteboard
(qua seam `PasteboardWriting` nếu cần).

### S2 — Tích hợp hệ thống

**Launch at login** — mới `Services/LaunchAtLoginManager.swift`
- `SMAppService.mainApp`; `isEnabled` true với `.enabled` và `.requiresApproval`.
- Protocol `LaunchAtLoginControlling` để test bằng mock.
- Key: `com.goxviet.ime.launchAtLoginEnabled` (cache), `...launchAtLoginUserDisabled`.
- Tự bật **một lần** sau khi onboarding xong, trừ khi user đã tắt tay; sau đó
  `SMAppService.status` là nguồn sự thật — không tự đăng ký lại nếu user đã gỡ trong
  System Settings (tránh đánh nhau với người dùng). `.requiresApproval` hiển thị là bật
  kèm nút mở Login Items.
- Kiểm tay trên build ở `/Applications`; build từ DerivedData có thể fail vì signing.
- UI: row "Khởi động cùng hệ thống" trong tab General, mục Hệ thống.

**Secure input** — mới `Services/SecureInputMonitor.swift`
- Poll 2 s + refresh khi `didWake`, `sessionDidBecomeActive`, leftMouseUp.
- Holder PID đọc từ IORegistry `IOConsoleUsers`/`kCGSSessionSecureInputPID`, tên qua
  `NSRunningApplication`.
- Khi block: `ime_clear_v2()`, publish state; menu bar đổi icon khoá + tooltip tên app;
  tab General hiện banner cảnh báo. Không đổi `isEnabled` đã lưu.

**Update flow** — `Managers/Update/UpdateManager.swift`, `AboutSettingsView.swift`,
`AppDelegate.swift`
- Bỏ `asyncAfter(1.5) { installDMG }`. Tải xong → `.readyToInstall`, chờ người dùng bấm.
- About: hiện release notes + nút "Khởi động lại để cập nhật"; menu item cùng hành vi.
- Bỏ `skipVersion` (được ghi nhưng không có UI).
- Đổi tên notification trạng thái IME `.updateStateChanged` → `.imeStateChanged`
  (đang trùng tên với notification của UpdateManager); sửa mọi nơi post/observe.

Test: `LaunchAtLoginTests` (mock: enable/disable/requiresApproval/userDisabled),
`SecureInputMonitorTests` (parse holder PID từ dữ liệu mẫu),
`UpdateFlowTests` (download xong không tự install).

### S3 — Shell UI

Chạm: `App/AppDelegate.swift`, `UI/MenuBar/`, `UI/Settings/GeneralSettingsView.swift`,
`Models/KeyboardShortcut.swift`, `Managers/Input/InputManager.swift`.

1. Menu bar: header (logo 32pt, "Gõ Việt", subtitle `<Telex|VNI> · <phím tắt>`, switch),
   item "Giới thiệu", "Kiểm tra cập nhật…" với title động, giữ nguyên các item hiện có.
2. Phím tắt thứ hai: thêm `secondaryToggleShortcut: KeyboardShortcut?` + flag bật/tắt;
   matching = primary OR secondary; UI row trong General, cảnh báo trùng primary.
3. Khôi phục từ sau khi xoá space: `ime_restore_word_v2` đã có trong core nhưng chưa
   được expose. Thêm `restoreWord(_:)` vào `Core/RustBridgeV2.swift` (nơi duy nhất gọi
   FFI), rồi nối vào `handleDeleteKey`: chỉ khi engine trả về rỗng, cursor đứng ngay sau
   **một** space/dấu câu, và `wordHistoryEnabled`. Bỏ qua toàn bộ cho tới khi có ký tự
   được gõ sau một cú click chuột (cùng cờ `skipWordRestoreAfterClick` như hiện có).
   Tách phần tìm word từ AX thành hàm thuần `wordBeforeCursor(in:at:)` để test.
4. Thêm toggle "Âm thanh khi bật/tắt" (`soundEnabled`) và "Ẩn khỏi Dock" (`hideFromDock`)
   vào General.
5. Dọn UI chết: `CandidateView`, `SmartModeIndicator`, `SmartModeMenuBarItem`,
   `MenuToggleView`, `.openSettings` không ai observe; sửa "Open Log File" (đang là
   closure rỗng) và "Copy Path" (đang copy thư mục).

Test: mở rộng `KeyboardShortcutTests` (matching secondary, conflict), test cho
`wordRestoreDecision` nếu tách hàm thuần.

### S4 — Một store per-app

Chạm: `Managers/PerAppModeManagerEnhanced.swift`, `Managers/PerAppInjectionManager.swift`,
`Models/PerAppInjectionProfile.swift`, `UI/Settings/PerAppSettingsView.swift`,
`UI/Settings/AdvancedSettingsView.swift`, `UI/Settings/AppPickerSheet.swift`.

- Model hợp nhất `PerAppProfile { bundleId, enabled: Bool?, delayPreset: DelayPreset?, injectionMethod: InjectionOverride }`,
  lưu JSON dưới `com.goxviet.ime.perAppProfiles`.
- `enabled == nil` = chưa ghi nhớ → xử lý như English (giữ đúng hành vi hiện tại, không
  biến app lạ thành bật). `smartModeEnabled` vẫn là công tắc chính; khi tắt, toàn bộ row
  hiển thị trạng thái "đang tắt theo Smart Mode" và không ghi trạng thái mới.
- Migrate một lần: `perAppModes` (Bool) → `enabled`; `perAppInjectionProfiles` → delay/method;
  đọc xong ghi key mới, chỉ xoá key cũ sau khi ghi thành công.
- `PerAppSettingsView`: mỗi row thêm delay slider + method picker + badge method
  auto-detect + reset-về-detected + nút thêm app (chuyển từ Advanced sang).
- Badge/prefill cho app không phải frontmost dùng bảng thuần `bundleDefault(bundleId:)`
  (không gọi AX, không dùng chung cache với injection). Chi tiết phụ thuộc role
  (`AXTextField`/`AXSearchField`) chỉ áp cho app đang frontmost.
- Xoá section "Cấu hình inject theo app" khỏi Advanced.
- Discovery vẫn dùng `knownApps`; giữ LRU 100 cho enabled-state.
- Xoá `PerAppInjectionProfile.isEnabled` (không nơi nào đọc).

Test: `PerAppMigrationTests` (Bool + old profile → profile mới, giữ nguyên hành vi),
`PerAppProfileTests` (auto/on/off resolve, unknown app = English như hiện tại).

### S5 — Dọn hạ tầng

Độc lập với S1–S4, chạm các file riêng:

1. Input source: xoá `Services/InputSourceWatcher.swift`, **chuyển nhánh Unicode Hex Input
   vào** `InputSourceMonitor` (hiện monitor coi mọi `com.apple.keylayout.*` là Latin nên
   nếu xoá watcher mà không chuyển sẽ mất chặn hex input). Chuyển
   `InputSourceWatcherTests` sang test cho monitor. `InputManager.handleInputSourceChanged`
   gọi thẳng monitor.
2. Logging: giữ `Log` (file + rotation), xoá `DebugLogger`; một viewer duy nhất thay
   `DebugLogView` + `InlineDebugLogView`; một toggle.
3. Settings window: giữ `SettingsWindowCoordinator`, xoá fallback
   `WindowManager.showSettingsWindow` nếu không còn caller.
4. Activation policy: `ActivationPolicyCoordinator` là owner duy nhất; AppDelegate và
   WindowManager chỉ gọi nó.
5. Xoá `SettingsManager.exportSettings/importSettings` hoặc nối vào nút Import/Export
   đang "Coming soon" — chọn **xoá** trong phạm vi này.

## 7. Quyết định đã chốt (builder check)

Các điểm dưới đây là quyết định của người viết, không phải điều người dùng đã nói —
kiểm lại khi đọc:

- **Output encoding**: gỡ picker khỏi Advanced và `.outputEncoding` khỏi Settings.
  FFI không có tham số encoding nên chọn gì cũng không có tác dụng; giữ `OutputEncoding`
  trong code chờ core hỗ trợ.
- **Import/Export settings**: xoá `exportSettings`/`importSettings` và nút "Coming soon".
- **`hideFromDock`**: đặt ở General, mục Hệ thống, cạnh "Khởi động cùng hệ thống".
- **Method override là quyết định cuối**: chọn Fast/Slow/Char-by-char trong per-app sẽ
  thực sự dùng method đó, không còn bị detection ghi đè. Có log + test.
- **`enabled == nil` = English**, giữ nguyên hành vi "app lạ mặc định English".
- **Word restore** dùng `ime_restore_word_v2` (đã có trong core), không replay phím.

## 8. Thứ tự và tiêu chí xong

S1 → S2 → S3 → S4 → S5. S5 có thể chạy song song sau S1.

Mỗi lát xong khi: `xcodebuild` build xanh, test liên quan xanh, không thêm cảnh báo
mới, và hành vi liệt kê ở mục Goals đã kiểm được bằng tay trên app chạy thật
(ghi rõ bước kiểm trong PR).

## 9. Rủi ro

- S1 đổi đường injection: nếu `.selection` mới không thay được text trong một app cụ
  thể, cần fallback gõ thường (không quay lại clipboard).
- S1.2 migrate `0 → nil`: ai từng cố ý chọn delay "Không" sẽ thấy app chậm hơn cho tới
  khi chọn lại. Chấp nhận, có log một lần.
- S2 secure input polling có thể tốn CPU nếu dày; giữ 2 s và chỉ đọc IORegistry khi
  trạng thái đổi.
- S4 migrate 2 key cũ: sai thứ tự ghi/xoá sẽ mất cấu hình per-app của người dùng.
  Bắt buộc: ghi key mới → verify đọc lại → mới xoá key cũ.
- S5 xoá `DebugLogger` khiến log cũ trong `debug.log` không còn được đọc; chấp nhận,
  log mới nằm ở `keyboard.log`.
