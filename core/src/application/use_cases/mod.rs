//! Application Use Cases
//!
//! Command/Query implementations for business operations.

pub mod manage_shortcuts;

// Re-export
pub use manage_shortcuts::{ManageShortcutsUseCase, Shortcut, ShortcutResult};
