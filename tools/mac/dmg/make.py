"""Packs BoltTorrent.app into the disk image people open: the drawn window of `draw.py`, the program on its left, the
Applications folder on its right, an icon for the volume.

    python tools/mac/dmg/make.py <BoltTorrent.app> <out.dmg> [--lang en|ru]

`tools/mac/build.sh --dmg` runs it, with the two packages of `requirements.txt`. The window is described in the `.DS_Store` of
the volume, written here directly: no Finder is opened or scripted, so it works over ssh and on a build machine.
"""
import argparse
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from ds_store import DSStore
from mac_alias import Alias

from layout import APP, BELOW, ICON, LINK, TEXT, TITLE, VIEW, WIDTH

HERE = Path(__file__).resolve().parent
VOLUME = "BoltTorrent"
# Where the window opens: near the middle of a 13 to 16 inch display.
CORNER = (380, 170)
# Finder never shows a name that begins with «._», not even to those who have hidden files shown.
PICTURE = "._background.tiff"


def run(*args, **more):
    return subprocess.run([str(a) for a in args], check=True, stdout=subprocess.PIPE, **more).stdout


def volume_icon(out, work):
    """volume.png in the sizes of an .icns."""
    folder = work / "volume.iconset"
    folder.mkdir()
    for size in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            name = f"icon_{size}x{size}{'@2x' if scale == 2 else ''}.png"
            run("sips", "-z", size * scale, size * scale, HERE / "volume.png", "--out", folder / name)
    run("iconutil", "-c", "icns", folder, "-o", out)


def window(root, app):
    """How Finder shows the volume."""
    with DSStore.open(str(root / ".DS_Store"), "w+") as d:
        d["."]["vSrn"] = ("long", 1)
        d["."]["bwsp"] = {
            "WindowBounds": f"{{{{{CORNER[0]}, {CORNER[1]}}}, {{{WIDTH}, {VIEW + TITLE}}}}}",
            "ContainerShowSidebar": False, "ShowSidebar": False, "SidebarWidth": 180, "PreviewPaneVisibility": False,
            "ShowPathbar": False, "ShowStatusBar": False, "ShowTabView": False, "ShowToolbar": False,
        }
        d["."]["icvl"] = ("type", b"icnv")
        # No `pBBk` (a bookmark of the picture) beside the alias: with it macOS 26.2 shows no background at all.
        d["."]["icvp"] = {
            "viewOptionsVersion": 1, "arrangeBy": "none",
            "backgroundType": 2, "backgroundImageAlias": Alias.for_file(str(root / PICTURE)).to_bytes(),
            "backgroundColorRed": 1.0, "backgroundColorGreen": 1.0, "backgroundColorBlue": 1.0,
            "gridOffsetX": 0.0, "gridOffsetY": 0.0, "gridSpacing": 100.0,
            "iconSize": float(ICON), "textSize": float(TEXT), "labelOnBottom": True,
            "showIconPreview": True, "showItemInfo": False, "scrollPositionX": 0.0, "scrollPositionY": 0.0,
        }
        d[app]["Iloc"] = APP
        d["Applications"]["Iloc"] = LINK
        # This one is shown to them: it stands below what the window shows.
        d[".VolumeIcon.icns"]["Iloc"] = BELOW


def main():
    a = argparse.ArgumentParser()
    a.add_argument("app", type=Path)
    a.add_argument("out", type=Path)
    a.add_argument("--lang", default="en", choices=["en", "ru"])
    a = a.parse_args()
    work = Path(tempfile.mkdtemp())
    root = work / "mount"
    root.mkdir()
    attached = False
    try:
        size = sum(f.lstat().st_size for f in a.app.rglob("*")) // 1_000_000
        run("hdiutil", "create", "-quiet", "-size", f"{size * 12 // 10 + 30}m", "-fs", "HFS+", "-volname", VOLUME,
            "-type", "UDIF", "-layout", "SPUD", work / "draft.dmg")
        run("hdiutil", "attach", "-quiet", "-nobrowse", "-noautoopen", "-owners", "off", "-mountpoint", root, work / "draft.dmg")
        attached = True
        run("ditto", a.app, root / a.app.name)
        os.symlink("/Applications", root / "Applications")
        # one file with the picture for ordinary displays and for Retina ones
        run("tiffutil", "-cathidpicheck", HERE / f"{a.lang}.png", HERE / f"{a.lang}@2x.png", "-out", root / PICTURE,
            stderr=subprocess.DEVNULL)
        volume_icon(root / ".VolumeIcon.icns", work)
        run("SetFile", "-a", "C", root)  # the volume has an icon of its own
        window(root, a.app.name)
        shutil.rmtree(root / ".fseventsd", ignore_errors=True)
        os.sync()
        run("hdiutil", "detach", "-quiet", root)
        attached = False
        a.out.unlink(missing_ok=True)
        run("hdiutil", "convert", "-quiet", work / "draft.dmg", "-format", "ULMO", "-o", a.out)
    finally:
        if attached:
            subprocess.run(["hdiutil", "detach", "-quiet", "-force", str(root)], check=False)
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
