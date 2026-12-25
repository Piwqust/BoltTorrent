//! What the system shows for a file as its picture: a frame of a film, a photo, the cover of an album. Windows makes
//! them for Explorer in a process of its own and keeps them, a Mac for its Finder. Only a picture of the file itself
//! counts: an icon of its kind says less than the letters of its ending do.

pub use own::*;

#[cfg(windows)]
mod own {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt as _, path::{Component, Path, Prefix}};

    use image::RgbaImage;
    use windows::{
        Win32::{
            Foundation::SIZE,
            Graphics::Gdi::{
                BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW,
                HBITMAP, ReleaseDC,
            },
            Storage::FileSystem::GetDriveTypeW,
            System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
            UI::Shell::{
                IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY,
            },
        },
        core::PCWSTR,
    };

    use super::super::unweighed;

    pub const HAS_ANY: bool = true;

    /// The shell's own things, for as long as the thread works.
    pub struct Shell(bool);

    pub fn enter() -> Shell {
        // SAFETY: a thread of ours, which leaves by `Drop` below what it entered here.
        Shell(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok())
    }

    impl Drop for Shell {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: entered on this thread; every interface of `thumbnail` is gone by then.
                unsafe { CoUninitialize() }
            }
        }
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain([0]).collect()
    }

    /// The file is on another computer: reading it may take any time.
    pub fn far(path: &Path) -> bool {
        const DRIVE_REMOTE: u32 = 4;
        match path.components().next() {
            Some(Component::Prefix(p)) => match p.kind() {
                Prefix::UNC(..) | Prefix::VerbatimUNC(..) => true,
                Prefix::Disk(d) | Prefix::VerbatimDisk(d) => {
                    let root = wide(OsStr::new(&format!("{}:\\", char::from(d))));
                    // SAFETY: a string that ends with a nought and outlives the call.
                    unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_REMOTE }
                }
                _ => true,
            },
            _ => true,
        }
    }

    struct Bitmap(HBITMAP);

    impl Drop for Bitmap {
        fn drop(&mut self) {
            // SAFETY: the shell gave it to us, and nobody uses it any more.
            let _ = unsafe { DeleteObject(self.0.into()) };
        }
    }

    pub fn thumbnail(path: &Path, side: u32) -> Option<RgbaImage> {
        let path = wide(path.as_os_str());
        // The middle of a film is cut out of it: it has to be as high as the tile.
        let box_ = SIZE { cx: side as i32 * 2, cy: side as i32 * 2 };
        // SAFETY: the path ends with a nought and outlives the call; the interface and the bitmap are let go of here.
        let bitmap = unsafe {
            let item: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok()?;
            Bitmap(item.GetImage(box_, SIIGBF_THUMBNAILONLY).ok()?)
        };
        pixels(&bitmap)
    }

    fn pixels(bitmap: &Bitmap) -> Option<RgbaImage> {
        let mut about = BITMAP::default();
        // SAFETY: `about` is a BITMAP of the size told.
        let told = unsafe {
            GetObjectW(bitmap.0.into(), size_of::<BITMAP>() as i32, Some((&raw mut about).cast()))
        };
        let (w, h) = (u32::try_from(about.bmWidth).ok()?, u32::try_from(about.bmHeight).ok()?);
        if told == 0 || !(1..=1024).contains(&w) || !(1..=1024).contains(&h) {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                // From the top down, whichever way it lies.
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut raw = vec![0u8; (w * h * 4) as usize];
        // SAFETY: the buffer holds `h` rows of `w` pixels of four bytes, as the header asks for them.
        let rows = unsafe {
            let dc = GetDC(None);
            let rows = GetDIBits(dc, bitmap.0, 0, h, Some(raw.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            rows
        };
        if rows != h as i32 {
            return None;
        }
        // Without a word about what is seen, all of it is.
        let told = raw.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        for p in raw.as_chunks_mut::<4>().0 {
            let [b, g, r, a] = *p;
            *p = if told { [unweighed(r, a), unweighed(g, a), unweighed(b, a), a] } else { [r, g, b, 255] };
        }
        RgbaImage::from_raw(w, h, raw)
    }
}

#[cfg(target_os = "macos")]
mod own {
    use std::{
        path::Path,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };

    use image::RgbaImage;

    pub const HAS_ANY: bool = true;

    /// A film that takes longer has no picture.
    const LONGEST: Duration = Duration::from_secs(8);

    pub struct Shell;

    pub fn enter() -> Shell {
        Shell
    }

    /// A drive that is not this computer's own is left alone when it is slow by its very place.
    pub fn far(path: &Path) -> bool {
        path.starts_with("/Network")
    }

    /// Quick Look draws it, in a process of its own.
    pub fn thumbnail(path: &Path, side: u32) -> Option<RgbaImage> {
        let to = std::env::temp_dir().join(format!("bolttorrent-look-{}", std::process::id()));
        std::fs::create_dir_all(&to).ok()?;
        let mut look = Command::new("/usr/bin/qlmanage")
            .args(["-t", "-s"])
            .arg((side * 2).to_string())
            .arg("-o")
            .args([&to, &path.to_path_buf()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let began = Instant::now();
        while look.try_wait().ok()?.is_none() {
            if began.elapsed() > LONGEST {
                let _ = look.kill();
                let _ = look.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut name = path.file_name()?.to_os_string();
        name.push(".png");
        let made = to.join(name);
        let image = image::open(&made).ok().map(|i| i.into_rgba8());
        let _ = std::fs::remove_dir_all(&to);
        image.filter(|i| i.width() <= 2048 && i.height() <= 2048)
    }
}

#[cfg(target_os = "linux")]
mod own {
    use std::path::Path;

    use image::RgbaImage;

    /// Every desktop has its own way here, and none is there for sure.
    pub const HAS_ANY: bool = false;

    pub struct Shell;

    pub fn enter() -> Shell {
        Shell
    }

    pub fn far(_: &Path) -> bool {
        false
    }

    pub fn thumbnail(_: &Path, _: u32) -> Option<RgbaImage> {
        None
    }
}
