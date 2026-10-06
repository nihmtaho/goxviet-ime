//! Vietnamese IME Engine
//!
//! Core engine for Vietnamese input method processing.
//! Uses pattern-based transformation with validation-first approach.
//!
//! ## Architecture
//!
//! 1. **Validation First**: Check if buffer is valid Vietnamese before transforming
//! 2. **Pattern-Based**: Scan entire buffer for patterns instead of case-by-case
//! 3. **Shortcut Support**: User-defined abbreviations with priority
//! 4. **Longest-Match-First**: For diacritic placement
//!
//! ## Module Structure
//!
//! ### Core Types
//! - `types`: Core types (Action, Result, Transform)
//! - `config`: Engine configuration options
//! - `buffer`: Typing buffer with character storage
//!
//! ### Processing
//! - `validation`: Vietnamese spelling validation
//! - `transform`: Vietnamese transformation functions
//! - `syllable`: Vietnamese syllable parser
//! - `tone_positioning`: Diacritic placement rules
//!
//! ### Compound Handling
//! - `vowel_compound`: uo/ươ vowel compound utilities
//!
//! ### English Detection & Restore
//! - `english_detection`: Multi-layer English word detection
//! - `restore`: Raw ASCII restoration utilities
//!
//! ### History & State
//! - `history`: Word history ring buffer for backspace-after-space
//! - `raw_input_buffer`: Raw keystroke history for ESC restore
//! - `rebuild`: Buffer rebuild utilities for output generation
//!
//! ### Features
//! - `shortcut`: User-defined text shortcuts

// SOLID module organization (migrated from legacy_engine)
pub mod buffer;
pub mod config;
pub mod core_types;
pub mod english;
pub mod features;
mod key_handling;
pub mod restore;
mod shortcuts;
pub mod state;
pub mod transform;
mod validation;

// Backward-compatible aliases for old module names
pub mod types {
    //! Backward-compatible re-export of core_types
    pub use super::core_types::*;
}
pub mod vietnamese {
    //! Backward-compatible re-export of transform
    pub use super::transform::*;
}

// Re-export core types
pub use self::core_types::config::{EngineConfig, InputMethod as EngineInputMethod};
pub use self::core_types::{Action, Result, Transform};
pub use self::state::history::WordHistory;

// Re-export external english detection (integrated with infrastructure::external::english)
pub use crate::infrastructure::external::english::language_decision::{
    DecisionResult, LanguageDecisionEngine,
};
pub use crate::infrastructure::external::english::phonotactic::{
    PhonotacticEngine, PhonotacticResult, ValidationResult, VietnameseSyllableValidator,
};

// Flat re-exports for direct access
pub use self::buffer::raw_input_buffer;
pub use self::buffer::rebuild;
pub use self::features::shortcut;
pub use self::state::history;
pub use self::transform::syllable;
pub use self::transform::tone_positioning;
pub use self::transform::vowel_compound;
pub use crate::infrastructure::external::english::phonotactic;

use self::buffer::Char;
use self::features::shortcut::{InputMethod, ShortcutTable};
use self::state::EngineState;

/// Main Vietnamese IME engine
pub struct Engine {
    state: EngineState,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Self {
            state: EngineState::new(),
        }
    }
}
