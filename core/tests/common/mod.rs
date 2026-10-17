//! Shared harness for integration tests.
#![allow(dead_code)]
// Not every test file uses every runner.
#![allow(unused_imports)]
use goxviet_core::infrastructure::engine::Engine;
pub use goxviet_core::utils::{
    telex, telex_auto_capitalize, telex_auto_restore, telex_traditional, type_word, vni,
    vni_traditional,
};

pub fn engine_vni() -> Engine {
    let mut e = Engine::new();
    e.set_method(1);
    e
}
