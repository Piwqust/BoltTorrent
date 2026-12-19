"""README media from the window's own off-screen pictures (tools/readme-media.ps1 calls this).

    py -3.12 -I tools/readme_media.py still   <in.png> <out.png> [--width 1200]
    py -3.12 -I tools/readme_media.py card    <in.png> <out.png> --theme dark|light
    py -3.12 -I tools/readme_media.py looks   <tablo.png> <classic.png> <out.png> --theme dark|light
    py -3.12 -I tools/readme_media.py film    <frames dir> <out base> --theme dark|light [--fps 15]
                                              [--pointer "0 700,600; 1800 983,214 click"]
    py -3.12 -I tools/readme_media.py story   <out base> --theme dark|light <step.png>...
    py -3.12 -I tools/readme_media.py social  <shot.png> <out.png>
    py -3.12 -I tools/readme_media.py sheet   <out.png> <file>...

A film's frames (f<ms>.png from `bolttorrent.exe --film`) come at uneven times; they are put on a
fixed frame rate, every hard cut (a tab switch) gets a short cross-fade, and each frame is laid on a
calm card. Out come <base>.gif, <base>.webp, <base>.mp4 and <base>.png (a still for posters).
The window's own pictures have no pointer: --pointer draws one that glides between the points (times
and places as in --act, in the window's logical pixels) with a ring where it clicks.
Needs Pillow; ffmpeg on PATH for the GIF, WebP and MP4.
"""
import argparse
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont, ImageStat

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "crates" / "bolttorrent_desktop" / "assets" / "fonts"

# The page around the pictures: GitHub's own background in each theme, so the card's rounded
# corners melt into it. The card is a calm tone a step away from the page.
THEMES = {
    "dark": {"page": (13, 17, 23), "card": (22, 25, 29), "line": (48, 54, 61),
             "text": (230, 237, 243), "muted": (139, 148, 158), "accent": (228, 242, 26),
             "shadow": 0},
    "light": {"page": (255, 255, 255), "card": (241, 243, 240), "line": (208, 215, 222),
              "text": (31, 35, 40), "muted": (89, 99, 110), "accent": (10, 10, 11),
              "shadow": 70},
}


def font(weight, size):
    names = {"regular": "Inter-Regular.ttf", "medium": "Inter-Medium.ttf",
             "semibold": "Inter-SemiBold.ttf", "bold": "InterDisplay-Bold.ttf"}
    for f in (FONTS / names[weight], Path("segoeui.ttf")):
        try:
            return ImageFont.truetype(str(f), size)
        except OSError:
            continue
    return ImageFont.load_default()


def rounded_mask(size, radius, scale=4):
    """An anti-aliased rounded-rectangle mask (drawn big, then shrunk)."""
    w, h = size
    big = Image.new("L", (w * scale, h * scale), 0)
    ImageDraw.Draw(big).rounded_rectangle((0, 0, w * scale - 1, h * scale - 1),
                                          radius * scale, fill=255)
    return big.resize(size, Image.Resampling.LANCZOS)


def window_shadow(size, radius, blur, alpha):
    w, h = size
    pad = blur * 3
    sh = Image.new("L", (w + pad * 2, h + pad * 2), 0)
    ImageDraw.Draw(sh).rounded_rectangle((pad, pad + blur // 2, pad + w, pad + h + blur // 2),
                                         radius, fill=alpha)
    return sh.filter(ImageFilter.GaussianBlur(blur)), pad


class Card:
    """Lays a window picture on a rounded card on the page colour, at a fixed output size."""

    def __init__(self, theme, win_size, out_w, pad=44, card_radius=20, win_radius=10, bottom=0):
        self.t = THEMES[theme]
        ww, wh = win_size
        inner_w = out_w - 2 * pad
        self.scale = inner_w / ww
        self.win = (inner_w, round(wh * self.scale))
        # bottom: room under the window, inside the card (the storyboard's step bar)
        self.size = (out_w, self.win[1] + 2 * pad + bottom)
        self.pad = pad
        self.win_mask = rounded_mask(self.win, win_radius)
        base = Image.new("RGB", self.size, self.t["page"])
        card = Image.new("RGB", self.size, self.t["card"])
        base.paste(card, (0, 0), rounded_mask(self.size, card_radius))
        if self.t["shadow"]:
            sh, sp = window_shadow(self.win, win_radius, 18, self.t["shadow"])
            dark = Image.new("RGB", sh.size, (0, 0, 0))
            base.paste(dark, (pad - sp, pad - sp), sh)
        # a hairline around the window, so dark windows stand off a dark card
        ring = Image.new("RGB", (self.win[0] + 2, self.win[1] + 2), self.t["line"])
        base.paste(ring, (pad - 1, pad - 1), rounded_mask(ring.size, win_radius + 1))
        self.base = base

    def frame(self, im):
        out = self.base.copy()
        w = im.convert("RGB").resize(self.win, Image.Resampling.LANCZOS)
        out.paste(w, (self.pad, self.pad), self.win_mask)
        return out


# ---------------------------------------------------------------------------------- encoders

def ffmpeg():
    ff = shutil.which("ffmpeg")
    if not ff:
        sys.exit("ffmpeg is not on PATH: the GIF, WebP and MP4 need it")
    return ff


def ui_palette(images):
    """256 colours for pictures of the window. A plain median cut counts pixels, and the few of the accent
    (a toggle, a chart's line, the bolt in the name) end up in a neighbour's colour; here they get a share."""
    parts = []
    for im in images:
        a = np.asarray(im.convert("RGB"))
        flat = a.reshape(-1, 3)
        strong = flat[flat.max(1).astype(int) - flat.min(1) > 50]
        parts.append(flat)
        if len(strong):
            parts.append(np.resize(strong, (max(len(strong), len(flat) // 8), 3)))
    px = np.concatenate(parts)
    px = px[: len(px) // 512 * 512].reshape(-1, 512, 3)
    return Image.fromarray(px).quantize(256, method=Image.Quantize.MEDIANCUT, kmeans=4, dither=Image.Dither.NONE)


def encode(frames_dir, fps, base: Path):
    ff = ffmpeg()
    pat = str(frames_dir / "c%05d.png")
    common = [ff, "-y", "-loglevel", "error", "-framerate", str(fps), "-i", pat]
    # GIF: one palette for the film (UI colours are few), no dither (clean text, small diffs),
    # only the changed rectangle of each frame stored.
    files = sorted(frames_dir.glob("c*.png"))
    some = [Image.open(f).convert("RGB") for f in files[:: max(1, len(files) // 14)]]
    table = (ui_palette(some).getpalette() + [0] * 768)[:768]
    chart = Image.new("RGB", (16, 16))
    chart.putdata([tuple(table[i:i + 3]) for i in range(0, 768, 3)])
    chart.save(frames_dir / "palette.png")
    subprocess.run(common + ["-i", str(frames_dir / "palette.png"), "-lavfi",
                             "paletteuse=dither=none:diff_mode=rectangle", "-loop", "0",
                             str(base.with_suffix(".gif"))], check=True)
    subprocess.run(common + ["-c:v", "libwebp_anim", "-lossless", "0", "-q:v", "82",
                             "-compression_level", "6", "-preset", "picture", "-loop", "0",
                             str(base.with_suffix(".webp"))], check=True)
    subprocess.run(common + ["-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", "-c:v", "libx264",
                             "-crf", "20", "-preset", "slow", "-pix_fmt", "yuv420p",
                             "-movflags", "+faststart", str(base.with_suffix(".mp4"))],
                   check=True)


def save_png(im, path, full=False):
    """UI pictures have few colours: a 256-colour palette without dither keeps text clean and
    the file a third of the size. `full` keeps every colour (the trophies need them)."""
    if full:
        im.save(path, optimize=True)
        return im
    im = im.convert("RGB")
    q = im.quantize(palette=ui_palette([im]), dither=Image.Dither.NONE)
    q.save(path, optimize=True)
    return q


def diff_level(a, b):
    """How different two frames are (0..255), on small grey copies."""
    sa = a.convert("L").resize((160, 100))
    sb = b.convert("L").resize((160, 100))
    return ImageStat.Stat(ImageChops.difference(sa, sb)).mean[0]


def crossfade_cuts(frames, n_fade, cut_level=9.0):
    """Every hard cut (frame much unlike the one before) fades in over n_fade frames."""
    out = list(frames)
    i = 1
    while i < len(out):
        if diff_level(frames[i - 1], frames[i]) > cut_level:
            before = frames[i - 1]
            for k in range(n_fade):
                j = i + k
                if j >= len(out):
                    break
                a = (k + 1) / (n_fade + 1)
                out[j] = Image.blend(before, frames[j], a)
            i += n_fade
        i += 1
    return out


def size_note(base):
    parts = []
    for ext in (".gif", ".webp", ".mp4"):
        p = base.with_suffix(ext)
        if p.exists():
            parts.append(f"{ext[1:]} {p.stat().st_size / 1e6:.2f} MB")
    return ", ".join(parts)


# ---------------------------------------------------------------------------------- commands

def cmd_still(a):
    im = Image.open(a.inp).convert("RGB")
    if im.width > a.width:
        im = im.resize((a.width, round(im.height * a.width / im.width)), Image.Resampling.LANCZOS)
    q = save_png(im, a.out, a.full)
    print(f"{Path(a.out).name}: {q.width}x{q.height}, {Path(a.out).stat().st_size / 1e3:.0f} KB")


def trim_black(im):
    """The picture without the black lines a window of a fractional size leaves at its edges."""
    box = [0, 0, im.width, im.height]
    for side, step in ((0, 1), (1, 1), (2, -1), (3, -1)):
        for _ in range(3):
            at = box[side] if step > 0 else box[side] - 1
            line = im.crop((at, 0, at + 1, im.height) if side % 2 == 0 else (0, at, im.width, at + 1))
            if ImageStat.Stat(line.convert("L")).mean[0] > 6:
                break
            box[side] += step
    return im.crop(box)


def cmd_card(a):
    """A small window (the installer's) on the calm card, at its own size."""
    im = trim_black(Image.open(a.inp).convert("RGB"))
    pad = 36
    card = Card(a.theme, im.size, im.width + 2 * pad, pad=pad, card_radius=18, win_radius=10)
    out = card.frame(im)
    if out.width > a.width:
        out = out.resize((a.width, round(out.height * a.width / out.width)), Image.Resampling.LANCZOS)
    q = save_png(out, a.out)
    print(f"{Path(a.out).name}: {q.width}x{q.height}, {Path(a.out).stat().st_size / 1e3:.0f} KB")


def cmd_looks(a):
    t = THEMES[a.theme]
    tab = Image.open(a.tablo).convert("RGB")
    cla = Image.open(a.classic).convert("RGB")
    W, H = 2400, 1500
    canvas = Image.new("RGB", (W, H), t["page"])
    card = Image.new("RGB", (W, H), t["card"])
    canvas.paste(card, (0, 0), rounded_mask((W, H), 40))
    ww = 1560
    for im, (x, y) in ((tab, (90, 90)), (cla, (W - ww - 90, H - 90 - round(cla.height * ww / cla.width)))):
        w = im.resize((ww, round(im.height * ww / im.width)), Image.Resampling.LANCZOS)
        sh, sp = window_shadow(w.size, 18, 36, 110 if a.theme == "light" else 160)
        canvas.paste(Image.new("RGB", sh.size, (0, 0, 0)), (x - sp, y - sp), sh)
        ring = Image.new("RGB", (w.width + 4, w.height + 4), t["line"])
        canvas.paste(ring, (x - 2, y - 2), rounded_mask(ring.size, 20))
        canvas.paste(w, (x, y), rounded_mask(w.size, 18))
    d = ImageDraw.Draw(canvas)
    f = font("semibold", 44)
    words = {
        "en": ("Tablo", "big figures, a live graph, tiles", "Classic", "menus, a sidebar, a dense table"),
        "ru": ("Табло", "крупные цифры, живой график, плитки", "Классика", "меню, боковая панель, плотная таблица"),
    }[a.lang]
    d.text((90, H - 150), words[0], font=f, fill=t["text"])
    d.text((90, H - 92), words[1], font=font("regular", 32), fill=t["muted"])
    # Classic's label sits in the free corner, top right
    lab, sub = words[2], words[3]
    x2 = W - 90 - max(d.textlength(lab, font=f), d.textlength(sub, font=font("regular", 32)))
    d.text((x2, 96), lab, font=f, fill=t["text"])
    d.text((x2, 154), sub, font=font("regular", 32), fill=t["muted"])
    out = canvas.resize((1200, round(H * 1200 / W)), Image.Resampling.LANCZOS)
    q = save_png(out, a.out)
    print(f"{Path(a.out).name}: {q.width}x{q.height}, {Path(a.out).stat().st_size / 1e3:.0f} KB")


def parse_pointer(s):
    """"0 700,600; 1800 983,214 click" -> [(ms, x, y, click)]."""
    out = []
    for part in filter(None, (p.strip() for p in (s or "").split(";"))):
        at, xy, *click = part.split()
        x, y = xy.split(",")
        out.append((int(at), float(x), float(y), bool(click)))
    return out


def pointer_at(path, t, glide=620):
    """Where the pointer is at `t` ms, and how long ago it clicked (None: not lately). It stands at a
    point and sets off so as to be at the next one on time."""
    x, y = path[0][1:3]
    since = None
    for at, nx, ny, click in path:
        if t >= at:
            x, y = nx, ny
            if click and t - at < 420:
                since = t - at
        elif t > at - glide:
            k = (t - (at - glide)) / glide
            k = 4 * k**3 if k < 0.5 else 1 - (-2 * k + 2) ** 3 / 2
            x, y = x + (nx - x) * k, y + (ny - y) * k
            break
        else:
            break
    return x, y, since


def draw_pointer(im, x, y, since, scale=1.5, ring=(110, 231, 183)):
    """The arrow of Windows (and a ring that opens where it clicked), drawn big and shrunk."""
    k = 4
    box = 96
    ox, oy = round(x) - box // 2, round(y) - box // 2
    tile = im.crop((ox, oy, ox + box, oy + box)).convert("RGBA").resize((box * k, box * k), Image.Resampling.LANCZOS)
    over = Image.new("RGBA", tile.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(over)
    cx = (x - ox) * k
    cy = (y - oy) * k
    if since is not None:
        p = since / 420
        r = (8 + 18 * (1 - (1 - p) ** 2)) * k
        d.ellipse((cx - r, cy - r, cx + r, cy + r), outline=(*ring, round(230 * (1 - p))), width=3 * k)
    arrow = [(0, 0), (0, 16.5), (3.8, 12.9), (6.3, 18.6), (8.8, 17.5), (6.4, 11.9), (11.6, 11.9)]
    pts = [(cx + px * scale * k, cy + py * scale * k) for px, py in arrow]
    d.polygon(pts, fill=(255, 255, 255, 255))
    d.line(pts + [pts[0], pts[1]], fill=(24, 24, 27, 255), width=round(1.5 * k), joint="curve")
    tile = Image.alpha_composite(tile, over).resize((box, box), Image.Resampling.LANCZOS)
    out = im.copy()
    out.paste(tile.convert("RGB"), (ox, oy))
    return out


def cmd_film(a):
    d = Path(a.dir)
    frames = sorted(d.glob("f*.png"), key=lambda p: int(p.stem[1:]))
    if not frames:
        sys.exit(f"no frames in {d}")
    times = [int(p.stem[1:]) for p in frames]
    t0, t1 = times[0], times[-1]
    step = 1000 / a.fps
    picks, j = [], 0
    t = t0
    while t <= t1:
        while j + 1 < len(times) and times[j + 1] <= t:
            j += 1
        picks.append(frames[j])
        t += step
    first = Image.open(picks[0])
    card = Card(a.theme, first.size, a.width)
    cache = {}
    imgs = []
    for p in picks:
        if p not in cache:
            cache[p] = card.frame(Image.open(p))
        imgs.append(cache[p])
    imgs = crossfade_cuts(imgs, max(1, round(a.fade / step)))
    path = parse_pointer(a.pointer)
    if path:
        # the window's logical pixels -> the frame's (the display's scale: 1, 1.25, 1.5 …) -> the card's
        k = card.scale * round(first.width / a.logical_width * 4) / 4
        for i, im in enumerate(imgs):
            x, y, since = pointer_at(path, t0 + i * step)
            imgs[i] = draw_pointer(im, card.pad + x * k, card.pad + y * k, since)
    # hold the first frame a moment, so the loop's start reads as a start
    imgs = [imgs[0]] * round(a.hold / step) + imgs
    base = Path(a.out)
    base.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for i, im in enumerate(imgs):
            im.save(tmp / f"c{i:05d}.png", compress_level=1)
        encode(tmp, a.fps, base)
    save_png(imgs[min(len(imgs) - 1, round(a.poster / step))], base.with_suffix(".png"))
    print(f"{base.name}: {len(imgs)} frames at {a.fps} fps, {card.size[0]}x{card.size[1]}; "
          f"{size_note(base)}")


def cmd_story(a):
    """add, download, seed: each step's picture on the card with a step bar under it."""
    t = THEMES[a.theme]
    steps = [("1", "Add", "a .torrent, a magnet or a link"),
             ("2", "Download", "on your regular connection"),
             ("3", "Seed", "only through your VPN adapter")]
    if a.lang == "ru":
        steps = [("1", "Добавить", ".torrent, magnet или ссылку"),
                 ("2", "Скачать", "через обычное подключение"),
                 ("3", "Раздать", "только через ваш VPN")]
    shots = [Image.open(p).convert("RGB") for p in a.steps]
    bar_h = 84
    card = Card(a.theme, shots[0].size, a.width, pad=40, bottom=bar_h - 16)
    W, H = card.size
    bar_y = 40 + card.win[1] + 22
    f_num, f_lab, f_sub = font("semibold", 22), font("semibold", 24), font("regular", 19)

    def frame(k, shot_img):
        im = card.frame(shot_img)
        dr = ImageDraw.Draw(im)
        col = (W - 80) // 3
        for i, (n, lab, sub) in enumerate(steps):
            x = 40 + i * col
            y = bar_y
            on = i == k
            # the current step: a short accent line above it, its words in full colour
            if on:
                dr.rounded_rectangle((x, y - 8, x + 56, y - 4), 2, fill=t["accent"])
            dr.text((x, y + 2), f"{n}  {lab}", font=f_lab, fill=t["text"] if on else t["muted"])
            dr.text((x, y + 34), sub, font=f_sub, fill=t["muted"])
        return im

    fps, hold, fade = a.fps, a.hold_s, a.fade_s
    seq = []
    stills = [frame(k, s) for k, s in enumerate(shots)]
    for k, s in enumerate(stills):
        seq += [s] * round(hold * fps)
        nxt = stills[(k + 1) % len(stills)]
        n = max(1, round(fade * fps))
        seq += [Image.blend(s, nxt, (i + 1) / (n + 1)) for i in range(n)]
    base = Path(a.out)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for i, im in enumerate(seq):
            im.save(tmp / f"c{i:05d}.png", compress_level=1)
        encode(tmp, fps, base)
    save_png(stills[2], base.with_suffix(".png"))
    print(f"{base.name}: {len(seq)} frames at {fps} fps, {W}x{H}; {size_note(base)}")


def cmd_social(a):
    """GitHub's social preview (1280x640): the window on the dark card, the name beside it."""
    t = THEMES["dark"]
    W, H = 1280, 640
    im = Image.new("RGB", (W, H), t["card"])
    shot = Image.open(a.inp).convert("RGB")
    ww = 820
    w = shot.resize((ww, round(shot.height * ww / shot.width)), Image.Resampling.LANCZOS)
    x, y = W - ww + 120, 120
    ring = Image.new("RGB", (w.width + 2, w.height + 2), t["line"])
    im.paste(ring, (x - 1, y - 1), rounded_mask(ring.size, 13))
    im.paste(w, (x, y), rounded_mask(w.size, 12))
    d = ImageDraw.Draw(im)
    sys.path.insert(0, str(ROOT / "tools" / "brand"))
    import bolt
    import make
    logo = make.word_image(52, bolt.CHALK, bolt.LEMON)
    im.paste(logo, (64, 214), logo)
    lines = ["A fast BitTorrent client", "for Windows and macOS,", "with two looks to choose from."]
    for i, s in enumerate(lines):
        d.text((66, 310 + i * 40), s, font=font("regular", 29), fill=t["muted"])
    im.save(a.out, optimize=True)
    print(f"{Path(a.out).name}: {W}x{H}, {Path(a.out).stat().st_size / 1e3:.0f} KB")


def cmd_sheet(a):
    """A contact sheet of pictures (and the middle frame of each GIF/WebP) to check them."""
    tiles = []
    for f in a.files:
        im = Image.open(f)
        n = getattr(im, "n_frames", 1)
        picks = [0] if n == 1 else [0, n // 3, (2 * n) // 3, n - 1]
        for k in picks:
            im.seek(k)
            tiles.append((f"{Path(f).name}" + (f" #{k}/{n}" if n > 1 else ""), im.convert("RGB").copy()))
    tw = 420
    cols = 4
    rows = []
    for name, im in tiles:
        rows.append((name, im.resize((tw, round(im.height * tw / im.width)))))
    th = max(im.height for _, im in rows) + 28
    sheet = Image.new("RGB", (cols * (tw + 10) + 10, ((len(rows) + cols - 1) // cols) * (th + 10) + 10), (60, 60, 60))
    d = ImageDraw.Draw(sheet)
    for i, (name, im) in enumerate(rows):
        x, y = 10 + (i % cols) * (tw + 10), 10 + (i // cols) * (th + 10)
        d.text((x, y + 4), name, font=font("regular", 15), fill=(240, 240, 240))
        sheet.paste(im, (x, y + 26))
    sheet.save(a.out)
    print(f"sheet: {len(rows)} tiles -> {a.out}")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("still"); s.add_argument("inp"); s.add_argument("out"); s.add_argument("--width", type=int, default=1200)
    s.add_argument("--full", action="store_true")
    s = sub.add_parser("card"); s.add_argument("inp"); s.add_argument("out"); s.add_argument("--theme", default="dark"); s.add_argument("--width", type=int, default=1200)
    s = sub.add_parser("looks"); s.add_argument("tablo"); s.add_argument("classic"); s.add_argument("out"); s.add_argument("--theme", default="dark")
    s.add_argument("--lang", default="en", choices=["en", "ru"])
    s = sub.add_parser("film"); s.add_argument("dir"); s.add_argument("out"); s.add_argument("--theme", default="dark")
    s.add_argument("--fps", type=int, default=15); s.add_argument("--width", type=int, default=1200)
    s.add_argument("--fade", type=int, default=320, help="ms of cross-fade at each cut")
    s.add_argument("--hold", type=int, default=600, help="ms the first frame is held")
    s.add_argument("--poster", type=int, default=1200, help="ms of the poster frame")
    s.add_argument("--pointer", default="", help="a drawn pointer: \"<ms> <x>,<y> [click]; ...\"")
    s.add_argument("--logical-width", type=float, default=1120, help="the filmed window's width")
    s = sub.add_parser("story"); s.add_argument("--lang", default="en"); s.add_argument("out"); s.add_argument("steps", nargs=3); s.add_argument("--theme", default="dark")
    s.add_argument("--fps", type=int, default=12); s.add_argument("--width", type=int, default=1200)
    s.add_argument("--hold-s", type=float, default=2.4); s.add_argument("--fade-s", type=float, default=0.17)
    s = sub.add_parser("social"); s.add_argument("inp"); s.add_argument("out")
    s = sub.add_parser("sheet"); s.add_argument("out"); s.add_argument("files", nargs="+")
    a = ap.parse_args()
    {"still": cmd_still, "card": cmd_card, "looks": cmd_looks, "film": cmd_film, "story": cmd_story,
     "social": cmd_social, "sheet": cmd_sheet}[a.cmd](a)


if __name__ == "__main__":
    main()
