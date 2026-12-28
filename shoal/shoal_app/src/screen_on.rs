//! The screen kept on while a game is played: Windows counts no pad's press as someone being there.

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

#[cfg(not(windows))]
fn tell(_on: bool) {}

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
