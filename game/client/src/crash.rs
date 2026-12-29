//! Panics written down as crash reports, and [`fatal`] for what is no bug (ADR 0058).

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

/// Version and commit (`build.rs`).
pub fn build() -> String {
    format!(
        "{} ({})",
        env!("CARGO_PKG_VERSION"),
        env!("LAST_ONE_DRY_COMMIT")
    )
}

thread_local! {
    /// Inside [`catching`]: a panic here is its catcher's to tell.
    static CATCHING: Cell<bool> = const { Cell::new(false) };
    static WRITTEN: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic with no message".into())
}

fn report_name(at: shell::replays::Stamp) -> String {
    format!(
        "crash-{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.txt",
        at.year, at.month, at.day, at.hour, at.minute, at.second
    )
}

fn write_report(folder: &Path, report: &str) -> Option<PathBuf> {
    shoal_os::fs::create_dir_all(folder).ok()?;
    let at = crate::local_time::stamp_now();
    let mut path = folder.join(report_name(at));
    // Two panics in one second (a thread's, then the window's): the second beside the first.
    for n in 2..100 {
        if !shoal_os::exists(&path) {
            break;
        }
        path = folder.join(report_name(at).replace(".txt", &format!("-{n}.txt")));
    }
    shoal_os::fs::write(&path, report).ok()?;
    Some(path)
}

/// `folder`: the settings folder.
pub fn install(folder: PathBuf) {
    std::panic::set_hook(Box::new(move |info| {
        let thread = shoal_os::thread::current();
        let thread = thread.name().unwrap_or("unnamed").to_string();
        let text = panic_text(info.payload());
        let place = info
            .location()
            .map_or_else(|| "an unknown place".into(), |l| l.to_string());
        let backtrace = std::backtrace::Backtrace::force_capture();
        let report = format!(
            "Last One Dry {}\n{} {}\n\nthread '{thread}' panicked at {place}:\n{text}\n\n{backtrace}\n",
            build(),
            std::env::consts::OS,
            std::env::consts::ARCH,
        );
        let written = write_report(&folder, &report);
        let named = written
            .as_ref()
            .map_or_else(|| "none written".into(), |p| p.display().to_string());
        log::error!("thread '{thread}' panicked at {place}: {text} (report: {named})");
        WRITTEN.with(|w| *w.borrow_mut() = written.clone());
        // In a browser no panic is caught, and none of its threads has a name.
        let ends = cfg!(target_family = "wasm") || thread == "main";
        if ends && !CATCHING.with(Cell::get) {
            tell(
                &format!(
                    "Last One Dry has crashed: {text}\n\nA report was written to\n{named}\n\
                     Please send it with what you were doing."
                ),
                true,
            );
        }
    }));
}

#[derive(Clone, Debug)]
pub struct Caught {
    pub text: String,
    pub report: Option<PathBuf>,
}

/// The hook writes the report but leaves the telling to the caller.
pub fn catching<T>(f: impl FnOnce() -> T) -> Result<T, Caught> {
    let was = CATCHING.with(|c| c.replace(true));
    WRITTEN.with(|w| w.borrow_mut().take());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    CATCHING.with(|c| c.set(was));
    result.map_err(|payload| Caught {
        text: panic_text(&*payload),
        report: WRITTEN.with(|w| w.borrow_mut().take()),
    })
}

/// A message box where there is no console (Windows, no `dev`), the page; else the log said it.
pub fn tell(text: &str, error: bool) {
    #[cfg(all(windows, not(feature = "dev")))]
    message_box(text, error);
    #[cfg(target_family = "wasm")]
    if error {
        shoal_app::web::over(text);
    }
    #[cfg(not(all(windows, not(feature = "dev"))))]
    let _ = (text, error);
}

/// Ends the run on what is no bug: logged, told, exit 1.
pub fn fatal(text: &str) -> ! {
    log::error!("{text}");
    tell(&format!("Last One Dry cannot go on:\n\n{text}"), true);
    std::process::exit(1)
}

#[cfg(all(windows, not(feature = "dev")))]
fn message_box(text: &str, error: bool) {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    const MB_ICONERROR: u32 = 0x10;
    const MB_ICONINFORMATION: u32 = 0x40;
    const MB_SETFOREGROUND: u32 = 0x1_0000;
    const MB_TOPMOST: u32 = 0x4_0000;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, caption) = (wide(text), wide("Last One Dry"));
    let icon = if error {
        MB_ICONERROR
    } else {
        MB_ICONINFORMATION
    };
    // SAFETY: both strings are NUL-terminated UTF-16 that outlive the call; no owner window.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            icon | MB_SETFOREGROUND | MB_TOPMOST,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_named_by_when_and_never_overwritten() {
        let at = shell::replays::Stamp::of_unix(1_765_022_400, 0);
        assert_eq!(report_name(at), "crash-2025-12-06_12-00-00.txt");
        let folder =
            std::env::temp_dir().join(format!("last_one_dry-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let first = write_report(&folder, "one").expect("written");
        let second = write_report(&folder, "two").expect("written");
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "one");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_panic_caught_says_what_it_said() {
        let caught = catching(|| -> i32 { panic!("the sea came in at {}", 3) }).unwrap_err();
        assert_eq!(caught.text, "the sea came in at 3");
        assert_eq!(catching(|| 7).unwrap(), 7);
    }
}
