//! Real words typed through Telex and VNI, plus the five-or-more vowel runs
//! whose current output is pinned rather than asserted as correct.
mod common;

/// Real words in Telex keystrokes, including the `ươ`/`ơ` family.
const TELEX_WORDS: &[(&str, &str)] = &[
    ("nuowcs", "nước"),
    ("muowif", "mười"),
    ("nguowif", "người"),
    ("thuowng", "thương"),
    ("dduwowcj", "được"),
    ("quow", "quơ"),
    ("khuow", "khuơ"),
    ("thuow", "thuơ"),
    ("tooi", "tôi"),
    ("teen", "tên"),
    ("laf", "là"),
    ("gif", "gì"),
    ("banj", "bạn"),
    ("nhaf", "nhà"),
    ("hocj", "học"),
    ("sinh", "sinh"),
    ("vieen", "viên"),
    ("gioir", "giỏi"),
    ("lamf", "làm"),
    ("vieecj", "việc"),
    ("ow", "ơ"),
    ("ddaay", "đây"),
    ("hoom", "hôm"),
    ("nay", "nay"),
    ("trowif", "trời"),
    ("ddepj", "đẹp"),
    ("quas", "quá"),
    ("khoong", "không"),
    ("cos", "có"),
    ("mowis", "mới"),
    ("Vieetj", "Việt"),
    ("Nam", "Nam"),
    ("tieesng", "tiếng"),
    ("bieens", "biến"),
    ("ddeens", "đến"),
    ("vowis", "với"),
    ("nhau", "nhau"),
    ("ddi", "đi"),
    ("chowi", "chơi"),
    ("thichs", "thích"),
    ("ddocj", "đọc"),
    ("sachs", "sách"),
    ("nghe", "nghe"),
    ("nhacj", "nhạc"),
    ("xem", "xem"),
    ("phim", "phim"),
    ("awn", "ăn"),
    ("uoongs", "uống"),
    ("ngur", "ngủ"),
    ("chayj", "chạy"),
    ("bor", "bỏ"),
    ("bieets", "biết"),
    ("hieeur", "hiểu"),
    ("raats", "rất"),
    ("nhieeuf", "nhiều"),
    ("nhuwng", "nhưng"),
    ("cungx", "cũng"),
    ("thees", "thế"),
    ("giao", "giao"),
    ("tieeps", "tiếp"),
    ("coong", "công"),
    ("huwng", "hưng"),
    ("thuw", "thư"),
    ("quyeenr", "quyển"),
    ("ngon", "ngon"),
    ("nguwx", "ngữ"),
    ("ys", "ý"),
    ("thuwcs", "thức"),
    ("chinhs", "chính"),
    ("xacs", "xác"),
    ("hoanf", "hoàn"),
    ("thanhf", "thành"),
    ("toots", "tốt"),
    ("nghieepj", "nghiệp"),
    ("chaof", "chào"),
    ("khoer", "khoẻ"),
    ("carm", "cảm"),
    ("own", "ơn"),
    ("vui", "vui"),
];

/// The same kind of words in VNI keystrokes: `1`=acute, `2`=grave, `3`=hook,
/// `4`=tilde, `5`=dot below, `6`=circumflex, `7`=horn, `8`=breve, `9`=đ.
const VNI_WORDS: &[(&str, &str)] = &[
    ("nuo7c1", "nước"),
    ("muo7i2", "mười"),
    ("to6i", "tôi"),
    ("la2", "là"),
    ("ban5", "bạn"),
    ("nha2", "nhà"),
    ("ho5c", "học"),
    ("vie6n", "viên"),
    ("gio3i", "giỏi"),
    ("la2m", "làm"),
    ("d9a6y", "đây"),
    ("a8n", "ăn"),
    ("ngu74", "ngữ"),
    ("y1", "ý"),
    ("thu7", "thư"),
    ("cu4ng", "cũng"),
    ("kho6ng", "không"),
    ("qua1", "quá"),
    ("sa1ch", "sách"),
    ("nghie6p5", "nghiệp"),
];

#[test]
fn telex_words() {
    common::telex(TELEX_WORDS);
}

#[test]
fn vni_words() {
    common::vni(VNI_WORDS);
}

/// Five-or-more vowel runs. These rows **pin the engine's current output**;
/// they make no claim that the output is the correct Vietnamese spelling.
const REVIEW_FOCUS_5: &[(&str, &str)] = &[
    ("khuyeu", "khuyeu"), // pins current output
    ("ngoeo", "ngoeo"),   // pins current output
    ("uowis", "ưới"),     // pins current output
    ("oaio", "ôai"),      // pins current output
    ("uyeu", "uyeu"),     // pins current output
];

#[test]
fn review_focus_5() {
    common::telex(REVIEW_FOCUS_5);
}
