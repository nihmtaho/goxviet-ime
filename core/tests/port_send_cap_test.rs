//! reference: cap Result.send() count at u8::MAX.
use goxviet_core::shared::types::{Action, Result};

#[test]
fn send_caps_count_at_u8_max_not_wrapping_to_zero() {
    let chars = vec!['a'; 300];
    let r = Result::send(1, &chars);
    assert_eq!(r.action, Action::Send as u8);
    assert_eq!(
        r.count,
        u8::MAX,
        "count must clamp at 255, not truncate 256->0"
    );
    assert_eq!(r.count as usize, 255);
    // safety: send() leaked a Vec of exactly `count` u32s — read then free via engine-free helper
    let slice = unsafe { std::slice::from_raw_parts(r.chars, r.count as usize) };
    assert!(slice.iter().all(|&c| c == 'a' as u32));
}
