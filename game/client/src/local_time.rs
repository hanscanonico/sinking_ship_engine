//! The time where the player is.

pub fn stamp_now() -> shell::replays::Stamp {
    shell::replays::Stamp::of_unix(shell::replays::unix_now(), utc_offset_seconds())
}

/// For replays' names, in the player's own time; UTC on Linux.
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
    #[cfg(target_os = "macos")]
    {
        #[repr(C)]
        struct Local {
            fields: [i32; 9],
            offset: i64,
            zone: *const std::ffi::c_char,
        }
        extern "C" {
            fn localtime_r(at: *const i64, into: *mut Local) -> *mut Local;
        }
        let now = shell::replays::unix_now();
        let mut local = Local {
            fields: [0; 9],
            offset: 0,
            zone: std::ptr::null(),
        };
        // SAFETY: laid out as the system's `struct tm`, which the call only fills in.
        unsafe { localtime_r(&raw const now, &raw mut local) };
        local.offset
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        0
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn the_offset_is_the_one_the_system_tells() {
        let told = std::process::Command::new("date").arg("+%z").output();
        let told = String::from_utf8(told.expect("a Mac has date").stdout).unwrap();
        let told: i64 = told.trim().parse().unwrap();
        let seconds = (told / 100 * 60 + told % 100) * 60;
        assert_eq!(super::utc_offset_seconds(), seconds);
    }
}
