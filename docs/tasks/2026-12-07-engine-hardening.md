---
title: Engine hardening after the 2026-12-07 gap review
updated: 2026-12-07
spec: ../specs/2026-12-07-engine-hardening.md
---
# Engine hardening after the 2026-12-07 gap review

Stopped at: T1 done (2026-12-07) — 1.276 ns/key, panic bắt được; next T2

## Checkpoint — after T1
`cd core && cargo build --release && cargo test --release --test panic_policy_test && cargo bench --bench keystroke_bench` — build xanh, panic bắt được, ≤ 1.500 ns/phím.

- [x] **T1 — Profile build, chính sách panic, vệ sinh metadata**
      Done means: `cargo build --release` xanh; `cargo test --release --test panic_policy_test` xanh; `cargo bench --bench keystroke_bench` in ≤ 1.500 ns/phím; `Cargo.toml` ghi `BSD-3-Clause`; 4 example debug và bench rỗng đã xoá.
      Touches: `core/Cargo.toml`, `core/benches/`, `core/examples/`, `core/tests/panic_policy_test.rs`
- [ ] **T2 — Xoá code chết**
      Done means: `cargo test` xanh với cùng số test; `cargo clippy --all-targets` 0 warning; không còn caller trỏ vào `application/use_cases/`, `shared/buffer/rebuild.rs`, `domain/entities/buffer.rs`, helper v1 trong `ffi/conversions.rs`, `.bin`/`.txt` rỗng.
      Touches: `core/src/application/`, `core/src/shared/buffer/`, `core/src/domain/entities/`, `core/src/presentation/ffi/`, `core/src/lib.rs`
      Depends on: T1
- [ ] **T3 — Trả lại lưới an toàn kiểm thử**
      Done means: có test hoán vị thứ tự gõ; cổng corpus VI gõ kèm dấu cách và đo cả `auto_restore` bật/tắt; corpus VI tách theo quy ước dấu; replay 3.386 vector chạy như test báo cáo không chặn CI. `cargo test` xanh.
      Touches: `core/tests/`, `core/tests/data/`
      Depends on: T2
- [ ] **T4 — Đảo chiều cổng tiếng Anh**
      Done means: corpus EN ≥ 98,0%, VI ≥ 99,0% ở cả hai chế độ `auto_restore`; replay ≥ 96% (từ 93,6%); không vector nào trong nhóm B còn lệch.
      Touches: `core/src/infrastructure/adapters/validation/english/`, `core/src/infrastructure/adapters/validation/language_detector_adapter.rs`, `core/tests/`
      Depends on: T3
- [ ] **T5 — Sinh lại 6 file trùng GPL**
      Done means: phép so từng dòng với `.uvasx` cho 0 file ≥ 95% trùng; corpus và replay giữ nguyên số của T4; `docs/adr/0001-relicense-by-rewrite.md` được cập nhật nếu cách làm đổi.
      Touches: `core/src/data/`, `core/src/input/`, `core/src/utils.rs`, `scripts/`
      Depends on: T4
