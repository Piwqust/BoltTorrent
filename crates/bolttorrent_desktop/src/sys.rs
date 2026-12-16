//! Windows calls the window needs around GPUI: an invisible window for checks (`--offscreen`),
//! a picture of it (`--shot`), rounded corners, the Windows build (for Mica), one instance per
//! data folder, a console for messages and a box for fatal errors. Taken from the classic
//! window (crates/bolttorrent/src/sys.rs).

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use anyhow::{Context as _, bail};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT},
        Graphics::{
            Dwm::{
                DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
                DwmGetWindowAttribute, DwmSetWindowAttribute,
            },
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
                DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
                MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, ReleaseDC, SelectObject,
            },
        },
        Storage::Xps::PrintWindow,
        System::{
            Console::{ATTACH_PARENT_PROCESS, AttachConsole},
            Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
        },
        UI::{
            HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::ReleaseCapture,
            WindowsAndMessaging::{
                EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, GetWindowPlacement,
                GetWindowRect, IsZoomed, SW_SHOWMINIMIZED, WINDOWPLACEMENT,
                WPF_RESTORETOMAXIMIZED,
                GetWindowTextW, GetWindowThreadProcessId, HTCAPTION, HWND_BOTTOM, HWND_TOPMOST,
                LWA_ALPHA, MB_ICONERROR, MB_OK, MessageBoxW, PostMessageW, SC_MOVE,
                SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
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

    /// The main window of this process for the tray's visibility commands.
    unsafe fn is_own_window(hwnd: HWND) -> bool {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != std::process::id() {
                return false;
            }
            let mut title = [0u16; 128];
            let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            String::from_utf16_lossy(&title[..n.max(0) as usize]) == "BoltTorrent"
        }
    }

    unsafe extern "system" fn find_each(hwnd: HWND, found: LPARAM) -> i32 {
        unsafe {
            if is_own_window(hwnd) {
                *(found as *mut HWND) = hwnd;
                return 0;
            }
            1
        }
    }

    pub fn own_window() -> Option<HWND> {
        let mut found: HWND = std::ptr::null_mut();
        unsafe {
            EnumWindows(Some(find_each), &mut found as *mut HWND as LPARAM);
        }
        (!found.is_null()).then_some(found)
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
        write_png(out, w, h, &rgb)?;
        Ok((w, h))
    }

    /// The window as it looks, RGB rows top to bottom, without its invisible borders.
    pub fn grab_window(target: Option<WindowTarget>) -> anyhow::Result<(u32, u32, Vec<u8>)> {
        let hwnd = target.context("the window was not found")?.hwnd();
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

    pub fn write_png(out: &Path, cw: u32, ch: u32, rgb: &[u8]) -> anyhow::Result<()> {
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

    pub type InstanceLock = bolttorrent_services::sys::InstanceLock;
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub fn fatal(text: &str) {
        eprintln!("{text}");
    }
    pub fn attach_console() {}
    #[derive(Clone, Copy)]
    pub struct WindowTarget;
    pub fn window_target(_window: &gpui_kit::Window) -> Option<WindowTarget> {
        None
    }
    pub fn frame_mini(_: WindowTarget) {}
    pub fn park_window(_: WindowTarget, _: (f32, f32)) {}
    pub fn show_mini(_: WindowTarget, _: (f32, f32), _: Option<[i32; 2]>) {}
    pub fn window_position(_: &gpui_kit::Window) -> Option<[i32; 2]> {
        None
    }
    pub fn maximized(_: &gpui_kit::Window) -> Option<bool> {
        None
    }
    pub fn start_mini_move(window: &gpui_kit::Window) {
        window.start_window_move();
    }
    pub fn round_window_corners(_: WindowTarget) {}
    pub fn capture_window(_: Option<WindowTarget>, _out: &Path) -> anyhow::Result<(u32, u32)> {
        anyhow::bail!("screenshots need Windows")
    }
    pub fn grab_window(_: Option<WindowTarget>) -> anyhow::Result<(u32, u32, Vec<u8>)> {
        anyhow::bail!("screenshots need Windows")
    }
    pub fn write_png(_out: &Path, _w: u32, _h: u32, _rgb: &[u8]) -> anyhow::Result<()> {
        anyhow::bail!("screenshots need Windows")
    }
    pub fn windows_build() -> u32 {
        0
    }
    pub fn animations_enabled() -> bool {
        true
    }
}

pub use imp::*;

#[cfg(windows)]
mod launches {
    use std::{io, path::Path, time::Duration};

    use anyhow::{Context as _, ensure};
    use tokio::{
        io::{AsyncReadExt as _, AsyncWriteExt as _},
        net::windows::named_pipe::{ClientOptions, ServerOptions},
        time::{sleep, timeout},
    };
    use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;

    /// Bounds each request and gives a simultaneous first launch time to start its listener.
    const MAX_REQUEST: usize = 256 * 1024;
    const START_WAIT: Duration = Duration::from_secs(10);
    const REQUEST_WAIT: Duration = Duration::from_secs(2);

    pub struct LaunchServer {
        pipe: String,
        _lock: super::InstanceLock,
    }

    impl LaunchServer {
        pub async fn claim_or_forward(
            dir: &Path,
            items: &[String],
        ) -> anyhow::Result<Option<Self>> {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Could not create {}", dir.display()))?;
            let path = dir.canonicalize()?;
            // Keep this prefix distinct from `"bolttorrent"` used by `bolttorrent_services::sys::single_instance`.
            let key = bolttorrent_services::sys::instance_key(
                "bolttorrent-ipc",
                &path.to_string_lossy().to_lowercase(),
            );
            let pipe = format!(r"\\.\pipe\{key}");
            if let Some(lock) = bolttorrent_services::sys::claim_lock(&key)? {
                return Ok(Some(Self { pipe, _lock: lock }));
            }

            timeout(START_WAIT, forward(&pipe, items))
                .await
                .context("The open BoltTorrent window did not respond")??;
            Ok(None)
        }

        pub fn listen(
            &self,
            rt: &tokio::runtime::Handle,
            on_launch: impl Fn(Vec<String>) + Send + Sync + 'static,
        ) -> anyhow::Result<tokio::task::JoinHandle<()>> {
            let options = ServerOptions::new().reject_remote_clients(true).to_owned();
            let mut listener = {
                let _enter = rt.enter();
                options
                    .clone()
                    .first_pipe_instance(true)
                    .create(&self.pipe)?
            };
            let pipe = self.pipe.clone();
            Ok(rt.spawn(async move {
                loop {
                    if let Err(e) = listener.connect().await {
                        tracing::warn!("Could not accept a BoltTorrent launch: {e}");
                        break;
                    }
                    let result = timeout(REQUEST_WAIT, async {
                        let len = listener.read_u32().await? as usize;
                        ensure!(len <= MAX_REQUEST, "Launch arguments are too large");
                        let mut bytes = vec![0; len];
                        listener.read_exact(&mut bytes).await?;
                        on_launch(serde_json::from_slice(&bytes)?);
                        listener.write_u8(1).await?;
                        // Keep the connection alive until the sender reads the acknowledgement.
                        let _ = listener.read_u8().await;
                        Ok::<_, anyhow::Error>(())
                    })
                    .await;
                    match result {
                        Ok(Ok(())) => {}
                        Ok(Err(e)) => tracing::warn!("Could not receive a BoltTorrent launch: {e}"),
                        Err(_) => tracing::warn!("A BoltTorrent launch did not finish sending"),
                    }
                    // Dropping the old connection discards any unread bytes from that sender.
                    listener = match options.create(&pipe) {
                        Ok(next) => next,
                        Err(e) => {
                            tracing::warn!("Could not reopen the BoltTorrent launch pipe: {e}");
                            break;
                        }
                    };
                }
            }))
        }
    }

    async fn forward(pipe: &str, items: &[String]) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec(items)?;
        ensure!(bytes.len() <= MAX_REQUEST, "Launch arguments are too large");
        let mut client = loop {
            match ClientOptions::new().open(pipe) {
                Ok(client) => break client,
                Err(e)
                    if e.kind() == io::ErrorKind::NotFound
                        || e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) =>
                {
                    sleep(Duration::from_millis(50)).await;
                }
                Err(e) => return Err(e).context("Could not contact the open BoltTorrent window"),
            }
        };
        client.write_u32(bytes.len() as u32).await?;
        client.write_all(&bytes).await?;
        ensure!(
            client.read_u8().await? == 1,
            "The open BoltTorrent window rejected the launch"
        );
        Ok(())
    }
}

#[cfg(windows)]
pub use launches::LaunchServer;
