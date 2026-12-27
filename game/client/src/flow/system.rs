//! The player's folders, clock and language, as the system has them.

use std::path::{Path, PathBuf};

/// In the settings folder.
pub const REPLAYS_FOLDER: &str = "replays";

pub fn stamp_now() -> shell::replays::Stamp {
    shell::replays::Stamp::of_unix(shell::replays::unix_now(), utc_offset_seconds())
}

/// For replays' names, in the player's own time; UTC off Windows.
pub fn utc_offset_seconds() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            fields: [u16; 8],
        }
        #[repr(C)]
        struct TimeZoneInformation {
            bias: i32,
            standard_name: [u16; 32],
            standard_date: SystemTime,
            standard_bias: i32,
            daylight_name: [u16; 32],
            daylight_date: SystemTime,
            daylight_bias: i32,
        }
        extern "system" {
            fn GetTimeZoneInformation(info: *mut TimeZoneInformation) -> u32;
        }
        let mut info = TimeZoneInformation {
            bias: 0,
            standard_name: [0; 32],
            standard_date: SystemTime { fields: [0; 8] },
            standard_bias: 0,
            daylight_name: [0; 32],
            daylight_date: SystemTime { fields: [0; 8] },
            daylight_bias: 0,
        };
        // SAFETY: laid out as Windows' TIME_ZONE_INFORMATION, which the call only fills in.
        let zone = unsafe { GetTimeZoneInformation(&mut info) };
        let bias = match zone {
            1 => info.bias + info.standard_bias,
            2 => info.bias + info.daylight_bias,
            0 => info.bias,
            _ => 0,
        };
        // UTC = local + bias, in minutes.
        -i64::from(bias) * 60
    }
    #[cfg(not(windows))]
    {
        0
    }
}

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

fn desktop() -> Option<PathBuf> {
    // OneDrive's backup moves the desktop out of the profile.
    ["USERPROFILE", "OneDrive", "HOME"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|home| PathBuf::from(home).join("Desktop"))
        .find(|desk| desk.is_dir())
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
