//! System calls the window needs around GPUI: an invisible window for checks (`--offscreen`),
//! a picture of it (`--shot`), rounded corners, the Windows build (for Mica), one instance per
//! data folder, a console for messages and a box for fatal errors. Taken from the classic
//! window (crates/bolttorrent/src/sys.rs). What macOS does is in `sys/mac.rs`.

#[cfg(windows)]
mod imp {
    use std::{
        path::Path,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use anyhow::{Context as _, bail};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, POINT, RECT},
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
                GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, GetWindowPlacement,
                GetWindowRect, IsWindow, IsWindowVisible, IsZoomed, SW_HIDE, SW_SHOWMINIMIZED, SW_SHOWNA,
                ShowWindow, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
                HTCAPTION, HWND_BOTTOM, HWND_TOPMOST,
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

    /// The main window while it exists.
    pub fn main_window() -> Option<HWND> {
        MAIN.get()
    }

    /// The main window is in the tray: hidden, not merely minimised.
    pub fn main_in_tray() -> bool {
        main_window().is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd) } == 0)
    }

    /// Shows a window that was hidden, as it was and without giving it the focus, or hides it.
    pub fn set_window_shown(target: WindowTarget, shown: bool) {
        unsafe { ShowWindow(target.hwnd(), if shown { SW_SHOWNA } else { SW_HIDE }) };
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
        super::write_png(out, w, h, &rgb)?;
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

#[cfg(not(any(windows, target_os = "macos")))]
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
    pub fn set_main_window(_: WindowTarget) {}
    pub fn main_in_tray() -> bool {
        false
    }
    pub fn set_window_shown(_: WindowTarget, _: bool) {}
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
    pub fn windows_build() -> u32 {
        0
    }
    pub fn animations_enabled() -> bool {
        true
    }
}

pub use imp::*;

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

/// Between a start of BoltTorrent and the open one: a named pipe.
#[cfg(windows)]
mod wire {
    use std::io;

    use anyhow::{Context as _, bail};
    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
    };
    use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;

    use crate::i18n::L;

    pub type Address = String;

    pub fn address(key: &str) -> Address {
        format!(r"\\.\pipe\{key}")
    }

    pub struct Listener {
        options: ServerOptions,
        pipe: Address,
        waiting: Option<NamedPipeServer>,
    }

    impl Listener {
        pub fn new(pipe: &Address) -> io::Result<Self> {
            let options = ServerOptions::new().reject_remote_clients(true).to_owned();
            let first = options.clone().first_pipe_instance(true).create(pipe)?;
            Ok(Self {
                options,
                pipe: pipe.clone(),
                waiting: Some(first),
            })
        }

        pub async fn accept(&mut self) -> io::Result<NamedPipeServer> {
            self.ready()?;
            let Some(pipe) = &self.waiting else {
                return Err(io::Error::other("no pipe"));
            };
            pipe.connect().await?;
            self.waiting.take().ok_or_else(|| io::Error::other("no pipe"))
        }

        /// The next one can come.
        pub fn ready(&mut self) -> io::Result<()> {
            if self.waiting.is_none() {
                self.waiting = Some(self.options.create(&self.pipe)?);
            }
            Ok(())
        }
    }

    /// None when nobody listens there now.
    pub async fn connect(pipe: &Address) -> anyhow::Result<Option<NamedPipeClient>> {
        match ClientOptions::new().open(pipe) {
            Ok(client) => Ok(Some(client)),
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    || e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) =>
            {
                Ok(None)
            }
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => bail!(L(
                "BoltTorrent is already open as administrator. Use that window, or close it and \
                 start BoltTorrent again.",
                "BoltTorrent уже открыт от имени администратора. Работайте в том окне или закройте \
                 его и запустите BoltTorrent снова.",
            )),
            Err(e) => Err(e).context("Could not contact the open BoltTorrent window"),
        }
    }
}

/// Between a start of BoltTorrent and the open one: a socket in the user's own folder.
#[cfg(target_os = "macos")]
mod wire {
    use std::{
        io,
        path::{Path, PathBuf},
    };

    use anyhow::Context as _;
    use tokio::net::{UnixListener, UnixStream};

    pub type Address = PathBuf;

    /// macOS takes no longer path for a socket.
    const LONGEST: usize = 103;

    pub fn address(key: &str) -> Address {
        // The hash alone: every letter of the path counts.
        let name = format!("ipc-{}.sock", key.rsplit('-').next().unwrap_or(key));
        let usual = bolttorrent_services::sys::run_dir().join(&name);
        if usual.as_os_str().len() <= LONGEST {
            usual
        } else {
            std::env::temp_dir().join(name)
        }
    }

    pub struct Listener {
        socket: UnixListener,
        path: Address,
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    impl Listener {
        /// The lock of the one instance is held: a socket still there is of one that crashed.
        pub fn new(path: &Address) -> io::Result<Self> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let _ = std::fs::remove_file(path);
            Ok(Self {
                socket: UnixListener::bind(path)?,
                path: path.clone(),
            })
        }

        pub async fn accept(&mut self) -> io::Result<UnixStream> {
            Ok(self.socket.accept().await?.0)
        }

        pub fn ready(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// None when nobody listens there now.
    pub async fn connect(path: &Path) -> anyhow::Result<Option<UnixStream>> {
        match UnixStream::connect(path).await {
            Ok(client) => Ok(Some(client)),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e).context("Could not contact the open BoltTorrent window"),
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod launches {
    use std::{path::Path, time::Duration};

    use anyhow::{Context as _, bail, ensure};
    use tokio::{
        io::{AsyncReadExt as _, AsyncWriteExt as _},
        time::{Instant, sleep, timeout},
    };

    use super::wire;
    use crate::i18n::L;

    /// Bounds each request.
    const MAX_REQUEST: usize = 256 * 1024;
    const REQUEST_WAIT: Duration = Duration::from_secs(2);
    /// How long a start waits for a BoltTorrent that does not listen: it is still starting, or it is
    /// closing (then this start takes its place).
    pub const START_WAIT: Duration = Duration::from_secs(30);
    /// The same for `--do quit`: one that does not listen is closing as it is.
    pub const QUIT_WAIT: Duration = Duration::from_secs(5);

    pub struct LaunchServer {
        address: wire::Address,
        _lock: bolttorrent_services::sys::InstanceLock,
    }

    impl LaunchServer {
        /// The place of the one BoltTorrent on this data folder, or None when the open one took
        /// `items` over.
        pub async fn claim_or_forward(
            dir: &Path,
            items: &[String],
            wait: Duration,
        ) -> anyhow::Result<Option<Self>> {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Could not create {}", dir.display()))?;
            let path = dir.canonicalize()?;
            // Keep this prefix distinct from `"bolttorrent"` used by `bolttorrent_services::sys::single_instance`.
            let key = bolttorrent_services::sys::instance_key(
                "bolttorrent-ipc",
                &path.to_string_lossy().to_lowercase(),
            );
            let address = wire::address(&key);
            let until = Instant::now() + wait;
            loop {
                // Looked at every time: the other one may have just ended.
                if let Some(lock) = bolttorrent_services::sys::claim_lock(&key)? {
                    return Ok(Some(Self { address, _lock: lock }));
                }
                if forward(&address, items).await? {
                    return Ok(None);
                }
                if Instant::now() >= until {
                    bail!(L(
                        "BoltTorrent is still starting or closing. It may be finishing a file move. \
                         Wait a minute and start it again.",
                        "BoltTorrent ещё запускается или закрывается. Возможно, он заканчивает перенос \
                         файлов. Подождите минуту и запустите его снова.",
                    ));
                }
                sleep(Duration::from_millis(50)).await;
            }
        }

        pub fn listen(
            &self,
            rt: &tokio::runtime::Handle,
            on_launch: impl Fn(Vec<String>) + Send + Sync + 'static,
        ) -> anyhow::Result<tokio::task::JoinHandle<()>> {
            let mut listener = {
                let _enter = rt.enter();
                wire::Listener::new(&self.address)?
            };
            Ok(rt.spawn(async move {
                loop {
                    let mut client = match listener.accept().await {
                        Ok(client) => client,
                        Err(e) => {
                            tracing::warn!("Could not accept a BoltTorrent launch: {e}");
                            break;
                        }
                    };
                    let result = timeout(REQUEST_WAIT, async {
                        let len = client.read_u32().await? as usize;
                        ensure!(len <= MAX_REQUEST, "Launch arguments are too large");
                        let mut bytes = vec![0; len];
                        client.read_exact(&mut bytes).await?;
                        on_launch(serde_json::from_slice(&bytes)?);
                        client.write_u8(1).await?;
                        // Keep the connection alive until the sender reads the acknowledgement.
                        let _ = client.read_u8().await;
                        Ok::<_, anyhow::Error>(())
                    })
                    .await;
                    match result {
                        Ok(Ok(())) => {}
                        Ok(Err(e)) => tracing::warn!("Could not receive a BoltTorrent launch: {e}"),
                        Err(_) => tracing::warn!("A BoltTorrent launch did not finish sending"),
                    }
                    if let Err(e) = listener.ready() {
                        tracing::warn!("Could not reopen the BoltTorrent launch pipe: {e}");
                        break;
                    }
                    // Dropping the old connection, now that the next one can come, discards any
                    // unread bytes from that sender.
                    drop(client);
                }
            }))
        }
    }

    /// Hands `items` to the open BoltTorrent. False when it does not listen now, or stopped
    /// listening before it had taken them.
    async fn forward(address: &wire::Address, items: &[String]) -> anyhow::Result<bool> {
        let bytes = serde_json::to_vec(items)?;
        ensure!(bytes.len() <= MAX_REQUEST, "Launch arguments are too large");
        let Some(mut client) = wire::connect(address).await? else {
            return Ok(false);
        };
        let exchange = async {
            client.write_u32(bytes.len() as u32).await?;
            client.write_all(&bytes).await?;
            client.read_u8().await
        };
        match timeout(REQUEST_WAIT, exchange).await {
            Ok(Ok(answer)) => {
                ensure!(answer == 1, "The open BoltTorrent window rejected the launch");
                Ok(true)
            }
            Ok(Err(_)) | Err(_) => Ok(false),
        }
    }

    #[cfg(test)]
    mod tests {
        use std::sync::{Arc, Mutex};

        use super::*;

        fn rt() -> tokio::runtime::Runtime {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .unwrap()
        }

        /// A folder of this test's own, removed at the end.
        struct Dir(std::path::PathBuf);

        impl Dir {
            fn new(name: &str) -> Dir {
                let dir = std::env::temp_dir()
                    .join(format!("bolttorrent-launch-{}-{name}", std::process::id()));
                std::fs::create_dir_all(&dir).unwrap();
                Dir(dir)
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        const SHORT: Duration = Duration::from_millis(200);

        #[test]
        fn a_start_while_the_other_one_closes_takes_its_place() {
            let (rt, dir) = (rt(), Dir::new("closing"));
            rt.block_on(async {
                let claim = |wait| LaunchServer::claim_or_forward(&dir.0, &[], wait);
                let closing = claim(SHORT).await.unwrap().expect("the first one");
                // it holds its place and listens to nobody: first for too long, then it ends
                let e = claim(SHORT).await.err().expect("no place yet").to_string();
                assert!(e.contains("starting or closing") || e.contains("закрывается"), "{e}");
                let ends = async move {
                    sleep(Duration::from_millis(400)).await;
                    drop(closing);
                };
                let (_, next) = tokio::join!(ends, claim(Duration::from_secs(20)));
                assert!(next.unwrap().is_some(), "it starts in place of the one that closed");
            });
        }

        #[test]
        fn a_start_while_the_other_one_starts_waits_for_it() {
            let (rt, dir) = (rt(), Dir::new("starting"));
            let got: Arc<Mutex<Vec<String>>> = Arc::default();
            rt.block_on(async {
                let first = LaunchServer::claim_or_forward(&dir.0, &[], SHORT)
                    .await
                    .unwrap()
                    .expect("the first one");
                let (seen, handle) = (got.clone(), tokio::runtime::Handle::current());
                let mut task = None;
                let listens = async {
                    sleep(Duration::from_millis(300)).await;
                    let on_launch = move |items| seen.lock().unwrap().extend(items);
                    task = Some(first.listen(&handle, on_launch).unwrap());
                };
                let items = ["magnet:?xt=1".to_owned()];
                let ((), second) = tokio::join!(
                    listens,
                    LaunchServer::claim_or_forward(&dir.0, &items, Duration::from_secs(20))
                );
                assert!(second.unwrap().is_none(), "the open one took it over");
                task.expect("it listens").abort();
            });
            assert_eq!(*got.lock().unwrap(), ["magnet:?xt=1"]);
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
pub use launches::{LaunchServer, QUIT_WAIT, START_WAIT};
