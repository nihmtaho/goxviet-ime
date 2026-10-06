//! Vietnamese transformation handlers and language-processing re-exports.

mod letter;
mod mark;
mod revert;
mod stroke;
mod tone;

// Compatibility re-exports retained from the prior transform shim.
pub use crate::infrastructure::adapters::transformation::syllable;
pub use crate::infrastructure::adapters::transformation::tone_positioning;
pub use crate::infrastructure::adapters::transformation::transform;
pub use crate::infrastructure::adapters::transformation::validation;
pub use crate::infrastructure::adapters::transformation::vowel_compound;

pub use crate::infrastructure::adapters::transformation::{
    ModifierType, Syllable, TransformResult,
};
