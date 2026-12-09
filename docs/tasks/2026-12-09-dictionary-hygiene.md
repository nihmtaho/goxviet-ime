---
title: Vệ sinh tầng từ điển
updated: 2026-12-09
spec: ../specs/2026-12-09-dictionary-hygiene.md
---
# Vệ sinh tầng từ điển

Stopped at: done (2026-12-09) — T1–T6 xong; bench on 1.751 µs/key vượt bar 1.700, cần follow-up

## Checkpoint — after T1

```bash
test ! -e core/data/keep_english.txt
cd core && cargo test
```

Xanh nghĩa là không còn file keep legacy và toàn bộ test core vẫn pass.

- [x] **T1 — Xoá nguồn keep-English legacy**
      Done means: `core/data/keep_english.txt` không còn; `grep -R "keep_english.txt" core` rỗng; `cargo test` xanh.
      Touches: `core/data/keep_english.txt`
      Kết quả: `core/data/keep_english.txt` đã xoá; `build.rs` chỉ đọc `.dic`; 874 test xanh.

- [x] **T2 — Bỏ compound dictionary khỏi build và binary**
      Done means: `grep -R "viet_compound" core/src core/build.rs` rỗng; `cargo test` xanh; `libgoxviet_core.a` nhỏ hơn số đo trước task; `core/data/TuDienTuGhep.dic` vẫn còn.
      Touches: `core/src/infrastructure/data/viet_compound_data.rs`, `core/src/infrastructure/data/mod.rs`, `core/build.rs`
      Kết quả: module + build step đã xoá; `libgoxviet_core.a` 28 MB → 25 MB; 868 test xanh.

- [x] **T3 — Xoá toàn bộ chuỗi language detector chết**
      Done means: `grep -R "LanguageDecisionEngine\|EnglishDictAdapter\|LanguageDetector\|detect_language" core/src core/tests` rỗng; `cargo test` xanh.
      Touches: `core/src/infrastructure/adapters/validation/english/language_decision.rs`, `core/src/infrastructure/adapters/validation/english/english_dict_adapter.rs`, `core/src/infrastructure/adapters/validation/language_detector_adapter.rs`, `core/src/infrastructure/adapters/validation/english/mod.rs`, `core/src/infrastructure/engine/mod.rs`, `core/src/domain/ports/validation/language_detector.rs`, `core/src/domain/ports/validation/mod.rs`, `core/src/application/services/processor_service.rs`, `core/src/presentation/di/container.rs`
      Kết quả: xoá 1.064 dòng (engine, adapter, port, DI, test); 832 test xanh; warm-up dictionary trong perf test.

- [x] **T4 — Chuẩn hoá TuDien.dic (lowercase, NFC, dedupe)**
      Done means: mọi entry trong `core/data/TuDien.dic` là lowercase + NFC và không trùng; test lookup toàn bộ entry xanh; corpus VI không giảm so với baseline.
      Touches: `core/data/TuDien.dic`, `core/src/data/viet_syllables.rs`
      Depends on: none
      Kết quả: 7.123 → 7.120 entry; tất cả lowercase/NFC/unique; bốn cổng corpus không đổi.

- [x] **T5 — Sửa comment/tài liệu lệch**
      Done means: `grep -R "TuDien.txt\|TuDienTuGhep.txt\|18k-word" core/src core/build.rs` rỗng; mô tả module trong `core/src/data/mod.rs` khớp file thật; `cargo test` xanh.
      Touches: `core/build.rs`, `core/src/data/viet_syllables.rs`, `core/src/data/mod.rs`
      Depends on: T2, T3
      Kết quả: `grep` các chuỗi cũ rỗng; 832 test xanh.

- [x] **T6 — Chuyển repo sang GPL-3.0-or-later và ghi nguồn dữ liệu**
      Done means: `LICENSE`/`Cargo.toml`/README/About/release notes khớp
      GPL-3.0-or-later; ADR-0004 thay ADR-0001; `TuDien.dic` và `TuDienTuGhep.dic`
      có `SOURCE`; `bash scripts/check-docs.sh` xanh.
      Kết quả: `LICENSE` thay bằng văn bản GPL-3.0; `core/Cargo.toml` ghi
      `GPL-3.0-or-later`; README, About, `scripts/release.sh`, `scripts/create-dmg.sh`,
      `scripts/build-dmg-unsigned.sh`, `scripts/README.md`, `CHANGELOG.md` cập nhật;
      `docs/adr/0004-license-gpl-3.0-or-later.md` thay ADR-0001 (đã ghi superseded);
      `core/data/TuDien.SOURCE.txt`, `core/data/TuDienTuGhep.SOURCE.txt`.
      Touches: `LICENSE`, `core/Cargo.toml`, `README.md`, `CHANGELOG.md`, `scripts/`,
      `platforms/macos/goxviet/goxviet/UI/Settings/AboutSettingsView.swift`,
      `docs/adr/0004-license-gpl-3.0-or-later.md`, `docs/adr/0001-relicense-by-rewrite.md`,
      `core/data/TuDien.SOURCE.txt`, `core/data/TuDienTuGhep.SOURCE.txt`
      Depends on: none

## Checkpoint — final

```bash
cd core && cargo test && cargo clippy --all-targets
cd core && cargo test --test vietnamese_corpus_test --test english_corpus_test -- --nocapture
cd core && cargo bench --bench keystroke_bench
cd platforms/macos/goxviet && xcodebuild test -project goxviet.xcodeproj -scheme goxviet -destination 'platform=macOS'
cd .. && bash scripts/check-docs.sh docs/PROJECT.md docs/specs/2026-12-09-dictionary-hygiene.md docs/tasks/2026-12-09-dictionary-hygiene.md
```

Green: test core và app xanh, clippy 0, bốn cổng corpus không dưới floor, docs check exit 0.

Bench 2026-12-09: off 1.676 µs/key, on 1.751 µs/key; baseline trước T1–T5 là
1.660/1.731. Bar 1.700 chưa đạt ở cấu hình on, nhưng không do T1–T5 (baseline
cũng trên bar); cần follow-up riêng, không chỉnh bar.
