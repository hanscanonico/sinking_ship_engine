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
    printed(mark).then(|| mark.to_ascii_uppercase())
}

#[cfg(any(windows, target_os = "macos"))]
fn printed(mark: char) -> bool {
    !mark.is_control() && !mark.is_whitespace()
}

/// None off the window's thread too: the system answers no other.
#[cfg(target_os = "macos")]
pub fn key_mark(key: KeyCode) -> Option<char> {
    use crate::mac::Held;
    use std::ffi::c_void;
    use winit::platform::scancode::PhysicalKeyExtScancode;

    const DISPLAYED: u16 = 3;
    const NO_DEAD_KEYS: u32 = 1;

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: *const c_void;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *const c_void;
        fn TISGetInputSourceProperty(source: *const c_void, key: *const c_void) -> *const c_void;
        fn LMGetKbdType() -> u8;
        fn UCKeyTranslate(
            layout: *const u8,
            key: u16,
            action: u16,
            modifiers: u32,
            keyboard: u32,
            options: u32,
            dead: *mut u32,
            most: usize,
            written: *mut usize,
            text: *mut u16,
        ) -> i32;
    }
    extern "C" {
        fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
        fn pthread_main_np() -> i32;
    }

    let code = u16::try_from(key.to_scancode()?).ok()?;
    // SAFETY: no arguments; it only tells the thread it is called on.
    if unsafe { pthread_main_np() } == 0 {
        return None;
    }
    // SAFETY: on the main thread, as it must be.
    let source = unsafe { TISCopyCurrentKeyboardLayoutInputSource() };
    // SAFETY: just copied.
    let source = unsafe { Held::new(source) }?;
    // SAFETY: a constant of the system's, set before the game starts.
    let wanted = unsafe { kTISPropertyUnicodeKeyLayoutData };
    // SAFETY: `source` is held; what it gives lives as long.
    let layout = unsafe { TISGetInputSourceProperty(source.get(), wanted) };
    if layout.is_null() {
        return None;
    }
    // SAFETY: the layout is the system's data, held with `source`.
    let bytes = unsafe { CFDataGetBytePtr(layout) };
    // SAFETY: no arguments.
    let keyboard = u32::from(unsafe { LMGetKbdType() });
    let mut text = [0u16; 4];
    let mut written = 0;
    let mut dead = 0;
    // SAFETY: `bytes` is a keyboard's layout; `text` holds as many units as is said.
    let failed = unsafe {
        UCKeyTranslate(
            bytes,
            code,
            DISPLAYED,
            0,
            keyboard,
            NO_DEAD_KEYS,
            &raw mut dead,
            text.len(),
            &raw mut written,
            text.as_mut_ptr(),
        )
    };
    if failed != 0 {
        return None;
    }
    let units = text.into_iter().take(written);
    let mark = char::decode_utf16(units).next()?.ok()?;
    printed(mark).then(|| mark.to_uppercase().next().unwrap_or(mark))
}

#[cfg(not(any(windows, target_os = "macos")))]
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
