---
title: Đóng 4.11, lưới hoán vị, và nối encoding vào app
updated: 2026-12-08
spec: ../specs/2026-12-08-remaining-gaps-and-encoding.md
---
# Đóng 4.11, lưới hoán vị, và nối encoding vào app

Stopped at: T3 done (2026-12-08) — xoá 1 luật keep + helper không còn đường chạy; plan hoàn tất

## Checkpoint — after T1
`cd core && cargo test --test english_corpus_test --test vietnamese_corpus_test --test golden_corpus_test -- --nocapture` — 4.11 xong, bốn cổng và snapshot xanh.

## Checkpoint — after T2
`cd core && cargo test --test typing_order_test -- --nocapture` — số biến thể tăng, ca hỏng còn lại có tên.

## Checkpoint — after T3
`cd core && cargo test` — toàn bộ xanh sau khi xoá luật `keep` không còn cần.

## Checkpoint — after T4
`cd core && cargo test --test english_corpus_test -- --nocapture` — cổng từ phổ biến xanh.

## Checkpoint — after T5
`cd core && cargo test && cd platforms/macos/goxviet && xcodebuild test -project goxviet.xcodeproj -scheme goxviet -destination 'platform=macOS'` — core và app xanh; ba bảng mã có test FFI.

- [x] **T1 — Đóng 4.11: từ điển trên phím thô thắng bản render không phải từ Việt**
      Done means: `pair`/`looks`/`goes`/`queue` restore; `bats`→`bát`; từ điển EN
      ≥ 98,9%; EN ≥ 97,7%; VI ≥ 98,7%; 3 mục golden đổi có ghi lý do; 9 từ VI mất
      được ghi trong spec.
      Touches: `core/src/infrastructure/engine/restore/boundary.rs`,
      `core/tests/english_corpus_test.rs`, `core/tests/data/golden_phase1.json`
- [x] **T2 — Mở rộng lưới hoán vị sang `w`/`ee`/`oo`**
      Done means: `typing_order_test` dời cả phím `w`, cặp `ee`, cặp `oo` quanh
      từ; biến thể tăng từ 32 lên 45; ca hỏng còn lại nằm trong danh sách có
      tên; `cargo test` xanh.
      Touches: `core/tests/typing_order_test.rs`
      Depends on: T1
- [x] **T3 — Dọn `boundary.rs` bằng lưới vừa dựng**
      Done means: xoá được ít nhất một luật `keep` mà bốn cổng corpus + test hoán
      vị chứng minh không còn cần; số dòng `boundary.rs` giảm; `cargo test` xanh.
      Kết quả: xoá khối "ENDS-WITH-DOUBLE-MODIFIER + VALID VN keep" và
      `ends_with_double_modifier()` (không còn caller); 889 → 879 dòng; bốn cổng
      và 869 test không đổi. Các keep còn lại đều có test/cổng canh, không xoá được.
      Touches: `core/src/infrastructure/engine/restore/boundary.rs`
      Depends on: T2
- [x] **T4 — Hai việc nhỏ: `truonfgw` và cổng từ phổ biến**
      Done means: `truonfgw` ghi lý do trong `KNOWN_ORDER_GAPS` (modifier sau coda, buffer đã về raw trước khi `w` tới); thêm cổng
      "500 từ EN phổ biến đầu corpus phải đạt ≥ 99,5% khi bật ưu tiên tiếng Anh";
      `cargo test` xanh.
      Touches: `core/tests/typing_order_test.rs`, `core/tests/english_corpus_test.rs`
      Depends on: T1
- [x] **T5 — Nối `features/encoding.rs` vào FFI + Settings**
      Done means: chọn TCVN3/VNI/CP1258 trong Settings đổi chữ chèn ra; Unicode
      vẫn mặc định; FFI có test cho cả ba bảng mã; `xcodebuild test` xanh.
      Touches: `core/src/presentation/ffi/`, `core/src/application/`,
      `platforms/macos/goxviet/goxviet/Core/`,
      `platforms/macos/goxviet/goxviet/Managers/Input/InputManager.swift`,
      `platforms/macos/goxviet/goxviet/UI/Settings/`
      Depends on: T1
