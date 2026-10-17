# Gap analysis — Rust core engine: `bản tham chiếu` vs `goxviet`

- **Ngày:** 2026-10-17
- **Phạm vi:** `core/` (Rust core engine)
- **Đối tượng so sánh:** `.uvasx/bản tham chiếu/core/` (bản tham chiếu, crate `bản tham chiếu-core`)
- **Phương pháp:** đọc code + chạy A/B thật (`type_word` trên cùng chuỗi phím, config khớp nhau) trên cả hai engine.

> **Cảnh báo config:** `Engine::new()` của goxviet mặc định `skip_w_shortcut=true`, `free_tone=true`
> (`core/src/infrastructure/engine/state/engine_state.rs`), trong khi bản ship qua FFI lại là `false`
> (`core/src/application/dto/engine_config.rs:93-116`). Nhiều so sánh dễ bị sai lệch vì bẫy này.
> Mọi bảng dưới đã chạy lại với config khớp (`skip_w=false, free_tone=false`).

---

## 1. Nhóm gap thật — ưu tiên cao

### A. English auto-restore: thiếu nhánh "modifier + phụ âm"

Reference có `has_english_modifier_pattern` (`ref src/engine/mod.rs:7280-7375`) — luật *phím dấu + phụ âm ⇒ tiếng Anh*.
goxviet chỉ dựa vào phonotactic, mà phonotactic không cho tín hiệu với `[t,e,x,t]`.

| gõ | bản tham chiếu | goxviet |
|---|---|---|
| `text ` | `text` | `tẽt` |
| `next ` | `next` | `nẽt` |
| `chucwsc ` | `chứcc` | `chucwsc` |
| `theses ` | `theses` | `thế` |
| `lissa ` | `lisa` | `lissa` |

`chucwsc` là thiếu `has_extra_duplicate_final_consonant` (`ref mod.rs:6102`) — goxviet không có hàm tương đương.
`wow / javascript / keyboard` thì **giống nhau**, không phải gap.

### B. VNI: modifier dư bị nhả ra thành ký tự số

`ref try_tone` khi không còn target thì *hấp thụ* phím (`ref mod.rs:2626-2633`);
`try_tone` của goxviet trả `None` (`core/src/infrastructure/engine/transform/tone.rs:311-314`)
→ rơi xuống nhánh số-thành-break (`core/src/infrastructure/engine/key_handling/modifier_routing.rs:373-376`).

| gõ (VNI) | bản tham chiếu | goxviet |
|---|---|---|
| `u7o7` | `ươ` | `ươ7` |
| `u7o7c` | `ươc` | `ươ7c` |
| `u7o72` | `ườ` | `ươ72` |
| `thu7o7ng` | `thương` | `thươ7ng` |
| `o7o` | `ơo` | `o7o` |
| `a8a8` | `ăă` | `a8a8` |
| `d99` | `d9` | `đ9` |

### C. Chữ số bị coi là break key

goxviet route `keys::is_number` vào nhánh commit (`core/src/infrastructure/engine/key_handling/on_key_ext.rs:264-345`
→ `core/src/infrastructure/engine/key_handling/dispatch.rs:18-60`); reference để chữ số vào buffer.

| gõ | bản tham chiếu | goxviet |
|---|---|---|
| shortcut `f1`→"formula one", gõ `f1 ` | `formula one ` | `f1 ` |

### D. Validator VN quá dễ dãi (gọi trực tiếp `validate()`)

| tổ hợp khóa | bản tham chiếu | goxviet | ghi chú |
|---|---|---|---|
| `ge gha gho ngha nge ngi` | invalid | **valid** | `SPELLING_RULES` g/gh, ng/ngh chết ở gate (`vietnamese_validator.rs:466-491` chỉ check c/k) |
| `ng nh ch ngh gh b c` | invalid | **valid** | thiếu luật "phải có nguyên âm" |
| `io ya yu oo` | invalid | **valid** | cụm nguyên âm ngoại lai được nhận |
| `krong kra` | **valid** | invalid | list initial 2 ký tự thiếu `(K,R)` |
| `ngueu` | **valid** | invalid | `VALID_TRIPHTHONGS` thiếu `uêu` |

Hệ quả gián tiếp: buffer ít bị coi là "invalid VN" hơn ⇒ cổng auto-restore tiếng Anh yếu đi,
phải bù bằng ngưỡng phonotactic.

### E. Runtime / config

| việc | bản tham chiếu | goxviet |
|---|---|---|
| Tắt IME qua config | `ime_enabled` (mặc định on) | **không có** — `to_engine_config_v2` hard-code `enabled: true` (`core/src/presentation/ffi/conversions.rs:134`) |
| Shortcut khi IME tắt | chữ/số vẫn tích, Space kích hoạt (`ref mod.rs:650-746`) | `on_key_ext.rs:19-54` xoá sạch → `btw ` ≠ `by the way ` (**đã chạy, khác thật**) |
| `restore_word` | arm `restored_pending_clear` + `re_detect_last_transform` (`ref mod.rs:4721-4749`) | không arm (`core/src/infrastructure/engine/state/mod.rs:73-95`) → gõ tiếp bị dính vào từ cũ (**đã chạy: ref `ư`, goxviet `uw`**) |
| `clear()` reset `shortcut_prefix` | có (`ref mod.rs:4585`) | không (`core/src/infrastructure/engine/state/mod.rs:20`) |
| Word history backspace-sau-space | luôn bật | `word_history_enabled` mặc định **false** (`engine_state.rs:133`) |
| `instant_restore_enabled` mặc định | **false** | **true** |
| `ime_set_config_v2` | setter tại chỗ | **tạo engine mới** → mất buffer + shortcut đã add |
| `enable_shortcuts` trong config | n/a | field chết, không được truyền vào engine |

---

## 2. Khác biệt nhỏ, ít ảnh hưởng thực tế

| gõ | bản tham chiếu | goxviet | đánh giá |
|---|---|---|---|
| `uow` / `uows` / `huow` | `uơ / uớ / huơ` | `ươ / ướ / hươ` | chỉ khác ở âm tiết mở; `quow`, `khuow`, `thuow`, `muowif`, `nguowif`, `nuowcs` đều **giống** |
| `kisna` | `kían` | `kína` | đảo vị trí dấu; từ vô nghĩa |
| `auns / oins / eons` | `áun / óin / éon` | `aún / oín / eón` | đảo thứ tự `TONE_FIRST_PATTERNS` (`core/src/data/vowel.rs:290-293` đặt rule "có coda → âm 2" *trước*) |
| `mienx / tienx / hiens` | `miẽn / tiẽn / hién` | `miễn / tiễn / hiến` | goxviet tự thêm dấu mũ ie→iê; **goxviet đúng hơn** (hiến là từ thật) |
| `ddd` | `dd` | `ddd` | revert gạch ngang d; baseline suite bỏ dòng `ddd`→`dd` vì engine trả `ddd` |
| shortcut tối đa | không giới hạn | 200 (`core/src/features/shortcut.rs:170`) | |

---

## 3. Chỗ goxviet **tốt hơn** — không nên "port" ngược

- `catch_unwind` ở mọi entry FFI (reference không có → panic xuyên `extern "C"`).
- Bảng viết tắt auto-capitalise (`v.v.`, `tp.`, `tr.` — `core/src/data/auto_capitalise.rs:7-32`), reference không có.
- Từ chối vần sai `och/uch/onh`, `qa/qe/qi/qo`, `ê`+`ng` — reference nhận.
- Clamp backspace shortcut (reference tràn `u8`).
- API v2 per-engine, double-tone correction live, tách config rõ ràng.

---

## 4. Thứ tự sửa đề xuất

1. **B** — hấp thụ modifier dư trong `try_tone` (một nhánh, ăn ngay toàn bộ họ `u7o7`/`a8a8`).
2. **A** — port `has_english_modifier_pattern` + `has_extra_duplicate_final_consonant`.
3. **C** — bỏ chữ số khỏi break key.
4. **E** — `restore_word` arm state; `clear()` reset prefix; truyền `enable_shortcuts`; `ime_set_config_v2` giữ buffer.
5. **D** — bật `SPELLING_RULES` g/gh, ng/ngh + luật có-nguyên-âm ở gate validator.

---

## 5. Chưa kiểm tra / rủi ro

- Chưa test VNI truyền thống; chưa chạy full test suite của hai repo.
- Các dòng `file:line` của reference ở mục E là **đọc code**, chưa chạy end-to-end.
- **Rủi ro:** gom sửa **D** sẽ làm nhiều buffer thành "invalid VN" hơn → hành vi auto-restore English
  thay đổi trên diện rộng, phải chạy lại `eval_english_100k` / `eval_vietnamese_22k` trước khi merge.
- **Dòng bị loại khỏi baseline suite (Task 3)**:
  - `oooo`: kỳ vọng `ôô`, engine trả `ooo` (khoá modifier lặp ở cuối không revert về `ôô`). Đã xoá dòng
    khỏi test thay vì nới assertion.
- **Sửa harness (Task 3, sau review):** `mod test_utils` trong `core/src/utils.rs` dựng engine bằng
  `Engine::new()`, mà hàm này mang default chỉ-dùng-cho-test khác với bản ship: `skip_w_shortcut` và
  `free_tone_enabled` là `true` ở đó nhưng `false` trong `EngineConfig::default()` (thứ mà
  `ime_create_engine_v2(NULL)` đưa cho platform). Các runner nay đi qua
  `engine_with_method(method)` để dùng đúng config ship. Vì vậy hiện tượng `dduwowcj` trả nguyên chuỗi
  (đã ghi ở bản trước của mục này) là **ảo giác do config harness**, không phải gap của engine: với config
  ship thì `dduwowcj` → `được`, `uwow` → `ươ`, `uwowng` → `ương`. Dòng `dduwowcj`→`được` đã được đưa lại
  vào `TELEX_WORDS`. Riêng bảng VNI `u7o7` ở mục 1B không nằm trong nhóm này — nó đã được đo với config khớp
  (`skip_w=false, free_tone=false`) nên vẫn là gap thật.
- **Hấp thụ modifier dư — hệ quả của việc breve/horn dùng chung một giá trị (Task 4):**
  `ToneType::value()` map `Breve` về cùng `tone::HORN` (`core/src/input/mod.rs:37`), nên nhánh hấp thụ
  modifier dư trong `try_tone` coi breve và horn là **một dấu**. Hệ quả: modifier dư *khác loại* trên
  nucleus đã đủ dấu cũng bị hấp thụ, không còn nhả số — `u78` → `ư` (trước: `ư8`), `o78` → `ơ`.
  Đây là hành vi **cố ý** (không còn target nào để áp thì tiêu thụ phím), đã khoá lại toàn bộ phạm vi
  trong `core/tests/redundant_modifier_test.rs`: VNI `u78`, `o78`, `u7o78`, `d99`, `b7`, `b8`, `u6`;
  Telex `aww`, `uwoww`, `dduwowc`, `dduwowcw`. Nếu sau này có kỳ vọng thật mâu thuẫn thì đảo ngược
  bằng cách thu hẹp guard về `ToneType::Horn` (một dòng).
- **Corpus gate (Task 8, đo 2026-10-17, config Telex ship):** dùng converter `vn_word_to_telex`
  trong `core/tests/common/mod.rs` (mỗi ký tự → phím gốc + modifier + `đ`, dấu thanh dồn cuối từ):
  - `vietnamese_69k_pure.txt`: **6367/6427 = 99.07%** (chỉ từ đơn, thuần chữ, chữ thường). 60 lỗi:
    41 lệch đặt dấu `oa/oe/uy`, 8 từ có `oo` literal bị Telex hiểu thành `ô`, 11 token ghép/phiên âm
    không phải một âm tiết (engine trả raw). Floor ghim **99.0%**.
  - `english_100k.txt`: **94360/97592 = 96.69%** với auto-restore bật, gõ thêm dấu cách cuối từ
    (chỉ từ ASCII alphabetic; từ vay mượn có dấu không gõ được qua harness đã loại).
    Floor ghim **96.5%**.
  - Hai floor này là mốc trước/sau cho thay đổi spelling gate (Task 9).
- **Corpus gate sau Task 9 (spelling gate, đo 2026-10-17):** `vietnamese_69k_pure.txt` **6365/6427 =
  99.04%** (floor 99.0%), `english_100k.txt` **94446/97592 = 96.78%** (floor 96.5%). Hai từ VI hỏng
  thêm so với baseline là **hỏng có chủ ý**, không sửa tiếp:
  - `kiôt` (engine trả `kioot`): **luật 3 — cụm nguyên âm ngoại lai**. Nucleus của từ đúng là `io`
    (`[k,i,o,t]`) mà gate bắt buộc `io` phải invalid → xung đột không thể giải quyết trong validator.
    Giữ luật, chấp nhận từ vay này hỏng.
  - `kroon` (engine trả `krôn`): **luật 4 — initial `kr`**. Nhận `kr` hợp lệ (cho tên địa danh như
    Krông Búk) làm `[k,r]` thành hợp lệ, nên biến đổi Telex `oo`→`ô` mới được áp và `kroon` mất cụm
    `oo`. Đây là cái giá của `kr`; muốn có cả hai phải sửa ở tầng transform/restore, không phải gate.
- **Xung đột đã biết thêm (không nằm trong corpus): `gê`** — biến thể khẩu ngữ của `ghê`, dùng chung
  chuỗi gốc `[g,e]` với cách viết sai `ge`. **Luật 1 — arm `(G, _, 1)`** từ chối `[G,E]`, mà `validate`
  không nhận thông tin dấu nên không phân biệt được `ge` với `gê`. Brief bắt buộc `valid("ge") == false`
  → `gê` bị từ chối cùng. Cùng dạng xung đột không thể giải quyết trong validator như `kiôt`.
- **Từ tiếng Anh mất restore (11 từ, đo được):** 8 từ `kr*` dưới **luật 4** — `kraus`, `krause`,
  `kremer`, `kreps`, `kress`, `kris`, `kronor`, `kronos`; `sueur` dưới **luật 5** (`ueu`);
  `iooo` và `housewife` **chưa xác minh nguyên nhân riêng** — chỉ ghi nhận là hỏng, không gán luật.
  Đổi lại 97 từ trước đây hỏng nay restore, tức 94360 → 94446; đây là bản ghi cái giá, không phải
  hồi quy ròng.
- **Ngoại lệ `[O,O]` (Task 9):** brief xếp `oo` vào cụm ngoại lai cần từ chối, nhưng `[O,O]` là buffer
  sống giữa lúc gõ cho `ô` (tiền tố của `ôi`, `cô`) — chặn nó sẽ đổi hành vi giữa từ. `xoong` là **phản
  ví dụ**, không phải ví dụ: Telex biến `oo` của nó thành `ô`, nên từ có `oo` literal chính là nhóm hỏng
  ở baseline. Giữ `[O,O]` hợp lệ. Hệ quả: trong dòng `io ya yu oo` ở mục 1D, goxviet nay từ chối
  `io/ya/yu` nhưng vẫn nhận `oo`.
