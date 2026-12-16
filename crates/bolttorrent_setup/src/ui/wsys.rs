//! Windows calls around GPUI, taken from the app (crates/bolttorrent_desktop/src/sys.rs): a window
//! parked off screen for checks (`--offscreen`), a picture of it (`--shot`), rounded corners, a
//! console for `--quiet`.

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        Graphics::{
            Dwm::{
                DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
                DwmGetWindowAttribute, DwmSetWindowAttribute,
            },
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
                DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
            },
        },
        Storage::Xps::PrintWindow,
        System::Console::{ATTACH_PARENT_PROCESS, AttachConsole},
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, HWND_BOTTOM, LWA_ALPHA,
                SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
                SetWindowLongPtrW, SetWindowPos, WS_EX_LAYERED, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
            },
        },
    };

    type Error = String;

    /// Where `--offscreen` parks the window: far outside every screen.
    const PARK: i32 = -32000;
    /// PW_RENDERFULLCONTENT: also captures windows drawn by the GPU.
    const PW_RENDERFULLCONTENT: u32 = 2;

    #[derive(Clone, Copy)]
    pub struct WindowTarget(usize);

    impl WindowTarget {
        fn hwnd(self) -> HWND {
            self.0 as HWND
        }
    }

    pub fn window_target(window: &gpui_kit::Window) -> Option<WindowTarget> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        Some(WindowTarget(handle.hwnd.get() as usize))
    }

    /// Makes the hidden window transparent and untouchable, then shows it outside the desktop:
    /// nothing reaches the screen or takes the focus.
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

    /// Photographs the window into a PNG with PrintWindow (works for parked, hidden and
    /// GPU-drawn windows without touching the screen).
    pub fn capture_window(target: Option<WindowTarget>, out: &Path) -> Result<(u32, u32), Error> {
        let (w, h, rgb) = grab_window(target)?;
        write_png(out, w, h, &rgb)?;
        Ok((w, h))
    }

    /// Windows' «Animation effects» (Settings › Accessibility › Visual effects): off means
    /// reduced motion.
    pub fn animations_enabled() -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
        };
        let mut on: i32 = 1;
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut on as *mut i32).cast(),
                0,
            )
        };
        ok == 0 || on != 0
    }

    /// The window's pixels (RGB) and size, as `capture_window` takes them.
    pub fn grab_window(target: Option<WindowTarget>) -> Result<(u32, u32, Vec<u8>), Error> {
        let Some(t) = target else {
            return Err("the window was not found".into());
        };
        let hwnd = t.hwnd();
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetWindowRect(hwnd, &mut r) };
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return Err("the window has no size".into());
        }
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let ok = unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let mem = CreateCompatibleDC(screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(mem, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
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
            return Err("PrintWindow failed".into());
        }
        // the window rectangle includes invisible resize borders; DWM's frame is what shows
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

    pub fn write_png(out: &Path, w: u32, h: u32, rgb: &[u8]) -> Result<(), Error> {
        if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(rgb).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())
    }

    /// Lets `println!` reach the terminal this program was started from.
    pub fn attach_console() {
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    #[derive(Clone, Copy)]
    pub struct WindowTarget;
    pub fn window_target(_: &gpui_kit::Window) -> Option<WindowTarget> {
        None
    }
    pub fn park_window(_: WindowTarget, _: (f32, f32)) {}
    pub fn round_window_corners(_: WindowTarget) {}
    pub fn capture_window(_: Option<WindowTarget>, _: &Path) -> Result<(u32, u32), String> {
        Err("pictures only on Windows".into())
    }
    pub fn grab_window(_: Option<WindowTarget>) -> Result<(u32, u32, Vec<u8>), String> {
        Err("pictures only on Windows".into())
    }
    pub fn write_png(_: &Path, _: u32, _: u32, _: &[u8]) -> Result<(), String> {
        Err("pictures only on Windows".into())
    }
    pub fn animations_enabled() -> bool {
        true
    }
    pub fn attach_console() {}
}

pub use imp::*;
