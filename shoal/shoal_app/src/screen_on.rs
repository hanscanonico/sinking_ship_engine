//! The screen kept on while a game is played: a pad's press is not counted as someone being there.

#[derive(Debug, Default)]
pub struct ScreenOn {
    kept: bool,
}

impl ScreenOn {
    /// From the window's thread alone: the system keeps it on by thread.
    pub fn keep(&mut self, on: bool) {
        if on != self.kept {
            self.kept = on;
            tell(on);
        }
    }
}

/// The system lets go of it by itself as the thread ends.
#[cfg(windows)]
fn tell(on: bool) {
    const CONTINUOUS: u32 = 0x8000_0000;
    const SYSTEM_REQUIRED: u32 = 1;
    const DISPLAY_REQUIRED: u32 = 2;
    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    let asked = if on {
        SYSTEM_REQUIRED | DISPLAY_REQUIRED
    } else {
        0
    };
    // SAFETY: a plain value in and out.
    let was = unsafe { SetThreadExecutionState(CONTINUOUS | asked) };
    if was == 0 {
        eprintln!("shoal: the system would not keep the screen on");
    }
}

/// The system lets go of it by itself as the game ends.
#[cfg(target_os = "macos")]
fn tell(on: bool) {
    use crate::mac::Held;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, Ordering};

    const ON: u32 = 255;
    /// What the system knows our asking by; 0 for none.
    static ASKED: AtomicU32 = AtomicU32::new(0);

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOPMAssertionCreateWithName(
            kind: *const c_void,
            level: u32,
            reason: *const c_void,
            id: *mut u32,
        ) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }

    let was = ASKED.swap(0, Ordering::Relaxed);
    if was != 0 {
        // SAFETY: a number the system gave, released once: ours was swapped for 0.
        unsafe { IOPMAssertionRelease(was) };
    }
    if !on {
        return;
    }
    let mut id = 0;
    let words = [c"PreventUserIdleDisplaySleep", c"a match is played"].map(Held::text);
    if let [Some(kind), Some(reason)] = &words {
        // SAFETY: both strings are held, and `id` outlives the call.
        unsafe { IOPMAssertionCreateWithName(kind.get(), ON, reason.get(), &raw mut id) };
    }
    if id == 0 {
        eprintln!("shoal: the system would not keep the screen on");
    }
    ASKED.store(id, Ordering::Relaxed);
}

#[cfg(target_family = "wasm")]
use crate::page::screen_on as tell;

#[cfg(not(any(windows, target_os = "macos", target_family = "wasm")))]
fn tell(_on: bool) {}

#[cfg(all(test, target_os = "macos"))]
mod mac_tests {
    use super::*;

    fn asked() -> bool {
        let ours = format!("pid {}(", std::process::id());
        let told = std::process::Command::new("pmset")
            .args(["-g", "assertions"])
            .output()
            .expect("pmset is on every Mac");
        String::from_utf8_lossy(&told.stdout)
            .lines()
            .any(|line| line.contains(&ours) && line.contains("PreventUserIdleDisplaySleep"))
    }

    #[test]
    fn the_system_is_asked_to_keep_the_screen_on_and_then_not() {
        let mut screen = ScreenOn::default();
        assert!(!asked());
        screen.keep(true);
        assert!(asked());
        screen.keep(false);
        assert!(!asked());
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }

    /// What this thread asks of the system; asked for again, it is given back as it was.
    fn asked() -> u32 {
        // SAFETY: a plain value in and out.
        let was = unsafe { SetThreadExecutionState(0x8000_0000) };
        // SAFETY: as above.
        unsafe { SetThreadExecutionState(was) };
        was & 3
    }

    #[test]
    fn the_system_is_asked_to_keep_the_screen_on_and_then_not() {
        let mut screen = ScreenOn::default();
        assert_eq!(asked(), 0);
        screen.keep(true);
        assert_eq!(asked(), 3, "the machine awake and its screen on");
        screen.keep(false);
        assert_eq!(asked(), 0);
    }
}
