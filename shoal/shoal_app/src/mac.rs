//! What the game asks CoreFoundation for: objects held till dropped, and text each way.

use std::ffi::{c_char, c_void, CStr};

const UTF8: u32 = 0x0800_0100;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(object: *const c_void);
    fn CFStringCreateWithCString(
        allocator: *const c_void,
        text: *const c_char,
        encoding: u32,
    ) -> *const c_void;
    fn CFStringGetCString(text: *const c_void, into: *mut c_char, size: isize, encoding: u32)
        -> u8;
    fn CFLocaleCopyPreferredLanguages() -> *const c_void;
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
}

/// An object of the system's that is ours to release.
pub(crate) struct Held(*const c_void);

impl Held {
    /// Safe for a null (None), or what a call named Create or Copy gave and nothing else holds.
    pub unsafe fn new(object: *const c_void) -> Option<Held> {
        (!object.is_null()).then_some(Held(object))
    }

    pub fn text(text: &CStr) -> Option<Held> {
        // SAFETY: the text ends in a zero and is copied.
        let made = unsafe { CFStringCreateWithCString(std::ptr::null(), text.as_ptr(), UTF8) };
        // SAFETY: just created.
        unsafe { Held::new(made) }
    }

    pub fn get(&self) -> *const c_void {
        self.0
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: ours, and released here alone.
        unsafe { CFRelease(self.0) };
    }
}

/// The first of System Settings' languages: a game opened from the Finder has no `LANG`.
pub fn first_language() -> Option<String> {
    // SAFETY: no arguments.
    let all = unsafe { CFLocaleCopyPreferredLanguages() };
    // SAFETY: just copied.
    let all = unsafe { Held::new(all) }?;
    // SAFETY: a list, held.
    if unsafe { CFArrayGetCount(all.get()) } == 0 {
        return None;
    }
    // SAFETY: it has a first, which lives as long as the list.
    let first = unsafe { CFArrayGetValueAtIndex(all.get(), 0) };
    let mut name = [0u8; 85];
    let into = name.as_mut_ptr().cast();
    // SAFETY: a list of strings alone; `name`'s own size is given.
    unsafe { CFStringGetCString(first, into, name.len() as isize, UTF8) };
    let name = CStr::from_bytes_until_nul(&name).ok()?.to_str().ok()?;
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_of_the_settings_languages_is_read() {
        let said = super::first_language().expect("every Mac has one");
        let letters = said.chars().take_while(char::is_ascii_lowercase).count();
        assert!((2..=3).contains(&letters), "{said}");
    }
}
