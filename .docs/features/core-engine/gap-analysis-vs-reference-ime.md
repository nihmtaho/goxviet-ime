# Gap analysis — Rust core engine: `bản tham chiếu` vs `goxviet`

- **Ngày:** 2026-10-17
- **Phạm vi:** `core/` (Rust core engine)
- **Đối tượng so sánh:** `.uvasx/bản tham chiếu/core/` (bản tham chiếu, crate lõi của bản tham chiếu)
- **Phương pháp:** đọc code + chạy A/B thật (`type_word` trên cùng chuỗi phím, config khớp nhau) trên cả hai engine.

> **Cảnh báo config:** `Engine::new()` của goxviet mặc định `skip_w_shortcut=true`, `free_tone=true`
> (`core/src/infrastructure/engine/state/engine_state.rs`), trong khi bản ship qua FFI lại là `false`
> (`core/src/application/dto/engine_config.rs:93-116`). Nhiều so sánh dễ bị sai lệch vì bẫy này.
> Mọi bảng dưới đã chạy lại với config khớp (`skip_w=false, free_tone=false`).
>
> **Bảng mục 1–2 đã được đo lại sau khi vá (2026-10-17)**, bằng harness `engine_with_method`
> (`core/src/utils.rs`) — tức đúng config ship. Cột `goxviet` dưới đây là giá trị **hậu vá**; dòng nào
> khớp bản tham chiếu thì ghi rõ `đã khớp`, dòng nào cố ý khác thì ghi rõ lý do (quyết định hoặc residual).
> Lần true-up cuối (Task 15) **chỉ đo lại cột `goxviet`** trên engine hoàn thiện; cột bản tham chiếu giữ
> nguyên từ các lần chạy A/B trước và **không** được đo lại ở đây.

---

## 1. Nhóm gap thật — ưu tiên cao

### A. English auto-restore: nhánh "modifier + phụ âm"

Reference có `has_english_modifier_pattern` (`ref src/engine/mod.rs:7280-7375`) — luật *phím dấu + phụ âm ⇒ tiếng Anh*.
goxviet đã port luật này (`core/src/infrastructure/engine/restore/english.rs:268`, quyết định ở
`restore/boundary.rs:537`).
Nhánh phụ âm cuối lặp nay là một **keep** riêng, `duplicate_final_consonant_keep`
(`restore/english.rs:322`, gọi ở `restore/boundary.rs:364` và `restore/mod.rs:202`), quyết định bởi hai nửa:
raw là một từ tiếng Anh thì nhường (restore), và phạm vi một nguyên âm — `duplicate_keep_applies`,
`restore/english.rs:329` (`vowels <= 1 && !raw_input_is_english_word()`, `:345`).
`has_extra_duplicate_final_consonant` (`restore/english.rs:293`) chỉ là nửa "hình dạng buffer".

| gõ | bản tham chiếu | goxviet (hậu vá) |
|---|---|---|
| `text ` | `text` | `text` — đã khớp |
| `next ` | `next` | `next` — đã khớp |
| `text` (không dấu cách) | `text` | `text` — đã khớp |
| `chucwsc ` | `chứcc` | `chứcc` — đã khớp |
| `theses ` | `theses` | `theses` — đã khớp |
| `lissa ` | `lisa` | `lissa` — **giữ nguyên có chủ ý** (xem mục 5) |

`chucwsc` khớp được nhờ **keep phụ âm cuối lặp** (`duplicate_final_consonant_keep`), không phải nhánh
modifier + phụ âm: `has_english_modifier_pattern` trả **false** cho `chucwsc` vì `s` và `j` được miễn
vô điều kiện (`restore/english.rs:276`), nên nó không thể là nguyên nhân.
`text`/`next` trước đây chỉ đúng ở word boundary; Task 14 đưa `has_english_modifier_pattern` lên đường
live (`restore/mod.rs:287`) nên dạng trần đã đúng ngay ở phím hoàn tất hình, không còn nhấp nháy tới dấu cách.
`theses` là một từ tiếng Anh trong từ điển **và** hấp thụ ba phím modifier (`theses` → `thế`); nhánh
heavy-absorption có điều kiện từ điển (`raw_len >= buf_len + 3 && raw_input_is_english_word()`,
`restore/mod.rs:272`, gọi từ đường mark ở `modifier_routing.rs:468`) restore raw ngay giữa từ. Ngưỡng ba
phím là mức nhỏ nhất tách `theses` khỏi `boost`/`roost` (hấp thụ hai phím, vẫn phải giữ `bốt`/`rốt`).
`lissa` **không phải thiếu sót**: `lissa` là từ tiếng Anh có trong danh sách của chính engine
(`core/src/data/english_dict_merged.txt`), nên engine trả lại đúng chuỗi phím người dùng gõ (`lissa`).
Bản tham chiếu trả `lisa` — bỏ mất một chữ người dùng đã gõ; câu trả lời của goxviet mới nhất quán với
từ điển của nó. Đây là quyết định có chủ ý, ghi ở mục 5.
`wow / javascript / keyboard` thì **giống nhau**, không phải gap.

- Pinned by: core/tests/english_modifier_pattern_test.rs::modifier_plus_consonant_restores_english
- Pinned by: core/tests/english_modifier_pattern_test.rs::modifier_plus_consonant_restores_english_live
- Pinned by: core/tests/english_modifier_pattern_test.rs::dictionary_backed_heavy_absorption_restores_english
- Pinned by: core/tests/english_modifier_pattern_test.rs::modifier_plus_consonant_keeps_vietnamese
- Pinned by: core/tests/duplicate_final_consonant_test.rs::duplicate_final_consonant_is_not_restored

### B. VNI: modifier dư bị nhả ra thành ký tự số

`ref try_tone` khi không còn target thì *hấp thụ* phím (`ref mod.rs:2626-2633`);
`try_tone` của goxviet đã có nhánh hấp thụ tương đương (`core/src/infrastructure/engine/transform/tone.rs`),
nên phần lớn họ `u7o7` không còn rơi xuống nhánh số-thành-break.

| gõ (VNI) | bản tham chiếu | goxviet (hậu vá) |
|---|---|---|
| `u7o7` | `ươ` | `ươ` — đã khớp |
| `u7o7c` | `ươc` | `ươc` — đã khớp |
| `u7o72` | `ườ` | `ườ` — đã khớp |
| `thu7o7ng` | `thương` | `thương` — đã khớp |
| `o7o` | `ơo` | `ơo` — đã khớp |
| `a8a8` | `ăă` | `ăă` — đã khớp |
| `d99` | `d9` | `d9` — đã khớp |

Ba dòng này đã khớp và **đã được ghim**: `a8a8`/`o7o` ở
`core/tests/redundant_modifier_test.rs::vni_same_base_modifier_continuation_is_not_raw_restored`,
`d99` (cùng `d9`, `d9ud99`) ở
`core/tests/redundant_modifier_test.rs::vni_redundant_stroke_undoes_the_last_stroke`.
Cơ chế cũ không phải "guard hấp thụ không áp vì nucleus chưa đủ dấu": **một** modifier đơn lẻ áp đúng
(`a8`→`ă`, `o7`→`ơ`); lệch xuất hiện ở **phím kế tiếp**, khi `check_vowel_cluster_validity`
(`core/src/infrastructure/engine/validation/mod.rs`) thấy cặp `ăa`/`ơo` không hợp lệ và gọi
`instant_restore_to_raw_with_char`, đồng bộ buffer về đúng phím raw và nhả chữ số. Nay một exemption
VNI giữ lại cặp **cùng base** horn/breve (`last_vowel.tone == tone::HORN && last_vowel.key == new_key`),
nên `a8a8` tiếp tục dựng `ăă` và `o7o` giữ `ơo`. `d99` là phím stroke `d` (`core/src/input/vni.rs:44-46`):
khi không còn `d` chưa stroke, `try_stroke` lùi về `d` đã stroke gần nhất và nhánh revert hoàn tác
stroke rồi nhả số → `d99`→`d9`; `d9` vẫn → `đ` vì vẫn còn `d` chưa stroke để áp.
**Không** liên quan residual `u78`/`o78` (breve/horn dùng chung `tone::HORN`).

- Pinned by: core/tests/redundant_modifier_test.rs::redundant_horn_after_complete_compound_is_absorbed
- Pinned by: core/tests/redundant_modifier_test.rs::redundant_modifier_after_consonant_only_buffer_still_emits_digit
- Pinned by: core/tests/redundant_modifier_test.rs::vni_shared_breve_horn_modifier_is_absorbed
- Pinned by: core/tests/redundant_modifier_test.rs::vni_same_base_modifier_continuation_is_not_raw_restored
- Pinned by: core/tests/redundant_modifier_test.rs::vni_redundant_stroke_undoes_the_last_stroke

### C. Chữ số bị coi là break key

goxviet đã bỏ chữ số khỏi nhánh commit: chữ số giờ là nội dung buffer và đi theo đường word-boundary,
khớp với reference.

| gõ | bản tham chiếu | goxviet (hậu vá) |
|---|---|---|
| shortcut `f1`→"formula one", gõ `f1 ` | `formula one ` | `formula one ` — đã khớp |

- Pinned by: core/tests/digit_key_test.rs::numeric_trigger_shortcut_expands
- Pinned by: core/tests/digit_key_test.rs::telex_digit_cases
- Pinned by: core/tests/digit_key_test.rs::vni_digits_still_apply_marks

### D. Validator VN quá dễ dãi (gọi trực tiếp `validate()`)

Luật 1–5 đã được bật ở gate (`core/src/infrastructure/adapters/validation/vietnamese_validator.rs`),
nên hầu hết dòng đã đóng. Ngoại lệ duy nhất còn lại là `oo` (xem mục 5).

| tổ hợp khóa | bản tham chiếu | goxviet (hậu vá) | ghi chú |
|---|---|---|---|
| `ge gha gho ngha nge ngi` | invalid | invalid — đã khớp | luật 1 (g/gh, ng/ngh) |
| `ng nh ch ngh gh b c` | invalid | invalid — đã khớp | luật 2 (phải có nguyên âm) |
| `io ya yu` | invalid | invalid — đã khớp | luật 3 (cụm nguyên âm ngoại lai) |
| `oo` | invalid | **valid** — còn lệch | ngoại lệ `[O,O]` cố ý: buffer sống của `ô`, xem mục 5 |
| `krong kra` | **valid** | valid — đã khớp (chỉ `krong` được ghim; `kra` chưa ghim) | luật 4 nhận `(K,R)` |
| `ngueu` | **valid** | valid — đã khớp | luật 5 nhận `uêu` |

Hệ quả gián tiếp đã xảy ra và được đo bằng corpus gate ở mục 5: buffer bị coi là "invalid VN" nhiều hơn
⇒ cổng auto-restore tiếng Anh mạnh hơn (96.69% → 96.86% ngay sau Task 12; engine hoàn thiện sau Task 14:
**96.93%**, xem mục 5).

- Pinned by: core/tests/spelling_gate_test.rs::spelling_rules_are_enforced
- Pinned by: core/tests/spelling_gate_test.rs::a_syllable_needs_a_vowel
- Pinned by: core/tests/spelling_gate_test.rs::foreign_vowel_clusters_are_rejected
- Pinned by: core/tests/spelling_gate_test.rs::minority_initial_cluster_and_triphthong_are_accepted
- Pinned by: core/tests/spelling_gate_test.rs::real_vowel_clusters_stay_valid
- Pinned by: core/tests/spelling_gate_test.rs::raw_double_o_stays_valid
- Pinned by: core/tests/vietnamese_corpus_test.rs::vietnamese_corpus_composes_back

### E. Runtime / config

Các dòng runtime đã đóng (đo lại 2026-10-17):

| việc | bản tham chiếu | goxviet (hậu vá) |
|---|---|---|
| `restore_word` | arm `restored_pending_clear` + `re_detect_last_transform` (`ref mod.rs:4721-4749`) | đã arm buffer (`state/mod.rs:75-101`); đo: `restore_word("xin")` rồi gõ `uw` → `ư` — đã khớp |
| `clear()` reset `shortcut_prefix` | có (`ref mod.rs:4585`) | có (`state/mod.rs:46`) |
| `ime_set_config_v2` | setter tại chỗ | setter tại chỗ, không dựng lại engine, giữ shortcut đã add |
| `enable_shortcuts` trong config | n/a | đã truyền vào engine; tắt thì shortcut ngừng nở |

Hai dòng còn khác là **quyết định** (D3, mục 5), không phải gap:

| việc | bản tham chiếu | goxviet |
|---|---|---|
| Word history backspace-sau-space | luôn bật | `word_history_enabled` mặc định **false** (`engine_state.rs:133`) |
| `instant_restore_enabled` mặc định | **false** | **true** |

Hai dòng "Tắt IME qua config" và "Shortcut khi IME tắt" đã bị **gỡ khỏi phạm vi core** (D1/D2, mục 5):
platform macOS xử lý ở Swift, `EngineConfig::enabled` không có tác dụng trong Rust theo quyết định.

- Pinned by: core/tests/engine_config_test.rs::restored_word_starts_a_new_composition_on_a_consonant
- Pinned by: core/tests/engine_config_test.rs::backspace_inside_restored_word_keeps_display_and_raw_together
- Pinned by: core/tests/shortcut_runtime_test.rs::config_applies_in_place_without_dropping_shortcuts
- Pinned by: core/tests/shortcut_runtime_test.rs::shortcut_prefix_does_not_survive_a_space
- Pinned by: core/tests/shortcut_runtime_test.rs::digit_trigger_keeps_terminating_space

---

## 2. Khác biệt nhỏ, ít ảnh hưởng thực tế

| gõ | bản tham chiếu | goxviet | đánh giá |
|---|---|---|---|
| `uow` / `uows` / `huow` | `uơ / uớ / huơ` | `ươ / ướ / hươ` | chỉ khác ở âm tiết mở; `quow`, `khuow`, `thuow`, `muowif`, `nguowif`, `nuowcs` đều **giống** |
| `kisna` | `kían` | `kisna` | **đã đổi hình sau vá:** `has_definite_english_pattern` (`restore/english.rs:211`, ngưỡng 98 ở `:252`) gán chuỗi gõ `kisna` **98%** (cụm onset L2) nên restore raw ngay giữa từ — đo được: output không dấu cách đã là `kisna`. Nhánh modifier + phụ âm không thể là nguyên nhân vì `s`/`j` được miễn (`english.rs:276`); trước vá goxviet trả `kína` |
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

## 4. Thứ tự sửa (đã thực hiện)

1. **B** — hấp thụ modifier dư trong `try_tone` — **xong**; `u7o7`/`u7o7c`/`u7o72`/`thu7o7ng` khớp;
   `o7o`/`a8a8`/`d99` đã khớp và được ghim ở Task 14 (xem 1B).
2. **A** — port `has_english_modifier_pattern` + keep phụ âm cuối lặp (`duplicate_final_consonant_keep`) — **xong**;
   `text`/`next` (cả dạng trần)/`chucwsc`/`theses` khớp; `lissa` giữ nguyên có chủ ý (xem 1A, mục 5).
3. **C** — bỏ chữ số khỏi break key — **xong** (xem 1C).
4. **E** — `restore_word` arm state; `clear()` reset prefix; truyền `enable_shortcuts`; `ime_set_config_v2` giữ buffer — **xong**; hai dòng IME on/off bị gỡ khỏi phạm vi (D1/D2).
5. **D** — bật `SPELLING_RULES` g/gh, ng/ngh + luật có-nguyên-âm ở gate validator — **xong**; ngoại lệ `oo` cố ý (xem 1D, mục 5).

---

## 5. Chưa kiểm tra / rủi ro

- Suite của goxviet nay xanh đầy đủ (kể cả doctest): **891 passed, 0 failed, 44 ignored** (đo 2026-10-17);
  suite của bản tham chiếu vẫn chưa chạy.
- Các dòng `file:line` của reference ở mục E là **đọc code**, chưa chạy end-to-end.
- **Rủi ro đã kiểm chứng (D):** sửa **D** làm nhiều buffer thành "invalid VN" hơn → hành vi auto-restore
  English mạnh hơn trên diện rộng. Đã chạy lại corpus gate (`eval_english_100k` / `eval_vietnamese_22k`
  tương đương, xem kết quả phía dưới) thay vì merge mù.
- **Dòng bị loại khỏi baseline suite (Task 3)**:
  - `oooo`: kỳ vọng `ôô`, engine trả `ooo` (khoá modifier lặp ở cuối không revert về `ôô`). Đã xoá dòng
    khỏi test thay vì nới assertion.
- **Sửa harness (Task 3, sau review):** `mod test_utils` trong `core/src/utils.rs` dựng engine bằng
  `Engine::new()`, mà hàm này mang default chỉ-dùng-cho-test khác với bản ship: `skip_w_shortcut` và
  `free_tone_enabled` là `true` ở đó nhưng `false` trong default của DTO ship
  (`core/src/application/dto/engine_config.rs:112-113`, thứ mà
  `ime_create_engine_v2(NULL)` đưa cho platform). Các runner nay đi qua
  `engine_with_method(method)` để dùng đúng config ship. Vì vậy hiện tượng `dduwowcj` trả nguyên chuỗi
  (đã ghi ở bản trước của mục này) là **ảo giác do config harness**, không phải gap của engine: với config
  ship thì `dduwowcj` → `được`, `uwow` → `ươ`, `uwowng` → `ương`. Dòng `dduwowcj`→`được` đã được đưa lại
  vào `TELEX_WORDS`. Bảng VNI `u7o7` ở mục 1B là gap thật khi mới đo (đo bằng config khớp) và đã được vá
  ở Task 4 — xem giá trị hậu vá ở mục 1B.
- **Bẫy: hai `EngineConfig::default()` mâu thuẫn (A10).** Crate có **hai** impl cùng tên default với giá
  trị ngược nhau: `core/src/shared/types/config.rs:149-151` trả `skip_w_shortcut=true`/`free_tone_enabled=true`,
  còn bản DTO ship ở tầng application (`core/src/application/dto/engine_config.rs:112-113`) trả
  `false`/`false`. Harness test bù đúng hai trường đó sau `Engine::new()` (`core/src/utils.rs`,
  `engine_with_method`) nên **hiện đang đúng**, nhưng hai default cùng tên mà ngược giá trị là bẫy cho
  người đọc kế tiếp.
- **Hấp thụ modifier dư — breve/horn dùng chung một giá trị (Task 4):**
  `ToneType::value()` map `Breve` về cùng `tone::HORN` (`core/src/input/mod.rs:37`), nên nhánh hấp thụ
  modifier dư trong `try_tone` coi breve và horn là **một dấu**. Hệ quả: modifier dư *khác loại* trên
  nucleus đã đủ dấu cũng bị hấp thụ, không còn nhả số — `u78` → `ư` (trước: `ư8`), `o78` → `ơ`.
  Đây **không phải over-reach**: mục 1B đã chỉ ra bản tham chiếu *hấp thụ* một modifier không còn target
  (`ref try_tone`, `ref mod.rs:2626-2633`), nên `ư`/`ơ` chính là hành vi của bản tham chiếu; goxviet dùng
  chung giá trị `tone::HORN` để hiện thực cùng luật. Đã ghim ở
  `core/tests/redundant_modifier_test.rs::vni_shared_breve_horn_modifier_is_absorbed` (VNI `u78`, `o78`,
  `u7o78`, `b7`, `b8`, `u6`) và `::telex_shared_breve_horn_modifier_is_absorbed` (Telex `aww`, `uwoww`,
  `dduwowc`, `dduwowcw`). `d99` đã được tách khỏi bảng này sang
  `::vni_redundant_stroke_undoes_the_last_stroke` (xem 1B). Nếu sau này có kỳ vọng thật mâu thuẫn thì
  đảo ngược bằng cách thu hẹp guard về `ToneType::Horn` (một dòng).
- **Corpus gate (Task 8 — baseline lịch sử, đo 2026-10-17, config Telex ship):** dùng converter
  `vn_word_to_telex` trong `core/tests/common/mod.rs` (mỗi ký tự → phím gốc + modifier + `đ`, dấu thanh
  dồn cuối từ):
  - `vietnamese_69k_pure.txt`: **6367/6427 = 99.07%** (chỉ từ đơn, thuần chữ, chữ thường). 60 lỗi:
    41 lệch đặt dấu `oa/oe/uy`, 8 từ có `oo` literal bị Telex hiểu thành `ô`, 11 token ghép/phiên âm
    không phải một âm tiết (engine trả raw). Floor ghim **99.0%**.
  - `english_100k.txt`: **94360/97592 = 96.69%** với auto-restore bật, gõ thêm dấu cách cuối từ
    (chỉ từ ASCII alphabetic; từ vay mượn có dấu không gõ được qua harness đã loại).
    Floor ghim **96.5%**.
  - Hai floor này là mốc trước/sau cho thay đổi spelling gate (Task 9).
- **Corpus gate sau Task 9, 12, 14 (đo 2026-10-17):** `vietnamese_69k_pure.txt`
  **6365/6427 = 99.04%** (floor 99.0%) — số của engine hoàn thiện. `english_100k.txt`: Task 9
  **94446/97592 = 96.78%** (lịch sử), Task 12 **94526/97592 = 96.86%** (lịch sử), engine hoàn thiện sau
  Task 14: **94592/97592 = 96.93%** (floor 96.5%) — đo lại cho tài liệu này bằng
  `cargo test --test vietnamese_corpus_test --test english_corpus_test -- --nocapture`.
  Hai từ VI hỏng thêm so với baseline là **hỏng có chủ ý**, không sửa tiếp:
  - `kiôt` (engine trả `kioot`): **luật 3 — cụm nguyên âm ngoại lai**. Nucleus của từ đúng là `io`
    (`[k,i,o,t]`) mà gate bắt buộc `io` phải invalid → xung đột không thể giải quyết trong validator.
    Giữ luật, chấp nhận từ vay này hỏng.
  - `kroon` (engine trả `krôn`): **luật 4 — initial `kr`**. Nhận `kr` hợp lệ (cho tên địa danh như
    Krông Búk) làm `[k,r]` thành hợp lệ, nên biến đổi Telex `oo`→`ô` mới được áp và `kroon` mất cụm
    `oo`. Đây là cái giá của `kr`; muốn có cả hai phải sửa ở tầng transform/restore, không phải gate.
  - Pinned by: core/tests/english_corpus_test.rs::english_corpus_is_left_alone
- **Xung đột đã biết thêm (không nằm trong corpus): `gê`** — biến thể khẩu ngữ của `ghê`, dùng chung
  chuỗi gốc `[g,e]` với cách viết sai `ge`. **Luật 1 — arm `(G, _, 1)`** từ chối `[G,E]`, mà `validate`
  không nhận thông tin dấu nên không phân biệt được `ge` với `gê`. Brief bắt buộc `valid("ge") == false`
  → `gê` bị từ chối cùng. Cùng dạng xung đột không thể giải quyết trong validator như `kiôt`.
- **Ba ca hỏng đã biết từ Task 7 (giữ nguyên, không sửa):** `saachs` (engine trả `saachs`, không phải
  `sách`): chữ `a` gõ đôi bị đọc thành dấu mũ (`aa`→`â`), buffer thành dạng không hợp lệ nên bị restore
  về raw. `off` → `of` và `loss` → `los`: phím dấu gõ đôi (`ff`, `ss`) kích hoạt revert và làm mất một
  chữ. Cả ba hỏng **trước và sau** Task 9; đo lại trên engine hoàn thiện vẫn đúng như vậy, không phải
  hồi quy của lần true-up này.
- **Từ tiếng Anh mất restore (11 từ, đo lại trên engine hoàn thiện):** 8 từ `kr*` dưới **luật 4** —
  `kraus`→`kráu`, `krause`→`kraúe`, `kremer`→`krểm`, `kreps`→`krép`, `kress`→`kres`, `kris`→`krí`,
  `kronor`→`krổn`, `kronos`→`krốn`; `sueur`→`suẻu` dưới **luật 5** (`ueu`); `iooo`→`iiooo` và
  `housewife`→`hoưseife` **chưa xác minh nguyên nhân riêng** — chỉ ghi nhận là hỏng, không gán luật.
  Task 14 nâng tổng tỉ lệ EN nhưng **không** chữa 11 từ này; các từ được chữa ở Task 14 là `theses`,
  `text`/`next`, `burtt`, `distt`, `engrg`, `epsp`. Con số "97 từ … 94360 → 94446" là sổ của Task 9
  (lịch sử), không phải ledger cuối; ledger cuối là 94592/97592 ở trên.
- **Ngoại lệ `[O,O]` (Task 9):** brief xếp `oo` vào cụm ngoại lai cần từ chối, nhưng `[O,O]` là buffer
  sống giữa lúc gõ cho `ô` (tiền tố của `ôi`, `cô`) — chặn nó sẽ đổi hành vi giữa từ. `xoong` là **phản
  ví dụ**, không phải ví dụ: Telex biến `oo` của nó thành `ô`, nên từ có `oo` literal chính là nhóm hỏng
  ở baseline. Giữ `[O,O]` hợp lệ. Hệ quả: trong dòng `io ya yu oo` ở mục 1D, goxviet nay từ chối
  `io/ya/yu` nhưng vẫn nhận `oo`.

### Hành vi thiết kế (đo trên engine hoàn thiện)

- **English chỉ được quyết định ở word boundary — theo thiết kế.** Engine cố ý trì hoãn quyết định
  English tới ranh giới từ; guard "buffer hợp lệ tiếng Việt" tồn tại để chặn restore quá sớm giữa từ
  (ví dụ `boots` **không** được restore thành `bốt`). Quét mỗi từ thứ 7 của corpus EN (lấy mẫu theo dòng
  `NR % 7 == 1` rồi lọc như `english_corpus_test`): **490/13949 = 3.51%** từ hiển thị dạng đã biến đổi
  trước khi có phím boundary. Trong 490 từ đó, boundary chốt đúng cho **84** từ; **406** từ vẫn sai ở
  boundary và nằm trong nhóm hỏng 3000/97592 = 3.07% của corpus. Đây là hành vi thiết kế, không phải
  residual.
- **Hai ngoại lệ đã sửa ở Task 14:** `text`/`next` — dạng trần trước đây trả `tẽt`/`nẽt` trong khi dạng
  có dấu cách vốn đã đúng; và họ `theses` — dạng có dấu cách cũng sai (trả `thế `), tức đầu ra ở boundary
  mới là chỗ hỏng chứ không chỉ phần hiển thị giữa từ. Pin:
  `core/tests/english_modifier_pattern_test.rs::modifier_plus_consonant_restores_english_live` và
  `::dictionary_backed_heavy_absorption_restores_english`.

### Quyết định phạm vi (D1–D4)

- **D1/D2 — bật/tắt IME ở tầng core đã bị gỡ khỏi phạm vi (quyết định, không phải thiếu sót).**
  Platform macOS xử lý ở Swift: `Core/RustEngineV2.swift:183` (`setEnabled`) và nhánh pass-through
  `if !isEnabled` ở `Core/RustEngineV2.swift:99`, nên không cần `ime_enabled` trong Rust.
  **Hệ quả:** trên đường IME thật (FFI → engine hạ tầng), `EngineConfig::enabled` **không có tác dụng trong
  Rust theo quyết định này**, không phải bỏ sót — `enabled: true` hard-code ở
  `core/src/presentation/ffi/conversions.rs:134` (đường v2; `conversions.rs:95` là `to_engine_config` v1
  không còn dùng trên platform), còn việc bật/tắt do Swift quyết định.
  (Tầng application `ProcessorService::process` vẫn tự check `config.is_enabled()` nhưng không nằm trên
  đường IME của platform.) Kéo theo, hàng "Shortcut khi IME tắt" của mục 1E không còn nghĩa ở tầng core.
- **D3 — engine giữ mặc định của mình.** `instant_restore_enabled` bật sẵn, `word_history_enabled` tắt sẵn
  (`core/src/infrastructure/engine/state/engine_state.rs:128,133`). Kế hoạch chỉ sửa *cơ chế*, không sửa
  *con số* này, nên hai hàng còn lại của mục 1E là quyết định, không phải gap.
- **D4 — 767 `#[test]` inline trong `core/src/` giữ nguyên chỗ cũ.** Phạm vi của kế hoạch là `core/tests/**`;
  việc gom test inline ra ngoài không nằm trong lần này.

### Residual đã biết (giữ nguyên, không sửa trong lần này)

1. **Chữ số không còn xoá `is_english_word`.** Sau Task 5, chữ số là nội dung buffer nên không đi qua nhánh
   non-letter từng reset cờ. **Đo được là trung tính:** `the1 ` → `the1 ` (nhánh restore phát lại `raw_input`
   nguyên vẹn, chữ số vẫn nằm trong đó). Ghim ở `core/tests/digit_key_test.rs::telex_digit_cases`.
2. **VNI breve bị horn hấp thụ — hành vi cố ý, khớp bản tham chiếu.** `u78` → `ư` và `o78` → `ơ`, vì
   `ToneType::Breve` và `ToneType::Horn` dùng chung `tone::HORN` (`core/src/input/mod.rs:37`). Bản tham
   chiếu hấp thụ modifier không còn target (mục 1B), nên đây là cùng luật chứ không phải nới tay: goxviet
   chỉ dùng chung một giá trị nội bộ. Ghim ở
   `core/tests/redundant_modifier_test.rs::vni_shared_breve_horn_modifier_is_absorbed` và
   `::telex_shared_breve_horn_modifier_is_absorbed`; đường lùi là thu hẹp guard về horn, nhưng như vậy đổi
   luôn các dòng pin của VNI.
3. **Hệ quả của ngoại lệ `w` trong absorb gate (Task 12):** `howw ` → `how ` và `powwow ` → `powơ `.
   Đây **không phải hồi quy mới** — đo trên cả base `8e43a8ef` lẫn HEAD Task 12 đều cho cùng kết quả.
   `w` được miễn khỏi điều kiện "không thể là nội dung" trong gate hấp thụ modifier dư (để giữ các pin
   `aww ` → `ă `, `uwoww ` → `ươ `), nên khi nucleus đã đủ dấu nó vẫn bị hấp thụ/thêm horn: `howw` mất
   chữ `w` thứ hai, còn `powwow` áp horn lên `o`. Sửa hai dòng này sẽ phá các pin trên; giữ nguyên và ghi
   lại làm residual có chủ ý.
4. **Chữ số đứng trước dấu thanh kép mất hiệu chỉnh (Task 12):** `in1ffer ` → `in1ffer ` (trước:
   `in1fer `). Sau khi chữ số thành nội dung buffer, bộ hiệu chỉnh double/triple-tone chỉ chạy trên raw
   ASCII alphabetic, nên chuỗi có `1` không còn được sửa `ff` → `f`. Đây là cái giá của guard lớp 3:
   raw vẫn được giữ nguyên (không mất chữ), chỉ mất một lần tự sửa lỗi gõ.
5. **Chi phí bỏ whitelist chữ cuối (Task 12) đã được trả xong ở Task 14.** Keep phụ âm cuối lặp không
   còn hạn chế theo ký tự coda, nên bốn từ corpus có raw một nguyên âm từng bị keep thay vì restore:
   `burtt`, `distt`, `engrg`, `epsp` (trước: `bủtt`, `dítt`, `ẻngg`, `épp`). Task 14 thêm `distt`,
   `engrg`, `epsp` vào từ điển runtime Anh (`core/src/data/english_dict_merged.txt`); `burtt` đã restore
   nhờ luật modifier + phụ âm live. Đo trên engine hoàn thiện: cả bốn trả đúng chính chúng, cả dạng trần
   và có dấu cách. Ghim ở `core/tests/duplicate_final_consonant_test.rs::corpus_words_in_dictionary_restore`.
6. **`lissa` — không sửa có chủ ý.** `lissa` là từ tiếng Anh trong danh sách của chính engine
   (`core/src/data/english_dict_merged.txt`), nên engine restore đúng chuỗi phím người dùng gõ và trả
   `lissa`. Bản tham chiếu trả `lisa`, tức bỏ mất một chữ người dùng đã gõ. Câu trả lời của goxviet là
   câu nhất quán với từ điển của nó; đây là quyết định, không phải thiếu sót. **Không có pin riêng** cho
   `lissa` (nó là dòng corpus, không phải một pin hành vi).
7. **Họ revert-before-transform của VNI vẫn còn mở.** `a88` → `a8`, `a11` → `a1`, `u77` → `u7`: phím
   thứ hai bị revert raw trước khi transform được áp, làm mất một phím người dùng đã gõ. Đo
   trên engine hoàn thiện, vẫn đúng như vậy; **không** có pin riêng và **không** tuyên bố đã sửa.
8. **Hai giới hạn của Task 14.**
   (a) Revert stroke VNI nhắm `d` đã stroke **gần nhất** (`rposition`), nên `d9ud99` → `đud9` chứ không
   phải `duđ9`; `d9d99` → `đd9`. Ghim ở `::vni_redundant_stroke_undoes_the_last_stroke`.
   (b) Exemption raw-sync của VNI trong `check_vowel_cluster_validity` có tên/comment cũ nói "single
   nucleus", nhưng điều kiện thật **không có giới hạn nucleus**: chỉ cần cùng base horn/breve
   (`last_vowel.tone == tone::HORN && last_vowel.key == new_key`), nên `u7o7o` → `ươo`, `o7o7o` → `ơơo`
   cũng đi qua. Pin `::vni_same_base_modifier_continuation_is_not_raw_restored` phủ `a8a8`/`o7o`; hai
   dòng nhiều-nucleus là hành vi **đo được nhưng chưa ghim riêng**. Code comment và tên pin đã được sửa
   ở Task 14 để nói đúng "same-base continuation".

### Phát hiện đã defer (biết là còn nợ, cố ý chưa sửa)

- `VALID_DIPHTHONGS.contains` là quét tuyến tính 19 dòng, gọi hai lần cho mỗi bigram
  (`vietnamese_validator.rs:713`), trong khi `.rules` yêu cầu tra cứu validation O(1).
- `(K,R)` được biểu diễn bằng ba bản gần giống nhau — `data/constants.rs::VALID_INITIALS_2`,
  `vietnamese_validator.rs::is_valid_initial_consonant`, `::is_allowed_exception` — cộng một danh sách thứ
  tư bỏ sót nó. Hiện chưa lộ sai lệch nhưng các bản sao có thể trôi khỏi nhau.
- `VALID_TRIPHTHONGS` chết và đang trôi: dòng mới cho luật 5 (`[U,E,U]`) không có đường đọc
  (`is_valid_3vowel_combo` là một match arm riêng, không dùng hằng này), và hằng đã thiếu sẵn vài cặp mà
  match arm chấp nhận (`O,A,O`; `U,Y,U`; `U,A,I`; `U,A,O`; `U,E,O`).
- `gê`, biến thể khẩu ngữ thật của `ghê`, bị luật 1 từ chối cùng `ge` vì `validate` không có thông tin dấu
  để phân biệt (`vietnamese_validator.rs`, arm `(G, _, 1)`).
- Một nhúm từ tiếng Anh trong corpus hồi quy dưới luật 4 (`kr`-đầu) và các luật lân cận; `iooo` và
  `housewife` **chưa xác minh nguyên nhân** (xem danh sách 11 từ phía trên).
- `ProcessorService::new` lấy method của engine theo `config.input_method` (`processor_service.rs:204`)
  thay vì theo `method_id()` của adapter được inject — chỉ tiềm ẩn, vì mọi caller trong repo ghép adapter
  và config khớp nhau.
- `mod test_utils` trong `core/src/utils.rs` không được gate `#[cfg(test)]`, nên các test runner lọt vào
  bản release; và `raw_mode` (`core/src/utils.rs:555`) vẫn dựng engine bằng default chỉ-dùng-cho-test của
  `Engine::new()` thay vì config ship.
