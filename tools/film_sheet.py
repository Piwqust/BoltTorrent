"""Frames of `bolttorrent.exe --film` (f<ms>.png) → sheet.png (a contact sheet with times) and
film.mp4 (the frames at their own times, in animation time: wall time / --slow).

    py -3.12 -I tools/film_sheet.py <dir> [--slow 3] [--sheet 16] [--crop x,y,w,h]
"""
import argparse
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def font(size):
    for name in ("segoeui.ttf", "arial.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("dir")
    ap.add_argument("--slow", type=float, default=1.0)
    ap.add_argument("--sheet", type=int, default=16)
    ap.add_argument("--crop", default="")
    a = ap.parse_args()
    d = Path(a.dir)
    frames = sorted(d.glob("f*.png"), key=lambda p: int(p.stem[1:]))
    if not frames:
        sys.exit("no frames")
    times = [int(p.stem[1:]) for p in frames]
    t0 = times[0]
    box = None
    if a.crop:
        x, y, w, h = (int(v) for v in a.crop.split(","))
        box = (x, y, x + w, y + h)

    def load(p):
        im = Image.open(p).convert("RGB")
        return im.crop(box) if box else im

    # ---- the sheet: frames picked evenly, each with its animation time
    pick = frames
    if a.sheet and len(frames) > a.sheet:
        step = (len(frames) - 1) / max(1, a.sheet - 1)
        pick = [frames[round(i * step)] for i in range(a.sheet)]
    first = load(pick[0])
    cols = 4
    scale = min(1.0, 460 / first.width)
    tw, th = int(first.width * scale), int(first.height * scale)
    label = 26
    rows = (len(pick) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * (tw + 12) + 12, rows * (th + label + 12) + 12), (24, 24, 27))
    draw = ImageDraw.Draw(sheet)
    f = font(15)
    for i, p in enumerate(pick):
        im = load(p).resize((tw, th), Image.Resampling.LANCZOS)
        cx, cy = 12 + (i % cols) * (tw + 12), 12 + (i // cols) * (th + label + 12)
        sheet.paste(im, (cx, cy + label))
        ms = (int(p.stem[1:]) - t0) / a.slow
        draw.text((cx, cy + 3), f"+{ms:.0f} ms", fill=(230, 230, 230), font=f)
    sheet.save(d / "sheet.png")

    # ---- the video: each frame held until the next one, in animation time
    ff = shutil.which("ffmpeg")
    if ff:
        lst = d / "frames.txt"
        lines = []
        src = frames[-1]
        for i, p in enumerate(frames):
            nxt = times[i + 1] if i + 1 < len(frames) else times[i] + 40
            dur = max(1, nxt - times[i]) / 1000 / a.slow
            src = p
            if box:
                src = d / "crop" / p.name
                src.parent.mkdir(exist_ok=True)
                load(p).save(src)
            lines.append(f"file '{src.as_posix()}'\nduration {dur:.4f}\n")
        lines.append(f"file '{(src).as_posix()}'\n")
        lst.write_text("".join(lines), encoding="utf-8")
        subprocess.run(
            [ff, "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", str(lst),
             "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2,fps=60", "-pix_fmt", "yuv420p",
             "-c:v", "libx264", "-crf", "18", str(d / "film.mp4")],
            check=True,
        )
    span = (times[-1] - t0) / a.slow
    print(f"{len(frames)} frames over {span:.0f} ms of animation time "
          f"(one every {span / max(1, len(frames) - 1):.1f} ms): {d / 'sheet.png'}")


if __name__ == "__main__":
    main()
