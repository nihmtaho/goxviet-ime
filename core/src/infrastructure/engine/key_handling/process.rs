use super::super::Result;
use super::PreTransformOutcome;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    /// Main processing pipeline - pattern-based
    #[inline]
    pub(in crate::infrastructure::engine) fn process(
        &mut self,
        key: u16,
        caps: bool,
        shift: bool,
    ) -> Result {
        let method = match self.pre_transform(key, caps, shift) {
            PreTransformOutcome::Complete(result) => return result,
            PreTransformOutcome::Continue(method) => method,
        };
        if let Some(result) = self.modifier_routing(key, caps, shift, method) {
            return result;
        }
        self.post_transform(key, caps, shift)
    }
}
