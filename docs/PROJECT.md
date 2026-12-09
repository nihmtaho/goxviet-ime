---
title: GoxViet
updated: 2026-12-09
---
# Bộ gõ tiếng Việt Telex/VNI cho người Việt: engine Rust dùng chung, app macOS bằng Swift, Windows mới dừng ở tài liệu.

## Run & verify

Test core (chạy 2026-12-08, xanh):

```bash
cd core && cargo test
```

→ 832 test, 0 failed, 38 ignored; `cargo clippy --all-targets` 0 warning.
Bốn cổng corpus, đo 2026-12-08:
- tiếng Việt 99,95% (modern, không auto-restore; real failures 3, convention-only 41) — floor 99,0%
- tiếng Việt 99,78% (shipped: auto-restore + dấu cách cuối từ; real 14, convention 41) — floor 98,5%
- tiếng Việt 99,95% (traditional; real 3, convention 65) — floor 98,5%
- tiếng Anh 97,58% — floor 97,0%; từ điển Anh 98,95% — floor 98,0%; 500 từ phổ biến nhất đạt 100% khi bật ưu tiên tiếng Anh

Độ trễ: `cd core && cargo bench --bench keystroke_bench` → 1.751 µs/phím khi bật
auto-restore, 1.676 khi tắt (bar ghi 1.700; đo 2026-12-09 sau đợt vệ sinh từ điển;
cấu hình on vượt nhẹ, baseline trước đợt là 1.731 — follow-up riêng).

Test app macOS (chạy 2026-12-08, xanh):

```bash
cd platforms/macos/goxviet
xcodebuild test -project goxviet.xcodeproj -scheme goxviet -destination 'platform=macOS'
```

→ 173 test, `** TEST SUCCEEDED **`, 1 test skip (`SecureInputMonitorTests`: máy
đang bật Secure Input — môi trường, không phải lỗi). Chạy 2026-12-08 cùng core
mới và cả diff chưa commit của `InputManager`/`InputSourceMonitor`.

Kiểm tài liệu này: `bash scripts/check-docs.sh docs/PROJECT.md` → không in gì, exit 0.

Chạy app: `./scripts/rust_build_lib_universal_for_macos.sh` (ra
`platforms/macos/goxviet/libgoxviet_core.a`, chỉ arm64) → mở
`platforms/macos/goxviet/goxviet.xcodeproj`, scheme `goxviet`, Cmd+R → cấp quyền
Accessibility. Release: `./scripts/build-release.sh <version>` rồi
`create-dmg.sh`, `release.sh` (cần chứng thư ký và notarytool; chưa chạy lần nào
trong phiên này).

Dấu hiệu "đúng": `vieejt ` → `việt `, `text ` giữ nguyên tiếng Anh, `ddc ` → `đc `.

## Module map

- `core/src/infrastructure/engine` → máy trạng thái gõ: buffer, xử lý phím, transform, restore → dễ vỡ nhất ở `key_handling/` và `restore/` (thứ tự khoá/dấu, auto-restore); toàn bộ gap 4.x đã ghi nằm ở đây.
- `core/src/infrastructure/adapters` → Telex/VNI, validator FSM, phát hiện tiếng Anh → dễ vỡ khi bảng FSM hoặc file `.bin` lệch với `core/tests/data/` và `.docs/features/core-engine/data/*.txt`.
- `core/src/presentation/ffi` → C ABI v2 (out-param + status code) → dễ vỡ khi quên `ime_free_string_v2` (rò rỉ) hoặc để panic lọt qua biên FFI.
- `core/src/domain` + `core/src/application` → port và use case thuần, không I/O → sửa một port là phải sửa cả 4 adapter.
- `core/src/features/encoding.rs` → converter TCVN3/VNI/CP1258, chỉ được `features/mod.rs` re-export, chưa nơi nào gọi.
- `platforms/macos/goxviet/goxviet/Managers/Input` + `Managers/Injection` → CGEventTap → `RustBridgeV2` → chèn chữ (Accessibility / clipboard / selection) → dễ vỡ ở quyền Accessibility, app đích chặn AX, delay; `InputManager.swift` là file rủi ro nhất.
- `platforms/macos/goxviet/goxviet/UI` + `Core/SettingsManager.swift` + `Core/SettingsKeys.swift` → Settings SwiftUI trên UserDefaults → dễ vỡ khi key trong `SettingsKeys.swift` lệch với chỗ đọc lúc chạy.
- `scripts/` → build arm64, DMG, notarize, quản lý từ điển (`manage_dict.py`); script canonical đã version hóa 2026-12-09 → dễ vỡ vì phụ thuộc chứng thư/Apple ID và `cargo clean` mỗi lần build.
- `platforms/windows` → chỉ có `AGENT.override.md`, chưa có code → TSF Phase 4 chưa bắt đầu.

## Features

| Tính năng | Trạng thái | Dừng ở | Tài liệu |
|---|---|---|---|
| Gõ Telex (`w`→`ư`, `ươ` nhanh, đặt dấu cũ/mới) | done | | |
| Gõ VNI (phím số, dấu gõ sớm trước coda) | done | | |
| Tự khôi phục tiếng Anh (auto-restore, keep phụ âm lặp) | done | | |
| Cổng chính tả âm tiết (FSM) | done | | |
| Gõ tắt / từ viết tắt, chạy được cả qua FFI | done | | `.docs/guides/text-expansion-guide.md` |
| Tự viết hoa sau dấu câu (mặc định tắt) | done | | |
| Ưu tiên tiếng Anh khi từ có hai nghĩa (mặc định tắt) | done | setting + FFI, `this`/`did`/`bats` giữ nguyên khi bật | `docs/adr/0002-ambiguous-words-not-frequency.md` |
| Khôi phục từ gốc bằng phím tự chọn (Key Restore) | done | | `.docs/specs/2026-10-23-key-restore-design.md` |
| Dấu câu/Enter sau auto-restore (`dxc.com` giữ dấu) | done | app đọc `key_consumed`, chèn lại phím ngắt từ sau payload | `docs/specs/2026-12-08-punctuation-after-restore.md` |
| Chế độ theo ứng dụng (Smart Mode) | done | | |
| Chèn chữ theo app: Accessibility / clipboard / selection + delay | done | | |
| Bảng mã đầu ra TCVN3 / VNI / CP1258 | in progress | FFI + Settings đã nối 2026-12-08; chỉ Unicode chọn được vì TCVN3 thiếu 17 chữ hoa, VNI là placeholder, CP1258 thiếu ký tự có dấu | `.docs/guides/output-encoding-guide.md` |
| Tự cập nhật qua GitHub Releases | done | | |
| Khởi động cùng máy, menu bar, onboarding | done | | |
| Tắt IME khi app khác bật Secure Input, hoặc khi đang ở Unicode Hex Input | done | | |
| Gia cố engine theo báo cáo 2026-12-07 (build, code chết, cổng English, giấy phép) | done | T1–T5 xong 2026-12-07; EN 97,43%, từ điển 98,26%, 0 file ≥95% trùng `docs/tasks/2026-12-07-engine-hardening.md` | `docs/specs/2026-12-07-engine-hardening.md` |
| Từ vay `oo/aw` + cổng corpus theo quy ước dấu | done | T0–T8 xong 2026-12-08; VI 99,95/99,78/99,95; EN 97,58; từ một ký tự ưu tiên Việt, restore key là cửa sang Anh; `kiôt`/`nêông`/`parabol` là chi phí đã ghi | `docs/specs/2026-12-08-loanwords-and-corpus-quality.md` · `docs/tasks/2026-12-08-loanwords-and-corpus-quality.md` |
| Vệ sinh tầng từ điển (compound, keep, detector chết, dữ liệu, license) | in progress | T1–T6 done 2026-12-09; bench on 1.751 > bar 1.700 (follow-up) | `docs/specs/2026-12-09-dictionary-hygiene.md` · `docs/tasks/2026-12-09-dictionary-hygiene.md` |
| Dọn `scripts/` và artifact lỗi thời | done | 2026-12-09: xóa 8 script one-off + junk untracked, version hóa script canonical | `docs/specs/2026-12-09-scripts-and-repo-cleanup.md` · `docs/tasks/2026-12-09-scripts-and-repo-cleanup.md` |
| Windows TSF | planned | chỉ có `platforms/windows/AGENT.override.md` | `.docs/plans/2026-10-06-phase4-windows-tsf-docs.md` |

## Decisions

- Core Rust + lớp nền tảng native, FFI v2 dùng out-param và status code, v1 đã xoá ở 3.0.0 — vì struct trả về làm vỡ ABI Swift, và mỗi engine giữ config riêng thay vì global state.
- Không port quirk của bản tham chiếu (mục 4.15–4.21 trong `.docs/features/core-engine/gap-sweep-2026-10-20.md`) — vì chúng xoá chữ người dùng thật đã gõ, ví dụ `off`→`of`.
- Dùng git, nhánh mặc định `main` (`origin/HEAD`); `feature/*`/`bugfix/*`/`chore/*` → PR → squash merge, `release/*`/`hotfix/*` → merge commit `--no-ff`, Conventional Commits — chi tiết ở `docs/GIT.md`, release ở `docs/RELEASE.md`.
- Giấy phép repo/app: **GPL-3.0-or-later** từ 2026-12-09 (`docs/adr/0004-license-gpl-3.0-or-later.md`, thay ADR-0001) — vì dữ liệu từ điển Việt lấy từ bản tham chiếu có `Cargo.toml` GPL; chấp nhận copyleft, phát hành binary kèm source.

## Next

1. Đợt từ vay 2026-12-08 xong (`docs/specs/2026-12-08-loanwords-and-corpus-quality.md`): 10 từ nhóm B, convention split, 4.11 ổn định. Còn mở: bảng mã TCVN3 (17 chữ hoa) / VNI / CP1258; 2 gap thứ tự gõ (`truonfgw`, `thuonwg`); `kiôt`/`nêông` (từ ghép có gạch nối).
2. Vệ sinh tầng từ điển xong T1–T6 (`docs/tasks/2026-12-09-dictionary-hygiene.md`); còn follow-up bench cấu hình auto-restore: 1.751 so với bar 1.700 (baseline 1.731).
3. Chốt số phận `core/src/features/encoding.rs`: nối vào FFI + Settings, hoặc xoá cùng guide đang mô tả nó.
4. Windows TSF Phase 4 theo `.docs/plans/2026-10-06-phase4-windows-tsf-docs.md`; nếu ưu tiên core trước thì thay bằng nhóm 4.11 (English under-restore, 14 dòng) trong gap-sweep, giữ floor VI ≥ 99.0 / EN ≥ 96.5.
