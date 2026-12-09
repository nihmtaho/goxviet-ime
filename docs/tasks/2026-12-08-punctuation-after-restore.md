---
title: Dấu câu không bị nuốt sau auto-restore
updated: 2026-12-08
spec: ../specs/2026-12-08-punctuation-after-restore.md
---
# Dấu câu không bị nuốt sau auto-restore

Stopped at: done (2026-12-08) — app macOS dùng `key_consumed`, chèn lại phím ngắt từ

## Vấn đề

Gõ `dxc.com` ra `dxccom`. Cùng lỗi với `,`, `-`, `/` và Enter/Tab: khi con trỏ
đang ở một từ mà boundary restore quyết định trả về chuỗi gốc (`dxc` → `dxc`,
`core` → `core`), engine gửi text thay thế nhưng **không** gửi kèm phím ngắt từ.
FFI báo `consumed = true` (có payload) và `key_consumed = false` (phím chưa bị
nuốt), nhưng app macOS chỉ đọc `consumed` nên nuốt luôn phím `.`.

## Nguyên tắc

- `consumed` = engine có payload cần áp dụng (xoá/lùi + chèn text).
- `key_consumed` = phím gốc đã được engine xử lý trọn vẹn (shortcut, bracket).
- Restore ở boundary trả `key_consumed = false`: platform phải áp dụng payload
  rồi tự gõ phím ngắt từ, đúng thứ tự.

## Checkpoint

`cd core && cargo test` → 874 passed, 0 failed; `cargo clippy --all-targets` → 0
warning. `cd platforms/macos/goxviet && xcodebuild test -project goxviet.xcodeproj
-scheme goxviet -destination 'platform=macOS'` → 173 tests, 1 skip, 0 failure.

## Task

- [x] **P1 — App tôn trọng `key_consumed`, chèn lại phím ngắt từ**
      Done means: `.`/`,`/`-`/`/`/Enter/Tab sau restore vẫn xuất hiện; word-boundary
      shortcut (`ko.` → `không.`) nhận đúng một dấu, break-char shortcut
      (`--` → `—`) không bị chèn thêm; space không bị nhân đôi; bracket
      shortcut (`[` → `ơ`, `[[` → `[`) vẫn nuốt phím gốc; core test pin
      `key_consumed = false` cho restore và `true` cho bracket; app test pin quyết
      định; `cargo test` + `xcodebuild test` xanh.
      Kết quả: `KeyboardEngine`/`RustEngineV2` mang thêm `keyConsumed`;
      `InputManager` gọi `TextInjector.postBreakKey` sau khi chèn payload;
      bracket shortcut set `FLAG_KEY_CONSUMED` trong core; 874 core test,
      173 app test (1 skip), 0 clippy.
      Touches: `platforms/macos/goxviet/goxviet/Core/KeyboardEngine.swift`,
      `platforms/macos/goxviet/goxviet/Core/RustEngineV2.swift`,
      `platforms/macos/goxviet/goxviet/Managers/Input/InputManager.swift`,
      `platforms/macos/goxviet/goxvietTests/KeyRestoreTests.swift`,
      `core/src/infrastructure/engine/key_handling/on_key_ext.rs`,
      `core/tests/ffi_config_test.rs`
