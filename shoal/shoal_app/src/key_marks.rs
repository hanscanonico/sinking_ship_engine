//! What the keyboard in use prints on a key: a [`KeyCode`] says where it lies, by its US name.

use winit::keyboard::KeyCode;

/// None where the system does not say, or the key types nothing.
#[cfg(windows)]
pub fn key_mark(key: KeyCode) -> Option<char> {
    use winit::platform::scancode::PhysicalKeyExtScancode;

    const SCAN_TO_KEY: u32 = 3;
    const KEY_TO_CHAR: u32 = 2;
    /// Set beside a dead key's accent.
    const DEAD: u32 = 1 << 31;

    #[link(name = "user32")]
    extern "system" {
        fn GetKeyboardLayout(thread: u32) -> isize;
        fn MapVirtualKeyExW(code: u32, kind: u32, layout: isize) -> u32;
    }
    let scan = key.to_scancode()?;
    // SAFETY: a plain value in and out; 0 is the calling thread.
    let layout = unsafe { GetKeyboardLayout(0) };
    // SAFETY: plain values in and out, the layout as the system just gave it.
    let mapped = |code, kind| unsafe { MapVirtualKeyExW(code, kind, layout) };
    let said = mapped(mapped(scan, SCAN_TO_KEY), KEY_TO_CHAR);
    let mark = char::from_u32(said & !DEAD)?;
    let printed = !mark.is_control() && !mark.is_whitespace();
    printed.then(|| mark.to_ascii_uppercase())
}

#[cfg(not(windows))]
pub fn key_mark(_key: KeyCode) -> Option<char> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_letter_keys_print_a_letter_each_and_the_others_none() {
        let keys = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD];
        let marks: std::collections::BTreeSet<_> = keys.into_iter().map(key_mark).collect();
        assert_eq!(marks.len(), keys.len(), "{marks:?}");
        assert!(!marks.contains(&None), "{marks:?}");
        for key in [KeyCode::Space, KeyCode::Escape, KeyCode::ShiftLeft] {
            assert_eq!(key_mark(key), None, "{key:?}");
        }
    }
}
