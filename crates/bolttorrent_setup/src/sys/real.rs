//! The real Windows behind the traits: files through std and Win32, shortcuts through
//! IShellLink, processes through the Tool Help snapshot. The registry is `bolttorrent_winint`'s
//! `Hkcu`. Nothing here runs in tests or in the sandbox, except `free_space`, the shortcut writer
//! test (into a temp folder) and the process spawner the sandbox uses for its own children.

use std::{
    collections::HashMap,
    ffi::OsString,
    io::{self, Read, Write},
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use bolttorrent_winint::Root;
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM,
        WAIT_OBJECT_0,
    },
    Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
    Storage::FileSystem::{GetDiskFreeSpaceExW, MoveFileExW},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        Threading::{
            CreateMutexW, GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
            WaitForSingleObject,
        },
    },
    UI::{
        Shell::{
            FO_DELETE, FOF_ALLOWUNDO, FOF_NO_CONNECTED_ELEMENTS, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
            FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW, ShellExecuteW,
        },
        WindowsAndMessaging::{
            EnumWindows, GetWindow, GetWindowThreadProcessId, GW_OWNER, PostMessageW, SW_SHOWNORMAL,
            WM_CLOSE,
        },
    },
};

use super::{FileWrite, Fs, Paths, Proc, Procs, Shell, Shortcut, System, is_under};

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

// ---- files -------------------------------------------------------------------------------------

pub struct RealFs;

struct RealFile(std::fs::File);

impl Write for RealFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl FileWrite for RealFile {
    fn finish(mut self: Box<Self>) -> io::Result<()> {
        self.0.flush()?;
        self.0.sync_all()
    }
}

/// Free bytes on the disk of `dir`, or of its nearest parent that exists.
pub fn free_space(dir: &Path) -> io::Result<u64> {
    let mut at = Some(dir);
    while let Some(d) = at {
        if d.exists() {
            let w = wide(d.as_os_str());
            let mut free: u64 = 0;
            let ok = unsafe {
                GetDiskFreeSpaceExW(
                    w.as_ptr(),
                    &mut free,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            return if ok != 0 {
                Ok(free)
            } else {
                Err(io::Error::last_os_error())
            };
        }
        at = d.parent();
    }
    Err(io::Error::new(io::ErrorKind::NotFound, "no such disk"))
}

impl Fs for RealFs {
    fn exists(&self, p: &Path) -> bool {
        p.exists()
    }
    fn is_dir(&self, p: &Path) -> bool {
        p.is_dir()
    }
    fn create_dir_all(&self, p: &Path) -> io::Result<()> {
        std::fs::create_dir_all(p)
    }
    fn create(&self, p: &Path) -> io::Result<Box<dyn FileWrite>> {
        Ok(Box::new(RealFile(std::fs::File::create(p)?)))
    }
    fn open(&self, p: &Path) -> io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(io::BufReader::new(std::fs::File::open(p)?)))
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        // no MOVEFILE_REPLACE_EXISTING: an existing target is an error, never overwritten
        let (f, t) = (wide(from.as_os_str()), wide(to.as_os_str()));
        if unsafe { MoveFileExW(f.as_ptr(), t.as_ptr(), 0) } != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
    fn remove_file(&self, p: &Path) -> io::Result<()> {
        std::fs::remove_file(p)
    }
    fn remove_dir(&self, p: &Path) -> io::Result<()> {
        std::fs::remove_dir(p)
    }
    fn remove_dir_all(&self, p: &Path) -> io::Result<()> {
        std::fs::remove_dir_all(p)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        out.sort();
        Ok(out)
    }
    fn len(&self, p: &Path) -> io::Result<u64> {
        Ok(std::fs::metadata(p)?.len())
    }
    fn free_space(&self, dir: &Path) -> io::Result<u64> {
        free_space(dir)
    }
    fn trash(&self, p: &Path) -> io::Result<()> {
        // a list of paths, each ended by a NUL, the list by another
        let mut from = wide(p.as_os_str());
        from.push(0);
        let mut op = SHFILEOPSTRUCTW {
            hwnd: std::ptr::null_mut(),
            wFunc: FO_DELETE,
            pFrom: from.as_ptr(),
            pTo: std::ptr::null(),
            // FOF_WANTNUKEWARNING: where there is no Recycle Bin, Windows asks before deleting.
            // FOF_NO_CONNECTED_ELEMENTS: a folder `x_files` does not go along with `x.html`
            fFlags: (FOF_ALLOWUNDO
                | FOF_NOCONFIRMATION
                | FOF_SILENT
                | FOF_NOERRORUI
                | FOF_WANTNUKEWARNING
                | FOF_NO_CONNECTED_ELEMENTS) as u16,
            fAnyOperationsAborted: 0,
            hNameMappings: std::ptr::null_mut(),
            lpszProgressTitle: std::ptr::null(),
        };
        let r = unsafe { SHFileOperationW(&mut op) };
        if r != 0 {
            return Err(io::Error::other(format!(
                "the Recycle Bin refused it (code {r})"
            )));
        }
        if op.fAnyOperationsAborted != 0 {
            return Err(io::Error::other("moving to the Recycle Bin was cancelled"));
        }
        Ok(())
    }
}

// ---- shell -------------------------------------------------------------------------------------

pub struct RealShell;

/// COM on this thread for as long as the guard lives.
struct Com(bool);

impl Com {
    fn init() -> Com {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        // S_OK and S_FALSE both need a CoUninitialize; another mode already set does not
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Com(hr.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

fn hr(e: windows::core::Error) -> io::Error {
    io::Error::other(e.message())
}

fn write_link(at: &Path, s: &Shortcut) -> windows::core::Result<()> {
    use std::{mem::ManuallyDrop, ptr};
    use windows::{
        Win32::{
            Storage::EnhancedStorage::PKEY_AppUserModel_ID,
            System::{
                Com::{
                    CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile,
                    StructuredStorage::{
                        PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
                        PropVariantClear,
                    },
                },
                Variant::VT_LPWSTR,
            },
            UI::Shell::{IShellLinkW, PropertiesSystem::IPropertyStore, SHStrDupW, ShellLink},
        },
        core::{HSTRING, Interface},
    };
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(s.target.as_os_str()))?;
        link.SetArguments(&HSTRING::from(s.args.as_str()))?;
        link.SetWorkingDirectory(&HSTRING::from(s.workdir.as_os_str()))?;
        link.SetIconLocation(&HSTRING::from(s.icon.as_os_str()), 0)?;
        link.SetDescription(&HSTRING::from(s.description.as_str()))?;
        if let Some(id) = &s.app_id {
            let store = link.cast::<IPropertyStore>()?;
            let mut value = PROPVARIANT {
                Anonymous: PROPVARIANT_0 {
                    Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                        vt: VT_LPWSTR,
                        Anonymous: PROPVARIANT_0_0_0 {
                            pwszVal: SHStrDupW(&HSTRING::from(id.as_str()))?,
                        },
                        ..Default::default()
                    }),
                },
            };
            let set = store.SetValue(&PKEY_AppUserModel_ID, &value);
            let _ = PropVariantClear(ptr::addr_of_mut!(value));
            set?;
            store.Commit()?;
        }
        let file = link.cast::<IPersistFile>()?;
        file.Save(&HSTRING::from(at.as_os_str()), true)
    }
}

fn read_link(at: &Path) -> windows::core::Result<Shortcut> {
    use windows::{
        Win32::{
            Storage::EnhancedStorage::PKEY_AppUserModel_ID,
            System::{
                Com::{
                    CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ,
                    StructuredStorage::PropVariantClear,
                },
                Variant::VT_LPWSTR,
            },
            UI::Shell::{IShellLinkW, PropertiesSystem::IPropertyStore, ShellLink},
        },
        core::{HSTRING, Interface},
    };
    fn text(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?
            .Load(&HSTRING::from(at.as_os_str()), STGM_READ)?;
        let mut buf = vec![0u16; 1024];
        // SLGP_RAWPATH = 4: the path as stored, environment variables unexpanded
        link.GetPath(&mut buf, std::ptr::null_mut(), 4)?;
        let target = PathBuf::from(text(&buf));
        let mut args = vec![0u16; 1024];
        let _ = link.GetArguments(&mut args);
        let mut dir = vec![0u16; 1024];
        let _ = link.GetWorkingDirectory(&mut dir);
        let mut icon = vec![0u16; 1024];
        let mut index = 0i32;
        let _ = link.GetIconLocation(&mut icon, &mut index);
        let mut desc = vec![0u16; 1024];
        let _ = link.GetDescription(&mut desc);
        let mut app_id = None;
        if let Ok(store) = link.cast::<IPropertyStore>()
            && let Ok(mut v) = store.GetValue(&PKEY_AppUserModel_ID)
        {
            let inner = &v.Anonymous.Anonymous;
            if inner.vt == VT_LPWSTR && !inner.Anonymous.pwszVal.is_null() {
                app_id = inner.Anonymous.pwszVal.to_string().ok();
            }
            let _ = PropVariantClear(&mut v);
        }
        Ok(Shortcut {
            target,
            args: text(&args),
            workdir: PathBuf::from(text(&dir)),
            icon: PathBuf::from(text(&icon)),
            description: text(&desc),
            app_id,
        })
    }
}

/// Whether this setup was started «as administrator».
fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut e = TOKEN_ELEVATION::default();
        let mut len = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut e).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && e.TokenIsElevated != 0
    }
}

/// Lets the user's Explorer open it, as a click on a shortcut does (tools\deploy.ps1 does the same):
/// it does not get this setup's administrator rights. An elevated BoltTorrent takes no files dropped
/// from Explorer, and a click on a .torrent cannot reach it. Explorer passes no arguments on.
fn open_through_explorer(target: &Path) -> io::Result<()> {
    let explorer = std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("explorer.exe"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "SystemRoot is not set"))?;
    Command::new(explorer).arg(target).spawn().map(|_| ())
}

impl Shell for RealShell {
    fn launch(&self, exe: &Path) -> io::Result<()> {
        if is_elevated() && open_through_explorer(exe).is_ok() {
            return Ok(());
        }
        self.launch_with(exe, "")
    }
    fn launch_in_tray(&self, exe: &Path) -> io::Result<()> {
        if is_elevated() && open_through_explorer(exe).is_ok() {
            return Ok(());
        }
        self.launch_with(exe, "--minimized")
    }
    fn write_shortcut(&self, at: &Path, s: &Shortcut) -> io::Result<()> {
        if let Some(dir) = at.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let _com = Com::init();
        write_link(at, s).map_err(hr)
    }
    fn read_shortcut(&self, at: &Path) -> Option<Shortcut> {
        if !at.exists() {
            return None;
        }
        let _com = Com::init();
        read_link(at).ok()
    }
    fn associations_changed(&self) {
        bolttorrent_winint::refresh_shell();
    }
    fn launch_with(&self, exe: &Path, args: &str) -> io::Result<()> {
        let file = wide(exe.as_os_str());
        let args = (!args.is_empty()).then(|| wide(args.as_ref()));
        let dir = exe.parent().map(|d| wide(d.as_os_str()));
        let verb = wide("open".as_ref());
        let r = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                args.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()),
                dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecute reports success with a value above 32
        if r as usize > 32 {
            Ok(())
        } else {
            Err(io::Error::other(format!("could not start it (code {})", r as usize)))
        }
    }
}

// ---- processes ---------------------------------------------------------------------------------

/// A named mutex that exists as long as a setup works on the folder.
pub struct Turn(HANDLE);

// SAFETY: a mutex handle that is only closed; any thread may do that.
unsafe impl Send for Turn {}

impl Drop for Turn {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub fn take_turn(dir: &Path, wait: Duration) -> Option<Turn> {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in dir.to_string_lossy().to_lowercase().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    let name = wide(format!("Local\\BoltTorrent-setup-{h:016x}").as_ref());
    let until = Instant::now() + wait;
    loop {
        let (handle, status) =
            unsafe { (CreateMutexW(std::ptr::null(), 0, name.as_ptr()), GetLastError()) };
        // the handle goes at once when another setup has the mutex: it must end with that one
        let turn = Turn(handle);
        let held = match handle.is_null() {
            // the other setup runs as administrator
            true => status == ERROR_ACCESS_DENIED,
            false => status == ERROR_ALREADY_EXISTS,
        };
        if !held {
            return Some(turn);
        }
        drop(turn);
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

pub struct RealProcs;

/// The processes `spawn` started, to read their exit codes.
fn children() -> &'static Mutex<HashMap<u32, Child>> {
    static C: OnceLock<Mutex<HashMap<u32, Child>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// CREATE_NO_WINDOW: a console program gets no window; CREATE_BREAKAWAY_FROM_JOB: a child that
/// must outlive this process (the last cleanup) is not ended with a job it may sit in.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

fn start(mut cmd: Command) -> io::Result<u32> {
    cmd.stdin(std::process::Stdio::null());
    let child = match cmd
        .creation_flags(CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB)
        .spawn()
    {
        Ok(c) => c,
        // a job that does not allow breaking away: start it inside the job
        Err(_) => cmd.creation_flags(CREATE_NO_WINDOW).spawn()?,
    };
    let pid = child.id();
    children()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(pid, child);
    Ok(pid)
}

/// How long `--do quit` may take. With an open BoltTorrent to talk to it is done in a moment; the one
/// of 2.1.0 that finds none shows a message box after 10 s, and it must not get that far.
const HELPER_WAIT: Duration = Duration::from_secs(8);

/// Runs a helper program of ours for at most `wait`, then ends it: none is left behind.
fn run_and_end(exe: &Path, args: &[OsString], wait: Duration) -> io::Result<()> {
    let pid = RealProcs.spawn(exe, args)?;
    if !RealProcs.wait_exit(pid, wait) {
        RealProcs.kill(pid)?;
        RealProcs.wait_exit(pid, Duration::from_secs(5));
        return Err(io::Error::new(io::ErrorKind::TimedOut, "no answer"));
    }
    match RealProcs.exit_code(pid) {
        Some(0) | None => Ok(()),
        Some(code) => Err(io::Error::other(format!("exit code {code}"))),
    }
}

fn image_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        (ok != 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

struct Find {
    pid: u32,
    found: Vec<HWND>,
}

unsafe extern "system" fn each_window(hwnd: HWND, data: LPARAM) -> i32 {
    unsafe {
        let find = &mut *(data as *mut Find);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        // top-level windows without an owner: the ones Alt+F4 would close
        if pid == find.pid && GetWindow(hwnd, GW_OWNER).is_null() {
            find.found.push(hwnd);
        }
        1
    }
}

impl Procs for RealProcs {
    fn running_in(&self, dir: &Path) -> Vec<Proc> {
        let own = std::process::id();
        let mut out = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap as isize == -1 {
                return out;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                let pid = e.th32ProcessID;
                if pid != own
                    && pid != 0
                    && let Some(exe) = image_path(pid)
                    && is_under(&exe, dir)
                {
                    out.push(Proc { pid, exe });
                }
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        out
    }

    fn signal_quit(&self, pid: u32) -> bool {
        bolttorrent_winint::quit::ask(pid)
    }

    fn ask_quit(&self, app: &Path) -> io::Result<()> {
        run_and_end(app, &["--do".into(), "quit".into()], HELPER_WAIT)
    }

    fn close_windows(&self, pid: u32) -> bool {
        let mut find = Find {
            pid,
            found: Vec::new(),
        };
        unsafe {
            EnumWindows(Some(each_window), &mut find as *mut Find as LPARAM);
            for w in &find.found {
                PostMessageW(*w, WM_CLOSE, 0, 0);
            }
        }
        !find.found.is_empty()
    }

    fn wait_exit(&self, pid: u32, timeout: Duration) -> bool {
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if h.is_null() {
                // gone already (or never there)
                return true;
            }
            let r = WaitForSingleObject(h, timeout.as_millis().min(u32::MAX as u128 - 1) as u32);
            CloseHandle(h);
            r == WAIT_OBJECT_0
        }
    }

    fn wait_left(&self, pid: u32, timeout: Duration) -> bool {
        bolttorrent_winint::handover::wait_left(pid, timeout)
    }

    fn has_let_go(&self, pid: u32) -> bool {
        bolttorrent_winint::handover::has_let_go(pid)
    }

    fn kill(&self, pid: u32) -> io::Result<()> {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if h.is_null() {
                return Err(io::Error::last_os_error());
            }
            let ok = TerminateProcess(h, 1);
            CloseHandle(h);
            if ok != 0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error())
            }
        }
    }

    fn spawn(&self, exe: &Path, args: &[OsString]) -> io::Result<u32> {
        let mut cmd = Command::new(exe);
        cmd.args(args);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        start(cmd)
    }

    fn spawn_raw(&self, exe: &Path, cmdline: &str) -> io::Result<u32> {
        let mut cmd = Command::new(exe);
        cmd.raw_arg(cmdline);
        // never inside a folder the command deletes
        if let Some(sys) = std::env::var_os("SystemRoot") {
            cmd.current_dir(sys);
        }
        start(cmd)
    }

    fn exit_code(&self, pid: u32) -> Option<u32> {
        let mut c = children().lock().unwrap_or_else(|e| e.into_inner());
        let child = c.get_mut(&pid)?;
        match child.try_wait() {
            Ok(Some(status)) => Some(status.code().unwrap_or(1) as u32),
            _ => None,
        }
    }

    fn own_pid(&self) -> u32 {
        std::process::id()
    }

    fn sleep(&self, d: Duration) {
        std::thread::sleep(d)
    }
}

// ---- folders -----------------------------------------------------------------------------------

fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::SHGetKnownFolderPath};
    // KF_FLAG_DONT_VERIFY: the path even when the folder does not exist yet
    const KF_FLAG_DONT_VERIFY: u32 = 0x0000_4000;
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        let r = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY as _, std::ptr::null_mut(), &mut p);
        if r != 0 || p.is_null() {
            if !p.is_null() {
                CoTaskMemFree(p.cast());
            }
            return None;
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p.cast());
        Some(PathBuf::from(s))
    }
}

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_default()
}

/// The real folders of this Windows user. The Desktop may be moved into OneDrive: the known
/// folder says where it is.
pub fn paths() -> io::Result<Paths> {
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_RoamingAppData, FOLDERID_UserProgramFiles,
    };
    let programs = known_folder(&FOLDERID_UserProgramFiles)
        .unwrap_or_else(|| env_dir("LOCALAPPDATA").join("Programs"));
    let roaming = known_folder(&FOLDERID_RoamingAppData).unwrap_or_else(|| env_dir("APPDATA"));
    Ok(Paths {
        install: programs.join("BoltTorrent"),
        start_menu: known_folder(&FOLDERID_Programs).unwrap_or_else(|| {
            roaming.join("Microsoft\\Windows\\Start Menu\\Programs")
        }),
        desktop: known_folder(&FOLDERID_Desktop)
            .unwrap_or_else(|| env_dir("USERPROFILE").join("Desktop")),
        // bolttorrent_core::Config::default_dir
        data: roaming.join("bolttorrent"),
        temp: std::env::temp_dir(),
        setup_exe: std::env::current_exe()?,
        cmd: std::env::var_os("ComSpec")
            .map(PathBuf::from)
            .unwrap_or_else(|| env_dir("SystemRoot").join("System32\\cmd.exe")),
    })
}

pub fn system() -> io::Result<System> {
    Ok(System {
        fs: Arc::new(RealFs),
        root: Root::user(),
        shell: Arc::new(RealShell),
        procs: Arc::new(RealProcs),
        paths: paths()?,
        ignore_pids: Vec::new(),
        sandbox: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real shortcut writer, into a temp folder (never the Start menu): the target, the
    /// icon and the AppUserModelID come back as written.
    #[test]
    fn shortcuts_keep_their_target_and_app_id() {
        let t = tempfile::tempdir().unwrap();
        let at = t.path().join("BoltTorrent.lnk");
        let target = t.path().join("BoltTorrent").join("bolttorrent.exe");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, b"MZ").unwrap();
        let s = Shortcut {
            target: target.clone(),
            args: String::new(),
            workdir: target.parent().unwrap().to_owned(),
            icon: target.clone(),
            description: "Torrent client".into(),
            app_id: Some(bolttorrent_winint::APP_ID.into()),
        };
        RealShell.write_shortcut(&at, &s).unwrap();
        let back = RealShell.read_shortcut(&at).expect("readable");
        // Windows writes a short name of the temp folder (RUNNER~1) out in full
        let full = |p: &Path| std::fs::canonicalize(p).unwrap();
        assert_eq!(full(&back.target), full(&target));
        assert_eq!(back.app_id.as_deref(), Some(bolttorrent_winint::APP_ID));
        assert_eq!(back.description, "Torrent client");
    }

    #[test]
    fn rename_never_replaces() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a"), t.path().join("b"));
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        assert!(RealFs.rename(&a, &b).is_err());
        assert_eq!(std::fs::read(&b).unwrap(), b"b");
        std::fs::remove_file(&b).unwrap();
        RealFs.rename(&a, &b).unwrap();
        assert!(free_space(t.path()).unwrap() > 0);
    }

    /// The update waits for BoltTorrent like this: it sees the program that runs from the folder, and
    /// goes on once it has ended.
    #[test]
    fn a_program_in_the_folder_is_seen_and_waited_for() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("app").join("bolttorrent.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        std::fs::copy(system.join("PING.EXE"), &exe).unwrap();
        let pid = RealProcs
            .spawn(&exe, &["-n".into(), "3".into(), "127.0.0.1".into()])
            .unwrap();
        let seen = RealProcs.running_in(exe.parent().unwrap());
        assert_eq!(seen.iter().map(|p| p.pid).collect::<Vec<_>>(), [pid], "{seen:?}");
        assert!(RealProcs.running_in(&t.path().join("ap")).is_empty());
        assert!(!RealProcs.wait_exit(pid, Duration::from_millis(50)));
        assert!(RealProcs.wait_exit(pid, Duration::from_secs(30)));
        assert!(RealProcs.running_in(exe.parent().unwrap()).is_empty());
    }

    /// A helper that does not come back (2.1.0's `--do quit` behind its message box) is ended: a
    /// program still running from the folder keeps the old exe from being deleted.
    #[test]
    fn a_helper_that_hangs_is_not_left_behind() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("bolttorrent.exe");
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        std::fs::copy(system.join("PING.EXE"), &exe).unwrap();
        let args = ["-n".into(), "60".into(), "127.0.0.1".into()];
        let r = run_and_end(&exe, &args, Duration::from_millis(400));
        assert_eq!(r.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(RealProcs.running_in(t.path()).is_empty());
        std::fs::remove_file(&exe).expect("nothing holds it");
    }

    /// `--launch-args` reach the started program as they were written, quotes included. By hand:
    /// `wscript.exe` is an optional part of Windows by now.
    #[test]
    #[ignore = "needs wscript.exe"]
    fn a_started_app_gets_its_command_line() {
        let t = tempfile::tempdir().unwrap();
        let (script, out) = (t.path().join("say.vbs"), t.path().join("said.txt"));
        std::fs::write(
            &script,
            format!(
                "Set f = CreateObject(\"Scripting.FileSystemObject\").CreateTextFile(\"{}\")\r\n\
                 For Each a In WScript.Arguments\r\nf.WriteLine a\r\nNext\r\nf.Close\r\n",
                out.display()
            ),
        )
        .unwrap();
        let wscript = PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join("wscript.exe");
        let args = format!(
            "//B //Nologo \"{}\" --shown --config \"D:\\my files\\config.toml\"",
            script.display()
        );
        RealShell.launch_with(&wscript, &args).unwrap();
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if std::fs::read_to_string(&out).is_ok_and(|s| s.contains("config.toml")) {
                break;
            }
        }
        let said = std::fs::read_to_string(&out).unwrap();
        assert_eq!(
            said.lines().collect::<Vec<_>>(),
            ["--shown", "--config", "D:\\my files\\config.toml"]
        );
    }
}
