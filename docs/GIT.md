---
title: Git workflow và versioning
updated: 2026-12-09
---
# Git workflow và versioning

## Mô hình nhánh

`main` là nhánh release-ready; `develop` là nhánh tích hợp. Cả hai là nhánh dài hạn.

| Nhánh | Tạo từ | Merge vào |
|---|---|---|
| `feature/<name>`, `bugfix/<name>`, `chore/<name>`, `docs/<name>` | `develop` | `develop` qua PR |
| `release/<version>` | `develop` | `main` qua PR, sau đó `main` → `develop` |
| `hotfix/<version>` | `main` | `main` qua PR, tag patch, sau đó `main` → `develop` |

- Tạo nhánh trước lần sửa đầu tiên. Không commit trực tiếp lên `main` hoặc `develop`.
- Xóa nhánh sau khi merge. Không force-push `main`, `develop`, hoặc tag đã push.

## Commit

Conventional Commits: `<type>(<scope>): <subject>`.

- Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
- Scopes: `core`, `macos`, `windows`, `ffi`, `docs`, `scripts`, `ci`.
- Subject imperative, lower-case, không dấu chấm cuối. Body chỉ khi cần giải thích *why*.
- Không thêm co-author hay chữ ký AI. Breaking change dùng `!` hoặc footer `BREAKING CHANGE:`.
- Mỗi commit trên nhánh phải build và test xanh trước review; gộp fixup/wip bằng `git rebase -i` trên nhánh chưa push.

## Changelog

Mỗi thay đổi tính năng (thêm, sửa, xóa) phải thêm một dòng vào `## [Unreleased]` trong `CHANGELOG.md` ngay trong PR đó. Docs/chore không bắt buộc, nhưng thay đổi người dùng thấy được thì thêm.

## Merge policy

| Nhánh vào | Cách merge | Khi nào |
|---|---|---|
| feature/bugfix/chore/docs → `develop` | Squash | Commit trên nhánh là wip/fixup; một PR = một thay đổi |
| `release/*` → `main` | Merge commit `--no-ff` | Giữ lịch sử develop và ranh giới release |
| `hotfix/*` → `main` | Merge commit `--no-ff` | Giữ nhánh hotfix tách biệt |
| `main` → `develop` | Merge commit `--no-ff` | Đồng bộ sau release/hotfix |

- Rebase nhánh lên `develop` trước khi review. Không rebase sau khi đã approve — review gắn với SHA cũ.
- Squash chỉ dùng khi các commit chưa từng là save point. Release/hotfix không squash vì sẽ làm mất lịch sử develop.
- Auto-merge chỉ bật sau khi required checks tồn tại.

## Version

- **App version = release version.** SemVer `MAJOR.MINOR.PATCH`; source of truth là `MARKETING_VERSION` trong `platforms/macos/goxviet/goxviet.xcodeproj/project.pbxproj`; `CURRENT_PROJECT_VERSION` tăng mỗi release.
- **Core version độc lập.** `VERSION` và `core/Cargo.toml` (hiện `3.0.0`) báo qua `ime_get_version_v2`; không dùng làm tag release.
- Tag annotated `vX.Y.Z` trên `main`; tag là bản release. `CHANGELOG.md` có mục `[X.Y.Z] - YYYY-MM-DD` trước khi tag.
- Không tạo pre-release tag cho đến khi `release.yml` và `release.sh` hỗ trợ; nếu cần, dùng `vX.Y.Z-rc.N` và cập nhật cả hai trước.

## Bảo vệ nhánh

Đã áp trên GitHub (2026-12-09):

- `main`: ruleset `branch ruleset` — chặn xóa và force-push, bắt PR (0 approval khi chỉ có một maintainer), dismiss stale review, require conversation resolution, required checks `core` + `macos-build`, cho phép merge commit và squash, CodeQL, không admin bypass.
- `develop`: ruleset `code review` — chặn xóa và force-push, bắt PR (0 approval khi chỉ có một maintainer), dismiss stale review, require conversation resolution, required checks `core` + `macos-build`, chỉ squash, Copilot review, không admin bypass.
- Repo cho phép merge commit, squash và rebase; auto-merge đang tắt; không tự xóa nhánh sau merge.
- Repo hiện chỉ có một maintainer nên approval = 0; PR vẫn bắt buộc. Khi thêm maintainer thứ hai, nâng `required_approving_review_count` lên 1 và giữ bypass = off.

CI cho PR: `.github/workflows/ci.yml` chạy `core` (fmt, clippy, test) và `macos-build` (Rust universal + xcodebuild build). Rust được pin `1.91.1` để lint ổn định; nâng pin khi sửa lint.

Còn thiếu:

- Ruleset JSON (nếu dùng) đặt ở `.github/rulesets/`; mọi thay đổi sau này chỉ apply sau khi chủ repo duyệt.

## Release

Quy trình và gate: `docs/RELEASE.md`.
