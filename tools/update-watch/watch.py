"""One way an update happens on Windows, timed: py -3.12 watch.py <way> --work <update-test.ps1's folder> --out <folder>.
See README.md."""
import argparse
import functools
import http.server
import json
import os
import shutil
import subprocess
import threading
import time
import winreg

import desk
import world

a = argparse.ArgumentParser()
a.add_argument("way", choices=("button", "quit", "start", "swap"))
a.add_argument("--work", required=True, help="the folder tools\\update-test.ps1 worked in: from\\ and site\\")
a.add_argument("--out", required=True, help="made anew each time")
a.add_argument("--state", choices=("normal", "maximized", "minimized", "tray"), default="normal")
a.add_argument("--torrents", type=int, default=6)
a.add_argument("--film", action="store_true")
o = a.parse_args()
if o.way == "button" and o.state == "maximized":
    a.error("where the buttons are is known in a window of the usual size: look at a maximized one with swap")

# In a window of 1430 × 766: the pill of a new version in the title, and "Update and restart" in the window it opens.
SIZE, PILL, BUTTON = (1430.0, 766.0), (1045, 21), (1037, 709)

out = os.path.abspath(o.out)
if os.path.isdir(out) and os.listdir(out) and not os.path.isdir(os.path.join(out, "box")):
    raise SystemExit(f"{out} is not a folder of this script")
shutil.rmtree(out, ignore_errors=True)
box, data, files = (os.path.join(out, n) for n in ("box", "data", "files"))
for folder in (files, os.path.join(data, "torrents")):
    os.makedirs(folder)
log, lock = [], threading.Lock()


def on(kind, **more):
    with lock:
        log.append(dict(t=time.perf_counter(), kind=kind, **more))


# ---- a list of torrents that are whole, and somebody who takes them ----
w = world.World(on)
seeds, now = [], int(time.time())
for i in range(o.torrents):
    name, size = f"torrent {i + 1:02}.bin", (40 + 7 * i) * 1_000_000 if i < 6 else 400_000
    ih, raw, pieces, plen = world.make_torrent(files, name, size, f"http://127.0.0.1:{w.ports['tracker']}/announce")
    w.sizes[ih] = size, pieces, plen
    torrent = os.path.join(data, "torrents", ih + ".torrent")
    with open(torrent, "wb") as f:
        f.write(raw)
    seeds.append(dict(info_hash=ih, name=name, total_bytes=size, folder=files, torrent_file=torrent, added_unix=now - 90000 * (i + 1),
                      uploaded_total=size * (i + 2), paused=False, kind="intake", finished_unix=now - 80000 * (i + 1),
                      downloaded_total=size, queue_pos=i))


def keep(name, what):
    with open(os.path.join(data, name), "w", encoding="utf8") as f:
        json.dump(what, f)


# Through a proxy it opens no port, so the firewall asks nobody.
keep("seeds.json", {"seeds": seeds, "settings": {"intake_proxy": f"socks5h://127.0.0.1:{w.ports['socks']}", "intake_dht": False,
                                                "intake_utp": False, "intake_lsd": False, "intake_upnp": False}})
keep("window.json", {"lang": "en", "theme": "dark", "look": "tablo", "api_enabled": False, "tray": True,
                     "main_window": {"bounds": [300.0, 200.0, *SIZE], "maximized": o.state == "maximized"},
                     "last_tab": "intake", "last_torrent": seeds[min(2, len(seeds) - 1)]["info_hash"], "layout": {"tabs": {"one_list": True}}})
config = os.path.join(out, "config.toml")
with open(config, "w", encoding="utf8") as f:
    f.write(f"interface = \"bolttorrent-update-test\"\ndata_dir = {json.dumps(data, ensure_ascii=False)}\n")


# ---- what a start of it writes outside of any sandbox ----
# Whose notifications these are, and the tasks of its button in the taskbar (the file's name is Windows' own hash of the
# program's id). Both are the installed BoltTorrent's: they are put back as they were.
SENDER = r"Software\Classes\AppUserModelId\dev.bolttorrent.app"
TASKS = os.path.join(os.environ["APPDATA"], r"Microsoft\Windows\Recent\CustomDestinations\e49f2a36f0450d8c.customDestinations-ms")


def shared():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, SENDER) as key:
            icon = winreg.QueryValueEx(key, "IconUri")[0]
    except OSError:
        icon = None
    try:
        with open(TASKS, "rb") as f:
            return icon, f.read()
    except OSError:
        return icon, None


def put_back(icon, tasks):
    if icon:
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, SENDER) as key:
            winreg.SetValueEx(key, "IconUri", 0, winreg.REG_SZ, icon)
    if tasks:
        with open(TASKS, "wb") as f:
            f.write(tasks)


theirs = shared()


# ---- GitHub, the sandbox and the desktop ----
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


site = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=os.path.join(o.work, "site")))
threading.Thread(target=site.serve_forever, daemon=True).start()
# Nobody is there when only the handover is looked at.
env = dict(os.environ, BOLTTORRENT_UPDATE_BASE=f"http://127.0.0.1:{9 if o.way == 'swap' else site.server_address[1]}")
desk_name = f"bt-update-{os.getpid()}"
place = desk.desktop(desk_name)
app = os.path.join(box, "Programs", "BoltTorrent", "bolttorrent.exe")
subprocess.run([os.path.join(o.work, "from", "bolttorrent-setup.exe"), "--install", "--quiet", "--root", box], creationflags=0x08000000, check=True)
says = open(os.path.join(out, "says.txt"), "ab", buffering=0)
watch = desk.Watch(out, on, place, frames=0.05 if o.film else 0.0)
desk.u.SetThreadDesktop(place)
over = threading.Event()


def run(args="", exe=app):
    return desk.start(exe, f'--config "{config}" {args}', desk_name, env, says)


def launcher():
    """The sandbox only writes down what it would start: it is started here, at once."""
    done = 0
    while not over.is_set():
        try:
            with open(os.path.join(box, "launches.txt"), encoding="utf-8-sig") as f:
                lines = f.read().splitlines()
        except OSError:
            lines = []
        for line in lines[done:]:
            exe, _, args = line.partition("\t")
            on("mark", what="the new one is started")
            desk.start(exe, args, desk_name, env, says)
        done = max(done, len(lines))
        time.sleep(0.003)


threading.Thread(target=launcher, daemon=True).start()


def wait(what, secs, there):
    till = time.perf_counter() + secs
    while time.perf_counter() < till:
        if there():
            return
        time.sleep(0.01)
    print("waited in vain for", what)


def ended(p, secs=20):
    desk.k.WaitForSingleObject(desk.W.HANDLE(p.hp), int(secs * 1000))


def main_window():
    return next((h for h, s in watch.now.items() if s["shown"] and s["cls"] == "Zed::Window" and s["title"].endswith("BoltTorrent")), None)


def handover(pid):
    """What tools\\deploy.ps1 does (`Request-Way`)."""
    ask = desk.k.OpenEventW(0x2, False, f"Local\\BoltTorrent-make-way-{pid}")
    left = desk.k.OpenEventW(0x100000, False, f"Local\\BoltTorrent-let-go-{pid}")
    if not ask or not left:
        raise SystemExit("this version does not know how to make way")
    on("mark", what="go")
    desk.k.SetEvent(desk.W.HANDLE(ask))
    desk.k.WaitForSingleObject(desk.W.HANDLE(left), 30000)
    on("mark", what="the new one is started")
    run()


try:
    first = run("--shown")
    wait("a block", 40, lambda: any(e["kind"] == "block" for e in log))
    wait("the window", 20, main_window)
    if o.way != "swap":
        wait("the download", 40, lambda: os.path.exists(os.path.join(data, "updates", "bolttorrent-update.json")))
    time.sleep(6)
    h = main_window()
    if o.way == "button":
        desk.click(h, *PILL)
        time.sleep(1)
    if o.state in ("minimized", "tray"):
        # Minimise, or the close button, which leaves it in the tray.
        desk.u.PostMessageW(h, *((0x112, 0xF020, 0) if o.state == "minimized" else (0x10, 0, 0)))
        time.sleep(1)
    if o.way == "button":
        on("mark", what="go")
        desk.click(h, *BUTTON)
    elif o.way == "quit":
        on("mark", what="go")
        desk.u.PostMessageW(h, 0x10, 0, 0) if o.state == "tray" else run("--do quit")
    elif o.way == "start":
        run("--do quit")
        ended(first)
        time.sleep(1.5)
        on("mark", what="go")
        run()
    else:
        handover(first.pid)
    if o.way != "quit":
        # In the tray there is no window to wait for: the process, and a moment more.
        mine = lambda: [pid for pid, (exe, _) in desk.processes({}).items() if exe.lower() == app.lower() and pid != first.pid]
        wait("the new one", 60, mine)
        if o.state not in ("minimized", "tray"):
            wait("its window", 30, lambda: any(s["shown"] and s["cls"] == "Zed::Window" and s["pid"] != first.pid for s in list(watch.now.values())))
    time.sleep(4)
finally:
    over.set()
    watch.stop.set()
    time.sleep(0.2)
    with lock:
        events = sorted(log, key=lambda e: e["t"])  # what the end of it all does is not part of it
    # what is left of the sandbox, by its path and pid
    for pid, (path, _) in desk.processes({}).items():
        if path.lower().startswith(out.lower() + os.sep):
            p = desk.k.OpenProcess(1, False, pid)
            desk.k.TerminateProcess(desk.W.HANDLE(p), 1)
    time.sleep(0.5)
    put_back(*theirs)

# ---- what there was to see ----
go = next(e["t"] for e in events if e["kind"] == "mark" and e["what"] == "go")
events = [dict(e, t=round(e["t"] - go, 3)) for e in events]
with open(os.path.join(out, "timeline.jsonl"), "w", encoding="utf8") as f:
    f.writelines(json.dumps(e, ensure_ascii=False) + "\n" for e in events)
seen, since, gaps = set(), None, []
for e in events:
    if e["t"] > -0.5 and e["kind"] != "block":
        print(f"{e['t']:8.3f}  {e['kind']:<12} " + " ".join(f"{k}={os.path.basename(v) if k == 'exe' else v}" for k, v in e.items() if k not in ("t", "kind")))
    if e.get("cls") == "Zed::Window" or e["kind"] == "window-gone":
        # A button in the taskbar is something to see as well.
        (seen.add if e.get("shown") and not e.get("tool") else seen.discard)(e["hwnd"])
        if not seen and since is None:
            since = max(e["t"], 0)
        elif seen and since is not None:
            if e["t"] > 0:
                gaps.append(round(e["t"] - since, 2))
            since = None
blocks = [e["t"] for e in events if e["kind"] == "block"]
still = max((b - a for a, b in zip(blocks, blocks[1:]) if b > 0), default=None)
print(f"\n{o.way}: no window for {' + '.join(map(str, gaps)) or 0} s" + (" and none at the end" if not seen else "")
      + f"; nothing sent for {'ever' if still is None else round(still, 2)} s")

if o.film:
    from PIL import Image, ImageDraw
    folder = os.path.join(out, "film")
    os.makedirs(folder)
    cells = []
    for t, h, (pw, ph, px) in watch.pics:
        if t - go > -0.3 and pw > 400:
            im = Image.frombuffer("RGB", (pw, ph), px, "raw", "BGRX", 0, 1)
            im.save(os.path.join(folder, f"{int((t - go) * 1000):06}-{h:x}.png"))
            cells.append((t - go, h, im.resize((600, ph * 600 // pw))))
    cells = cells[:: max(1, len(cells) // 24)][:24]
    tall = max(im.height for _, _, im in cells)
    sheet = Image.new("RGB", (4 * 606, -(-len(cells) // 4) * (tall + 22)), (60, 60, 60))
    for i, (t, h, im) in enumerate(cells):
        x, y = i % 4 * 606, i // 4 * (tall + 22)
        ImageDraw.Draw(sheet).text((x + 4, y + 2), f"{t:.2f} s   window {h:x}", fill=(255, 255, 255))
        sheet.paste(im, (x, y + 16))
    sheet.save(os.path.join(out, "film.png"))
    print("the film:", os.path.join(out, "film.png"))
