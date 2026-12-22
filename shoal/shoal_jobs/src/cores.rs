#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn SetPriorityClass(process: *mut std::ffi::c_void, class: u32) -> i32;
    fn SetProcessInformation(
        process: *mut std::ffi::c_void,
        class: i32,
        of: *const PowerThrottling,
        size: u32,
    ) -> i32;
}

#[cfg(windows)]
#[repr(C)]
struct PowerThrottling {
    version: u32,
    control: u32,
    state: u32,
}

/// Any core, but behind a game played by hand and whatever else is at normal priority.
pub fn give_way() {
    on_any_core();
    behind_others(true);
}

/// Whether what is at normal priority goes before this process, or beside it.
#[cfg_attr(
    not(windows),
    expect(unused_variables, reason = "only Windows is asked")
)]
pub fn behind_others(behind: bool) {
    #[cfg(windows)]
    {
        const NORMAL_PRIORITY_CLASS: u32 = 0x20;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
        let class = if behind {
            BELOW_NORMAL_PRIORITY_CLASS
        } else {
            NORMAL_PRIORITY_CLASS
        };
        // SAFETY: takes nothing; the pseudo-handle is always valid in this process, never closed.
        let process = unsafe { GetCurrentProcess() };
        // SAFETY: only changes this process's scheduling; a failure leaves it as it was.
        unsafe {
            SetPriorityClass(process, class);
        }
    }
}

/// Windows may keep a process with no window shown to its slow cores: not this one (ADR 0330).
pub fn on_any_core() {
    #[cfg(windows)]
    {
        const PROCESS_POWER_THROTTLING: i32 = 4;
        const EXECUTION_SPEED: u32 = 1;
        let unthrottled = PowerThrottling {
            version: 1,
            control: EXECUTION_SPEED,
            state: 0,
        };
        // SAFETY: takes nothing; the pseudo-handle is always valid in this process, never closed.
        let process = unsafe { GetCurrentProcess() };
        // SAFETY: `unthrottled` outlives the call, its size given; a failure leaves it as it was.
        unsafe {
            SetProcessInformation(
                process,
                PROCESS_POWER_THROTTLING,
                &raw const unthrottled,
                std::mem::size_of::<PowerThrottling>() as u32,
            );
        }
    }
}
