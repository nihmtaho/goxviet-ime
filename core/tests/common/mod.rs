//! Shared harness for integration tests.
#![allow(dead_code)]
// Not every test file uses every runner.
#![allow(unused_imports)]
use goxviet_core::infrastructure::engine::Engine;
pub use goxviet_core::utils::{
    engine_with_method, telex, telex_auto_capitalize, telex_auto_restore, telex_traditional,
    type_word, vni, vni_traditional,
};

pub fn engine_vni() -> Engine {
    engine_with_method(1)
}
