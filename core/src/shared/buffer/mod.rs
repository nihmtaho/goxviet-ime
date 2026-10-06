//! Buffer management for Vietnamese IME
//!
//! Handles typing buffer, raw input tracking, and output generation.

// Public module structure is frozen (public path `shared::buffer::buffer` must
// keep existing); allow the inception lint instead of restructuring.
#[allow(clippy::module_inception)]
pub mod buffer;
pub mod raw_input_buffer;
pub mod rebuild;

pub use buffer::{Buffer, Char, MAX};
pub use raw_input_buffer::RawInputBuffer;
