---
title: Dọn scripts và artifact lỗi thời
updated: 2026-12-09
---
# Dọn scripts và artifact lỗi thời

## Problem

`scripts/` trộn script còn dùng với one-off đã chết, nhưng `.gitignore` ignore
`scripts/*` nên phần lớn script canonical (`manage_dict.py`, `notarize.sh`,
`bump_version.sh`, `dict_config/`) không được version hóa; thay đổi
whitelist/blacklist từ điển không vào git. Vài script còn trỏ path đã xóa từ
v3.0.0 (`core/src/engine_v2/`) hoặc tên app cũ (`GoNhanh`). Ngoài `scripts/` còn
junk untracked: 28 symlink hỏng trong `.commandcode/`, bản trùng
`core/scripts/calc_hash.py`, `__pycache__`, và 8,9 MB artifact `.superpowers/`.

## Use cases

- Clone repo mới có đủ script build/release/dictionary, không phải copy tay.
- `git diff` thấy thay đổi whitelist/blacklist từ điển.
- Người đọc không gặp script trỏ path hoặc tên app không còn tồn tại.
- `scripts/` chỉ còn script có caller hoặc còn đúng vai trò.

## Acceptance criteria

- [x] Tám script chết bị xóa: `test-performance.sh`,
      `test-editor-performance.sh`, `test_settings_persistence.sh`,
      `generate_dictionary_root.py`, `extract_vn_words.py`,
      `refine_vn_words.py`, `generate_optimized_dictionary.py`,
      `remove_word_from_dict.py`.
- [x] `.commandcode/`, `core/scripts/calc_hash.py`, `scripts/__pycache__/` và
      `.superpowers/` bị xóa.
- [x] `.gitignore` không còn ignore `scripts/*`; `git ls-files scripts/` chứa
      các script canonical và `dict_config/`.
- [x] `grep` trong docs sống không còn tham chiếu script đã xóa.
- [x] `bash scripts/check-docs.sh docs/PROJECT.md` exit 0; core test không đổi
      (không sửa core).
- [x] `docs/PROJECT.md` ghi việc này done và link spec/task.

## Out of scope

- `.claude/rules/` và `.uvasx/` (tài liệu/công cụ cá nhân, giữ nguyên).
- `.docs/features/core-engine/engine_v2/` (đã đánh dấu historical, cố ý giữ).
- Mọi thay đổi code Rust/Swift và hành vi engine.
