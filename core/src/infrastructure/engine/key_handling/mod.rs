//! Key-event dispatch and processing phases for the engine.

mod dispatch;
mod modifier_routing;
mod on_key_ext;
mod post_transform;
mod pre_transform;
mod process;

use super::Result;
use crate::data::keys;
use crate::input::Method;

/// Fixed-capacity ASCII buffer for sentence-boundary context (US4).
///
/// Replaces `String` to avoid heap allocation in the DOT key handler.
/// The longest abbreviation entry is 7 bytes ("pgsts."), and the accumulated
/// context across multiple dots is always within this bound.
/// 32-byte capacity is a safe upper limit for any conceivable abbreviation.
#[derive(Clone, Copy, Default)]
pub(super) struct AbbrevBuf {
    data: [u8; 32],
    len: u8,
}

impl AbbrevBuf {
    #[inline]
    pub(super) fn clear(&mut self) {
        self.len = 0;
    }

    #[inline]
    pub(super) fn as_str(&self) -> &str {
        // SAFETY: `data[..len]` is populated exclusively by `push_str` / `push_byte`
        // which only accept ASCII bytes produced by `key_to_char`.
        unsafe { core::str::from_utf8_unchecked(&self.data[..self.len as usize]) }
    }

    #[inline]
    pub(super) fn push_byte(&mut self, b: u8) {
        if self.len < 32 {
            self.data[self.len as usize] = b;
            self.len += 1;
        }
    }
}

enum PreTransformOutcome {
    Complete(Result),
    Continue(&'static dyn Method),
}

/// Check if a break key is neutral with respect to pending sentence capitalization.
#[inline]
pub(super) fn is_neutral_key(key: u16, shift: bool) -> bool {
    key == keys::QUOTE
        || key == keys::LBRACKET
        || key == keys::RBRACKET
        || (shift && key == keys::N9)
        || (shift && key == keys::N0)
        || key == keys::LEFT
        || key == keys::RIGHT
        || key == keys::UP
        || key == keys::DOWN
        || key == keys::TAB
        || key == keys::ESC
}

#[cfg(test)]
mod tests {
    use crate::infrastructure::engine::Engine;
    use crate::utils::{raw_mode, telex};

    // Raw mode test cases: typing prefix (@, #, :, /) at start skips Vietnamese transforms
    // Like JOKey's feature: @gox → @gox (NOT @gõ)
    const RAW_MODE_PREFIX: &[(&str, &str)] = &[
        ("@gox", "@gox"),         // @ prefix: "gox" stays raw
        ("@text", "@text"),       // @ prefix: "text" stays raw
        ("#hashtag", "#hashtag"), // # prefix
        (":smile:", ":smile:"),   // : prefix (emoji shortcut)
        ("/command", "/command"), // / prefix (slash command)
    ];

    // Normal mode (without prefix): Vietnamese transforms apply
    const RAW_MODE_NORMAL: &[(&str, &str)] = &[
        ("gox", "gõ"),      // Without prefix: "gox" → "gõ"
        ("vieejt", "việt"), // Normal Vietnamese typing
    ];

    #[test]
    #[ignore] // TEMP DISABLED: raw mode prefix detection
    fn test_raw_mode_prefix() {
        raw_mode(RAW_MODE_PREFIX);
    }

    #[test]
    fn test_raw_mode_normal() {
        // Without prefix, Vietnamese transforms should still apply
        telex(RAW_MODE_NORMAL);
    }

    #[test]
    fn test_on_key_with_char_special_shortcut() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.shortcuts_mut().add(Shortcut::immediate("√√", "✅"));

        let r1 = e.on_key_with_char(crate::data::keys::V, false, false, false, Some('√'));
        assert_eq!(r1.action, 0, "first √ should be action=None");
        assert!(!r1.key_consumed(), "first √ should not consume key");

        let r2 = e.on_key_with_char(crate::data::keys::V, false, false, false, Some('√'));
        assert_eq!(
            r2.action, 1,
            "second √ should trigger shortcut (action=Send)"
        );
        assert_eq!(r2.backspace, 1, "should backspace 1");
        assert!(r2.key_consumed(), "trigger key should be consumed");
        let out: String = (0..r2.count as usize)
            .filter_map(|i| unsafe { char::from_u32(*r2.chars.offset(i as isize)) })
            .collect();
        assert_eq!(out, "✅");
    }

    #[test]
    fn test_on_key_with_char_suffix_match() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.shortcuts_mut().add(Shortcut::immediate("√√", "✅"));

        let r1 = e.on_key_with_char(crate::data::keys::X, false, false, false, Some('≈'));
        assert_eq!(r1.action, 0);

        let r2 = e.on_key_with_char(crate::data::keys::V, false, false, false, Some('√'));
        assert_eq!(r2.action, 0);

        let r3 = e.on_key_with_char(crate::data::keys::V, false, false, false, Some('√'));
        assert_eq!(r3.action, 1);
        assert_eq!(r3.backspace, 1);
        assert!(r3.key_consumed());
        let out: String = (0..r3.count as usize)
            .filter_map(|i| unsafe { char::from_u32(*r3.chars.offset(i as isize)) })
            .collect();
        assert_eq!(out, "✅");
    }

    #[test]
    fn test_break_char_immediate_shortcut() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.shortcuts_mut().add(Shortcut::immediate("->", "→"));

        let r1 = e.on_key_ext(crate::data::keys::MINUS, false, false, false);
        assert_eq!(r1.action, 0, "- should pass through (action=None)");

        // Shift+. = >
        let r2 = e.on_key_ext(crate::data::keys::DOT, false, false, true);
        assert_eq!(r2.action, 1, "-> should trigger shortcut");
        assert_eq!(r2.backspace, 1, "backspace 1 to remove -");
        assert!(r2.key_consumed(), "> should be consumed by shortcut");
        let out: String = (0..r2.count as usize)
            .filter_map(|i| unsafe { char::from_u32(*r2.chars.offset(i as isize)) })
            .collect();
        assert_eq!(out, "→");
    }

    #[test]
    fn test_immediate_shortcut_works_when_ime_disabled() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.set_enabled(false);
        e.shortcuts_mut().add(Shortcut::immediate("->", "→"));

        // Type "-"
        e.on_key_ext(crate::data::keys::MINUS, false, false, false);

        // Type ">" (Shift+DOT) — shortcut should fire even though IME is disabled
        let r = e.on_key_ext(crate::data::keys::DOT, false, false, true);
        assert_eq!(
            r.action, 1,
            "immediate shortcut should fire when IME disabled"
        );
        assert!(r.key_consumed());
    }

    #[test]
    fn test_break_char_shortcut_after_word_commit() {
        use crate::features::shortcut::Shortcut;

        let mut e = Engine::new();
        e.shortcuts_mut().add(Shortcut::immediate("->", "→"));

        for key in [
            crate::data::keys::A,
            crate::data::keys::B,
            crate::data::keys::C,
        ] {
            e.on_key_ext(key, false, false, false);
        }

        let r1 = e.on_key_ext(crate::data::keys::MINUS, false, false, false);
        assert_eq!(r1.action, 0);

        let r2 = e.on_key_ext(crate::data::keys::DOT, false, false, true);
        assert_eq!(r2.action, 1);
        assert_eq!(r2.backspace, 1);
        assert!(r2.key_consumed());
    }
}
