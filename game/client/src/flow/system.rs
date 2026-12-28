//! The player's folders, clock and language, as the system has them.

use std::path::{Path, PathBuf};

/// In the settings folder.
pub const REPLAYS_FOLDER: &str = "replays";

/// In the settings folder, where there is no desktop or the settings are a playtest's.
pub const PHOTOS_FOLDER: &str = "photos";

pub(super) fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// Named by when, to the millisecond: two in a second are two files, sorted as taken.
pub(super) fn photo_name(unix_ms: i64, offset_seconds: i64) -> String {
    let at = shell::replays::Stamp::of_unix(unix_ms.div_euclid(1000), offset_seconds);
    format!(
        "last-one-dry_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}.png",
        at.year,
        at.month,
        at.day,
        at.hour,
        at.minute,
        at.second,
        unix_ms.rem_euclid(1000)
    )
}

/// The player's photos go on their desktop; a playtest's stay in its own folder.
pub fn photos_folder(settings: &Path) -> PathBuf {
    let in_settings = settings.join(PHOTOS_FOLDER);
    if settings != settings_folder() {
        return in_settings;
    }
    desktop().unwrap_or(in_settings)
}

/// As Windows has it: OneDrive's backup moves it, and may name it in the player's language.
#[cfg(windows)]
fn desktop() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;

    const DESKTOP_DIRECTORY: i32 = 0x10;
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetFolderPathW(
            window: isize,
            folder: i32,
            token: isize,
            flags: u32,
            path: *mut u16,
        ) -> i32;
    }
    let mut path = [0u16; 260];
    // SAFETY: the buffer holds MAX_PATH (260) UTF-16 units, as the call asks; no window, no token.
    let failed = unsafe { SHGetFolderPathW(0, DESKTOP_DIRECTORY, 0, 0, path.as_mut_ptr()) };
    let len = path.iter().position(|unit| *unit == 0)?;
    let desk = PathBuf::from(std::ffi::OsString::from_wide(&path[..len]));
    (failed == 0 && desk.is_dir()).then_some(desk)
}

#[cfg(not(windows))]
fn desktop() -> Option<PathBuf> {
    let desk = PathBuf::from(std::env::var_os("HOME")?).join("Desktop");
    desk.is_dir().then_some(desk)
}

pub fn settings_folder() -> PathBuf {
    let per_user = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    match per_user {
        Some(folder) if !folder.as_os_str().is_empty() => folder.join("LastOneDry"),
        _ => std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_default()
            .join("saves"),
    }
}

pub fn credits_register() -> PathBuf {
    crate::asset_path("CREDITS.md")
}

/// As a code (`fr-FR`), or "" where the system says none.
pub fn system_language() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultLocaleName(name: *mut u16, size: i32) -> i32;
        }
        let mut name = [0u16; 85];
        // SAFETY: the buffer holds LOCALE_NAME_MAX_LENGTH (85) UTF-16 units, as the call asks.
        let written = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        let len = usize::try_from(written).unwrap_or(0).saturating_sub(1);
        String::from_utf16_lossy(&name[..len.min(name.len())])
    }
    #[cfg(not(windows))]
    {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|value| !value.is_empty())
            .unwrap_or_default()
    }
}
