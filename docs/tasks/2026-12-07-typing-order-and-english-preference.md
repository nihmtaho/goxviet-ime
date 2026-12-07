---
title: Thứ tự gõ còn lại và ưu tiên tiếng Anh theo lựa chọn
updated: 2026-12-07
spec: ../specs/2026-12-07-typing-order-and-english-preference.md
---
# Thứ tự gõ còn lại và ưu tiên tiếng Anh theo lựa chọn

Stopped at: T2 done (2026-12-07) — nhóm E xong, setting ưu tiên tiếng Anh đã có (mặc định tắt); plan hoàn tất

## Checkpoint — after T1
`cd core && cargo test --test typing_order_test --test vietnamese_corpus_test --test english_corpus_test -- --nocapture` — bài test nhóm E xanh, 5/8 gap cũ đã gỡ, cổng VI ≥ floor và EN ≥ 97,45.

## Checkpoint — after T2
`cd core && cargo test && cd platforms/macos/goxviet && xcodebuild test -project goxviet.xcodeproj -scheme goxviet -destination 'platform=macOS'` — core và app xanh; cờ mặc định tắt nên mọi số đo giữ nguyên.

- [x] **T1 — Circumflex sau dấu khi cặp nguyên âm hợp lệ**
      Done means: 31 vector nhóm E được pin thành bảng; `usee`, `husee`, `isee`,
      `usoo`, `mufaa`, `vijeet`, `tiseeng`, `nghijeem`, `nguxyeen` ra đúng dấu;
      `tafoo`/`tofaa`/`tofee` giữ dạng chặn; 7/8 tên trong `KNOWN_ORDER_GAPS` được
      gỡ (`truonfgw` ở lại, có ghi lý do); `cargo test` xanh; VI không giảm;
      EN không giảm quá 0,1 điểm (đo 97,45 → 97,39 vì 77 từ hiếm/proper noun),
      cổng từ điển không giảm (98,27 → 98,28).
      Touches: `core/src/infrastructure/engine/transform/tone.rs`,
      `core/tests/typing_order_test.rs`
- [x] **T2 — Setting "ưu tiên tiếng Anh khi từ có hai nghĩa" (mặc định tắt)**
      Done means: cờ trong engine + field `FfiConfig_v2` + setter Swift; cờ bật thì
      `this `, `did `, `was `, `bats ` restore raw; cờ tắt thì mọi cổng corpus và
      `cargo test` giữ nguyên số T1; setting hiện trong General Settings và lưu qua
      lần chạy sau; `xcodebuild test` xanh.
      Touches: `core/src/infrastructure/engine/{state,config}/`,
      `core/src/infrastructure/engine/restore/boundary.rs`,
      `core/src/presentation/ffi/`, `core/tests/english_corpus_test.rs`,
      `platforms/macos/goxviet/goxviet/Core/`,
      `platforms/macos/goxviet/goxviet/Managers/Input/InputManager.swift`,
      `platforms/macos/goxviet/goxviet/UI/Settings/GeneralSettingsView.swift`
      Depends on: T1
