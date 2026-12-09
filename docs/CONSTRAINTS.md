---
title: GoxViet core constraints
updated: 2026-12-08
---
# Constraints

## Quality bar
| Area | Bar | Proven by | Who can lower it |
|---|---|---|---|
| Correctness | Corpus tiếng Việt ≥ 99,0% (profile modern), ≥ 98,5% (shipped có biên từ, traditional); tiếng Anh ≥ 97,0%; từ điển EN biết phải giữ ≥ 98,0%; không panic nào lọt qua biên FFI | `cd core && cargo test --test vietnamese_corpus_test --test english_corpus_test --test panic_policy_test` | human |
| Tests | Không xoá, không `#[ignore]`, không nới ngưỡng để lấy xanh; hành vi mới có test đỏ trước | `git diff` + `cd core && cargo test` | human |
| Performance | ≤ 1.700 ns/phím ở release trên bộ 8 từ cố định (`opt-level = 3`). Trước 2026-12-07 là 1.500; nâng lên 1.700 khi từ điển tiếng Anh đổi từ 17,6k sang 246k từ công khai (đo 1.276 → 1.599 ns/phím, +25%) | `cd core && cargo bench --bench keystroke_bench` | human |
| Security | n/a — engine chạy trong bộ nhớ tiến trình, không log keystroke, không I/O mạng | đọc `presentation/ffi/api.rs` | human |

## Measurement notes
- Từ 2026-12-08, cổng corpus VI chấp nhận cả hai quy ước đặt dấu cho rhyme mở `oa`/`oe`/`uy` và in riêng `real_failures` / `convention_only`. Đây là sửa phép đo cho đúng chính tả, không đổi hành vi engine; floor giữ nguyên.

## Never
- Xoá hay comment một test, thêm `#[ignore]`, hạ ngưỡng corpus, tắt một rule clippy để build xanh.
- Đổi corpus hay file dữ liệu để né một lỗi thay vì sửa engine.
- Để `panic = "abort"` quay lại profile release khi vẫn còn `catch_unwind` ở biên FFI.

## When a check is red
Sửa ở code. Một ngưỡng chỉ đổi trong file này, kèm tên người và ngày. Số cũ là sự thật, không phải số mới.
