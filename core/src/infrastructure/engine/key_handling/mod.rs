//! Key-event dispatch and processing phases for the engine.

mod dispatch;
mod modifier_routing;
mod on_key_ext;
mod post_transform;
mod pre_transform;
mod process;

use super::Result;
use crate::input::Method;

enum PreTransformOutcome {
    Complete(Result),
    Continue(&'static dyn Method),
}
