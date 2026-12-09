//! Validation Ports (Interfaces)
//!
//! Defines abstractions for input validation following SOLID principles.

pub mod syllable_validator;

// Re-export main types
pub use syllable_validator::SyllableValidator;
