//! What the program has let go of goes back to the system.
//!
//! A start reads thousands of .torrent files and checks them, and lets go of nearly all of it; a busy hour does the same
//! with its peers. The heap keeps such pages for the next time, for as long as the program runs.

/// Gives back the pages nothing is on any more. It takes less than a millisecond, and the heap waits meanwhile: for when
/// much has been let go of, and for now and then.
pub fn give_back() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Memory::{HeapOptimizeResources, HeapSetInformation};
        /// `HEAP_OPTIMIZE_RESOURCES_INFORMATION`.
        #[repr(C)]
        struct Optimize {
            version: u32,
            flags: u32,
        }
        let how = Optimize { version: 1, flags: 0 };
        // SAFETY: null stands for every heap of the program, and the structure lives through the call.
        unsafe {
            HeapSetInformation(std::ptr::null_mut(), HeapOptimizeResources, (&raw const how).cast(), size_of::<Optimize>());
        }
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: it takes the locks of the heap by itself.
    unsafe {
        libc::malloc_trim(0);
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: null stands for every zone, 0 for as much as there is.
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
}
