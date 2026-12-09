//
//  KeyboardEngine.swift
//  GoxViet
//
//  Engine seam used by InputManager (Phase 3, Task 5, Step 5).
//  Mirrors today's ime_*_v2 key-path calls; the production impl delegates
//  to the kept global v2 API. RustBridgeV2.swift is untouched.
//

/// Key-processing + buffer surface InputManager exercises per keystroke.
protocol KeyboardEngine {
    func processKey(_ keyCode: UInt16, caps: Bool, ctrl: Bool) -> (text: String, backspace: Int, consumed: Bool)
    func processKeyExt(_ keyCode: UInt16, caps: Bool, ctrl: Bool, shift: Bool) -> (text: String, backspace: Int, consumed: Bool, keyConsumed: Bool)
    func clearBuffer()
    func clearAll()
}

/// Production engine: thin delegation to the global v2 API (no logic here).
struct DefaultKeyboardEngine: KeyboardEngine {
    func processKey(_ keyCode: UInt16, caps: Bool, ctrl: Bool) -> (text: String, backspace: Int, consumed: Bool) {
        ime_key_v2(keyCode, caps, ctrl)
    }

    func processKeyExt(_ keyCode: UInt16, caps: Bool, ctrl: Bool, shift: Bool) -> (text: String, backspace: Int, consumed: Bool, keyConsumed: Bool) {
        ime_key_ext_v2(keyCode, caps, ctrl, shift)
    }

    func clearBuffer() {
        ime_clear_v2()
    }

    func clearAll() {
        ime_clear_all_v2()
    }
}
