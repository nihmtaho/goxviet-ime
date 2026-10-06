use super::super::Result;
use crate::data::keys;

use crate::infrastructure::engine::state::EngineState;

impl EngineState {
    pub(super) fn post_transform(&mut self, key: u16, caps: bool, shift: bool) -> Result {
        // Note: is_english_word check moved to earlier (before modifiers) to prevent
        // Vietnamese transforms on English words like "user" from [u,s,s,e,r]

        // 5. In Telex: "w" as vowel "ư" when valid Vietnamese context
        // Examples: "w" → "ư", "nhw" → "như", but "kw" → "kw" (invalid)
        if self.method == 0 && key == keys::W {
            if let Some(result) = self.try_w_as_vowel(caps) {
                return result;
            }
        }

        // Not a modifier - normal letter
        self.handle_normal_letter(key, caps, shift)
    }
}
