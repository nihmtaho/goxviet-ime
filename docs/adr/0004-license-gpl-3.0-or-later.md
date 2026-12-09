---
title: Chuyển repo sang GPL-3.0-or-later
updated: 2026-12-09
---
# Chuyển repo sang GPL-3.0-or-later

## Context

ADR-0001 chọn giữ BSD-3 bằng cách sinh lại sáu file code trùng bản tham chiếu.
Đợt này giải quyết phần còn lại: **dữ liệu**.

- Bản tham chiếu `.uvasx/gonhanh.org` có `LICENSE` BSD-3-Clause nhưng
  `core/Cargo.toml` ghi `GPL-3.0-or-later`; hai khai báo mâu thuẫn.
- `core/data/TuDien.dic` chứa **toàn bộ 6.711 từ** của `vi.dic` trong bản tham
  chiếu, cộng 412 từ GoxViet thêm. Không có file `SOURCE` hay license riêng cho
  `vi.dic`.
- `core/data/TuDienTuGhep.dic` (68.769 cụm) cũng không có nguồn/giấy phép.
- `core/data/english_words.txt` lấy từ dwyl/english-words, The Unlicense — tương
  thích GPL.
- Báo cáo `.docs/features/core-engine/dictionary-usage-2026-12-09.html` kết luận
  không thể tiếp tục coi dữ liệu Việt là BSD-3 nếu đọc `Cargo.toml` của bản tham
  chiếu là GPL.

Người quyết: chủ dự án, 2026-12-09 — chọn GPL-3.0-or-later.

## Decision

Repo, core crate và app macOS dùng **GPL-3.0-or-later**. ADR-0001 được thay thế.
Các thay đổi đi kèm:

- `LICENSE` = văn bản GPL-3.0-or-later; `core/Cargo.toml` `license =
  "GPL-3.0-or-later"`.
- README, About trong app, release notes và DMG README ghi GPL-3.0-or-later.
- `SOURCE` cho `TuDien.dic` và `TuDienTuGhep.dic` trỏ về ADR này.
- ADR-0001 giữ làm lịch sử nhưng ghi rõ đã bị thay thế.

## Rejected options

- **Giữ BSD-3 và viết lại dữ liệu từ nguồn permissive** — không có nguồn thay thế
  cho 7.123 từ và 68.769 cụm; viết lại từ đầu là thay đổi sản phẩm, không phải
  việc giấy phép.
- **Giữ BSD-3 và bỏ từ điển Việt** — mất hành vi cốt lõi (validation/restore).
- **Giấy phép kép BSD/GPL** — dữ liệu GPL không thể phát hành lại dưới BSD; giấy
  phép kép chỉ hợp lệ nếu toàn bộ tác phẩm là của chủ dự án.
- **Giữ nguyên và ghi nhận rủi ro** — đã bị loại ở ADR-0001 vì binary vẫn được
  phân phối.

## Consequences

- Copyleft: phát hành binary phải kèm source tương ứng; app macOS không còn phù
  hợp với App Store theo cách thông thường. Homebrew/DMG vẫn được nếu kèm source.
- ADR-0001 vẫn là lịch sử kỹ thuật hữu ích, nhưng không còn là cơ sở giấy phép;
  hai file còn 86%/72% trùng không còn là blocker pháp lý.
- English word list (The Unlicense) và các dependency permissive vẫn tương thích.
- Đây là quyết định của chủ dự án, không phải tư vấn pháp lý; nên để luật sư xác
  nhận trước khi phát hành thương mại.
