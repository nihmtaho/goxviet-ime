---
title: Dấu câu sau auto-restore
updated: 2026-12-08
---
# Dấu câu sau auto-restore

## Problem

Khi engine quyết định auto-restore ở boundary (`.`/`,`/`-`/`/`/Enter/Tab), nó
gửi payload thay thế từ đã gõ nhưng cố ý không gửi kèm phím ngắt từ — phím đó
do platform gõ. FFI đã phân biệt hai việc: `consumed` (có payload cần áp dụng)
và `key_consumed` (phím gốc đã bị engine xử lý trọn vẹn). App macOS chỉ đọc
`consumed`, nên nuốt luôn dấu: `dxc.com` thành `dxccom`.

## Use cases

- Gõ `dxc.` rồi `com` → `dxc.com`; tương tự `dxc,com`, `dxc-com`, `dxc/com`.
- Từ tiếng Anh được restore ở boundary: `core` + Enter vẫn xuống dòng.
- Word-boundary shortcut `ko.` → `không.` nhận đúng một dấu `.` (shortcut không
  kèm dấu, platform gõ); break-char shortcut `--` → `—` không bị chèn thêm.
- Space sau restore không bị nhân đôi.
- Bracket shortcut `[` → `ơ`, `[[` → `[` vẫn nuốt phím ngoặc gốc.

## Acceptance criteria

- App áp dụng payload khi `consumed`, và chỉ gõ lại phím ngắt từ khi
  `key_consumed == false`, trừ space (payload đã có dấu cách) và ESC (không
  phải ký tự).
- Core giữ `key_consumed == false` cho restore ở boundary; bracket shortcut set
  `key_consumed == true`.
- `cargo test` và `xcodebuild test` xanh; có test pin cả hai phía.

## Out of scope

- Windows TSF: platform mới sẽ đọc cùng contract `key_consumed`.
