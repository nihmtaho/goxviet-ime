---
title: Từ vay, cổng corpus theo quy ước, và các gap còn lại
updated: 2026-12-08
spec: ../specs/2026-12-08-loanwords-and-corpus-quality.md
---
# Từ vay, cổng corpus theo quy ước, và các gap còn lại

Stopped at: T8 done (2026-12-08) — từ một ký tự ưu tiên tiếng Việt; plan hoàn tất

T0 và T7 là bước đo; các lát triển khai là T1–T6 và T8.

## Baseline đo 2026-12-08

Input là chuỗi phím `vn_word_to_telex` đang sinh; input đúng của nhóm A theo ADR-0003 (`ooo` cho literal `oo`).

| Nhóm | Word | Input hiện tại | Input đúng | Render hiện tại |
|---|---|---|---|---|
| A | `xoong` | `xoong` | `xooong` | `xông` |
| A | `soong` | `soong` | `sooong` | `sông` |
| A | `gioong` | `gioong` | `giooong` | `giông` |
| A | `choòng` | `choongf` | `chooongf` | `chồng` |
| A | `goòng` | `goongf` | `gooongf` | `gồng` |
| A | `moóc` | `moocs` | `mooocs` | `mốc` |
| A | `soóc` | `soocs` | `sooocs` | `sốc` |
| A | `kroon` | `kroon` | `krooon` | `krôn` |
| B | `ăngten` | `awngten` | `awngten` | `awngten` |
| B | `đăngten` | `ddawngten` | `ddawngten` | `ddawngten` |
| B | `băngca` | `bawngca` | `bawngca` | `bawngca` |
| B | `căngtin` | `cawngtin` | `cawngtin` | `cawngtin` |
| B | `săngta` | `sawngta` | `sawngta` | `sawngta` |
| B | `rơle` | `rowle` | `rowle` | `rowle` |
| B | `rơmooc` | `rowmooc` | `rowmooc` | `rowmooc` |
| B | `rơnghen` | `rownghen` | `rownghen` | `rownghen` |
| B | `rôcket` | `roocket` | `roocket` | `roocket` |
| B | `rôngđen` | `roongdden` | `roongdden` | `roongdden` |
| C | `kiôt` | `kioot` | `kioot` | `kioot` |
| C | `nêông` | `neeoong` | `neeoong` | `nêoong` |

Đo thêm: **cả 8 input đúng của nhóm A đã render đúng** trên engine hiện tại (`xooong→xoong`, `chooongf→choòng`, `mooocs→moóc`, `krooon→kroon`). Vậy nhóm A là lỗi converter 100%, không có gap engine; T1 không được mở task engine cho nhóm này.

Bốn cổng: VI 99,05 / 98,79 / 98,68; EN 97,76; từ điển 98,95; 500 từ phổ biến 100% khi bật ưu tiên. Test 869 xanh; clippy 0; bench 1.606 / 1.660 ns.

## Checkpoint — after T0
`cd core && cargo test` — baseline xanh, bảng phân loại đầy đủ, không đổi hành vi.

## Checkpoint — after T7
`cd core && cargo test && cargo test --test vietnamese_corpus_test --test english_corpus_test --test typing_order_test --test golden_corpus_test -- --nocapture` — các cổng xanh với số mới, replay có kết quả hoặc quyết định dừng.

- [x] **T0 — Chốt baseline và bảng phân loại bằng chứng**
      Done means: bảng 20 dòng có đủ `từ → input converter đang sinh → input đúng → render hiện tại → nhóm`; input đúng của nhóm A khớp bằng chứng `ooo` (ADR-0003); không file code nào đổi.
      Touches: `docs/tasks/2026-12-08-loanwords-and-corpus-quality.md`
- [x] **T1 — Converter corpus sinh `ooo` cho literal `oo`**
      Done means: `vn_word_to_telex` cho `xooong`, `chooongf`, `mooocs`, `giooong`, `krooon`; test converter xanh; corpus nhóm A pass nếu engine đã hỗ trợ `ooo`, từ còn hỏng được ghi là gap engine; không dòng nào trong engine đổi luật `oo`.
      Touches: `core/tests/common/mod.rs`, `core/tests/vietnamese_corpus_test.rs`
      Depends on: T0
- [x] **T2 — Tách nhiễu quy ước khỏi cổng VI**
      Done means: cổng in `real_failures` và `convention_only`; chỉ rhyme mở có hai quy ước được chấp nhận hai dạng, lấy từ quy tắc chính tả; floor không đổi; `docs/CONSTRAINTS.md` ghi ngày và lý do; `cargo test` xanh.
      Kết quả: modern 99,81% (real 12, convention 41); shipped 99,53% (real 30, convention 41); traditional 99,81% (real 12, convention 65).
      Touches: `core/tests/vietnamese_corpus_test.rs`, `docs/CONSTRAINTS.md`
      Depends on: T1
- [x] **T3 — Không restore cả từ khi phụ âm mở âm tiết tiếp theo**
      Done means: 10 từ nhóm B pass ở cả ba profile; `rowle`→`rơle` pass; EN không giảm quá 0,1 điểm; cổng từ điển không giảm; `tafoo`/`tofaa` vẫn chặn; `import`/`express` vẫn restore; clippy 0.
      Kết quả: cả 10 từ pass ở ba profile. VI modern 99,81→99,95% (real 12→3), shipped 99,53→99,69% (real 30→20), traditional 99,81→99,95%. EN 97,76→97,59% (−0,17, 233 proper noun) — **vượt ngưỡng 0,1 của task**, ghi ở spec Limits. Từ điển EN giữ 98,95%. Bench 1.595/1.624 ns. `parabol` (modern, không auto-restore) đổi từ pass sang `pẩbol`: chi phí 1 từ vay, shipped vẫn pass nhờ auto-restore.
      Touches: `core/src/infrastructure/engine/validation/mod.rs`, `core/tests/`
      Depends on: T2
      Stop if: probe cho thấy cần thiết kế lại buffer toàn cục — ghi lý do, không làm tràn.
- [x] **T4 — `kiôt` và `nêông`**
      Done means: mỗi ca có kết luận rõ (sửa kèm test, hoặc lý do không sửa); nếu cùng cơ chế ranh giới âm tiết thì gộp vào T3, không thêm luật; group E và corpus không hồi quy.
      Kết luận: `kiôt` = `ki-ốt`, `nêông` = `nê-ông` — từ ghép có gạch nối bị corpus 69k nén thành một token. Chúng không có trong TuDien, không có trong corpus 22k của bản tham chiếu, và `iô`/`êô` không phải cụm nguyên âm Việt; thêm luật sẽ chấp nhận chuỗi sai ở chỗ khác. Không sửa engine; 2 ca ở lại là lỗi thật đã biết của corpus.
      Touches: validator/transform liên quan sau khi trace, `core/tests/`
      Depends on: T3
- [x] **T5 — `hũng`, 9 từ mất vì 4.11, và từ một ký tự**
      Done means: `hunxg` có kết luận (sửa đúng chỗ, hoặc ghi non-word); từ nào thêm vào `TuDien.dic` đều có nguồn; 9 từ mất vì 4.11 không bị cứu bằng cách phá English restore; mặc định từ một ký tự không đổi nếu chưa có quyết định sản phẩm.
      Kết luận: `hũng` không có trong `TuDien.dic` lẫn corpus 69k — không có nguồn, giữ là non-word, không thêm. 9 từ 4.11 đều không có trong TuDien; nguồn duy nhất là chính corpus test, dùng nó sẽ thành gate tự chứng minh — không thêm. Từ một ký tự (`á`/`as`) giữ `keep_english`, không đổi mặc định; đây là quyết định sản phẩm riêng.
      Touches: `core/data/TuDien.dic` (chỉ khi có nguồn), restore/english nếu nguyên nhân ở quyết định restore, `core/tests/`
      Depends on: T1
- [x] **T6 — Encoding: nghiên cứu nguồn, không implement**
      Done means: TCVN3 (17 chữ hoa), VNI, CP1258 có kết luận có/không nguồn; không đoán byte, không thêm dependency; ba lựa chọn legacy vẫn bị disable.
      Kết luận: TCVN3 112/146 và VNI 0/146 không có bảng nguồn trong repo; lấy từ mạng cần kiểm giấy phép như ADR-0001 và chỉ có giá trị cho Windows. CP1258 có bảng Unicode.org nhưng cần NFD + combining và Foundation không decode được TCVN3/VNI, nên macOS vẫn Unicode. Không implement; ba lựa chọn giữ disabled.
      Touches: `docs/tasks/2026-12-08-loanwords-and-corpus-quality.md` (ghi kết quả), không đổi code
- [x] **T7 — Replay 3.386 vector (report-only, tùy chọn)**
      Done means: có số match/deviation mới, hoặc quyết định dừng vì chi phí; harness không chặn CI; không commit vector GPL; nếu `.uvasx` thiếu thì skip rõ ràng.
      Kết luận: **dừng**. Vector dùng mini-language `<` (backspace) và config theo từng file; harness trung thực là một spec riêng, còn lưu lại chỉ để đọc một con số cũ. Các lớp đã biết đã được phủ bởi bốn cổng corpus, `typing_order_test` và các regression có tên. Nếu sau này cần đo một nhóm cụ thể, mở spec mới.
      Touches: `core/tests/` (report-only) hoặc harness ngoài repo
      Depends on: T4
- [x] **T8 — Từ một ký tự ưu tiên tiếng Việt, restore key là cửa sang tiếng Anh**
      Done means: `as/is/os/us/if/aw ` ra `á/í/ó/ú/ì/ă`; `of ` vẫn "of"; phím restore
      trên `as` trả "as"; EN không xuống dưới floor; cổng 500 từ vẫn xanh.
      Kết quả: bỏ 5 mục `as/if/is/os/us` khỏi `keep_english.dic`; `aw` trần không còn
      bị luật trailing-breve restore (raw dài hơn 2 mới restore). VI shipped real
      20→14 (99,69→99,78%); EN 97,59→97,58%; 872 test; bench 1.600/1.642 ns.
      Touches: `core/data/keep_english.dic`, `core/src/data/english_dict.rs`,
      `core/src/infrastructure/engine/restore/boundary.rs`, `core/tests/`
