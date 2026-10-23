# macOS: gộp restore thành "Key Restore"

**Ngày:** 2026-10-23
**Phạm vi:** `platforms/macos/goxviet/` (Swift). Không đổi Rust core.
**Loại:** thay đổi nhỏ (một tính năng, một vùng code).

## Ý định

Hiện có hai cách restore-to-raw cùng một hành vi: "ESC Key Restore" (cờ đẩy xuống
core) và "Restore to Raw Input" (chuỗi 1–4 lần bấm modifier). Gộp còn **một**:
"Key Restore", phím tuỳ chọn, mặc định ESC.

## Goals

1. Xoá hẳn cơ chế multi-tap restore khỏi code, UI, test.
2. Giữ hành vi restore-to-raw, chỉ còn một nguồn kích hoạt.
3. Phím restore chọn được, mặc định ESC, lưu lại qua các lần chạy.
4. Recorder: bấm phím để chọn, **Enter để xác nhận**, "Huỷ" để bỏ; ESC là một giá
   trị hợp lệ chứ không phải nút huỷ.
5. Chỉ nhận phím **không tạo ký tự** (ESC, Tab, arrows, Home/End/Page, Forward
   Delete, F1–F20), có thể kèm ⌘/⌃/⌥/⇧.

## Non-goals / Anti-goals

- Không cho phím chữ/số làm phím restore (sẽ ăn phím khi bật).
- Không đổi cách core restore text; không thêm FFI.
- Không giữ tương thích với chuỗi modifier cũ: ai đang dùng ⌥⌥ sẽ mất trigger đó.

## Quyết định

- **Một nguồn kích hoạt: Swift.** `esc_restore_enabled` của core luôn `false`; bỏ
  `ime_esc_restore_v2` khỏi `InputManager`. Swift bắt phím, gọi
  `RustBridgeV2.restoreToRaw()`; nếu có text/backspace thì inject và consume, nếu
  không thì để phím đi tiếp như bình thường.
- **Settings:** `keyRestoreEnabled` (`com.goxviet.ime.keyRestoreEnabled`) và
  `keyRestoreShortcut` (`…keyRestoreShortcut`, JSON `KeyboardShortcut`, default ESC).
  Migrate một lần từ `escRestoreEnabled` (giữ nguyên giá trị bật/tắt), không xoá key
  cũ để rollback an toàn.
- **Model:** dùng lại `KeyboardShortcut` (keyCode + modifiers) thay vì tạo type mới.
- **Xoá:** `Models/RestoreShortcut.swift`, `restoreShortcut`,
  `restoreShortcutEnabled`, `RestoreShortcutRecorderRow`, `restoreTapHistory`,
  `.restoreShortcutChanged`, 4 preset, test liên quan, UI "Restore to Raw Input".
- **UI:** một row "Key Restore" trong Smart Features: toggle + recorder + key caps,
  disable recorder khi toggle tắt.

## Kiểm

- Unit: migrate; `isRestorableKey` (chỉ allowed set); matcher khớp đúng modifier;
  restorer chỉ consume khi có gì để restore (hàm thuần tách riêng).
- Tay: gõ `vieejt` → ESC ra `viet`; đổi sang F1 → F1 ra `viet`, ESC không còn
  restore; khi buffer rỗng bấm F1/ESC vẫn hoạt động bình thường (không bị nuốt).
