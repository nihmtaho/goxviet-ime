//! The FFI boundary relies on `catch_unwind`; that is only real while the
//! shipped profile unwinds. `panic = "abort"` turns every guard in
//! `presentation/ffi/api.rs` into a no-op, and the host app dies instead of
//! getting a status code.
//!
//! Run this in the profile that ships:
//! `cargo test --release --test panic_policy_test`
//! Under `panic = "abort"` the test binary aborts (exit 134) instead of
//! reporting a caught panic.

#[test]
fn panic_is_catchable_in_the_shipped_profile() {
    // Keep the deliberate panic out of the test output.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let caught = std::panic::catch_unwind(|| {
        panic!("deliberate panic: must be caught at the FFI boundary");
    });
    std::panic::set_hook(previous);
    assert!(caught.is_err(), "catch_unwind must return Err, not abort");
}
