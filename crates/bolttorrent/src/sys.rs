//! A few Windows calls: message box for fatal errors, single instance, console for --headless.

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
        System::{
            Console::{ATTACH_PARENT_PROCESS, AttachConsole},
            Registry::{
                HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
                RegGetValueW,
            },
            Threading::CreateMutexW,
        },
        UI::HiDpi::GetDpiForWindow,
        UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
            HWND_BOTTOM, LWA_ALPHA, MB_ICONERROR, MB_OK, MessageBoxW, SW_SHOWNOACTIVATE,
            SWP_NOACTIVATE, SWP_NOMOVE, SetLayeredWindowAttributes, SetWindowLongPtrW,
            SetWindowPos, ShowWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TRANSPARENT,
        },
    };

    use std::sync::atomic::{AtomicBool, Ordering};

    static STOP: AtomicBool = AtomicBool::new(false);

    /// The main window of this process (GPUI gives no handle before it is created; the title
    /// is set at creation).
    unsafe fn is_own_window(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != std::process::id() {
                return false;
            }
            let mut title = [0u16; 128];
            let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            String::from_utf16_lossy(&title[..n.max(0) as usize]).contains("BoltTorrent")
        }
    }

    /// Runs `found` on our window from a background thread, polling until it exists.
    fn when_window_exists(
        found: unsafe extern "system" fn(windows_sys::Win32::Foundation::HWND, isize) -> i32,
        done: &'static AtomicBool,
        tries: u32,
        every: std::time::Duration,
    ) {
        std::thread::spawn(move || {
            for _ in 0..tries {
                unsafe {
                    EnumWindows(Some(found), 0);
                }
                if done.load(Ordering::SeqCst) {
                    return;
                }
                std::thread::sleep(every);
            }
        });
    }

    unsafe extern "system" fn each_window(
        hwnd: windows_sys::Win32::Foundation::HWND,
        _: isize,
    ) -> i32 {
        unsafe {
            if !is_own_window(hwnd) {
                return 1;
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let wanted =
                (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
            if ex & wanted != wanted {
                // Fully transparent, click-through, no taskbar button, never activated:
                // the window renders (so it can be photographed) but nobody can see or touch it.
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | wanted);
                SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
                // A window created hidden gets Windows' default size (3/4 of the screen), not the
                // one the UI asked for: set the size of the normal window (1180x780 logical).
                let dpi = GetDpiForWindow(hwnd).max(96) as i32;
                SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    1180 * dpi / 96,
                    780 * dpi / 96,
                    SWP_NOMOVE | SWP_NOACTIVATE,
                );
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                STOP.store(true, Ordering::SeqCst);
            }
            1
        }
    }

    /// For `--offscreen`: the window is created hidden by the UI; this thread makes it invisible
    /// to the user *before* it is shown, then shows it so that it can be rendered and captured.
    pub fn show_own_window_invisibly() {
        when_window_exists(
            each_window,
            &STOP,
            7500,
            std::time::Duration::from_millis(2),
        );
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Reads a registry value of the given type into `buf`; returns the number of bytes read.
    fn reg_read(root: HKEY, key: &str, value: &str, kind: u32, buf: &mut [u8]) -> Option<usize> {
        let (k, v) = (wide(key), wide(value));
        let mut len = buf.len() as u32;
        let status = unsafe {
            RegGetValueW(
                root,
                k.as_ptr(),
                v.as_ptr(),
                kind,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        };
        (status == 0).then_some(len as usize)
    }

    /// Windows build number, e.g. 22631; 0 when it cannot be read.
    pub fn windows_build() -> u32 {
        let mut buf = [0u8; 64];
        let Some(n) = reg_read(
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            "CurrentBuildNumber",
            RRF_RT_REG_SZ,
            &mut buf,
        ) else {
            return 0;
        };
        let units: Vec<u16> = buf[..n]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .take_while(|&u| u != 0)
            .collect();
        String::from_utf16_lossy(&units).trim().parse().unwrap_or(0)
    }

    /// The accent palette Windows derives from the user's accent colour: Light3, Light2, Light1,
    /// Accent, Dark1, Dark2, Dark3 as 0xRRGGBB. WinUI 3 apps paint with these.
    pub fn accent_palette() -> Option<[u32; 7]> {
        let mut buf = [0u8; 32];
        let n = reg_read(
            HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent",
            "AccentPalette",
            RRF_RT_REG_BINARY,
            &mut buf,
        )?;
        if n < 28 {
            return None;
        }
        let mut out = [0u32; 7];
        for (i, c) in buf.as_chunks::<4>().0.iter().take(7).enumerate() {
            out[i] = (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
        }
        Some(out)
    }

    unsafe extern "system" fn round_corners(
        hwnd: windows_sys::Win32::Foundation::HWND,
        _: isize,
    ) -> i32 {
        unsafe {
            if is_own_window(hwnd) {
                let pref: i32 = DWMWCP_ROUND;
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    (&pref as *const i32).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
                CORNERS_DONE.store(true, Ordering::SeqCst);
            }
            1
        }
    }

    static CORNERS_DONE: AtomicBool = AtomicBool::new(false);

    /// Asks Windows 11 for the 8 px rounded corners of top-level windows once the window exists
    /// (a window with a client-drawn title bar does not always get them by default).
    pub fn round_own_window_corners() {
        when_window_exists(
            round_corners,
            &CORNERS_DONE,
            500,
            std::time::Duration::from_millis(20),
        );
    }

    pub fn fatal(text: &str) {
        let (t, c) = (wide(text), wide("BoltTorrent"));
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                t.as_ptr(),
                c.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }

    /// Lets `println!` reach the terminal this program was started from (release builds have
    /// no console of their own).
    pub fn attach_console() {
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }

    /// Returns false when another instance with the same key already runs.
    pub fn single_instance(key: &str) -> bool {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in key.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        let name = wide(&format!("Local\\bolttorrent-{h:016x}"));
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            // The handle stays open until the process ends: that is the lock. No handle at all: the
            // other one runs as administrator and does not share it, so this one is not alone.
            !handle.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn fatal(text: &str) {
        eprintln!("{text}");
    }
    pub fn attach_console() {}
    pub fn show_own_window_invisibly() {}
    pub fn windows_build() -> u32 {
        0
    }
    pub fn accent_palette() -> Option<[u32; 7]> {
        None
    }
    pub fn round_own_window_corners() {}
    pub fn single_instance(_key: &str) -> bool {
        true
    }
}

pub use imp::*;

#[cfg(all(test, windows))]
mod tests {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        Security::{
            ACL, ACL_REVISION, InitializeAcl, InitializeSecurityDescriptor, SECURITY_ATTRIBUTES,
            SECURITY_DESCRIPTOR, SetSecurityDescriptorDacl,
        },
        System::Threading::CreateMutexW,
    };

    /// A BoltTorrent that runs as administrator holds a lock this one may not even open.
    #[test]
    fn a_lock_that_may_not_be_opened_is_held_by_another() {
        let key = format!("denied-{}", std::process::id());
        let mut h: u64 = 0xcbf29ce484222325;
        for b in key.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        let wide: Vec<u16> = format!("Local\\bolttorrent-{h:016x}\0").encode_utf16().collect();
        unsafe {
            let mut acl: ACL = std::mem::zeroed();
            let mut sd: SECURITY_DESCRIPTOR = std::mem::zeroed();
            let sd_ptr = (&raw mut sd).cast();
            // an access list with nobody on it
            assert_ne!(InitializeAcl(&mut acl, size_of::<ACL>() as u32, ACL_REVISION), 0);
            assert_ne!(InitializeSecurityDescriptor(sd_ptr, 1), 0);
            assert_ne!(SetSecurityDescriptorDacl(sd_ptr, 1, &acl, 0), 0);
            let attributes = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd_ptr,
                bInheritHandle: 0,
            };
            let held = CreateMutexW(&attributes, 0, wide.as_ptr());
            assert!(!held.is_null());
            assert!(!super::single_instance(&key));
            CloseHandle(held);
        }
        assert!(super::single_instance(&key), "free again");
    }
}
