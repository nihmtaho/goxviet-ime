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
    // The heap Vec is reclaimed automatically by `Result::drop`
    // (shared/types/types.rs:214-229) when `r` leaves scope — no manual free is
    // needed in Rust tests. (`ime_free()` only matters on the boxed-FFI path,
    // where Drop does not run until the pointer is returned to Rust.)
    let slice = unsafe { std::slice::from_raw_parts(r.chars, r.count as usize) };
    assert!(slice.iter().all(|&c| c == 'a' as u32));
}

#[test]
fn send_cap_pins_exact_u8_boundary() {
    // Boundary semantics (shared/types/types.rs:122, `chars.len().min(u8::MAX)`):
    // a 255-char send passes through untouched; 256 caps at 255 (pre-fix,
    // `256 as u8` wrapped to 0 — a non-null buffer reporting an empty send).
    // Each input is (len-1) 'a's plus a distinct 'ÿ' as the final char.
    let cases: &[(usize, u8)] = &[
        (254, 254), // below the boundary: untouched
        (255, 255), // exact boundary: passes through
        (256, 255), // first overflow: caps, does NOT wrap to 0
    ];
    for &(len, expected) in cases {
        let mut chars = vec!['a'; len - 1];
        chars.push('ÿ');
        let r = Result::send(1, &chars);
        assert_eq!(
            r.count, expected,
            "send of {} chars must report count {}",
            len, expected
        );
        assert_eq!(r.as_slice().len(), expected as usize);
        assert!(!r.chars.is_null());
        if len <= u8::MAX as usize {
            // Full pass-through: the distinct final char survives.
            assert_eq!(r.as_slice()[expected as usize - 1], 'ÿ' as u32);
        } else {
            // Capped: only the 256th char is dropped; first 255 kept in order.
            assert!(r.as_slice().iter().all(|&c| c == 'a' as u32));
        }
    }
}
