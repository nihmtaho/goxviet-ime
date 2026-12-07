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
- failure path: `keep `, `took `, `things ` phải restore; `bát ` gõ `bats ` phải giữ `bát`.

## Acceptance criteria
- [x] `cargo build --release` xanh; `cargo test --release --test panic_policy_test` xanh.
- [x] `cargo bench --bench keystroke_bench` ≤ 1.500 ns/phím (đo 1.276).
- [x] `cargo test` xanh, 863 test, không test nào bị xoá hay `#[ignore]`.
- [ ] Corpus EN ≥ 98,0% — **không đạt**, dừng ở 97,14% (xem `## Limits`).
- [x] Corpus VI ≥ 99,0% ở cả `auto_restore` bật và tắt (99,05 / 98,79 / 98,68).
- [~] Số dòng trùng bản tham chiếu giảm về 0 — thuộc T5.
- [x] `cargo clippy --all-targets` 0 warning.

## Limits
- **Vì sao corpus EN dừng ở 97,14% chứ không 98%.** Phần lớn từ còn hỏng
  (`this`→`thí`, `there`→`thể`, `been`→`bên`, `did`→`đi`, `or`→`ỏ`) render ra
  **âm tiết tiếng Việt hợp lệ**. Chọn tiếng Anh cho chúng cần dữ liệu tần suất
  (từ nào phổ biến hơn), không phải một luật mới; đổi mù sẽ lấy `bát` của người
  gõ `bats`. T4 chỉ sửa được nhóm render **không phải tiếng Việt** (`kêp`, `lốk`,
  `thíng`): +83 từ trong cổng từ điển, mất 2 từ hiếm (`dên`, `â`).
- Cổng "từ điển biết thì phải giữ" giữ 97,0%; đây là mức sàn, không phải đích.

## Out of scope
- 152 vector lệch còn lại sau nhóm B — thuộc 7 nhóm cơ chế khác (họ `aw`, `w` là nguyên âm, dấu trước cặp nguyên âm…), mỗi nhóm cần quyết định ngôn ngữ học riêng.
- Mô hình tần suất để phân xử từ hai nghĩa (`this`/`thí`) — **đã đo và loại**, xem `docs/adr/0002-ambiguous-words-not-frequency.md`: mỗi từ Anh cứu được đổi lấy đúng một từ Việt bị mất, ở mọi ngưỡng.
- Phía macOS (CGEventTap, injection, Smart Mode) — báo cáo chỉ đo `core/`.
- Nối `features/encoding.rs` vào FFI/Settings: đó là feature "in progress" trong `PROJECT.md`, không phải code chết.
- Windows TSF.

## Open questions
- Từ ≤2 ký tự (`as`, `of`, `or`) ưu tiên tiếng Việt hay raw: đã chốt giữ tiếng Việt (`of`→`ò`) trong T4, vì `is_english_by_phonotactic` chỉ đọc raw khi raw dài ≥ 3 phím.
