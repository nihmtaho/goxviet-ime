---
title: Release rules
updated: 2026-12-09
---
# Release rules

## Scheme

`semver` cho app macOS. Release version là `MARKETING_VERSION` của app, không phải `VERSION` của core.

- `MAJOR`: thay đổi không tương thích với người dùng hoặc cấu hình cũ.
- `MINOR`: tính năng mới, tương thích.
- `PATCH`: sửa lỗi, tương thích.
- `CURRENT_PROJECT_VERSION` tăng đều mỗi release; không dùng làm version hiển thị.
- Core version (`VERSION`, `core/Cargo.toml`) độc lập, hiện `3.0.0`; không so với tag app.
- Mọi thay đổi tính năng thêm vào `## [Unreleased]` ngay trong PR (xem `docs/GIT.md`).

## Published places

| Place | Command reads it |
|---|---|
| Git tag | `git tag -l "v<version>"` |
| GitHub release | `gh release view "v<version>" --json tagName --jq .tagName` |
| App `MARKETING_VERSION` | `sed -n 's/.*MARKETING_VERSION = \(.*\);/\1/p' platforms/macos/goxviet/goxviet.xcodeproj/project.pbxproj` |
| `CHANGELOG.md` | `grep -m1 "^## \[<version>\]" CHANGELOG.md` |
| DMG trên GitHub Release | `gh release view "v<version>" --json assets --jq '.assets[].name'` |

- `VERSION` và `core/Cargo.toml` là core version, độc lập và không thuộc gate release app.
- `.release-notes/release_note_<version>.md` là tùy chọn; nếu có, workflow chèn link vào release.
- `homebrew/goxviet.rb` là file local (gitignored), không phải published place; cập nhật tay nếu phát hành qua Homebrew.

## Flow

1. `develop` phải chứa đúng commit sẽ release; `git status --short` sạch, không ahead/behind upstream.
2. Tạo `release/<version>` từ `develop`. Tăng `MARKETING_VERSION` ở cả Debug và Release trong `project.pbxproj`, tăng `CURRENT_PROJECT_VERSION`, chuyển `## [Unreleased]` thành `## [<version>] - <date>` trong `CHANGELOG.md`. Commit `chore(release): bump version to <version>`.
3. PR `release/<version>` → `main`; review và merge `--no-ff`.
4. Trên `main`, chạy suite theo `docs/PROJECT.md` `## Run & verify`; xanh trên đúng commit sẽ tag.
5. Tag annotated `v<version>` trên tip `main`, push branch rồi push tag:

   ```bash
   git tag -a v<version> -m "Release v<version>"
   git push origin main
   git push origin v<version>
   ```

6. Tag push chạy `.github/workflows/release.yml`: build, tạo DMG, tạo GitHub Release, đính changelog và release note.
7. Chạy gate ở trên; chỉ khi mọi place đều đúng mới ghi done vào `docs/PROJECT.md`.
8. Merge `main` → `develop`, xóa `release/<version>`.

Hotfix: tạo `hotfix/<version>` từ `main`, sửa, tăng PATCH, PR → `main`, tag, rồi merge `main` → `develop`.

## Gates

- Branch là `main`, tree sạch, không ahead/behind upstream.
- Tag `v<version>` chưa tồn tại local và remote.
- `CHANGELOG.md` có mục version, không rỗng.
- Suite xanh trên đúng commit được tag.
- GitHub Release tồn tại và không còn placeholder `<...>`.
- Mọi published place ở trên hiển thị đúng version.

## Known gaps

- `scripts/bump_version.sh` đang bump `VERSION`/`core/Cargo.toml` và ghi đè `Info.plist` (đang dùng `$(MARKETING_VERSION)`), không bump `MARKETING_VERSION`; không dùng script này cho release app cho đến khi sửa.
- `scripts/release.sh` nhận version qua tham số và tag đúng, nhưng bước cập nhật `Info.plist` sẽ thay biến `$(MARKETING_VERSION)` bằng literal; build local nên dùng `xcodebuild MARKETING_VERSION=<version>` hoặc sửa script trước.
- `homebrew/goxviet.rb` còn trỏ v2.0.8 và không được version hóa.
- Chưa có PR CI; required checks chưa bật được.
- Tag gần nhất `v2.0.16`; app đang `2.1.17` và CHANGELOG có `[2.1.0] - 2026-10-12` chưa từng được tag. Chốt nội dung cho `2.1.17` trước khi release.
