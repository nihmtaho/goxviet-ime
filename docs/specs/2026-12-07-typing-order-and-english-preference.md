---
title: Thứ tự gõ còn lại và ưu tiên tiếng Anh theo lựa chọn
updated: 2026-12-07
---
# Thứ tự gõ còn lại và ưu tiên tiếng Anh theo lựa chọn

## Problem
Hai chỗ còn đau nhất sau đợt gia cố 2026-12-07, mỗi chỗ đo được bằng một con số:

1. **Dấu/circumflex gõ trước cặp nguyên âm** (nhóm E của báo cáo gap review, 25 vector).
   Người gõ nhanh bấm phím dấu trước khi cặp nguyên âm hoàn tất — `vijeet`,
   `tiseeng`, `usee`, `nghijeem` — và engine trả lại đúng chuỗi thô. Đo hôm nay:
   16/31 vector mẫu của nhóm E còn lệch, trong đó 5/8 gap đã đặt tên trong
   `core/tests/typing_order_test.rs` là cùng một cơ chế. Nguyên nhân: luật chặn
   circumflex khi buffer đã có dấu (`tafoo` → `tàoo`) đang chặn luôn cả trường hợp
   cặp nguyên âm *hợp lệ* (`uê`, `iê`, `uô`, `uâ`).
2. **1.131 từ tiếng Anh render ra một từ tiếng Việt hợp lệ** (`this`→`thí`,
   `did`→`đi`, `was`→`ứa`). `docs/adr/0002` đã đo và loại mô hình tần suất: mỗi từ
   Anh cứu được đổi lấy đúng một từ Việt bị mất. Kết luận của ADR: chỉ **người
   dùng** phân xử được, bằng một setting opt-in, không phải bằng suy đoán.

Người chịu: người gõ nhanh tiếng Việt (mục 1) và người viết tiếng Anh trong app
(mục 2).

## Use cases
1. Người gõ `vijeet`, `tiseeng`, `nghijeem`, `usee` — dấu đến trước cặp nguyên âm —
   vẫn nhận `việt`, `tiếng`, `nghiệm`, `uế`; còn `tafoo`, `tofaa` (cặp không hợp lệ)
   vẫn bị chặn như hôm nay.
2. Người viết tiếng Anh trong Slack/Docs bật **"Ưu tiên tiếng Anh khi từ có hai
   nghĩa"** và `this`, `did`, `was`, `bats` giữ nguyên. Người gõ tiếng Việt để mặc
   định (tắt) thì `bats ` vẫn ra `bát ` — không ai bị đổi hành vi sau khi nâng cấp.

## Structure
- `core/src/infrastructure/engine/transform/tone.rs` — điều kiện chặn circumflex
  khi buffer đã có dấu; thêm luật "cặp nguyên âm hợp lệ thì cho phép".
- `core/src/infrastructure/engine/state/` — cờ `english_priority_enabled`.
- `core/src/infrastructure/engine/restore/boundary.rs` — luật ưu tiên tiếng Anh
  đứng trên `keep_english`, đọc từ điển trên phím thô.
- `core/src/presentation/ffi/{types,conversions,api}.rs` — field mới trong
  `FfiConfig_v2` (nối cuối struct), không thêm hàm FFI riêng.
- `platforms/macos/goxviet/goxviet/Core/{RustBridgeV2,SettingsManager,SettingsKeys,RustEngineV2}.swift`,
  `Managers/Input/InputManager.swift`, `UI/Settings/GeneralSettingsView.swift` — setting.
- `core/tests/typing_order_test.rs`, `core/tests/english_corpus_test.rs` — test.

## Code style
- Theo lối hiện có: luật mới là một hàm nhỏ `pub(in crate::infrastructure::engine)`
  trong file đang giữ luật đó, không thêm module; comment một dòng ghi *vì sao*.
- Test bảng `(input, expected)` như `core/tests/typing_order_test.rs`; test corpus
  ghi số đo vào `docs/CONSTRAINTS.md` cùng ngày.
- Không thêm dependency mới.

## Test plan
- `cd core && cargo test` — toàn bộ suite xanh, không test nào bị xoá hay `#[ignore]`.
- `cd core && cargo test --test typing_order_test --test english_corpus_test --test vietnamese_corpus_test -- --nocapture` — đọc số đo hai cổng.
- `cd platforms/macos/goxviet && xcodebuild test -project goxviet.xcodeproj -scheme goxviet -destination 'platform=macOS'` — app xanh sau khi thêm setting.
- Failure path: `tafoo `, `tofaa `, `tofee ` vẫn ra `tàoo `, `toàa `, `toèe `; cờ ưu
  tiên tiếng Anh **tắt** thì `bats ` vẫn ra `bát `.

## Acceptance criteria
- [ ] T1: `usee`→`uế`, `husee`→`huế`, `isee`→`iế`, `usoo`→`uố`, `mufaa`→`muầ`,
      `vijeet`→`việt`, `tiseeng`→`tiếng`, `nghijeem`→`nghiệm`, `nguxyeen`→`nguyễn`;
      `tafoo`/`tofaa`/`tofee` giữ dạng chặn; cổng VI không giảm, cổng EN không giảm;
      5/8 gap trong `KNOWN_ORDER_GAPS` được gỡ.
- [ ] T2: cờ tắt (mặc định) thì mọi cổng corpus giữ nguyên số hôm nay; cờ bật thì
      `this `, `did `, `was `, `bats ` restore về raw; setting hiện trong app và
      `xcodebuild test` xanh.

## Limits
- **1 gap horn-order còn lại** (`truonfgw`, tone trước cả coda). Bản render trung
  gian `truòn` không phải âm tiết hợp lệ nên bị restore về raw **trước khi** `w`
  tới; hai biến thể còn lại (`trufongw`, `ddufowng`) đã qua nhờ luật giữ một phím.
  Sửa nốt cần đường restore tự dựng lại từ raw, không phải một luật trong transform.
  Ghi lại trong `KNOWN_ORDER_GAPS`.
- **Auto-capitalise không đổi mặc định.** Đề xuất ban đầu là "một dòng đổi mặc
  định", nhưng lần chạy đầu ghi toàn bộ giá trị (kể cả `false`) vào UserDefaults,
  nên đổi default không đổi được hành vi của người đã dùng app; phải migrate dữ
  liệu đã lưu. Migrate ngầm setting của người dùng tệ hơn là để họ tự bật.
- **Độ trễ end-to-end không đo.** Core đo 1,54 µs/phím, không có triệu chứng lag;
  muốn đo phải instrument `InputManager` — chưa đáng làm khi chưa có triệu chứng.
- Cờ ưu tiên tiếng Anh **không** vào floor corpus: nó là lựa chọn của người dùng,
  bật lên thì đổi chiều 1:1 đã đo ở ADR-0002. Chỉ đo và ghi số, không gác cổng.

## Out of scope
- Mô hình tần suất / ngữ cảnh câu — đã loại ở ADR-0002.
- 20 vector quirk của bản tham chiếu (nhóm H) và 11 vector lặt vặt (nhóm F).
- `features/encoding.rs` (nối FFI hay xoá) — quyết định riêng, đang ở `PROJECT.md ## Next`.
- Windows TSF.
