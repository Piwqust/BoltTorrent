"""The sign of BoltTorrent, drawn as geometry: the head of a bolt and a lightning for its shank, together the letter T.

Everything the program, the installer, the Web UI and the README show of the logo comes from here; `make.py` writes the files.
No dependencies: a shape is a list of corners with a radius at each, `path()` gives it as SVG and `flat()` as a polygon.
"""
import math

LEMON, INK, PAPER, CHALK = "#E4F21A", "#0A0A0B", "#EEEDE8", "#F4F4F5"


def num(v):
    return f"{v:.3f}".rstrip("0").rstrip(".")


def corners(shape):
    """For each corner: where the edge before it ends, where the edge after it begins, the radius and the turn."""
    k = len(shape)
    for i in range(k):
        (x0, y0, _), (x1, y1, r), (x2, y2, _) = shape[i - 1], shape[i], shape[(i + 1) % k]
        ax, ay, bx, by = x0 - x1, y0 - y1, x2 - x1, y2 - y1
        la, lb = math.hypot(ax, ay), math.hypot(bx, by)
        ax, ay, bx, by = ax / la, ay / la, bx / lb, by / lb
        half = math.acos(max(-1.0, min(1.0, ax * bx + ay * by))) / 2
        cut = min(r / math.tan(half), la / 2, lb / 2)
        rad = cut * math.tan(half)
        yield (x1 + ax * cut, y1 + ay * cut), (x1 + bx * cut, y1 + by * cut), rad, ax * by - ay * bx < 0


def path(shapes):
    """The shapes as the `d` of one SVG path."""
    out = []
    for shape in shapes:
        for i, (p, q, r, cw) in enumerate(corners(shape)):
            out.append(f"{'L' if i else 'M'}{num(p[0])} {num(p[1])}")
            if r > 1e-6:
                out.append(f"A{num(r)} {num(r)} 0 0 {int(cw)} {num(q[0])} {num(q[1])}")
        out.append("Z")
    return "".join(out)


def flat(shape, steps=10):
    """The shape as a plain polygon, the arcs cut into chords."""
    pts = []
    for (px, py), (qx, qy), r, cw in corners(shape):
        if r <= 1e-6:
            pts.append((px, py))
            continue
        mx, my, d = (px + qx) / 2, (py + qy) / 2, math.hypot(qx - px, qy - py)
        h = math.sqrt(max(0.0, r * r - d * d / 4))
        nx, ny = -(qy - py) / d, (qx - px) / d
        s = 1 if cw else -1
        cx, cy = mx + nx * h * s, my + ny * h * s
        a0, a1 = math.atan2(py - cy, px - cx), math.atan2(qy - cy, qx - cx)
        if cw and a1 < a0:
            a1 += 2 * math.pi
        if not cw and a1 > a0:
            a1 -= 2 * math.pi
        pts += [(cx + r * math.cos(a0 + (a1 - a0) * i / steps), cy + r * math.sin(a0 + (a1 - a0) * i / steps)) for i in range(steps + 1)]
    return pts


def bounds(shapes):
    """The box of what is really drawn, the rounded corners taken off: (left, top, right, bottom)."""
    pts = [p for s in shapes for p in flat(s, 24)]
    xs, ys = [x for x, _ in pts], [y for _, y in pts]
    return min(xs), min(ys), max(xs), max(ys)


def in_word(shapes):
    """What turns the sign into the T of the name, capitals 100 high: (left, top, scale). The tip goes a hair
    below the line of the letters, as round and pointed letters do."""
    left, top, _, bottom = bounds(shapes)
    return left, top, 101.2 / (bottom - top)


def head(x0, x1, y0, y1, cut, r):
    """The head from the side: flat below, its upper corners cut as on a hexagonal bolt."""
    return [(x0 + cut, y0, r * 1.4), (x1 - cut, y0, r * 1.4), (x1, y0 + cut, r * 1.4), (x1, y1, r), (x0, y1, r), (x0, y0 + cut, r * 1.4)]


def shank(top, a, w, m1, m2, step, bottom, lean, r):
    """The lightning: all its edges but the long one lean alike and its two steps are equal."""
    left = a - lean * (m2 - top)
    right = a + w - lean * (m1 - top)
    tip = left + step - lean * (bottom - m2)
    return [(a, top, r), (a + w, top, r), (right, m1, r * .6), (right + step, m1, r), (tip, bottom, r * .9), (left + step, m2, r * .6), (left, m2, r)]


def sign():
    """The master, in a field of 100 x 100: 76 wide, 96 high."""
    return [head(12, 88, 2, 21.5, 8.5, 1.9), shank(29, 35.5, 36.5, 54.5, 67.5, 15, 98, .30, 1.7)]


def sign_small():
    """For the letters of the title bar and other places under 32 px: a wider gap, a bigger lightning, fewer niceties."""
    return [head(9, 91, 2, 23, 7, 1.2), shank(34, 35, 39, 57, 70, 17, 99, .30, .8)]


# The application's icon at the sizes Windows draws most: whole pixels for every level edge.
# size: head (x0, x1, y0, y1, cut), shank (top, a, w, m1, m2, step, bottom)
PIXELS = {
    16: ((3, 13, 3, 5, .8), (6, 6.7, 4.2, 9, 10, 2.7, 14)),
    20: ((4, 16, 3, 6, 1.2), (7, 8, 5.4, 11, 13, 3.2, 17.6)),
    24: ((5, 19, 4, 7, 1.3), (8, 9.2, 6.4, 13, 15, 3.6, 20.8)),
    32: ((7, 25, 6, 10, 1.7), (12, 12.2, 8.8, 18, 21, 3.8, 27.6)),
    40: ((9, 31, 7, 12, 2.2), (14, 15.4, 10.8, 21, 25, 4.6, 34)),
    48: ((11, 37, 9, 15, 2.7), (17, 18.6, 12.8, 26, 30, 5.4, 41)),
}


def tile(size, part=None):
    """The icon at a size, in its own pixels: (the tile, the sign). `part`: how much of the tile the sign's field
    takes where the size has no drawing of its own; smaller icons want a bigger sign."""
    r = size * .225
    base = [(0, 0, r), (size, 0, r), (size, size, r), (0, size, r)]
    if size in PIXELS and not part:
        h, s = PIXELS[size]
        k = size / 100
        return base, [head(*h, 1.4 * k), shank(*s, .28, 1.2 * k)]
    k, part = size / 100, part or (.70 if size <= 64 else .66)
    move = [[(50 * k + (x - 50) * part * k, 50 * k + (y - 50) * part * k, rr * part * k) for x, y, rr in shape] for shape in sign()]
    return base, move
