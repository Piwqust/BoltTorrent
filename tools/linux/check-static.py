#!/usr/bin/env python3
"""Starts the static server where routers would: beside a busybox and nothing else, and all alone.

    tools/linux/wsl.sh --root 'tools/linux/check-static.py --dir /home/bolt/target/<name>/dist'
    sudo tools/linux/check-static.py --dir dist/linux

It takes bolttorrent-server-linux-….tar.gz of this processor with `-static` in its name (build-packages.sh --only server-static).
First that it asks for no library, then tools/server_smoke.py with it on this computer. Then two containers with a root nobody can
write: busybox, whose C library is another one, and one that holds the program and not one file more, so no certificates, no time
zones, no home and no shell. In both the Web UI is opened, a torrent is added, and it stops as it should; the second also downloads
one from a tracker that it has to find by its name. Needs podman or docker and root. What it makes is called bt-check-… and taken away.
"""

from __future__ import annotations

import argparse
import importlib.util
import io
import os
import platform
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import threading
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("check_image", HERE / "check-image.py")
image = importlib.util.module_from_spec(spec)
spec.loader.exec_module(image)
smoke, check, until, engine = image.smoke, image.check, image.until, image.engine

# 1.38 with musl. A newer one: `podman pull busybox:musl`, the RepoDigest of the list for all processors.
BUSYBOX = "docker.io/library/busybox@sha256:d08c8fa1bd2ff48a2e28bab531d5076edf66eed42730a526557206210ebe529c"
# What asks for names of a system without a resolver of its own: the first line of /etc/resolv.conf, port 53.
NAMES = "127.0.0.77"


def answer_names() -> None:
    """A name server that knows one thing: every name is this computer. It has no IPv6 address for any."""
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.bind((NAMES, 53))

    def serve() -> None:
        while True:
            ask, who = sock.recvfrom(1500)
            end = ask.index(b"\0", 12) + 5
            a = ask[end - 4 : end - 2] == b"\0\1"
            head = ask[:2] + b"\x81\x80\0\1" + (b"\0\1" if a else b"\0\0") + b"\0\0\0\0"
            record = b"\xc0\x0c\0\1\0\1\0\0\0\x3c\0\4" + socket.inet_aton("127.0.0.1")
            sock.sendto(head + ask[12:end] + (record if a else b""), who)

    threading.Thread(target=serve, daemon=True).start()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dir", type=Path, default=HERE.parent.parent / "dist/linux", help="where the archive is")
    a = ap.parse_args()
    if os.geteuid():
        ap.error("run it as root: containers of their own network, a name server")
    arch = {"x86_64": "x86_64", "aarch64": "arm64"}[platform.machine()]
    archive = a.dir / f"bolttorrent-server-linux-{arch}-static.tar.gz"
    tmp = Path(tempfile.mkdtemp(prefix="bt-check-"))
    os.chmod(tmp, 0o755)
    boxes: list[image.Box] = []
    alone = f"localhost/{image.NAME}-alone:check"

    def box(what: str, *options: str, **more) -> image.Box:
        boxes.append(image.Box(what, "-e", "BOLTTORRENT_DATA_DIR=/data", "-e", "BOLTTORRENT_DOWNLOAD_DIR=/data/downloads",
                               *options, **more))
        return boxes[-1]

    def folder(name: str) -> tuple[Path, list[str]]:
        d = tmp / name
        d.mkdir()
        os.chown(d, 1000, 1000)
        return d, ["--user=1000:1000", "-v", f"{d}:/data"]

    failed = smoke.FAILURES
    try:
        with tarfile.open(archive) as t:
            t.extractall(tmp / "archive", filter="data")
        program = next((tmp / "archive").glob("*/bolttorrent-server"))
        check(subprocess.run([HERE / "pack/needs.sh", "--static", program]).returncode == 0, "it asks for no library")
        check(subprocess.run([sys.executable, "-I", "-X", "utf8", HERE.parent / "server_smoke.py", program]).returncode == 0,
              "everything a server does, on this computer")

        content = os.urandom(40_000)
        torrent, info_hash = smoke.make_torrent("smoke.bin", content, "http://127.0.0.1:9/announce")

        # ---- beside a busybox, as on a router: root without rights, a folder on a drive
        data, options = folder("busybox")
        b = box(BUSYBOX, *options, "-v", f"{program}:/data/bolttorrent-server:ro", "-e", "BOLTTORRENT_WEBUI_ADDRESS=*",
                "-e", "TZ=CET-1CEST,M3.5.0,M10.5.0/3", command=["/bin/sh", "-c", "/data/bolttorrent-server; exit $?"])
        check(b.up(), "starts from a busybox's shell")
        api = smoke.Api(b.port)
        check(api.login(b.password()), "the password of the log signs in")
        code, text = api.add_torrent("smoke.torrent", torrent, Path("/data/downloads"))
        check(code == 200 and list(until(api.torrents, 20)) == [info_hash], f"a torrent is added ({code} {text})")
        check("panicked" not in b.log(), "nothing in it breaks off")
        check(api.call("app/shutdown", {})[0] == 200, "Shut down in the Web UI")
        check(until(lambda: b.state() == "exited", 20) and "BoltTorrent server stopped" in b.log(), "ends by itself")
        check(info_hash in (data / "seeds.json").read_text(encoding="utf-8"), "the list is saved")

        # ---- nothing but the program
        whole = io.BytesIO()
        with tarfile.open(fileobj=whole, mode="w") as t:
            t.add(program, "bolttorrent-server")
        subprocess.run([image.ENGINE, "import", "-", alone], input=whole.getvalue(), check=True, capture_output=True)
        answer_names()
        (tmp / "resolv.conf").write_text(f"nameserver {NAMES}\n")
        seeder = smoke.Seeder()
        tracker = smoke.Tracker(seeder.port)
        url = tracker.url.replace("127.0.0.1", "tracker.bolttorrent.test")
        content = os.urandom(3_000_000)
        torrent, info_hash = smoke.make_torrent("transfer.bin", content, url)
        seeder.torrents[bytes.fromhex(info_hash)] = content
        port = smoke.free_port()
        data, options = folder("alone")
        b = box(alone, "--network=host", *options, "-v", f"{tmp}/resolv.conf:/etc/resolv.conf:ro",
                "-e", "BOLTTORRENT_WEBUI_ADDRESS=127.0.0.1", "-e", f"BOLTTORRENT_WEBUI_PORT={port}",
                "-e", f"BOLTTORRENT_PEER_PORT={smoke.free_port()}", port=port, publish=False, command=["/bolttorrent-server"])
        check(b.up(), "starts where there is nothing but itself")
        check("the one it carries" in b.log() and (data / "certificates.pem").stat().st_size > 100_000,
              "and brings the certificate authorities along")
        api = smoke.Api(port)
        check(api.login(b.password()), "sign-in")
        got = api.set(dht=False, lsd=False, upnp=False, encryption=2)
        check(got[0] == 200, f"settings for a transfer on this computer {got}")
        api.add_torrent("transfer.torrent", torrent, Path("/data/downloads"))
        there = data / "downloads/transfer.bin"
        check(until(lambda: there.exists() and there.read_bytes() == content, 60), "a file came whole, from a tracker found by its name")
        check("panicked" not in b.log(), "nothing in it breaks off")
        b.stop("with a running torrent, as the first process")
        events = tracker.told(info_hash)
        check(events[-1:] == ["stopped"], f"the tracker was told goodbye: {events}")
    finally:
        for b in boxes:
            if failed:
                print(f"---- {b.name}\n{b.log()}")
            b.remove()
        engine("rmi", "-f", alone, ok=False)
        shutil.rmtree(tmp, ignore_errors=True)
    print(f"FAILED: {len(failed)}" if failed else "all passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
