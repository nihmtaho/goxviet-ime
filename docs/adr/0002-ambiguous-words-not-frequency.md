---
title: Từ có hai nghĩa — không phân xử bằng tần suất
updated: 2026-12-07
---
# Từ có hai nghĩa — không phân xử bằng tần suất

## Context
Sau đợt gia cố 2026-12-07, corpus tiếng Anh dừng ở 97,43%. Phần còn hỏng tập trung vào một lớp: từ tiếng Anh mà bản render Telex của nó **là một từ tiếng Việt hợp lệ** — `this`→`thí`, `there`→`thể`, `been`→`bên`, `did`→`đi`, `was`→`ứa`. Không luật hình thái nào tách được, vì hai bên cùng hợp lệ. Giả thuyết đưa ra: so tần suất hai từ, bên nào phổ biến hơn thì thắng.

## Decision
**Không dùng mô hình tần suất.** Đo xong thì nó không phân xử được: mỗi từ tiếng Anh được cứu đổi lấy đúng một từ tiếng Việt bị mất, ở mọi ngưỡng. Giữ nguyên tắc hiện tại — bản render hợp lệ tiếng Việt thắng — và ghi nhận đây là giới hạn đã biết, không phải bug.

## Rejected options
- **So tần suất tuyệt đối hai bên** (nguồn: `hermitdave/FrequencyWords`, MIT; 50k từ mỗi ngôn ngữ, corpus OpenSubtitles). Đo trên 97.592 từ corpus EN và 6.427 từ corpus VI: có **1.131 cặp** mà render là từ Việt thật, 565 cặp có tần suất cả hai phía. Quét ngưỡng:

  | ngưỡng | EN cứu được | VI mất |
  |---:|---:|---:|
  | 1× | 232 | 216 |
  | 10× | 117 | 110 |
  | 100× | 68 | 64 |
  | 1000× | 53 | 49 |

  Tỉ lệ luôn ~1:1 vì hai tập bù nhau theo cấu trúc. Tệ hơn: ngưỡng thấp cho `too`→`tô` "thắng", mà `tô` (ô tô) là từ tiếng Việt rất phổ biến — tần suất corpus EN và VI không so được với nhau vì chúng đo hai ngôn ngữ khác nhau, không đo ngôn ngữ người dùng đang gõ.
- **Mở rộng whitelist `keep_english`** bằng tay cho các từ chức năng phổ biến. Cùng bức tường: `this` cứu được thì `thí` mất; `did` cứu được thì `đi` mất — và `đi` phổ biến hơn `did` với người gõ tiếng Việt.
- **Ưu tiên theo ngữ cảnh câu** (từ trước là tiếng Anh thì từ sau cũng vậy): cần trạng thái nhiều từ và corpus trộn để đo; để ngỏ, không loại vĩnh viễn.

## Consequences
- Corpus EN giữ 97,43%; 1.131 từ hai nghĩa vẫn ra tiếng Việt. Đây là **lựa chọn**, không phải nợ kỹ thuật.
- Cách duy nhất còn đúng là để người dùng chọn: một setting "ưu tiên tiếng Anh khi từ có hai nghĩa" (mặc định tắt) sẽ biến lựa chọn này thành của người dùng, không phải phỏng đoán của engine. Chưa làm vì nó cần FFI + Settings UI, không phải core.
- Nếu sau này có corpus trộn Việt–Anh của chính người dùng (bật/tắt theo từng từ), đó là dữ liệu đúng để thử lại; tần suất hai ngôn ngữ rời thì không.
