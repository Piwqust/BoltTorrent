"""Draws the window of the Mac's disk image: the background under the two icons, and the volume's own icon.

    uv run --no-project --with numpy --with pillow python tools/mac/dmg/draw.py

The program and the Applications folder are two poles, and the lightning of the logo strikes from one to the other: it is
the arrow. The ground is cut in steps along the lines of equal distance around the three, as a field runs around charges,
and the lightning is the lamp that lights the steps. All of it is computed from `tools/brand/bolt.py`.

Finder writes the names under the icons in black or in white, as it likes (it depends on the version and on dark mode),
and nobody can tell it which. So each name lies on a tag of a middle grey, where both read equally well (4.6 to 1).
"""
import argparse
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
sys.path.insert(0, str(ROOT / "tools" / "brand"))
import bolt  # noqa: E402

# Points of the window; `layout.py` puts the icons at the same places.
from layout import APP, CAPTION, LINK, MIDDLE, PICTURE, TAG, VIEW, WIDTH, WORDS_AT  # noqa: E402

FONTS = ROOT / "crates/bolttorrent_desktop/assets/fonts"
SS = 2  # each pixel of the 2x picture is computed as SS x SS


def rgb(h):
    """A colour as linear light, where lamps add up."""
    c = np.array([int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)])
    return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)


def srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= .0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - .055)


# ---- distances ---------------------------------------------------------------------------------
def box(x, y, cx, cy, hw, hh, r):
    qx, qy = np.abs(x - cx) - hw + r, np.abs(y - cy) - hh + r
    return np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r


def polygon(x, y, pts):
    d, sign = np.full(x.shape, np.inf, x.dtype), np.ones(x.shape, x.dtype)
    for i in range(len(pts)):
        (ax, ay), (bx, by) = pts[i], pts[i - 1]
        ex, ey, wx, wy = bx - ax, by - ay, x - ax, y - ay
        t = np.clip((wx * ex + wy * ey) / (ex * ex + ey * ey), 0, 1)
        d = np.minimum(d, (wx - ex * t) ** 2 + (wy - ey * t) ** 2)
        a, b, c = y >= ay, y < by, ex * wy > ey * wx
        sign = np.where((a & b & c) | (~a & ~b & ~c), -sign, sign)
    return sign * np.sqrt(d)


def smooth_min(a, b, k):
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.minimum(a, b) - h * h * h * k / 6


def strike(length, cx, cy):
    """The lightning of the logo as an arrow: the same drawing with a longer, leaner stroke, laid on its side so that
    the tip is level with its flat end, or nearly."""
    pts = [((y, -x), r) for x, y, r in bolt.shank(16, 50, 25, 58, 66, 20, 116, .55, 1.6)]
    (ax, ay), (bx, by) = pts[0][0], pts[1][0]  # its flat end
    tip = max(pts, key=lambda p: p[0][0])[0]
    tail = (ax + bx) / 2, (ay + by) / 2
    turn = -.9 * math.atan2(tip[1] - tail[1], tip[0] - tail[0])
    c, s = math.cos(turn), math.sin(turn)
    pts = [(x * c - y * s, x * s + y * c, r) for (x, y), r in pts]
    left, top, right, bottom = bolt.bounds([pts])
    k = length / (right - left)
    return [(cx + (x - (left + right) / 2) * k, cy + (y - (top + bottom) / 2) * k, r * k) for x, y, r in pts]


def blur(f, sigma):
    """A Gaussian, the edges carried on."""
    r = math.ceil(sigma * 3)
    w = np.exp(-np.arange(-r, r + 1, dtype=np.float32) ** 2 / (2 * sigma * sigma))
    w /= w.sum()
    for axis in (0, 1):
        f = np.moveaxis(f, axis, 0)
        wide = np.concatenate([np.repeat(f[:1], r, 0), f, np.repeat(f[-1:], r, 0)])
        f = np.moveaxis(sum(w[i] * wide[i:i + f.shape[0]] for i in range(len(w))), 0, axis)
    return f


def grow(f, size):
    return np.asarray(Image.fromarray(f.astype(np.float32), "F").resize(size, Image.Resampling.BICUBIC))


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# ---- the picture -------------------------------------------------------------------------------
STEPS = [12, 23, 36, 51, 68, 88, 111, 137, 167, 202]
PAD = 20  # points drawn around the picture and cut off: a shadow may come from outside

# the steps from the lowest to the outermost; the lamp and how far it reaches; the room's light; how deep the shadows are;
# the edge that catches the light; the tag under a name and how the words are written
LOOKS = {
    "ink": dict(low="#101013", high="#34343B", lamp="#F0E61A", glow=.24, room=.84, deep=.82, edge="#C4C4CC", lip=.30,
                core=bolt.LEMON, tag="#757577", text="#F4F4F5"),
    "paper": dict(low="#C9C8C1", high="#F6F5F1", lamp=bolt.LEMON, glow=.85, room=1.0, deep=.50, edge="#FFFFFF", lip=.60,
                  core=bolt.LEMON, tag="#757570", text="#0A0A0B"),
    "lemon": dict(low="#AEBB00", high="#E8F526", lamp=bolt.LEMON, glow=0, room=1.0, deep=.62, edge="#FBFFB0", lip=.60,
                  core=bolt.INK, tag="#757A0A", text="#0A0A0B"),
}


def field_at(x, y, arrow):
    """How far a point is from the two icons, the lightning and the names: the steps are its levels."""
    f = smooth_min(box(x, y, *APP, 64.5, 64.5, 30), polygon(x, y, bolt.flat(arrow, 16)) + 1, 96)
    f = smooth_min(f, box(x, y, *LINK, 73, 60, 14), 96)
    for cx in (APP[0], LINK[0]):
        f = smooth_min(f, box(x, y, cx, TAG[1], TAG[0] / 2, TAG[2] / 2, TAG[2] / 2), 34)
    # Between the names the ground is level above the first step: with a hollow there the picture had a face. And
    # below them it is level above the third: the words stand there.
    for (cx, cy, w, h), up in ((MIDDLE, 17), (CAPTION, 43)):
        f = smooth_min(f, np.maximum(box(x, y, cx, cy, w / 2, h / 2, 40), 0) + up, 30)
    return f


def scene(look, scale):
    """The picture without words, `scale` pixels to a point."""
    p = LOOKS[look]
    n = scale * SS
    ax, ay = APP
    lx, ly = LINK
    arrow = strike(150, (ax + 64 + lx - 73) / 2, ay)
    wide, high = PICTURE
    w, h = wide + 2 * PAD, high + 2 * PAD

    # the field is smooth but for the creases between its poles: those are rounded, the more the farther out
    ys, xs = np.mgrid[0:h * 2, 0:w * 2].astype(np.float32)
    coarse = field_at((xs + .5) / 2 - PAD, (ys + .5) / 2 - PAD, arrow)
    for sigma, near, far in ((2.5, 6, 16), (6, 18, 44), (13, 46, 100)):
        t = smooth(coarse, near, far)
        coarse = coarse * (1 - t) + blur(coarse, sigma * 2) * t
    field = grow(coarse, (w * n, h * n))
    ys, xs = np.mgrid[0:h * n, 0:w * n].astype(np.float32)
    x, y = (xs + .5) / n - PAD, (ys + .5) / n - PAD
    d_bolt = polygon(x, y, bolt.flat(arrow, 16))

    # which step a point is on: 0 is the floor the icons stand on
    level = sum((field > s).astype(np.float32) for s in STEPS)
    gy, gx = np.gradient(field, 1 / n)
    g = np.hypot(gx, gy) + 1e-6
    gy = gy / g  # outwards, to the higher step

    up = (level / len(STEPS))[..., None]
    ground = rgb(p["low"]) * (1 - up) + rgb(p["high"]) * up

    # the light of the room comes from above: what is higher throws a shadow down
    shade = np.zeros_like(field)
    throws = 18
    for i in range(1, throws + 1):
        over = np.roll(level, (round(i * .8 * n), round(i * .22 * n)), (0, 1)) - level
        shade = np.maximum(shade, np.clip(over, 0, 2) * (1 - (i - 1) / throws) ** 1.3)
    near = np.zeros_like(field)  # and corners are darker
    for s in STEPS:
        near = np.maximum(near, np.where(field <= s, np.exp(-np.maximum(s - field, 0) / 3.0), 0))
    out = ground * (p["room"] * (1 - p["deep"] * smooth(shade, 0, 1.5)) * (1 - .35 * p["deep"] * near))[..., None]

    # the lamp: its light falls on the floor and climbs the steps
    lamp = rgb(p["lamp"])
    dist = np.maximum(d_bolt, 0)
    if p["glow"]:
        reach = 1 / (1 + (dist / 30) ** 1.9) * np.exp(-level * .16) * (1 - .5 * near)
        if look == "paper":  # paint under a coloured light, rather than light added to white
            out = out * (1 - (1 - lamp) * np.clip(reach * p["glow"], 0, 1)[..., None])
        else:
            out += lamp * (reach * p["glow"])[..., None]

    # the lip of each step: a thin edge that catches the room's light from above and the lamp's from the middle
    lip = np.zeros_like(field)
    for s in STEPS:
        lip = np.maximum(lip, smooth(field, s - .1, s + .1) * (1 - smooth(field, s + .6, s + 1.1)))
    out += rgb(p["edge"]) * (lip * p["lip"] * (.12 + .88 * np.clip(gy, 0, 1)))[..., None]
    if look == "ink":
        out += rgb(bolt.LEMON) * (lip * 1.1 / (1 + (dist / 58) ** 2.3))[..., None]

    # the tags under the names
    for cx in (ax, lx):
        t = box(x, y, cx, TAG[1], TAG[0] / 2, TAG[2] / 2, TAG[2] / 2)
        cover = 1 - smooth(t, -.35, .35)
        under = np.exp(-np.maximum(np.roll(t, round(2.4 * n), 0), 0) / 3.6)
        out *= (1 - .60 * p["deep"] * under * (1 - cover))[..., None]
        out = out * (1 - cover[..., None]) + rgb(p["tag"]) * cover[..., None]
        rim = smooth(t, -1.1, -.3) * cover * np.clip(.5 - (y - TAG[1]) / TAG[2], 0, 1)
        out += (rim * .12)[..., None]

    # the lightning itself, hotter in the middle
    body = 1 - smooth(d_bolt, -.3, .3)
    core = rgb(p["core"])
    hot = smooth(-d_bolt, 1, 14)[..., None] * (np.array([.12, .07, .20]) if p["glow"] else 0)
    if look == "paper":  # on white a lamp needs an outline
        under = np.exp(-np.maximum(d_bolt, 0) / 2.2)
        out *= (1 - .45 * under * (1 - body))[..., None]
    out = out * (1 - body[..., None]) + (core + hot) * body[..., None]

    # where the folder stands: should Finder fail to draw its icon (macOS 26 does at times), the place is still marked
    out += (applications(x, y, lx, ly) * (.05 if look == "ink" else -.14))[..., None]

    if look == "ink":  # the corners of the window step back
        v = np.hypot((x - WIDTH / 2) / (WIDTH * .62), (y - ay) / (VIEW * .86))
        out *= (1 - .55 * smooth(v, .45, 1.25))[..., None]

    im = srgb(out)[PAD * n:-PAD * n, PAD * n:-PAD * n]
    im = im.reshape(high * scale, SS, wide * scale, SS, 3).mean((1, 3))
    # half a level of noise: no bands in the dark
    grain = np.random.default_rng(7).normal(0, .5, (high * scale, wide * scale, 1))
    return Image.fromarray(np.clip(im * 255 + grain + .5, 0, 255).astype(np.uint8), "RGB")


def applications(x, y, cx, cy):
    """The letter A of the Applications folder, three strokes."""
    def stroke(x0, y0, x1, y1, w):
        ex, ey = x1 - x0, y1 - y0
        t = np.clip(((x - x0) * ex + (y - y0) * ey) / (ex * ex + ey * ey), 0, 1)
        return np.hypot(x - x0 - ex * t, y - y0 - ey * t) - w
    d = np.minimum(np.minimum(stroke(cx - 22, cy + 28, cx + 6, cy - 22, 4), stroke(cx - 6, cy - 22, cx + 22, cy + 28, 4)),
                   stroke(cx - 28, cy + 13, cx + 28, cy + 13, 4))
    return 1 - smooth(d, -.4, .4)


# ---- the volume's icon -------------------------------------------------------------------------
def volume(size=1024):
    """A drive seen from the front and a little from above, the sign cut into its lid and lit from inside."""
    n = 2
    ys, xs = np.mgrid[0:size * n, 0:size * n].astype(np.float32)
    u = 1024 / (size * n)
    x, y = (xs + .5) * u, (ys + .5) * u
    cx = 512

    body = box(x, y, cx, 528, 400, 372, 116)         # the whole drive
    lid = box(x, y, cx, 478, 400, 322, 116)          # its lid, above the front
    a = 1 - smooth(body, -1, 1)
    top = 1 - smooth(lid, -1, 1)
    front = np.clip((y - 700) / 200, 0, 1)
    out = rgb("#242429") * (1 - front[..., None] * .62)
    face = rgb("#313138") * (1 - np.clip((y - 156) / 644, 0, 1)[..., None] * .52)
    out = out * (1 - top[..., None]) + face * top[..., None]
    # the edge of the lid catches the light, the seam under it is dark
    rim = smooth(lid, -7, -2) * top
    out += (rim * (.05 + .30 * np.clip((430 - y) / 280, 0, 1)))[..., None]
    out *= (1 - .55 * np.exp(-np.maximum(lid, 0) / 7) * (1 - top))[..., None]

    # the sign, and steps around it as in the window
    k = 4.15
    sign = [[((px - 50) * k + cx, (py - 50) * k + 470, r * k) for px, py, r in s] for s in bolt.sign()]
    d = np.minimum(*(polygon(x, y, bolt.flat(s, 16)) for s in sign))
    f = blur(smooth_min(*(polygon(x, y, bolt.flat(s, 16)) for s in sign), 90)[::4, ::4], 5)
    f = grow(f, (size * n, size * n))
    for i, s in enumerate((30, 62)):
        step = smooth(-f, -s - 1.2, -s + 1.2) * top
        fall = np.exp(-np.maximum(s - f, 0) / 13) * step
        out *= (1 - .10 * step - .42 * fall * np.clip(.65 - (y - 470) / 520, .1, 1))[..., None]
        lip = np.exp(-((f - s) / 2.2) ** 2) * top
        out += rgb(bolt.LEMON) * (lip * (.50, .20)[i])[..., None]
    out += rgb("#F0E61A") * (.30 * top / (1 + (np.maximum(d, 0) / 42) ** 2))[..., None]
    on = 1 - smooth(d, -1, 1)
    hot = smooth(-d, 4, 60)[..., None] * np.array([.10, .06, .16])
    out = out * (1 - on[..., None]) + (rgb(bolt.LEMON) + hot) * on[..., None]

    # the lamp on the front
    led = box(x, y, 800, 848, 26, 8, 8)
    out += rgb(bolt.LEMON) * (.5 * np.exp(-np.maximum(led, 0) / 12) * (1 - top))[..., None]
    out = np.where((led < 0)[..., None], rgb(bolt.LEMON), out)

    shadow = blur(np.roll(a, round(14 / u), 0)[::4, ::4], 11 * size / 1024)
    shadow = grow(shadow, (size * n, size * n)) * .42
    alpha = a + shadow * (1 - a)
    colour = srgb(out) * (a / np.maximum(alpha, 1e-4))[..., None]
    im = np.concatenate([colour * alpha[..., None], alpha[..., None]], 2).reshape(size, n, size, n, 4).mean((1, 3))
    im[..., :3] /= np.maximum(im[..., 3:], 1e-4)
    return Image.fromarray(np.clip(im * 255 + .5, 0, 255).astype(np.uint8), "RGBA")


# ---- words -------------------------------------------------------------------------------------
WORDS = {
    "en": ("Drag BoltTorrent onto Applications", "If macOS stops the first start: System Settings → Privacy & Security → Open Anyway"),
    "ru": ("Перетащите BoltTorrent в папку Applications", "Если macOS не откроет программу: Системные настройки → Конфиденциальность и безопасность → Всё равно открыть"),
}


def font(name, size):
    return ImageFont.truetype(str(FONTS / name), size)


def words(im, look, lang, hint, scale):
    d = ImageDraw.Draw(im, "RGBA")
    c = tuple(int(LOOKS[look]["text"][i:i + 2], 16) for i in (1, 3, 5))
    first, second = WORDS[lang]
    y = WORDS_AT - (10 if hint else 0)
    d.text((WIDTH * scale / 2, y * scale), first, font=font("Inter-Medium.ttf", 14 * scale), fill=(*c, 225), anchor="mm")
    if hint:
        d.text((WIDTH * scale / 2, (y + 21) * scale), second, font=font("Inter-Regular.ttf", 10.5 * scale), fill=(*c, 135), anchor="mm")
    return im


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--out", type=Path, default=HERE)
    a.add_argument("--look", default="ink", choices=LOOKS)
    a.add_argument("--lang", default="en,ru")
    a = a.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    volume().save(a.out / "volume.png", optimize=True)
    big = scene(a.look, 2)
    for lang in a.lang.split(","):
        two = words(big.copy(), a.look, lang, lang == "en", 2)
        one = words(big.resize(PICTURE, Image.Resampling.BOX), a.look, lang, lang == "en", 1)
        for im, name in ((two, f"{lang}@2x.png"), (one, f"{lang}.png")):
            im.save(a.out / name, optimize=True)
            print(a.out / name, im.size, f"{(a.out / name).stat().st_size / 1024:.0f} KB")


if __name__ == "__main__":
    main()
