//! The time where the player is.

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
