---
title: Engine hardening after the 2026-12-07 gap review
updated: 2026-12-07
spec: ../specs/2026-12-07-engine-hardening.md
---
# Engine hardening after the 2026-12-07 gap review

Stopped at: T5 done (2026-12-07) — 0 file ≥95% trùng; EN 97,43%, từ điển 98,26%; plan hoàn tất

## Checkpoint — after T1
`cd core && cargo build --release && cargo test --release --test panic_policy_test && cargo bench --bench keystroke_bench` — build xanh, panic bắt được, ≤ 1.500 ns/phím.

- [x] **T1 — Profile build, chính sách panic, vệ sinh metadata**
      Done means: `cargo build --release` xanh; `cargo test --release --test panic_policy_test` xanh; `cargo bench --bench keystroke_bench` in ≤ 1.500 ns/phím; `Cargo.toml` ghi `BSD-3-Clause`; 4 example debug và bench rỗng đã xoá.
      Touches: `core/Cargo.toml`, `core/benches/`, `core/examples/`, `core/tests/panic_policy_test.rs`
- [x] **T2 — Xoá code chết**
      Done means: `cargo test` xanh; `cargo clippy --all-targets` 0 warning; không còn caller trỏ vào 3 file use case chết, `shared/buffer/rebuild.rs`, helper v1 trong `ffi/conversions.rs`, `FfiResult`/`FfiConfig`, `.bin`/`.txt` rỗng.
      Touches: `core/src/application/`, `core/src/shared/buffer/`, `core/src/presentation/ffi/`
- [x] **T3 — Trả lại lưới an toàn kiểm thử**
      Done means: có test hoán vị thứ tự gõ; cổng corpus VI đo 3 profile (modern, shipped có biên từ, traditional); corpus EN thêm cổng "từ điển biết thì phải giữ"; `cargo test` xanh.
      Touches: `core/tests/`
      Note: replay 3.386 vector bị bỏ khỏi T3 — vector đó sinh từ file test của bản GPL, commit chúng sẽ vô hiệu ADR-0001. Thay bằng cổng corpus theo tần suất ở trên.
      Depends on: T2
- [x] **T4 — Đảo chiều cổng tiếng Anh**
      Done means: corpus EN 97,14% (mục tiêu 98,0% không đạt — lý do ở `## Limits` của spec); VI 99,05 / 98,79 / 98,68; cổng từ điển 96,56% → 97,03%; `keep`, `took`, `things` được pin bằng tên.
      Touches: `core/src/infrastructure/engine/english/mod.rs`, `core/src/infrastructure/engine/restore/boundary.rs`, `core/tests/english_corpus_test.rs`
      Depends on: T3
- [x] **T5 — Sinh lại 6 file trùng GPL**
      Done means: không còn file nào ≥95% trùng (đo lại: file cao nhất còn 86%); corpus và replay giữ hoặc tăng so với T4 (EN 97,14 → 97,43, từ điển 97,03 → 98,26, VI không đổi); `cargo test` xanh 862 test, clippy 0 warning.
      Touches: `core/src/data/{chars,telex_doubles,constants,english_dict}.rs`, `core/src/input/`, `core/data/`, `core/tests/golden_phase1.json`
      Note: `vowel.rs` (86%) và `utils.rs` (72%) nằm dưới ngưỡng 95% nên không cần sinh lại trong đợt này; `english_dict_merged.txt` (17,6k từ) và `telex_doubles.rs` (10k dòng) đã bị thay bằng danh sách công khai + hàm suy ra.
      Depends on: T4
