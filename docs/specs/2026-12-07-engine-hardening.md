---
title: Engine hardening after the 2026-12-07 gap review
updated: 2026-12-07
---
# Engine hardening after the 2026-12-07 gap review

## Problem
Báo cáo `.docs/features/core-engine/gap-review-2026-12-07.html` đo được: 216/3.386 vector hành vi còn lệch bản tham chiếu, 2.892 từ tiếng Anh bị biến dạng (601 trong đó có sẵn trong từ điển của ta), engine ship ở `opt-level = "z"` với `panic = "abort"` làm `catch_unwind` ở biên FFI thành vô nghĩa, ~2.600 dòng code chết, và ~11.000 dòng trùng bản tham chiếu GPL-3.0 trong khi repo phát hành BSD-3. Người chịu: người gõ tiếng Anh trong app tiếng Việt, và người bảo trì core.

## Use cases
1. Người dùng gõ `keep`, `this`, `pair` trong Slack: chữ giữ nguyên tiếng Anh thay vì thành `kêp`, `thí`, `pải`.
2. Người bảo trì mở `core/` và không phải đọc một tầng `application/use_cases` không ai gọi, hay 2.600 dòng không chạy.
3. Người phát hành build bản phát hành và không phải lo app sập vì một `unwrap()` — hoặc lo giấy phép vì code copy.

## Structure
- `core/Cargo.toml` — profile release, metadata giấy phép; bỏ 4 example debug và bench rỗng.
- `core/src/application/`, `core/src/shared/buffer/rebuild.rs`, `core/src/domain/entities/buffer.rs`, `core/src/presentation/ffi/conversions.rs` — xoá phần chết.
- `core/src/infrastructure/adapters/validation/english/language_decision.rs`, `language_detector_adapter.rs` — tra từ điển trên phím thô, cho quyền phủ quyết trước phonotactic.
- `core/tests/` — cổng corpus, test hoán vị thứ tự gõ, test panic policy, replay vector bản tham chiếu (báo cáo, không chặn).
- `core/src/data/chars.rs`, `telex_doubles.rs`, `english_dict_merged.txt`, `input/*.rs`, `utils.rs` — sinh lại từ nguồn Unicode/công khai để bỏ phần trùng GPL.

## Code style
- Theo lối hiện có: module `mod.rs` mỏng, hàm thuần trong `data/`, adapter giữ `pub(crate)` khi chỉ dùng nội bộ.
- Câu lệnh đo trong test dùng `assert_eq!(result, expected, "input → output")`, xem `core/tests/vietnamese_corpus_test.rs`.
- Không thêm dependency mới; `phf`, `serde` là trần.

## Test plan
- `cd core && cargo test` — toàn bộ suite, phải xanh và số test không giảm.
- `cd core && cargo test --test english_corpus_test --test vietnamese_corpus_test` — hai cổng corpus, số đo ghi vào `CONSTRAINTS.md`.
- `cd core && cargo test --release --test panic_policy_test` — panic trong `catch_unwind` phải trả `Err` thay vì abort tiến trình.
- `cd core && cargo bench --bench keystroke_bench` — ns/phím sau khi đổi profile.
- failure path: `keep `, `this `, `hunxg ` phải đi đúng nhánh restore, và `hũng ` phải không bị restore.

## Acceptance criteria
- [ ] `cargo build --release` xanh; `nm`/chạy thử cho thấy panic không còn abort tiến trình.
- [ ] `cargo bench --bench keystroke_bench` ≤ 1.500 ns/phím.
- [ ] `cargo test` xanh với số test ≥ 839, không test nào bị xoá hay `#[ignore]`.
- [ ] Corpus EN tăng từ 97,04% lên ≥ 98,0%; corpus VI giữ ≥ 99,0% ở cả `auto_restore` bật và tắt.
- [ ] Số dòng trùng bản tham chiếu trong 6 file ≥95% giảm về 0 theo phép so từng dòng.
- [ ] `git grep` không còn caller nào trỏ vào code đã xoá; `cargo clippy --all-targets` 0 warning.

## Out of scope
- 152 vector lệch còn lại sau nhóm B — thuộc 7 nhóm cơ chế khác (họ `aw`, `w` là nguyên âm, dấu trước cặp nguyên âm…), mỗi nhóm cần quyết định ngôn ngữ học riêng.
- Phía macOS (CGEventTap, injection, Smart Mode) — báo cáo chỉ đo `core/`.
- Nối `features/encoding.rs` vào FFI/Settings: đó là feature "in progress" trong `PROJECT.md`, không phải code chết.
- Windows TSF.

## Open questions
- Từ ≤2 ký tự (`as`, `of`, `or`) ưu tiên tiếng Việt hay raw: cần chốt ở T4 và ghi ADR.
