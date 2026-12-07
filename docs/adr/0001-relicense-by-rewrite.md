---
title: Giữ BSD-3 bằng cách sinh lại 6 file trùng bản tham chiếu
updated: 2026-12-07
---
# Giữ BSD-3 bằng cách sinh lại 6 file trùng bản tham chiếu

## Context
Báo cáo 2026-12-07 đo được ~11.000 dòng trong 6 file `core/src` trùng từng dòng với bản tham chiếu `.uvasx/gonhanh.org/core/` (GPL-3.0-or-later): `data/chars.rs` (byte-identical), `data/telex_doubles.rs` 10.030/10.066, `input/vni.rs` 100%, `input/mod.rs` 100%, `data/constants.rs` 97%, `input/telex.rs` 95%, cộng `data/vowel.rs` 86% và `utils.rs` 72%. Repo phát hành dưới BSD-3-Clause trong khi `Cargo.toml` ghi MIT. GPL là copyleft: phần phái sinh phải giữ GPL khi phân phối.

## Decision
Viết lại 6 file đó từ nguồn dữ liệu công khai: `chars.rs` sinh từ `UnicodeData.txt`, các bảng Telex/double sinh bằng script từ danh sách từ, `input/*` viết lại theo đặc tả Telex/VNI. Giữ giấy phép BSD-3 cho repo và cho app macOS. Người quyết: chủ dự án, 2026-12-07.

## Rejected options
- **Đổi repo sang GPL-3.0-or-later** — rẻ nhất, đúng thực tế hiện tại, nhưng app macOS phải phát hành kèm source và gần như mất App Store.
- **Giữ nguyên, ghi nhận rủi ro** — không chấp nhận được vì binary vẫn được phân phối.

## Consequences
- T5 không đổi hành vi **có chủ đích**: các cổng corpus chỉ được đi lên (EN 97,04 → 97,43; cổng từ điển 96,56 → 98,26), VI giữ nguyên. Hai mục golden `buss`/`loss` đổi từ dạng gộp (`bus`, `los`) sang giữ nguyên — đúng quyết định "không port collapse phụ âm đôi" trong `PROJECT.md`.
- Từ điển tiếng Anh lấy từ dwyl/english-words (The Unlicense), lọc 4–10 ký tự; từ <4 ký tự đi vào `core/data/english_extra.txt` vì `too`/`taa` đụng Telex `tô`/`tâ`.
- Độ trễ tăng 1.276 → 1.599 ns/phím do từ điển 17,6k → 246k từ; bar trong `docs/CONSTRAINTS.md` được nâng lên 1.700 cùng ngày, có ghi lý do.
- Còn lại dưới ngưỡng 95%: `data/vowel.rs` (86%), `utils.rs` (72%) — bảng ngữ âm và harness test, không sinh lại trong đợt này.
