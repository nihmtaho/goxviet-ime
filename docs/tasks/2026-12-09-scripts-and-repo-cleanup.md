---
title: Dọn scripts và artifact lỗi thời
updated: 2026-12-09
spec: ../specs/2026-12-09-scripts-and-repo-cleanup.md
---
# Dọn scripts và artifact lỗi thời

Stopped at: done (2026-12-09) — T1–T5 xong

## Checkpoint — after T3

```bash
for f in test-performance.sh generate_dictionary_root.py remove_word_from_dict.py; do
  test ! -e "scripts/$f"
done
git check-ignore scripts/manage_dict.py; test $? -eq 1
test ! -e .commandcode && test ! -e core/scripts && test ! -e .superpowers
```

Xanh nghĩa là script chết và junk đã biến mất, còn script canonical không bị ignore.

- [x] **T1 — Xóa tám script chết**
      Done means: tám file trong acceptance criteria không còn; không có caller
      sống trong repo.
      Touches: `scripts/test-performance.sh`, `scripts/test-editor-performance.sh`,
      `scripts/test_settings_persistence.sh`,
      `scripts/generate_dictionary_root.py`, `scripts/extract_vn_words.py`,
      `scripts/refine_vn_words.py`,
      `scripts/generate_optimized_dictionary.py`,
      `scripts/remove_word_from_dict.py`
      Depends on: none
      Kết quả: cả tám file đã xóa; không caller nào còn trong docs sống.

- [x] **T2 — Xóa junk untracked**
      Done means: `.commandcode/`, `core/scripts/calc_hash.py`,
      `scripts/__pycache__/`, `.superpowers/` không còn.
      Touches: các path trên
      Depends on: none
      Kết quả: đã xóa; kèm các file `.DS_Store` trong `docs/` và `.docs/`.

- [x] **T3 — Version hóa script canonical**
      Done means: `.gitignore` bỏ khối `scripts/*` + hai dòng `!`; `git ls-files
      scripts/` chứa `manage_dict.py`, `generate_binary_dict.py`,
      `decode_dictionary.py`, `notarize.sh`, `bump_version.sh`,
      `create-homebrew-cask.sh`, `lookup_word.py`, `query_dict.sh`,
      `dict_config/*`, `README.md`.
      Touches: `.gitignore`, `scripts/`
      Depends on: T1
      Kết quả: `.gitignore` chỉ còn ignore `bindings/`; 14 file script canonical
      được stage, gồm `dict_config/whitelist.txt` và `blacklist.txt`.

- [x] **T4 — Cập nhật docs lỗi thời**
      Done means: `.github/workflows/README.md` dùng `create-dmg.sh` (không còn
      `create_dmg.sh`); `STRUCTURE.md` mô tả `.agent/` và `.claude/skills/` khớp
      thực tế.
      Touches: `.github/workflows/README.md`, `STRUCTURE.md`,
      `scripts/bump_version.sh`
      Depends on: none
      Kết quả: bỏ workflow auto-tag không tồn tại, sửa link chết, sửa
      `create-dmg.sh`, bỏ `.planning/` và danh sách skill cũ; `bump_version.sh`
      không còn nhắc auto-tag.

- [x] **T5 — Ghi PROJECT.md và verify**
      Done means: feature row mới trong `docs/PROJECT.md`; `bash
      scripts/check-docs.sh docs/PROJECT.md` exit 0; không còn tham chiếu script
      đã xóa trong docs sống.
      Touches: `docs/PROJECT.md`
      Depends on: T1, T2, T3, T4
      Kết quả: feature row + module map cập nhật; check-docs exit 0.
