---
title: Đóng 4.11, lưới hoán vị, và nối encoding vào app
updated: 2026-12-08
---
# Đóng 4.11, lưới hoán vị, và nối encoding vào app

## Problem
Sau đợt 2026-12-07, báo cáo gap review còn đúng ở ba chỗ:

1. **4.11 — English under-restore.** Từ điển có từ, bản render là chuỗi *trông
   như* âm tiết Việt nhưng không phải từ Việt, và engine vẫn giữ bản render:
   `pair`→`pải`, `looks`→`lốk`, `goes`→`goé`, `queue`→`quêu` (`keep` đã xong ở
   T4). Nguyên nhân: bước kiểm tra cấu trúc (Priority 1b) đứng trên luật từ điển
   trên phím thô, mà `pải` qua được cấu trúc (P là phụ âm đầu vay, `k` là coda
   hợp lệ trong FSM).
2. **Test hoán vị còn mỏng.** `typing_order_test` chỉ dời phím dấu; bản tham
   chiếu có 1.708 dòng phủ cả vị trí `w`/circumflex/horn. Nhóm E vừa sửa là một
   ca của lớp lỗi này — cần lưới rộng hơn trước khi dọn `boundary.rs`.
3. **`features/encoding.rs` (441 dòng + test) chưa nối vào đâu.** Quyết định:
   **nối vào FFI + Settings**, không xoá. Bảng mã TCVN3/VNI/CP1258 là tính năng
   người dùng chọn, và code đã có sẵn.

Người chịu: người gõ tiếng Anh (1), người bảo trì (2), người cần xuất bảng mã cũ
(3).

## Use cases
1. Người gõ `pair`, `looks`, `goes`, `queue` trong Slack nhận đúng tiếng Anh;
   người gõ `bats` vẫn nhận `bát`.
2. Người bảo trì dời phím `w`/circumflex/horn quanh một từ và thấy cùng một kết
   quả, hoặc thấy ca hỏng được ghi tên — không phải phát hiện lại bằng tay.
3. Người dùng chọn bảng mã TCVN3 trong Settings và chữ chèn ra đúng bảng mã, đổi
   lại Unicode bất cứ lúc nào.

## Structure
- `core/src/infrastructure/engine/restore/boundary.rs` — luật từ điển trên phím
  thô đứng trước bước cấu trúc, chỉ ở biên từ.
- `core/tests/typing_order_test.rs` — mở rộng phép dời phím sang `w`/`ee`/`oo`.
- `core/src/features/encoding.rs` — nối vào đường FFI; không viết lại converter.
- `core/src/presentation/ffi/{types,conversions,api}.rs` — enum bảng mã trong
  `FfiConfig_v2`.
- `platforms/macos/goxviet/goxviet/Core/{RustBridgeV2,RustEngineV2,SettingsManager,SettingsKeys}.swift`,
  `Managers/Input/InputManager.swift`, `UI/Settings/GeneralSettingsView.swift`.

## Code style
- Luật mới là một khối nhỏ trong `check_and_restore_english_at_boundary`, comment
  một dòng ghi *vì sao*; không thêm module.
- Test bảng `(input, expected)`; ca hỏng đã biết ghi vào hằng danh sách như
  `KNOWN_ORDER_GAPS`.
- Không thêm dependency.

## Test plan
- `cd core && cargo test` — toàn bộ suite xanh.
- `cd core && cargo test --test english_corpus_test --test vietnamese_corpus_test -- --nocapture` — bốn cổng corpus.
- `cd core && cargo test --test golden_corpus_test` — snapshot.
- `cd platforms/macos/goxviet && xcodebuild test ...` — app xanh sau khi thêm setting encoding.
- Failure path: `bats ` vẫn ra `bát `; `dỉ` gõ `dir` vẫn ra `dỉ` (dir không có
  trong từ điển của ta).

## Acceptance criteria
- [ ] T1: `pair`/`looks`/`goes`/`queue` restore; `bats`→`bát`; từ điển EN ≥ 98,9%;
      EN ≥ 97,7%; VI ≥ 98,7% (floor 98,5); golden cập nhật 3 mục có lý do.
- [ ] T2: test hoán vị phủ vị trí `w`, `ee`, `oo`; ca hỏng còn lại có tên trong
      danh sách; `cargo test` xanh.
- [ ] T3: `boundary.rs` ngắn hơn mà bốn cổng corpus và test hoán vị không đổi.
- [ ] T4: `truonfgw` (nếu sửa được) hoặc ghi lý do; cổng 500 từ EN phổ biến.
- [ ] T5: chọn bảng mã trong Settings đổi chữ chèn ra; Unicode vẫn mặc định;
      FFI có test cho cả ba bảng mã; `xcodebuild test` xanh.

## Limits
- **T1 đổi 9 từ Việt lấy 376 từ Anh.** Luật mới chỉ chạy khi bản render không phải
  từ Việt thật (TuDien), nhưng 9 từ trong corpus VI không có trong TuDien và phím
  thô của chúng là từ Anh: `bín` (bins), `chía` (chias), `chếp` (cheeps), `loán`
  (loans), `píp` (pips), `quí` (quis), `quến` (queens), `rím` (rims), `síc` (sics).
  Đây là đánh đổi có ý thức: 9 từ hiếm lấy 376 từ Anh phổ biến, và vẫn trên floor
  98,5. Ba mục golden (`hoax`, `muons`, `poor`) đổi theo cùng lý do — bản render
  của chúng không phải từ Việt.
- Cờ ưu tiên tiếng Anh (đã có) vẫn là cách duy nhất xử lý lớp hai nghĩa thật
  (`this`/`thí`); T1 không đụng lớp đó.
- Encoding chỉ đổi *chuỗi chèn*, không đổi phím hay buffer: chọn TCVN3 thì gõ vẫn
  như cũ, chỉ chữ ra khác bảng mã.

## Out of scope
- Nhóm H (quirk của bản tham chiếu) và nhóm F (lặt vặt).
- Windows TSF.
- Replay 3.386 vector: vector sinh từ file test GPL, không port (ADR-0001).
