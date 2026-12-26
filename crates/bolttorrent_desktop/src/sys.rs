//! System calls the window needs around GPUI: an invisible window for checks (`--offscreen`),
//! a picture of it (`--shot`), rounded corners, the Windows build (for Mica), one instance per
//! data folder, a console for messages and a box for fatal errors. What macOS and Linux do is
//! in `sys/mac.rs` and `sys/linux.rs`.

/// How a window takes another size (`fit_window`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub enum Grow {
    /// It comes up, in the middle of the screen the pointer is on.
    Open,
    /// Both ways from where it is.
    Middle,
    /// Upward: its foot, with the button under the pointer, stays.
    Foot,
    /// Out of everybody's sight, for a picture.
    Parked,
}

#[cfg(windows)]
mod imp {
    use std::{
        path::Path,
        sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    use anyhow::{Context as _, bail};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use super::Grow;
    use crate::views::update::light::Picture;
    use windows_sys::Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::{
            Dwm::{
                DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_TRANSITIONS_FORCEDISABLED,
                DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
                DwmGetWindowAttribute, DwmSetWindowAttribute,
            },
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
                ClientToScreen, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
                MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
                MonitorFromWindow, ReleaseDC, SelectObject,
            },
        },
        Storage::Xps::PrintWindow,
        System::{
            Console::{ATTACH_PARENT_PROCESS, AttachConsole},
            Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
            Threading::GetCurrentThreadId,
        },
        UI::{
            HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::ReleaseCapture,
            WindowsAndMessaging::{
                AllowSetForegroundWindow, EnumThreadWindows, GetForegroundWindow, GetWindowThreadProcessId, HWND_TOP,
                IsIconic, SetForegroundWindow, WS_MAXIMIZE,
                GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetCursorPos, GetWindowLongPtrW,
                GetWindowPlacement,
                GetWindowRect, IsWindow, IsWindowVisible, IsZoomed, SW_HIDE, SW_SHOW, SW_SHOWMAXIMIZED,
                SW_SHOWMINIMIZED, SW_SHOWMINNOACTIVE, SW_SHOWNA, SetWindowPlacement, ShowWindow, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
                HTCAPTION, HWND_BOTTOM, HWND_TOPMOST,
                LWA_ALPHA, MB_ICONERROR, MB_OK, MessageBoxW, PostMessageW, SC_MOVE,
                SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
                SetWindowLongPtrW, SetWindowPos, WM_SYSCOMMAND, WS_EX_LAYERED, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    };

    /// Where `--offscreen` parks the window: far outside every screen.
    const PARK: i32 = -32000;
    /// PW_RENDERFULLCONTENT: also captures windows drawn by the GPU (DirectComposition).
    const PW_RENDERFULLCONTENT: u32 = 2;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    // Keep an integer copy so PrintWindow can run off the UI thread.
    #[derive(Clone, Copy)]
    pub struct WindowTarget(usize);

    pub fn window_target(window: &gpui_kit::Window) -> Option<WindowTarget> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        Some(WindowTarget(handle.hwnd.get() as usize))
    }

    impl WindowTarget {
        fn hwnd(self) -> HWND {
            self.0 as HWND
        }

        /// The window of the BoltTorrent before this one.
        pub fn of(like: &crate::handover::Stood) -> Self {
            Self(like.hwnd as usize)
        }
    }

    /// The main window, for the tray's show and hide. Kept by its handle: its title changes
    /// («Show speed in title bar»), and other windows of the program have titles too.
    static MAIN: Kept = Kept(AtomicUsize::new(0));

    struct Kept(AtomicUsize);

    impl Kept {
        fn get(&self) -> Option<HWND> {
            let hwnd = self.0.load(Ordering::Relaxed) as HWND;
            (!hwnd.is_null() && unsafe { IsWindow(hwnd) } != 0).then_some(hwnd)
        }
    }

    pub fn set_main_window(target: WindowTarget) {
        MAIN.0.store(target.0, Ordering::Relaxed);
    }

    /// It is gone. Windows may give its handle to a window of anybody.
    pub fn forget_main_window() {
        MAIN.0.store(0, Ordering::Relaxed);
    }

    /// The main window started out of sight and was maximised when it was last used: the first
    /// time it is shown, it is shown so.
    static MAXIMIZED: AtomicBool = AtomicBool::new(false);

    pub fn opens_maximized(on: bool) {
        MAXIMIZED.store(on, Ordering::Relaxed);
    }

    /// Shows a window that is hidden, where it is, and maximised if it is to open so.
    pub fn show_hidden(hwnd: HWND) {
        let how = if MAXIMIZED.swap(false, Ordering::Relaxed) { SW_SHOWMAXIMIZED } else { SW_SHOW };
        unsafe { ShowWindow(hwnd, how) };
    }

    /// Shows a window that is hidden as a button in the taskbar alone; a press on it brings the
    /// window up where it is, or maximised if it is to open so.
    pub fn show_minimized(hwnd: HWND) {
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if MAXIMIZED.swap(false, Ordering::Relaxed) && unsafe { GetWindowPlacement(hwnd, &mut wp) } != 0 {
            wp.showCmd = SW_SHOWMINNOACTIVE as u32;
            wp.flags = WPF_RESTORETOMAXIMIZED;
            unsafe { SetWindowPlacement(hwnd, &wp) };
        } else {
            unsafe { ShowWindow(hwnd, SW_SHOWMINNOACTIVE) };
        }
    }

    /// The main window while it exists.
    pub fn main_window() -> Option<HWND> {
        MAIN.get()
    }

    /// The same, for a film of it.
    pub fn main_target() -> Option<WindowTarget> {
        main_window().map(|hwnd| WindowTarget(hwnd as usize))
    }

    /// The main window is in the tray: hidden, not merely minimised.
    pub fn main_in_tray() -> bool {
        main_window().is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd) } == 0)
    }

    /// Shows a window that was hidden, as it was and without giving it the focus, or hides it.
    pub fn set_window_shown(target: WindowTarget, shown: bool) {
        unsafe { ShowWindow(target.hwnd(), if shown { SW_SHOWNA } else { SW_HIDE }) };
    }

    // ---- the window of the BoltTorrent before this one, and of the one after it (`crate::handover`) ----

    use crate::handover::{How, Stood};

    /// How a window of `pid` stands now; None when it is gone.
    pub fn stands(hwnd: u64, pid: u32) -> Option<Stood> {
        let window = hwnd as usize as HWND;
        let (mut of, mut r) = (0, RECT::default());
        let there = unsafe {
            GetWindowThreadProcessId(window, &mut of) != 0 && of == pid && GetWindowRect(window, &mut r) != 0
        };
        there.then(|| Stood {
            hwnd,
            rect: [r.left, r.top, r.right, r.bottom],
            how: unsafe {
                if IsWindowVisible(window) == 0 {
                    How::Away
                } else if IsIconic(window) != 0 {
                    How::Minimized
                } else if IsZoomed(window) != 0 {
                    How::Maximized
                } else {
                    How::Normal
                }
            },
            front: unsafe { GetForegroundWindow() } == window,
        })
    }

    /// The same of this program's main window; None off screen, where it stands nowhere.
    pub fn main_stands() -> Option<Stood> {
        let window = main_window()?;
        let parked = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } & WS_EX_NOACTIVATE as isize != 0;
        stands(window as usize as u64, std::process::id()).filter(|_| !parked)
    }

    /// The next BoltTorrent may take the keys from this one, which has them.
    pub fn let_the_next_in_front() {
        const ASFW_ANY: u32 = u32::MAX;
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    }

    /// Hides every window of this thread, without the fading Windows does.
    pub fn hide_every_window() {
        unsafe extern "system" fn hide(hwnd: HWND, _: isize) -> i32 {
            if unsafe { IsWindowVisible(hwnd) } != 0 {
                no_fading(hwnd, true);
                unsafe { ShowWindow(hwnd, SW_HIDE) };
            }
            1
        }
        unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(hide), 0) };
    }

    fn no_fading(hwnd: HWND, off: bool) {
        let off = i32::from(off);
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                (&raw const off).cast(),
                std::mem::size_of::<i32>() as u32,
            )
        };
    }

    /// Shows a window that is still hidden where the one before it stands, as big as it, and right
    /// behind it (`behind`: it is there); nobody loses the keys. Without it: over everything if that one
    /// had the keys, else right behind the window that has them.
    pub fn stand_like(target: WindowTarget, like: &Stood, behind: bool) {
        let hwnd = target.hwnd();
        let after = if behind {
            like.hwnd as usize as HWND
        } else if like.front {
            HWND_TOP
        } else {
            unsafe { GetForegroundWindow() }
        };
        let [x, y, right, bottom] = like.rect;
        no_fading(hwnd, true);
        MAXIMIZED.store(false, Ordering::Relaxed);
        unsafe {
            if like.how == How::Maximized {
                // `ShowWindow` would maximise it too, and take the keys and come over everything at once.
                let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                SetWindowLongPtrW(hwnd, GWL_STYLE, style | WS_MAXIMIZE as isize);
            }
            let flags = SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW;
            SetWindowPos(hwnd, after, x, y, right - x, bottom - y, flags);
        }
    }

    /// The window stands for itself from now on; `front`: it takes the keys.
    pub fn stand_alone(target: WindowTarget, front: bool) {
        no_fading(target.hwnd(), false);
        if front && unsafe { GetForegroundWindow() } != target.hwnd() {
            unsafe { SetForegroundWindow(target.hwnd()) };
        }
    }

    pub fn frame_mini(target: WindowTarget) {
        // GPUI PopUp supplies TOOLWINDOW and TOPMOST. WS_POPUP removes the overlapped frame.
        unsafe { SetWindowLongPtrW(target.hwnd(), GWL_STYLE, WS_POPUP as isize) };
    }

    /// Make the hidden window transparent and untouchable before showing it outside the desktop.
    pub fn park_window(target: WindowTarget, (w, h): (f32, f32)) {
        let hwnd = target.hwnd();
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let wanted =
                (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | wanted);
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            let dpi = GetDpiForWindow(hwnd).max(96) as f32;
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                PARK,
                PARK,
                (w * dpi / 96.).round() as i32,
                (h * dpi / 96.).round() as i32,
                SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
    }

    pub fn show_mini(target: WindowTarget, (w, h): (f32, f32), position: Option<[i32; 2]>) {
        let hwnd = target.hwnd();
        unsafe {
            let [x, y] = position.unwrap_or([0, 0]);
            let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                tracing::warn!("Could not find a monitor for the mini window");
                return;
            }
            let mut dpi = GetDpiForWindow(hwnd).max(96);
            let mut dpi_y = dpi;
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
            let w = (w * dpi as f32 / 96.).round() as i32;
            let h = (h * dpi as f32 / 96.).round() as i32;
            let work = info.rcWork;
            let bounds = info.rcMonitor;
            let (x, y) = if position.is_some()
                && x >= bounds.left
                && x < bounds.right
                && y >= bounds.top
                && y < bounds.bottom
            {
                (
                    x.clamp(work.left, (work.right - w).max(work.left)),
                    y.clamp(work.top, (work.bottom - h).max(work.top)),
                )
            } else {
                (
                    work.left + (work.right - work.left - w).max(0) / 2,
                    work.top + (work.bottom - work.top - h).max(0) / 2,
                )
            };
            round_window_corners(target);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
    }

    /// The screen the pointer is on, by the number GPUI knows it by.
    pub fn pointer_display() -> Option<u64> {
        let mut at = POINT { x: 0, y: 0 };
        let known = unsafe { GetCursorPos(&mut at) } != 0;
        known.then(|| unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY) } as u64)
    }

    /// Gives the add dialog's own window (`views::add_window`) this room for what is in it. Its
    /// frame, which Windows keeps outside of what is seen, comes on top.
    pub fn fit_window(target: WindowTarget, (w, h): (f32, f32), how: Grow) {
        let hwnd = target.hwnd();
        unsafe {
            if how != Grow::Parked && IsZoomed(hwnd) != 0 {
                return;
            }
            let mut at = POINT { x: 0, y: 0 };
            let monitor = if how == Grow::Open && GetCursorPos(&mut at) != 0 {
                MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY)
            } else {
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
            };
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                tracing::warn!("Could not find a monitor for the add window");
                return;
            }
            let work = info.rcWork;
            if how == Grow::Open {
                // First over to its screen: on one of another scale Windows changes its size as it
                // comes there.
                let keep = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(hwnd, std::ptr::null_mut(), work.left, work.top, 0, 0, keep);
            }
            let (mut whole, mut inner) = (RECT::default(), RECT::default());
            GetWindowRect(hwnd, &mut whole);
            GetClientRect(hwnd, &mut inner);
            let (was_w, was_h) = (whole.right - whole.left, whole.bottom - whole.top);
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
            let w = (w * scale).round() as i32 + was_w - (inner.right - inner.left);
            let h = (h * scale).round() as i32 + was_h - (inner.bottom - inner.top);
            let (x, y) = match how {
                Grow::Parked => (PARK, PARK),
                Grow::Open => (
                    work.left + (work.right - work.left - w) / 2,
                    work.top + (work.bottom - work.top - h) / 2,
                ),
                Grow::Middle => (whole.left + (was_w - w) / 2, whole.top + (was_h - h) / 2),
                Grow::Foot => (whole.left + (was_w - w) / 2, whole.bottom - h),
            };
            let (x, y) = if how == Grow::Parked {
                (x, y)
            } else {
                (
                    x.min(work.right - w).max(work.left),
                    y.min(work.bottom - h).max(work.top),
                )
            };
            let show = if how == Grow::Open { SWP_SHOWWINDOW } else { 0 };
            let flags = SWP_NOZORDER | SWP_NOACTIVATE | show;
            SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, flags);
        }
    }

    /// Whether the main window is maximised, also while it is minimised (it comes back
    /// maximised) or hidden in the tray: for the next start.
    pub fn maximized(window: &gpui_kit::Window) -> Option<bool> {
        let hwnd = window_target(window)?.hwnd();
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if unsafe { GetWindowPlacement(hwnd, &mut wp) } == 0 {
            return None;
        }
        let minimized = wp.showCmd == SW_SHOWMINIMIZED as u32;
        Some(
            unsafe { IsZoomed(hwnd) } != 0
                || (minimized && wp.flags & WPF_RESTORETOMAXIMIZED != 0),
        )
    }
    pub fn window_position(window: &gpui_kit::Window) -> Option<[i32; 2]> {
        let mut rect = RECT::default();
        let target = window_target(window)?;
        (unsafe { GetWindowRect(target.hwnd(), &mut rect) } != 0).then_some([rect.left, rect.top])
    }

    pub fn start_mini_move(window: &gpui_kit::Window) {
        if let Some(target) = window_target(window) {
            unsafe {
                ReleaseCapture();
                PostMessageW(
                    target.hwnd(),
                    WM_SYSCOMMAND,
                    (SC_MOVE | HTCAPTION) as usize,
                    0,
                );
            }
        }
    }

    pub fn round_window_corners(target: WindowTarget) {
        unsafe {
            let pref: i32 = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                target.hwnd(),
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&pref as *const i32).cast(),
                std::mem::size_of::<i32>() as u32,
            );
        }
    }

    /// Photographs our window into a PNG with PrintWindow, which works for hidden, parked and
    /// GPU-drawn windows without touching the screen. Returns the picture's size in pixels.
    pub fn capture_window(target: Option<WindowTarget>, out: &Path) -> anyhow::Result<(u32, u32)> {
        let (w, h, rgb) = grab_window(target)?;
        super::write_png(out, w, h, &rgb)?;
        Ok((w, h))
    }

    /// A window with its invisible borders, as it looks: blue, green, red and nothing for each pixel, and where it is.
    fn print(hwnd: HWND) -> anyhow::Result<(Vec<u8>, RECT)> {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetWindowRect(hwnd, &mut r) };
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            bail!("the window has no size");
        }
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let ok = unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let mem = CreateCompatibleDC(screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // Negative: rows top to bottom.
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(
                mem,
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            let ok = if dib.is_null() || bits.is_null() {
                false
            } else {
                let old = SelectObject(mem, dib);
                let ok = PrintWindow(hwnd, mem, PW_RENDERFULLCONTENT) != 0;
                std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), pixels.len());
                SelectObject(mem, old);
                DeleteObject(dib);
                ok
            };
            DeleteDC(mem);
            ReleaseDC(std::ptr::null_mut(), screen);
            ok
        };
        if !ok {
            bail!("PrintWindow failed");
        }
        Ok((pixels, r))
    }

    /// What is inside a window's frame, as it looks: blue first, as GPUI wants a picture. Also of the window of the
    /// BoltTorrent before this one, whose thread has to answer.
    pub fn picture_of(target: WindowTarget) -> Option<Picture> {
        let hwnd = target.hwnd();
        let (pixels, whole) = print(hwnd).ok()?;
        let (mut inner, mut at) = (RECT::default(), POINT::default());
        if unsafe { GetClientRect(hwnd, &mut inner) == 0 || ClientToScreen(hwnd, &mut at) == 0 } {
            return None;
        }
        let (wide, high) = ((whole.right - whole.left) as usize, (whole.bottom - whole.top) as usize);
        let x = usize::try_from(at.x - whole.left).ok()?;
        let y = usize::try_from(at.y - whole.top).ok()?;
        let (w, h) = ((inner.right as usize).min(wide.checked_sub(x)?), (inner.bottom as usize).min(high.checked_sub(y)?));
        let mut px = Vec::with_capacity(w * h * 4);
        for row in y..y + h {
            px.extend_from_slice(&pixels[(row * wide + x) * 4..(row * wide + x + w) * 4]);
        }
        // Windows leaves the fourth byte as it likes.
        px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        (w > 1 && h > 1).then_some(Picture { px, w, h })
    }

    /// The window as it looks, RGB rows top to bottom, without its invisible borders.
    pub fn grab_window(target: Option<WindowTarget>) -> anyhow::Result<(u32, u32, Vec<u8>)> {
        let hwnd = target.context("the window was not found")?.hwnd();
        let (pixels, r) = print(hwnd)?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        // The window rectangle includes the invisible resize borders (left, right, bottom);
        // DWM's frame bounds are the window as it looks. Keep only those.
        let mut frame: RECT = unsafe { std::mem::zeroed() };
        let got = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut frame as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
        };
        let (x0, y0, x1, y1) = if got == 0
            && frame.left >= r.left
            && frame.top >= r.top
            && frame.right <= r.right
            && frame.bottom <= r.bottom
            && frame.right > frame.left
            && frame.bottom > frame.top
        {
            (
                frame.left - r.left,
                frame.top - r.top,
                frame.right - r.left,
                frame.bottom - r.top,
            )
        } else {
            (0, 0, w, h)
        };
        // BGRA → RGB, cropped.
        let mut rgb = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 3) as usize);
        for y in y0..y1 {
            let row = &pixels[(y * w * 4) as usize..((y + 1) * w * 4) as usize];
            for p in row.as_chunks::<4>().0[x0 as usize..x1 as usize].iter() {
                rgb.extend_from_slice(&[p[2], p[1], p[0]]);
            }
        }
        let (cw, ch) = ((x1 - x0) as u32, (y1 - y0) as u32);
        Ok((cw, ch, rgb))
    }

    /// Windows' «Show animations in Windows» (Accessibility → Visual effects). Read at most
    /// once a second: the window asks on every theme sync.
    pub fn animations_enabled() -> bool {
        use std::sync::Mutex;
        use std::time::{Duration, Instant};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
        };
        static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, on)) = *last
            && at.elapsed() < Duration::from_secs(1)
        {
            return on;
        }
        let mut on: i32 = 1;
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut on as *mut i32).cast(),
                0,
            )
        } != 0;
        let on = !ok || on != 0;
        *last = Some((Instant::now(), on));
        on
    }

    /// Windows build number, e.g. 26100; 0 when it cannot be read.
    pub fn windows_build() -> u32 {
        let (k, v) = (
            wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            wide("CurrentBuildNumber"),
        );
        let mut buf = [0u16; 32];
        let mut len = std::mem::size_of_val(&buf) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                k.as_ptr(),
                v.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        };
        if status != 0 {
            return 0;
        }
        let n = (len as usize / 2).min(buf.len());
        String::from_utf16_lossy(&buf[..n])
            .trim_end_matches('\0')
            .trim()
            .parse()
            .unwrap_or(0)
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

    /// The tray finds the main window whatever its title is now («Show speed in title bar»).
    #[test]
    fn the_main_window_is_known_by_its_handle() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};
        let (class, title) = (wide("STATIC"), wide("[D: 1 MB/s, U: 2 MB/s] BoltTorrent"));
        // Never shown: no WS_VISIBLE, and nothing here shows it.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        let main = Kept(AtomicUsize::new(hwnd as usize));
        assert_eq!(main.get(), Some(hwnd));
        unsafe { DestroyWindow(hwnd) };
        assert_eq!(main.get(), None);
    }
}

#[cfg(target_os = "macos")]
#[path = "sys/mac.rs"]
mod imp;

#[cfg(target_os = "linux")]
#[path = "sys/linux.rs"]
mod imp;

pub use imp::*;

/// What a Linux desktop finds the window's name and icon by; nothing elsewhere looks at it.
pub fn app_id() -> &'static str {
    #[cfg(target_os = "linux")]
    return bolttorrent_services::linux::app();
    #[cfg(not(target_os = "linux"))]
    "bolttorrent"
}

/// RGB rows, top to bottom, as a PNG.
pub fn write_png(out: &std::path::Path, cw: u32, ch: u32, rgb: &[u8]) -> anyhow::Result<()> {
    use anyhow::Context as _;
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::fs::File::create(out)
        .with_context(|| format!("could not write {}", out.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), cw, ch);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(rgb)?;
    writer.finish()?;
    Ok(())
}

/// Later starts of BoltTorrent hand their files over to the open one (the server has it too).
pub use bolttorrent_services::launch::{LaunchServer, QUIT_WAIT, START_WAIT};
