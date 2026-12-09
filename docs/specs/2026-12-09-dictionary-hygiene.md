---
title: Vệ sinh tầng từ điển
updated: 2026-12-09
---
# Vệ sinh tầng từ điển

## Problem

Báo cáo `.docs/features/core-engine/dictionary-usage-2026-12-09.html` chỉ ra
năm chỗ nợ trong tầng từ điển, không phải lỗi hành vi:

- `TuDienTuGhep` (68.769 cụm) được build thành blob 1,06 MB, nhúng vào binary
  nhưng không có caller production; `build.rs` còn không bỏ dòng đếm đầu file.
- `keep_english.txt` (16 từ) là bản legacy; build đọc `keep_english.dic` (11 từ),
  nên sửa `.txt` không đổi hành vi.
- `LanguageDecisionEngine` / `LanguageDetectorAdapter` vẫn quyết định trên output
  đã render và trừ 70 điểm vì dấu; cả chuỗi `LanguageDetector` chỉ được DI tạo,
  `ProcessorService::detect_language` không gọi port.
- `TuDien.dic` có 31 entry chứa chữ hoa (`Đắk`, `Lắk`, `Nguyễn`…); lookup
  lowercase nên các entry chỉ có chữ hoa không bao giờ khớp. File cũng không NFC
  chuẩn hoá và không dedupe.
- Chưa có `SOURCE`/license cho `TuDien.dic` và `TuDienTuGhep.dic`; repo tham chiếu
  có `LICENSE` BSD-3 nhưng `core/Cargo.toml` ghi GPL-3.0-or-later. ADR-0001 mới
  xử lý code, chưa xử lý dữ liệu. **Chủ dự án đã quyết 2026-12-09: dùng
  GPL-3.0-or-later cho repo và app** (ADR-0004, thay ADR-0001).

Mục tiêu: mỗi danh sách có **một nguồn sự thật**, binary không mang dữ liệu chết,
dữ liệu Việt tra được đúng case, và câu hỏi giấy phép có hồ sơ để người quyết.

## Use cases

- Một người sửa `keep_english.dic` và thấy hành vi đổi; không còn file `.txt`
  song song để sửa nhầm.
- Build `libgoxviet_core.a` không mang 1,06 MB blob compound không ai gọi.
- Gõ `Đắk` / `đắk` qua boundary dùng được entry proper name thay vì trượt lookup.
- Người review release tìm được nguồn và giấy phép của hai file `.dic` trong một
  chỗ, thay vì suy từ lịch sử git.
- Nếu sau này cần kiểm tra cụm, dữ liệu `TuDienTuGhep.dic` vẫn còn để mở spec mới
  có use case thật.

## Acceptance criteria

- [ ] Chỉ `core/data/keep_english.dic` điều khiển keep-English; `keep_english.txt`
      bị xoá và không còn tham chiếu trong `core/`.
- [ ] `viet_compound_data` và blob `viet_compound.bin` không còn trong build hoặc
      binary; `core/data/TuDienTuGhep.dic` vẫn được giữ làm dữ liệu.
- [ ] `LanguageDecisionEngine`, `EnglishDictAdapter`, `LanguageDetectorAdapter`,
      port `LanguageDetector`, `detect_language`, field/DI tương ứng bị xoá; không
      còn hai mô hình quyết định song song.
- [ ] `TuDien.dic` được chuẩn hoá lowercase + NFC, dedupe; mọi entry tra được qua
      `is_valid_vietnamese_syllable`; corpus VI không giảm.
- [ ] Comment lệch được sửa: `.txt` → `.dic`, “18k” → 245.880, và mô tả module
      khớp file thật.
- [x] Repo, core crate và app dùng **GPL-3.0-or-later**: `LICENSE`,
      `core/Cargo.toml`, README, About, release notes và DMG README khớp nhau;
      ADR-0004 thay thế ADR-0001; `TuDien.dic` và `TuDienTuGhep.dic` có `SOURCE`
      trỏ về ADR-0004.
- [ ] `cargo test`, `cargo clippy --all-targets`, bốn cổng corpus và app test xanh;
      bench không vượt 1.700 ns/phím.

## Out of scope

- Đổi kích thước/cấu trúc từ điển Anh, thêm/bớt từ Việt ngoài chuẩn hoá case.
- Đổi luật restore/keep hay hành vi gõ.
- Replay 3.386 vector, Windows TSF, bảng mã legacy.
- Tư vấn pháp lý: ADR chỉ ghi bằng chứng và để chủ dự án quyết.
