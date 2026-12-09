//! Core types and configuration for Vietnamese IME engine

pub mod config;

pub use config::EngineConfig;

// Re-export types from types.rs
pub use types::{Action, Result, Transform};

// Public module structure is frozen (public path `shared::types::types` must
// keep existing); allow the inception lint instead of restructuring.
#[allow(clippy::module_inception)]
mod types;
