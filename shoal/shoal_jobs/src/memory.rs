/// What the system can still give out, page file and all; None where it is not asked.
pub fn memory_left() -> Option<u64> {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct MemoryStatus {
            length: u32,
            load: u32,
            physical: [u64; 2],
            page_file: u64,
            page_file_left: u64,
            address_space: [u64; 3],
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
        }
        let mut status = MemoryStatus {
            length: std::mem::size_of::<MemoryStatus>() as u32,
            ..Default::default()
        };
        // SAFETY: `status` is laid out as MEMORYSTATUSEX, its length given, and outlives the call.
        let read = unsafe { GlobalMemoryStatusEx(&raw mut status) };
        (read != 0).then_some(status.page_file_left)
    }
    #[cfg(not(windows))]
    None
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn the_memory_left_is_read() {
        let left = super::memory_left().expect("Windows says");
        assert!((1 << 20..1 << 50).contains(&left), "{left}");
    }
}
