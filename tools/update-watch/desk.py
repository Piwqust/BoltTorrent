"""What Windows shows of the programs of one folder, moment by moment: processes and windows. They live on a desktop
of their own (CreateDesktop): nothing of it is ever on the screen."""
import ctypes
import msvcrt
import threading
import time
from ctypes import wintypes as W

u = ctypes.WinDLL("user32", use_last_error=True)
k = ctypes.WinDLL("kernel32", use_last_error=True)
g = ctypes.WinDLL("gdi32", use_last_error=True)
d = ctypes.WinDLL("dwmapi", use_last_error=True)
u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
u.CreateDesktopW.restype = W.HANDLE
u.SetThreadDesktop.argtypes = [W.HANDLE]
u.EnumDesktopWindows.argtypes = [W.HANDLE, ctypes.c_void_p, W.LPARAM]
k.OpenProcess.restype = W.HANDLE
k.CreateToolhelp32Snapshot.restype = W.HANDLE
for f in (u.GetDC, g.CreateCompatibleDC, g.CreateDIBSection, g.SelectObject):
    f.restype = W.HANDLE
g.SelectObject.argtypes = [W.HANDLE, W.HANDLE]
g.DeleteObject.argtypes = [W.HANDLE]
g.DeleteDC.argtypes = [W.HANDLE]
u.PrintWindow.argtypes = [W.HWND, W.HANDLE, W.UINT]
u.ReleaseDC.argtypes = [W.HWND, W.HANDLE]
g.CreateCompatibleDC.argtypes = [W.HANDLE]
g.CreateDIBSection.argtypes = [W.HANDLE, ctypes.c_void_p, W.UINT, ctypes.POINTER(ctypes.c_void_p), W.HANDLE, W.DWORD]
u.GetWindow.restype = W.HWND
u.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
k.OpenEventW.restype = W.HANDLE
u.GetWindowLongPtrW.restype = ctypes.c_ssize_t


class PE(ctypes.Structure):
    _fields_ = [("dwSize", W.DWORD), ("cntUsage", W.DWORD), ("pid", W.DWORD), ("heap", ctypes.c_void_p), ("mod", W.DWORD),
                ("threads", W.DWORD), ("parent", W.DWORD), ("pri", W.LONG), ("flags", W.DWORD), ("exe", W.WCHAR * 260)]


class SI(ctypes.Structure):
    _fields_ = [("cb", W.DWORD), ("r", W.LPWSTR), ("desk", W.LPWSTR), ("title", W.LPWSTR)] + [(n, W.DWORD) for n in
                ("x", "y", "xs", "ys", "xc", "yc", "fill", "flags")] + [("show", W.WORD), ("r2", W.WORD), ("r3", ctypes.c_void_p),
                ("i", W.HANDLE), ("o", W.HANDLE), ("e", W.HANDLE)]


class PI(ctypes.Structure):
    _fields_ = [("hp", W.HANDLE), ("ht", W.HANDLE), ("pid", W.DWORD), ("tid", W.DWORD)]


class BI(ctypes.Structure):
    _fields_ = [("size", W.DWORD), ("w", W.LONG), ("h", W.LONG), ("planes", W.WORD), ("bits", W.WORD), ("comp", W.DWORD),
                ("img", W.DWORD), ("a", W.LONG), ("b", W.LONG), ("c", W.DWORD), ("e", W.DWORD), ("pad", W.DWORD * 4)]


def desktop(name):
    h = u.CreateDesktopW(name, None, None, 0, 0x10000000, None)
    if not h:
        raise ctypes.WinError(ctypes.get_last_error())
    return h


def start(exe, args, desk, env, says):
    """Starts a program on the desktop named `desk`; what it says on its two outputs goes to the end of the file `says`."""
    out = msvcrt.get_osfhandle(says.fileno())
    k.SetHandleInformation(W.HANDLE(out), 1, 1)
    si = SI(cb=ctypes.sizeof(SI), desk=desk, flags=0x100, o=out, e=out)
    pi = PI()
    line = ctypes.create_unicode_buffer(f'"{exe}" {args}')
    block = ctypes.create_unicode_buffer("\0".join(f"{a}={b}" for a, b in sorted(env.items(), key=lambda p: p[0].upper())) + "\0\0")
    ok = k.CreateProcessW(exe, line, None, None, True, 0x08000000 | 0x400, block, None, ctypes.byref(si), ctypes.byref(pi))
    if not ok:
        raise ctypes.WinError(ctypes.get_last_error())
    return pi


def processes(known):
    snap = k.CreateToolhelp32Snapshot(2, 0)
    e = PE(dwSize=ctypes.sizeof(PE))
    out = {}
    ok = k.Process32FirstW(W.HANDLE(snap), ctypes.byref(e))
    while ok:
        key = (e.pid, e.exe)
        if key not in known:
            path = ""
            if "bolttorrent" in e.exe.lower():
                h = k.OpenProcess(0x1000, False, e.pid)
                if h:
                    buf = ctypes.create_unicode_buffer(2000)
                    n = W.DWORD(2000)
                    if k.QueryFullProcessImageNameW(W.HANDLE(h), 0, buf, ctypes.byref(n)):
                        path = buf.value
                    k.CloseHandle(W.HANDLE(h))
            known[key] = path
        if known[key]:
            out[e.pid] = (known[key], e.parent)
        ok = k.Process32NextW(W.HANDLE(snap), ctypes.byref(e))
    k.CloseHandle(W.HANDLE(snap))
    return out


def grab(hwnd):
    r = W.RECT()
    u.GetWindowRect(hwnd, ctypes.byref(r))
    w, h = r.right - r.left, r.bottom - r.top
    if w <= 0 or h <= 0 or w > 6000 or h > 4000:
        return None
    dc = u.GetDC(None)
    mem = g.CreateCompatibleDC(dc)
    bi = BI(size=40, w=w, h=-h, planes=1, bits=32)
    bits = ctypes.c_void_p()
    bmp = g.CreateDIBSection(mem, ctypes.byref(bi), 0, ctypes.byref(bits), None, 0)
    old = g.SelectObject(mem, bmp)
    ok = u.PrintWindow(hwnd, mem, 2)
    data = ctypes.string_at(bits, w * h * 4) if ok else None
    g.SelectObject(mem, old)
    g.DeleteObject(bmp)
    g.DeleteDC(mem)
    u.ReleaseDC(None, dc)
    return (w, h, data) if data else None


def look(hwnd):
    """What there is to see of a window."""
    r = W.RECT()
    u.GetWindowRect(hwnd, ctypes.byref(r))
    c = W.DWORD()
    d.DwmGetWindowAttribute(hwnd, 14, ctypes.byref(c), 4)
    vis = bool(u.IsWindowVisible(hwnd))
    return dict(shown=vis and not c.value, iconic=bool(u.IsIconic(hwnd)), zoomed=bool(u.IsZoomed(hwnd)),
                rect=[r.left, r.top, r.right, r.bottom], tool=bool(u.GetWindowLongPtrW(hwnd, -20) & 0x80))


class Watch:
    """Tells `on` of each change in what the programs under `root` show; with `frames` it photographs their windows too,
    that many seconds apart."""

    def __init__(self, root, on, desk, frames=0.0):
        self.root, self.on, self.desk, self.frames = root.lower(), on, desk, frames
        self.now = {}
        self.stop = threading.Event()
        self.pics = []
        self.t = threading.Thread(target=self.run, daemon=True)
        self.t.start()
        if frames:
            self.f = threading.Thread(target=self.film, daemon=True)
            self.f.start()

    def mine(self, path):
        return self.root in path.lower()

    def enum(self, pids):
        found = []
        proto = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)

        def each(h, _):
            pid = W.DWORD()
            u.GetWindowThreadProcessId(h, ctypes.byref(pid))
            if pid.value in pids and not u.GetWindow(h, 4):
                found.append((h, pid.value))
            return True

        cb = proto(each)
        u.EnumDesktopWindows(self.desk, cb, 0)
        return found

    def run(self):
        u.SetThreadDesktop(self.desk)
        known, procs, wins, signs, handles = {}, {}, {}, {}, {}
        while not self.stop.is_set():
            now = {p: v for p, v in processes(known).items() if self.mine(v[0])}
            for p in now.keys() - procs.keys():
                handles[p] = k.OpenProcess(0x1000, False, p)
                self.on("process", pid=p, exe=now[p][0], parent=now[p][1])
            for p in procs.keys() - now.keys():
                code = W.DWORD()
                k.GetExitCodeProcess(W.HANDLE(handles[p]), ctypes.byref(code))
                k.CloseHandle(W.HANDLE(handles.pop(p)))
                self.on("process-end", pid=p, exe=procs[p][0], code=code.value)
            procs = now
            for p in procs:
                for sign in ("make-way", "let-go", "taken-over"):
                    if signs.get((p, sign)) == "set" or "bolttorrent.exe" not in procs[p][0].lower():
                        continue
                    h = signs.get((p, sign)) or k.OpenEventW(0x100000, False, f"Local\\BoltTorrent-{sign}-{p}")
                    if h:
                        signs[(p, sign)] = h
                        if k.WaitForSingleObject(W.HANDLE(h), 0) == 0:
                            self.on(sign, pid=p)
                            signs[(p, sign)] = "set"
                            k.CloseHandle(W.HANDLE(h))
            seen = {}
            for h, pid in self.enum(procs):
                cls = ctypes.create_unicode_buffer(100)
                u.GetClassNameW(h, cls, 100)
                title = ctypes.create_unicode_buffer(200)
                u.InternalGetWindowText(h, title, 200)
                st = look(h)
                if st["shown"] or h in wins:
                    seen[h] = dict(pid=pid, cls=cls.value, title=title.value, **st)
            for h, s in seen.items():
                old = wins.get(h)
                if old != s:
                    self.on("window", hwnd=h, **s)
            for h in wins.keys() - seen.keys():
                self.on("window-gone", hwnd=h, pid=wins[h]["pid"])
            wins = self.now = seen
            time.sleep(0.004)

    def film(self):
        u.SetThreadDesktop(self.desk)
        while not self.stop.is_set():
            t = time.perf_counter()
            for h, s in list(self.now.items()):
                if s["shown"] and not s["iconic"]:
                    p = grab(h)
                    if p:
                        self.pics.append((t, h, p))
            time.sleep(max(0.0, self.frames - (time.perf_counter() - t)))


def click(hwnd, x, y):
    """A press at a place in the window's own logical pixels, as messages: nobody's pointer moves."""
    scale = u.GetDpiForWindow(hwnd) / 96
    at = (int(y * scale) << 16) | (int(x * scale) & 0xFFFF)
    for message, keys, pause in ((0x200, 0, 0.05), (0x201, 1, 0.03), (0x202, 0, 0)):
        u.PostMessageW(hwnd, message, keys, at)
        time.sleep(pause)
