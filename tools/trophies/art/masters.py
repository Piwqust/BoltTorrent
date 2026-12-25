"""Skills: a feed, a search indexer, a torrent of one's own, the schedule, categories and tags.

The letter box is put up and gets its post, the magnifying glass opens its eye, catches its hat and finds, the
scroll springs open to be signed and sealed, the alarm clock rolls in and rings, the tags ride a merry-go-round."""
from functools import cache

from space import *  # noqa: F403
from art import trophy
from art.air import Upright, beats, blinks


INK = "#43557e"


def add_(at, dx, dy):
    """A place and what is added to it."""
    return lambda f: (at(f)[0] + dx(f), at(f)[1] + dy(f))


def envelope(g, w, h, paper="#ffffff", seal="#ff4a55"):
    """A letter round (0, 0), its flap to the eye."""
    b = rrect(-w / 2, -h / 2, w, h, 6)
    g.stroke(b, INK, 13)
    g.fill(b, lin((-w / 2, -h / 2), (w / 2, h / 2), paper, tone(paper, -0.05), tone(paper, -0.16)))
    for s in (-1, 1):
        g.stroke(poly((s * (w / 2 - 5), h / 2 - 5), (s * w * 0.1, 0), closed=False), INK, 3.6, o=45)
    flap = poly((-w / 2 + 4, -h / 2 + 3), (w / 2 - 4, -h / 2 + 3), (0, h * 0.16, 6))
    g.fill(flap, lin((0, -h / 2), (0, h * 0.16), "#ffffff", tone(paper, -0.03)))
    g.stroke(poly((-w / 2 + 4, -h / 2 + 4), (0, h * 0.14), (w / 2 - 4, -h / 2 + 4), closed=False, r=4), INK, 5)
    g.fill(ell(0, h * 0.09, h * 0.19), mix(seal, "#400010", 0.45))
    g.fill(ell(0, h * 0.08, h * 0.135), rad((-h * 0.04, h * 0.03), h * 0.2, (0, "#ffd0cc"), (0.45, seal), (1, tone(seal, -0.12))))


class Letter:
    """A letter that opens, drawn round (0, 0) as `envelope` is: its back, its flap, what comes out of it, its pocket.
    `flap(f)`: 0 shut, 180 up. `out(f)`: how far the heart is out of it, `beat(f)`: how large it is."""

    def __init__(self, g, w, h, flap, out, beat, paper="#ffffff", seal="#ff4a55"):
        b, y = rrect(-w / 2, -h / 2, w, h, 6), -h / 2
        up = B(lambda f: 100 if flap(f) >= 90 else 0, 1)
        shut = B(lambda f: 0 if flap(f) >= 90 else 100, 1)
        tall = B(lambda f: (100, 100 * max(abs(cos(flap(f))), 0.03)), 2)
        g.stroke(b, INK, 13)
        g.fill(b, lin((0, y), (0, h / 2), tone(paper, -0.24), tone(paper, -0.14)))
        lifted = g.group(o=up).group(pivot=(0, y + 3), s=tall)
        p = poly((-w / 2 + 4, y + 3), (0, y - h * 0.62, 6), (w / 2 - 4, y + 3))
        lifted.stroke(p, INK, 13)
        lifted.fill(p, lin((0, y - h * 0.62), (0, y), tone(paper, -0.05), tone(paper, -0.18)))
        # The heart, with a light of its own.
        m = enamel("#ff3d5a")
        high = (lambda f: lerp(14, y - 24, out(f)))
        q = g.group(d=B(lambda f: (0, high(f)), 1), s=B(lambda f: (100 * beat(f),) * 2, 1), o=up)
        glow(q, (0, 0), 62, "#ff7a90", 0.55)
        heart = Path([(0, 34, -9, 26, 9, 26), (38, -9, 38, 9, 38, -36), (0, -17, 8, -35, -8, -35), (-38, -9, -38, -36, -38, 9)])
        q.stroke(heart, m.dark, 13)
        body(q, heart, m, w=4, edge=4)
        q.fill(ell(-19, -16, 8, 5.5, -35), "#ffffff", o=92)
        # The pocket: the same paper without its flap.
        pocket = poly((-w / 2, y + 5), (0, h * 0.10, 5), (w / 2, y + 5), (w / 2, h / 2, 6), (-w / 2, h / 2, 6))
        g.fill(pocket, lin((-w / 2, -h / 2), (w / 2, h / 2), paper, tone(paper, -0.05), tone(paper, -0.16)))
        g.group(o=up).stroke(poly((-w / 2 + 1, y + 5), (0, h * 0.10), (w / 2 - 1, y + 5), closed=False, r=5), INK, 5)
        for s in (-1, 1):
            g.stroke(poly((s * (w / 2 - 5), h / 2 - 5), (s * w * 0.1, h * 0.06), closed=False), INK, 3.6, o=45)
        k = g.group(o=shut).group(pivot=(0, y + 3), s=tall)
        k.fill(poly((-w / 2 + 4, y + 3), (w / 2 - 4, y + 3), (0, h * 0.16, 6)), lin((0, y), (0, h * 0.16), "#ffffff", tone(paper, -0.03)))
        k.stroke(poly((-w / 2 + 4, y + 4), (0, h * 0.14), (w / 2 - 4, y + 4), closed=False, r=4), INK, 5)
        k.fill(ell(0, h * 0.09, h * 0.19), mix(seal, "#400010", 0.45))
        k.fill(ell(0, h * 0.08, h * 0.135), rad((-h * 0.04, h * 0.03), h * 0.2, (0, "#ffd0cc"), (0.45, seal), (1, tone(seal, -0.12))))


@trophy("feeds", fit=(0.98, (270, 490)), acts=True, plays=True)
def feeds(t):
    """The post is put up, the box drops on it and lets its door fall; three letters fly in, and the flag goes up.
    Under the pointer there is a letter for you: it climbs out of the box, opens its flap, and a heart comes up out of it and
    beats; then it shuts and slips back to the others."""
    down, opens, eats, flag_ = 32, 40, (72, 84, 96), 104
    frees, there, unfolds, folds, goes, home = 9, 32, 34, 92, 99, 120
    if t.plays:
        gives = act(t, (0, 0), (5, 0.6), (frees, 0, "out"), (frees + 5, 1.3), (frees + 16, -0.6), (frees + 28, 0.2), (frees + 38, 0), (home - 4, 0, "out"), (home + 1, -1.7), (home + 12, 0.8), (home + 24, -0.3), (home + 36, 0), (END, 0))
    orange, wood, green = enamel("#ff8a1e"), enamel("#9a6236"), enamel("#4cae44")
    cx, FLOOR, BASE, R, LEG, LONG = 292, 486, 338, 90, 74, 150
    YC = BASE - LEG
    yaw = add(come(t, (0, 78, "out"), (down, 38), (down + 12, 45), (down + 26, 42), (END, 42)), t.live(sway(10)))
    step = grid(t, yaw, down + 26)
    s = Upright(yaw, c=(cx, 300), step=step)
    if t.enters:
        shadow_of(t, 488, 126, cx=cx, height=lambda f: -150 * (1 - smooth(f / 16)))
    else:
        shadow_of(t, 488, 126, cx=cx)
    push = add(*[(lambda f, a=a: 1.0 * settle(f, a, 1, 18, 0.12) * smooth((f - a) / 3)) for a in eats]) if t.enters else (lambda f: 0.0)
    lean = (lambda f: 0.035 * push(f))
    root = pose(t, "body", None, (cx, FLOOR), lean=lean if t.enters else (lambda f: -0.022 * gives(f)) if t.plays else None, step=beats(t, eats[0], eats[-1] + 40, 3))

    # The post stands in grass; the blades behind it first.
    def blades(name, rows):
        for i, (x, a, long) in enumerate(rows):
            g = t.layer(name, None, pivot=(cx + x, 489), r=B(add(come(t, (0, a * 0.2), (4 + 2 * i, a * 0.2, "out"), (14 + 2 * i, a * 1.25), (24 + 2 * i, a), (down, a, "out"), (down + 6, a * 1.35), (down + 20, a), (END, a)), t.live(sway(3, 1, i / 5))), beats(t, 0, down + 20, 3)),
                        s=B(lambda f, i=i: (100 * come(t, (0, 0.0), (2 * i, 0.0, "out"), (12 + 2 * i, 1.12), (22 + 2 * i, 1), (END, 1))(f),) * 2, beats(t, 0, 34, 3)))
            p = leaf(cx + x, 489, 0, long, 13 + long * 0.1)
            g.stroke(p, green.dark, 12)
            g.fill(p, lin((cx + x, 488 - long), (cx + x, 488), "#a5e85c", "#4cae44", "#247a34"))
    blades("grass", ((-56, -30, 44), (-26, -10, 60), (34, 14, 58), (64, 34, 42)))
    post = t.layer("post", root, pivot=(cx, FLOOR), s=B(lambda f: (100 * come(t, (0, 0.5), (10, 1.04), (16, 1), (END, 1))(f), 100 * come(t, (0, 0.0, "out"), (13, 1.1), (21, 0.97), (28, 1), (down, 1, "out"), (down + 5, 0.93), (down + 13, 1.02), (down + 22, 1), (END, 1))(f)), beats(t, 0, down + 22, 2)))

    def grain(i, h, lay):
        if i > 3:
            for r in (6, 14) if t.enters else ():
                h.stroke(lay(ell(3, 0, r)), wood.dark, 3, o=48)
            return
        for x, bend_ in ((-9, 4), (10, -4)):
            h.stroke(lay(spline((x, -24), (x + bend_, 14), (x - bend_, 64), closed=False)), wood.dark, 3.6, o=48)
    solid3(post, box(-25, -79, -25, 25, 79, 25), lambda f: View(yaw(f), s.pitch(f), c=(cx, FLOOR - 79)), wood, step=step, on=grain, gain=1.2, level=0.36, edge=2.6, edge_o=55)
    blades("grass front", ((-40, -20, 34), (-4, 3, 32), (44, 24, 36)))

    # Lands on the post, a little late to stop.
    high = come(t, (0, -60), (9, -60, "out"), (18, -96, "in"), (down, 0, "out"), (down + 5, 10), (down + 13, -3), (down + 22, 0), (END, 0))
    size = come(t, (0, 0), (9, 0, "out"), (22, 0.92), (down, 1), (END, 1))
    tip_ = come(t, (0, -16), (9, -16), (down - 2, 4), (down + 7, -3), (down + 17, 1.5), (down + 27, 0), (END, 0))
    flat = come(t, (0, 0), (down - 6, -0.03), (down, 0, "out"), (down + 5, 0.06), (down + 14, -0.02), (down + 23, 0), (END, 0))
    bx = pose(t, "box", root, (cx, BASE), d=lambda f: (0, high(f)), k=size, r=add(tip_, lambda f: -1.2 * push(f)) if not t.plays else (lambda f: -1.6 * gives(f)), squash=flat if not t.plays else (lambda f: 0.012 * gives(f)), step=beats(t, 0, eats[-1] + 40, 2))

    def skin(f, x, y, z=None):
        """A point of the box's side: x along it from the middle, y as on paper; above its shoulder it goes over the arch."""
        r = R + (z or 0.0)
        a = max(0.0, (YC - y) / R)
        return s.at(f, cx + x, YC - r * math.sin(a) if a else y, r * math.cos(a))

    def on(path, z=None):
        return Morph(lambda f: path.map(lambda x, y: skin(f, x, y, z)), step)

    def shell(f):
        a, p = yaw(f), s.pitch(f)
        top = 180 - math.degrees(math.atan2(cos(p) / cos(PITCH) * cos(a), sin(p)))       # where the eye grazes the arch
        ribs = []
        for x, a0, a1 in ((-LONG, 0, top), (LONG, top, 0)):
            ribs.append(arc(0, YC, R, R, -a0, -a1, 4).map(lambda z, y, x=x: s.at(f, cx + x, y, z)))
        low = [Path([(*s.at(f, cx + x, BASE, R),) * 3], False) for x in (-LONG, LONG)]
        return join(low[0], *ribs, low[1])
    l = t.layer("tin", bx)
    body_ = Morph(shell, step)
    x0, y0, x1, y1 = body_.bbox()
    l.paint(body_, (orange.dark, 100, 16), lin((x0 + 150, y0), (x0 + 172, y1 - 14), (0, "#ffe0ae"), (0.10, "#ffc26e"), (0.34, "#ff9f3a"), (0.62, "#ff8412"), (0.86, "#dd5f0a"), (1, "#b84604")))
    # Two pressed ribs near its ends, and a hem along the foot.
    for x in (-LONG + 22, LONG - 20):
        l.stroke(Morph(lambda f, x=x: arc(0, YC, R, R, 0, -92, 4).map(lambda z, y: s.at(f, cx + x, y, z)), step), "#b84604", 3.4, o=40)
    l.stroke(on(poly((-LONG + 8, BASE - 13), (LONG - 8, BASE - 13), closed=False)), "#8f3404", 5, o=40)
    # Air mail stripes run along its shoulder.
    ya, yb = YC - 50, YC - 28
    l.fill(on(poly((-LONG + 30, ya), (LONG - 32, ya), (LONG - 32, yb), (-LONG + 30, yb))), "#fff3dc")
    for i in range(8):
        x = -LONG + 36 + 29.5 * i
        l.fill(on(poly((x, yb), (x + 10, ya), (x + 24, ya), (x + 14, yb))), "#e83246" if i % 2 else "#2265c1")
    l.stroke(Morph(lambda f: join(Path([(*skin(f, x, YC - 78),) * 3 for x in (-LONG + 30, LONG - 38)], False), arc(0, YC, R, R, -50, -16, 3).map(lambda z, y: s.at(f, cx + LONG - 14, y, z)), closed=False), step), "#fff5e0", 7, o=85)
    # The sign of a feed: with every letter its waves light up one after another; in the calm they do it softly.
    sx, sy = -84, 316
    for i, r in enumerate((0, 38, 70)):
        def beat(f, i=i):
            if t.enters:
                return max(during(f, a + 2 + 5 * i, a + 13 + 5 * i, 4) for a in eats)
            if t.plays:
                # It sends with every beat of the heart.
                return max(during(f, a + 6 * i, a + 13 + 6 * i, 5) for a in (50, 72))
            return 0.8 * during(f, 24 + 9 * i, 58 + 9 * i, 14) + 0.8 * during(f, 114 + 9 * i, 148 + 9 * i, 14)
        tint = B(lambda f, beat=beat: mix("#fff6e2", "#ffe036", beat(f)), beats(t, eats[0], eats[-1] + 28, 3, 6))
        if not r:
            l.paint(on(ell(sx, sy, 14, 13)), (orange.dark, 100, 11), (tint,))
        else:
            l.paint(on(arc(sx - 4, sy + 4, r, r, 272, 358, 4)), (orange.dark, 100, 25), (tint, 100, 14))

    # The flag lies along the side and stands up when there is post.
    lift = add(come(t, (0, -84), (down, -84, "out"), (down + 6, -76), (down + 16, -86), (down + 26, -84), (flag_, -84, "out"), (flag_ + 9, 10), (flag_ + 19, -8), (flag_ + 30, 4), (flag_ + 42, -1), (flag_ + 52, 0), (END, 0)), t.live(sway(1.6, 1, -0.12)),
               act(t, (0, 0), (6, 4), (15, -9), (27, 6), (39, -2), (50, 0), (home - 2, 0, "out"), (home + 6, -13), (home + 18, 8), (home + 31, -4), (home + 45, 0), (END, 0)))
    red, pivot = enamel("#f2323f"), (cx + 84, 252)
    fl = t.layer("flag", bx)
    pl = s.plane(fl, R + 5)
    turn_ = beats(t, down, flag_ + 52, 2)
    g = pl.group(pivot=pivot, r=B(lift, turn_))
    pole, cloth = rrect(pivot[0] - 7, 74, 14, 178, 5), rrect(pivot[0] - 6, 56, 88, 58, 7)
    mast = Mat([red.dark], ["#ff9a92", "#f2323f", "#b30f2c"], "#ffd3cd", "#8c0f20", ["#c41b30", "#8c0f20"])
    for q in (pole, cloth):
        s.deep(g, R + 5, R + 5).stroke(q, red.dark, 15)
    g.fill(pole, lin((pivot[0] - 7, 0), (pivot[0] + 7, 0), "#ff9a92", "#f2323f", "#b30f2c"))
    s.block(g, cloth, R - 1, R + 8, mast, w=15, n=3, at=R + 5)
    body(s.deep(g, R + 8, R + 5), cloth, red, w=5, edge=5, inset=6)
    pl.fill(ell(*pivot, 18, 17), red.dark)
    pl.fill(ell(pivot[0] - 1, pivot[1] - 1, 11, 10), rad((pivot[0] - 4, pivot[1] - 5), 15, "#ffffff", "#ffb0a8", "#f2323f"))

    # The mouth is the end of the box to the left: what is drawn at x = cx + z stands z before the axis.
    def arch(k, y1=BASE, x=cx):
        c = 0.5523 * k
        return Path([(x - k, y1) * 3, (x - k, YC, x - k, YC, x - k, YC - c), (x, YC - k, x - c, YC - k, x + c, YC - k), (x + k, YC, x + k, YC - c, x + k, YC), (x + k, y1) * 3])
    front = t.layer("mouth", bx)
    end = dict(az=-90, o=(-LONG, 0))
    rim, hole = arch(R + 3), arch(R - 15, BASE - 12)
    m = s.plane(front, 0, **end)
    s.block(m, rim, -10, 6, Mat([orange.dark], ["#ffa23c"], "#ffe2b4", "#a23c04", ["#ffb457", "#d65d08"]), n=3, at=0, az=-90)
    m = s.deep(m, 6, 0, -90)
    m.fill(rim, lin((cx - 90, 170), (cx + 80, 338), "#ffe3b4", "#ffb052", "#f07a14", "#d45c08"))
    m.stroke(rim.inset(5), lin((cx - 90, 170), (cx + 60, 338), (0, "#fff6e4", 0.95), (0.6, "#fff6e4", 0)), 4.5)
    # Inside: the far wall takes some light, the rest is dark.
    m.fill(hole, lin((cx - 74, 0), (cx + 74, 0), "#7a3208", "#4a1a04", "#2a0c02"))
    m.stroke(hole, orange.dark, 7)

    # What is in it: the pile, and three that come by air and land on it.
    papers = ("#bfe3ff", "#ffe7b8", "#ffffff")
    pile = s.sheet(t, "letters", bx, 0, az=-90, o=(-LONG, 0)).clip(hole.inset(3))
    lies = ((-14, 296, -13, -34, "#ffffff", 0), (16, 262, 11, -46, papers[0], eats[0]), (-10, 276, -9, -32, papers[1], eats[1]), (6, 298, 7, -20, papers[2], eats[2]))
    for z, y, r, deep_, col, born in sorted(lies, key=lambda q: q[3]):
        g = s.deep(pile, deep_, 0, -90)
        jolt = (lambda f, y=y: 5 * max(0.0, push(f)) if t.enters else 0.0)
        g = g.group(d=B(lambda f, z=z, y=y, jolt=jolt: (cx + z, y + jolt(f)), beats(t, eats[0], eats[-1] + 30, 3)), r=r, o=B(lambda f, born=born: 100 if f >= born else 0, 1) if t.enters and born else 100)
        if t.plays and deep_ == -20:
            # The nearest of them comes forward in the mouth; from there on it is a letter of its own.
            come_ = act(t, (0, 0), (2, 0), (frees, 1), (home, 1, "out"), (home + 9, 0), (END, 0))

            def nearer(f, r=r):
                a, p, k = yaw(f) - 90, s.pitch(f), 20 * come_(f)
                x, y = k * math.tan(math.radians(a)), k * sin(p) * cos(PITCH) / cos(p) / cos(a) - 6 * come_(f)
                return x * cos(r) + y * sin(r), y * cos(r) - x * sin(r)         # it lies aslant itself
            g = g.group(d=B(nearer, 1), r=B(lambda f, r=r: -r * come_(f) - 5 * math.sin(f * 0.7) * during(f, 0, frees, 4), 1), o=B(lambda f: 0 if frees <= f < home else 100, 1))
        envelope(g, 112, 74, col)

    # The door hangs on the lower edge of the mouth. Shut it is 0, lying flat 90.
    hang = add(come(t, (0, 0), (opens, 0, "in"), (opens + 13, 138, "out"), (opens + 21, 108), (opens + 30, 127), (opens + 40, 119), (opens + 50, 122), (END, 122)), lambda f: 5 * push(f), t.live(sway(1.8, 1, -0.1)),
               act(t, (0, 0), (frees, -3, "out"), (frees + 7, 9), (frees + 18, -4), (frees + 30, 0), (goes + 6, 0), (home, -12, "out"), (home + 9, 9), (home + 20, -5), (home + 32, 2), (home + 44, 0), (END, 0)))
    leafy = arch(R - 8, BASE)
    swing_ = beats(t, opens, eats[-1] + 34, 2)
    if not t.enters:
        swing_ = step if not t.plays else beats(t, 0, 0, 4)

    def door(q, out=0.0):
        """A drawing on the door, `out` before its outer side."""
        def at(f, x, y):
            w, h = hang(f), BASE - y
            return s.at(f, cx - LONG - 8 - h * sin(w) - out * cos(w), BASE - 2 - h * cos(w) + out * sin(w), x - cx)
        return Morph(lambda f: q.map(lambda x, y: at(f, x, y)), sorted({*swing_, *step}) if t.enters else swing_)
    inner = (lambda f: math.tan(math.radians(clamp(hang(f), 0, 89.9))) > sin(yaw(f)) / math.tan(math.radians(s.pitch(f))) if hang(f) < 90 else True)
    d = t.layer("door", bx)
    for q in (door(leafy, 5), door(leafy, -5)):
        d.stroke(q, orange.dark, 15)
    d.fill(door(leafy, 5), "#b84604")
    x0, y0, x1, y1 = door(leafy).bbox()
    a = d.group(o=B(lambda f: 100 if inner(f) else 0, 1)) if t.enters else d
    a.fill(door(leafy, -5), lin((x1, y0), (x0, y1), "#c4560a", "#f58a22", "#ffb75c"))
    a.stroke(door(leafy.inset(12), -5), "#a23c04", 4, o=55)
    a.stroke(door(leafy.inset(15.5), -5), "#ffdca6", 2.6, o=70)
    a.fill(door(ell(cx, YC - 56, 11, 9), -5), orange.dark)
    if t.enters:
        a = d.group(o=B(lambda f: 0 if inner(f) else 100, 1))
        a.fill(door(leafy, 5), lin((cx - 175, 180), (cx - 60, 380), "#ffd9a0", "#ff9d38", "#ea700e"))
        a.stroke(door(leafy.inset(8), 5), "#fff0d2", 5, o=70)
        a.fill(door(ell(cx, YC - 40, 17, 16), 6), orange.dark)
        a.fill(door(ell(cx, YC - 41, 11, 10), 8), "#ffd75a")

    # They come round from behind the box, each a card that turns on its way, and go in.
    for i, land in enumerate(eats if t.enters else ()):
        z, y, r, deep_, col, _ = lies[i + 1]
        t0 = land - 30

        def way(f, z=z, y=y, deep_=deep_, i=i, t0=t0):
            q = clamp((f - t0) / 30)
            a, b, c, e = (170, 176 - 14 * i, -120), (20, 26 + 18 * i, 40), (-330 - 10 * i, 60 + 24 * i, 100), (-LONG + 6 + deep_ * -1, y, z)
            u = 1 - q
            return [u ** 3 * a[k] + 3 * u * u * q * b[k] + 3 * u * q * q * c[k] + q ** 3 * e[k] for k in range(3)]
        keys_ = [t0, *range(t0, land + 1, 2)]
        g = t.layer("letter", bx, pivot=(0, 0), ip=t0, op=land, d=B(lambda f, way=way: s.at(f, cx + way(f)[0], *way(f)[1:]), keys_, t0, land),
                    s=B(lambda f, t0=t0: (100 * smooth((f - t0) / 9),) * 2, keys_, t0, land))
        card = Upright(lambda f, t0=t0, i=i: lerp(40 - 20 * i, yaw(f) - 90, smooth((f - t0 - 6) / 22)), c=(0, 0), step=keys_)
        envelope(card.plane(g, 0).group(r=B(lambda f, r=r, t0=t0, i=i: lerp((-40, 30, -30)[i], r, smooth((f - t0) / 28)), keys_)), 112, 74, col)
    if t.plays:
        free = act(t, (0, 0), (frees, 0), (there, 1), (goes, 1), (home, 0), (END, 0))
        kiss = act(t, (0, 0), (frees, 0, "out"), (there + 3, 1.08), (there + 14, 0.97), (there + 24, 1), (goes - 4, 1.03), (home, 0), (END, 0))
        slot = (lambda f: s.at(f, cx - LONG, 292, 6))

        def place(f):
            (x0, y0), q = slot(f), free(f)
            return lerp(x0, 134, q) - 34 * math.sin(math.pi * q), lerp(y0, 274, q) - 16 * math.sin(math.pi * q) + 5 * math.sin((f - there) * 0.11) * during(f, there, goes, 12)
        when = [*range(frees, home, 2), home]
        lt = t.layer("letter", bx, pivot=(0, 0), ip=frees, op=home, d=B(place, when, frees, home), s=B(lambda f: (100 * (1 + 0.48 * kiss(f)),) * 2, when, frees, home))
        # In the mouth it is seen as the mouth is, outside it turns to the eye.
        card = Upright(lambda f: lerp(yaw(f) - 90, -7, free(f)), c=(0, 0), step=when)
        flap = act(t, (0, 0), (unfolds - 4, 0, "in"), (unfolds + 7, 180), (folds, 180, "in"), (folds + 8, 0), (END, 0))
        rises = act(t, (0, 0), (unfolds + 4, 0, "out"), (unfolds + 17, 1.16), (unfolds + 30, 0.94), (unfolds + 40, 1), (folds - 13, 1.06, "in"), (folds, 0), (END, 0))
        beat = act(t, (0, 0.6), (unfolds + 3, 0.6, "out"), (unfolds + 12, 1.05), (48, 1.0), (55, 1.34), (62, 1.02), (70, 1.0), (77, 1.38), (86, 0.98), (folds, 0.6), (END, 0.6))
        Letter(card.plane(lt, 0).group(r=B(lambda f: lerp(0, (-4 + 2.5 * math.sin((f - there) * 0.14)), free(f)), when)), 112, 74, flap, rises, beat)
        burst(t, bx, (134, 158), 3, 56, hearts(15), power=104, up=0.9, spread_=150, dur=40, seed=5, stagger=5, fall=-0.1, turn=30)
        spark(t, 150, 214, 134, 32, parent=bx, dur=40)
    elif t.enters:
        spark(t, 428, 92, flag_ + 12, 38, parent=bx, dur=38)
    else:
        shine(l, body_, body_.bbox(), 20, 80, 0.55)
        spark(t, 428, 84, 66, 34, parent=bx, dur=40)
        spark(t, 150, 214, 130, 32, parent=bx, dur=40)


@trophy("seeker", fit=(0.96, (262, 474)), acts=True, plays=True)
def seeker(t):
    """The glass sweeps in from afar, its eye opens and searches; the hat comes sailing on to its head, and it finds.
    Under the pointer it is a gentleman: it bows, lifts its hat and winks, and the hat drops back on its head."""
    c, R = (226, 258), 132
    wakes, throw, lands, found = 36, 60, 88, 99
    lifts, winks, claps = 9, 47, 104         # the play: the hat goes up, one wink, the hat is on again
    yaw = add(come(t, (0, -66, "out"), (14, -38), (27, 26), (38, -7), (48, 0), (64, 9), (lands, 6), (lands + 12, 0), (END, 0)), t.live(sway(14)))
    step = grid(t, yaw, 48)
    s = Upright(yaw, c=(262, 268), step=step)
    x = come(t, (0, 118), (14, -84), (27, 14), (38, -4), (48, 0), (END, 0))
    y = add(come(t, (0, -136), (14, 52), (27, -8), (38, 3), (48, 0), (lands, 0, "out"), (lands + 5, 11), (lands + 15, -4), (lands + 26, 0), (END, 0)), t.live(sway(4, 1, 0.25)))
    root = pose(t, "body", None, (262, 268), d=lambda f: (x(f), y(f)), k=come(t, (0, 0), (14, 0.62), (27, 1.03), (38, 1), (END, 1)),
                r=add(come(t, (0, 64), (14, -34), (27, 13), (38, -4), (48, 0), (lands, 0, "out"), (lands + 6, -4), (lands + 17, 1.5), (lands + 28, 0), (END, 0)), t.live(sway(1.6, 1, -0.1))),
                squash=come(t, (0, 0), (lands, 0, "out"), (lands + 4, 0.045), (lands + 13, -0.02), (lands + 23, 0), (END, 0)), step=beats(t, 0, lands + 28, 2)) if not t.plays else \
        pose(t, "body", None, (262, 268), d=add_(lambda f: (x(f), y(f)), act(t, (0, 0), (30, -22), (80, -22), (claps, 0), (END, 0)), act(t, (0, 0), (7, -4), (30, 25), (44, 18), (winks + 14, 22), (82, 20), (claps, 6, "out"), (claps + 6, 20), (claps + 17, -5), (claps + 29, 2), (claps + 42, 0), (END, 0))),
             k=act(t, (0, 1), (26, 0.88), (88, 0.88), (claps + 8, 1), (END, 1)), r=add(sway(1.6, 1, -0.1), act(t, (0, 0), (8, -3), (30, 15), (43, 11.5), (80, 13), (claps, -1, "out"), (claps + 7, -5), (claps + 19, 2.4), (claps + 32, -0.8), (claps + 45, 0), (END, 0))),
             squash=act(t, (0, 0), (7, 0.02), (18, -0.015), (30, 0.02), (44, 0), (claps, 0, "out"), (claps + 4, 0.05), (claps + 13, -0.022), (claps + 24, 0), (END, 0)), step=2)
    halo(t, c, 190, "#8fd4ff", 0.5, lambda f: (0.75 if not t.enters else 0.75 * smooth((f - 6) / 24)) + 0.35 * during(f, found, found + 34, 9) * t.enters, root)
    if t.enters:
        burst(t, root, c, 5, found, stars(21, GOLD), power=236, up=0.92, spread_=250, lead=-70, dur=44, seed=11, stagger=0.5, fall=0.3)

    wood = enamel("#b5452c")
    h = s.plane(t.layer("handle", root), 0).group(pivot=c, r=-45)
    hx, hy = c[0], c[1] + R
    grip = poly((hx - 26, hy + 52), (hx + 26, hy + 52), (hx + 32, hy + 160, 24), (hx - 32, hy + 160, 24), r=8)
    neck_ = rrect(hx - 18, hy - 4, 36, 62, 5)
    for q, m in ((neck_, GOLD), (grip, wood)):
        h.stroke(q, m.dark, 16)
        body(h, q, m, ang=12, w=6, edge=6)
    for yy in (hy + 62, hy + 138):
        b = rrect(hx - 31, yy, 62, 14, 6)
        h.stroke(b, GOLD.dark, 12)
        h.fill(b, lin((hx - 31, 0), (hx + 31, 0), *round_bands(GOLD)))
    # It is round: its light goes over it as it turns.
    h.group(d=B(lambda f: (0.55 * yaw(f), 0), step)).stroke(poly((hx - 13, hy + 92), (hx - 14, hy + 124), closed=False), "#ffd9c8", 7, o=80)

    e = ell(*c, R - 16)
    s.plane(t.layer("glass", root), 0).fill(e, rad((c[0] - 30, c[1] - 40), R * 1.5, (0, "#f4fdff"), (0.5, "#bfe9ff"), (1, "#5cb2ee")))

    # The eye is a ball that stands behind the glass: when the glass turns, it goes the other way.
    look = add(come(t, (0, 0), (wakes + 6, 0), (wakes + 13, -28), (wakes + 21, -28), (throw + 6, 33), (throw + 14, 33), (lands, 6), (found, 0), (END, 0)), t.live(sway(8)))
    lookv = add(come(t, (0, 0), (wakes + 6, 0), (wakes + 13, 6), (throw + 4, 0), (throw + 14, -12), (lands, -26), (found, 0), (END, 0)), t.live(sway(2.5, 2)))
    shut = blinks(52, 140)
    if t.plays:
        shut = blinks(claps + 1, 148)
        look = add(sway(8), act(t, (0, 0), (8, 0), (20, 4), (winks, 0), (END, 0)))
        lookv = add(sway(2.5, 2), act(t, (0, 0), (7, -20), (26, 8), (winks + 22, 6), (80, -14), (claps - 6, -24), (claps + 6, 0), (END, 0)))
    lids = come(t, (0, 0.0), (wakes, 0.0), (wakes + 8, 0.6), (wakes + 20, 0.48), (throw + 6, 0.95), (lands - 2, 0.9, "in"), (lands + 3, 0.04), (lands + 7, 0.1, "out"), (found + 5, 1.2), (found + 14, 0.98), (found + 22, 1.08), (found + 34, 0.86), (END, 0.86))
    big = come(t, (0, 1), (lands, 0.97), (found, 0.95, "out"), (found + 6, 1.2), (found + 15, 1.06), (found + 24, 1.12), (found + 38, 1), (END, 1))
    open_ = (lambda f: lids(f) * (1 - (0 if t.enters else shut(f))))
    lidstep = beats(t, wakes, found + 38, 2, sorted({*range(0, 50, 10), *range(50, 70, 2), *range(70, 138, 10), *range(138, 158, 2), *range(160, END, 10), END}))
    if t.plays:
        # The wink is a slow one, screwed up from below; then it is all smiles.
        lids = act(t, (0, 0.86), (8, 1.06), (winks - 6, 0.95), (winks, 0.0), (winks + 17, 0.0), (winks + 24, 1.05), (winks + 34, 0.92), (claps - 4, 1.05), (claps + 14, 0.86), (END, 0.86))
        big = act(t, (0, 1), (24, 1.05), (winks + 20, 1.05), (claps, 1.0), (END, 1))
        lidstep = [0, 4, 8, 20, 34, winks - 6, winks - 4, winks - 2, winks, winks + 17, winks + 19, winks + 21, winks + 24, winks + 34, 92, *range(claps - 4, claps + 16, 2), 126, 140, *range(146, 162, 2), 168, END]

    def ball(f, x, y):
        z = -24 + math.sqrt(max(165 ** 2 - x * x - y * y, 0)) - 165
        return s.at(f, c[0] + x, c[1] + y - z * sin(PITCH), z)

    def almond(f, up, low, wide=95):
        k = big(f)
        if t.plays:
            # Shut in a wink, the line bends up like a smile turned over.
            q = smooth((0.4 - up) / 0.4) * during(f, winks - 6, winks + 23, 5)
            up, low = up + 0.42 * q, low - 0.42 * q
        return Path([tuple(v for a, b in zip(p[::2], p[1::2]) for v in ball(f, a * k, b * k)) for p in (
            (-wide, 4, -wide + 10, 4 + 20 * low, -wide + 26, 4 - 60 * up), (wide, 4, wide - 26, 4 - 60 * up, wide - 10, 4 + 20 * low), (0, 4 + 56 * low, 48, 4 + 56 * low, -48, 4 + 56 * low))])
    low = (lambda f: 0.03 + 0.97 * open_(f))
    m = Morph(lambda f: almond(f, open_(f) * 1.02, low(f)), sorted({*lidstep, *step}))
    skin = Morph(lambda f: almond(f, max(1.0, open_(f)) * 1.24, max(1.0, low(f)) * 1.16, 101), sorted({*lidstep, *step}) if t.enters else step)
    eye_ = t.layer("eye", root).clip(s.on(e, 0))
    eye_.fill(skin, lin((c[0], c[1] - 70), (c[0], c[1] + 70), "#5aa9e2", "#8ccdf4", "#74bdec"))
    eye_.stroke(skin, "#2f74b4", 5, o=75)
    eye_.stroke(m, "#17304f", 17)
    sees = B(lambda f: 100 if open_(f) > 0.07 else 0, 1)
    eye_.fill(m, lin((c[0], c[1] - 60), (c[0], c[1] + 60), "#cbd9ea", "#ffffff", "#ffffff"), o=sees)
    iris = t.layer("iris", root).clip(m)
    looks = beats(t, wakes, found + 38, 2)
    ig = iris.group(pivot=c, d=B(lambda f: tuple(a - b for a, b in zip(ball(f, look(f) * big(f), lookv(f) * big(f)), c)), looks),
                    s=B(lambda f: (100 * big(f) ** 1.25 * cos(clamp(yaw(f), -50, 50) + look(f) * 0.38), 100 * big(f) ** 1.25 * cos(lookv(f) * 0.38)), looks), o=sees)
    ig.fill(ell(*c, 47), "#0f3b2a")
    ig.fill(ell(*c, 42), rad((c[0], c[1] + 12), 49, (0, "#c8ff9e"), (0.5, "#4fc45c"), (1, "#16703f")))
    ig.stroke([poly((c[0] + 25 * math.cos(a), c[1] + 25 * math.sin(a)), (c[0] + 36 * math.cos(a), c[1] + 36 * math.sin(a)), closed=False)
               for a in (TAU * i / 12 for i in range(12))], "#0f5a34", 3.6, o=55)
    pup = ig.group(pivot=c, s=B(lambda f, k=come(t, (0, 88), (wakes + 20, 84), (found, 80, "out"), (found + 7, 126), (found + 26, 112), (found + 42, 100), (END, 100)): (k(f),) * 2, looks) if t.enters else (100, 100))
    pup.fill(ell(*c, 22), "#0a1a18")
    if t.enters:
        # What it found shines in the pupil.
        pup.group(pivot=c, r=B(lambda f: 3 * (f - found), 3, 0, END), s=B(lambda f: (100 * during(f, found, found + 34, 9),) * 2, 3)).fill(spark_path(23, 0.26).move(*c), "#ffe36b")
    # The light in the eye stays where the lamp is.
    wet = ig.group(d=B(lambda f: (-0.35 * look(f) - 0.3 * clamp(yaw(f), -30, 30), -0.3 * lookv(f)), looks))
    wet.fill(ell(c[0] - 14, c[1] - 16, 12), "#ffffff")
    wet.fill(ell(c[0] + 14, c[1] + 14, 5.5), "#ffffff", o=80)

    # The lens before it, and the round ring that holds it.
    top = s.plane(t.layer("rim", root), 0)
    top.fill(ell(*c, R - 16), rad(c, R - 16, (0.72, "#0e4a86", 0), (1, "#0e4a86", 0.6)))
    lens = s.deep(top, 15, 0)
    lens.stroke(arc(*c, R - 36, R - 36, 196, 250, 5), "#ffffff", 13, o=90)
    lens.stroke(arc(*c, R - 36, R - 36, 262, 272, 3), "#ffffff", 13, o=90)
    lens.stroke(arc(*c, R - 34, R - 34, 24, 66, 4), "#ffffff", 7, o=55)
    shine(top, e, e.bbox(), *((found + 6, found + 40) if t.enters else (84, 126) if not t.plays else (116, 156)), 0.6)
    r_ = ell(*c, R)
    for z, w in ((-13, 34), (-5, 41), (5, 41), (13, 34)):
        s.deep(top, z, 0).stroke(r_, GOLD.dark, w)
    for z, w in ((-10, 21), (-4, 25), (3, 26)):
        s.deep(top, z, 0).stroke(r_, lin((c[0] - R, c[1] - R), (c[0] + R, c[1] + R), "#e39a1c", "#a85a0a"), w)
    face = s.deep(top, 8, 0)
    face.stroke(r_, lin((c[0] - R, c[1] - R), (c[0] + R, c[1] + R), *GOLD.fill, "#b5640f"), 23)
    face.stroke(ell(*c, R + 7), lin((c[0] - R, c[1] - R), (c[0] + R, c[1] + R), (0, GOLD.hi, 1), (0.5, GOLD.hi, 0.1)), 4.5)
    face.stroke(ell(*c, R - 8), lin((c[0] + R, c[1] + R), (c[0] - R, c[1] - R), (0, GOLD.hi, 0.9), (0.5, GOLD.hi, 0)), 4)

    # The hat, thrown like a saucer: it goes once round itself on its way and sits down aslant.
    hc, hy = c[0] - 4, 136
    ip = throw if t.enters else 0
    way = beats(t, throw, lands + 34, 2)
    fx = come(t, (0, 214), (throw, 214, "out"), (throw + 11, 176, "go"), (lands, 14, "out"), (lands + 9, -4), (lands + 20, 0), (END, 0))
    fy = come(t, (0, 74), (throw, 74, "out"), (throw + 16, -44, "in"), (lands, 0, "out"), (lands + 4, 9), (lands + 13, -7), (lands + 22, 0), (END, 0))
    if t.plays:
        # Up, over to the side and held there; a wave of it; then back in an arc.
        fx = act(t, (0, 0), (lifts, 0), (lifts + 20, 96), (lifts + 32, 86), (winks + 4, 92), (winks + 18, 84), (80, 90, "io"), (claps - 3, 0), (END, 0))
        fy = act(t, (0, 0), (lifts - 2, 5, "io"), (lifts + 10, -66), (lifts + 22, -34), (lifts + 34, -44), (winks + 8, -38), (80, -46), (92, -54, "in"), (claps, 0, "out"), (claps + 4, 9), (claps + 13, -7), (claps + 22, 0), (END, 0))
        way = [*range(0, 134, 2), 142, 152, 165, END]
    spin_ = add(yaw, come(t, (0, -390), (throw, -390), (lands, -22, "out"), (lands + 12, 5), (lands + 24, 0), (END, 0)), t.live(sway(3, 1, -0.12)))
    turns = sorted({*way, *step}) if t.enters else step
    askew = add(come(t, (0, 22), (throw, 22), (lands - 8, 12, "in"), (lands, -2, "out"), (lands + 7, -21), (lands + 17, -9), (lands + 28, -13), (END, -13)), t.live(sway(1.8, 1, -0.16)),
                act(t, (0, 0), (lifts, -4), (lifts + 20, 44), (lifts + 32, 33), (winks + 6, 40), (winks + 18, 33), (80, 38), (claps, -3, "out"), (claps + 6, -10), (claps + 17, 5), (claps + 29, -2), (claps + 41, 0), (END, 0)))
    felt = enamel("#8a6238")
    hat = t.layer("hat", root, pivot=(hc, hy), ip=ip, d=B(lambda f: tuple(a - b for a, b in zip((s.at(f, hc, hy, 0)[0] + fx(f), s.at(f, hc, hy, 0)[1] + fy(f)), (hc, hy))), way), r=B(askew, way),
                  s=B(lambda f, k=come(t, (0, 0), (throw, 0, "out"), (throw + 12, 0.5), (lands, 1), (END, 1)), q=come(t, (0, 0), (lands, 0, "out"), (lands + 4, 0.08), (lands + 13, -0.03), (lands + 22, 0), (END, 0)): (100 * k(f) * (1 + q(f)), 100 * k(f) / (1 + q(f))), way))

    def crown(f):
        a = spin_(f)
        d, w = 26 * sin(a), 23 * abs(cos(a))                 # its dent is on the front, a hump on each side
        n = 14 * abs(cos(a))
        return spline((hc - 78, hy, 0), (hc - 74, hy - 50), (hc - 50 + d * 0.15, hy - 94), (hc - w + d * 0.6, hy - 100), (hc + d, hy - 100 + n), (hc + w + d * 0.6, hy - 100), (hc + 52 + d * 0.15, hy - 92), (hc + 74, hy - 48), (hc + 78, hy, 0))
    crown_ = Morph(crown, turns)
    brim = spline((hc - 140, hy - 4), (hc - 100, hy - 16), (hc, hy - 6), (hc + 100, hy - 16), (hc + 140, hy - 4), (hc + 96, hy + 20), (hc, hy + 30), (hc - 96, hy + 20))
    az = (lambda f: 29 + spin_(f))
    flies = come(t, (0, 14), (throw, 14), (lands - 4, 16, "in"), (lands + 6, -20), (lands + 16, 9), (lands + 28, -3), (lands + 38, 0), (END, 0))
    if t.plays:
        flies = act(t, (0, 0), (lifts, 5), (lifts + 14, -26), (lifts + 28, 15), (lifts + 42, -7), (winks + 14, 5), (80, 0), (claps - 6, 17, "in"), (claps + 6, -22), (claps + 17, 11), (claps + 29, -4), (claps + 41, 0), (END, 0))

    def plume(near):
        """The feather and its jewel, on the band; round the back they are behind the crown."""
        if not (near or t.enters):
            return
        g = hat.group(d=B(lambda f: (78 * sin(az(f)) - 38, 5 * cos(az(f)) - 4), turns), o=B(lambda f: 100 if (cos(az(f)) >= 0) == near else 0, 1) if t.enters else 100)
        u = g.group(pivot=(hc + 38, hy - 16), r=B(add(lambda f: 45 * (sin(az(f)) - sin(29)), flies, t.live(sway(4, 1, -0.2))), turns))
        p = leaf(hc + 38, hy - 16, 42, 99, 36)
        body(u, p, enamel("#23c5bc"), w=7, edge=3)
        u.stroke(poly((hc + 38, hy - 16), (hc + 92, hy - 76), closed=False), "#187788", 4)
        if near:
            jewel(g.group(pivot=(hc + 38, hy - 19), s=B(lambda f: (100 * max(0.25, cos(az(f)) / cos(29)), 100), turns)), hc + 38, hy - 19, 11, "#ee3450")
    plume(False)
    for q in (crown_, brim):
        hat.stroke(q, felt.dark, 16)
    hat.fill(brim, felt.dark)
    x0, y0, x1, y1 = hc - 78, hy - 100, hc + 78, hy
    hat.fill(crown_, lin((x0, 0), (x1, 0), "#5e3d1e", "#9b7145", "#a67a4a", "#80582f", "#53361a"))
    hat.stroke(Morph(lambda f: Path(crown(f).inset(7).pts[1:5], False), turns), "#dcb98a", 6, o=70)
    # The pinch in its front: a soft fold under the dent.
    hat.stroke(Morph(lambda f, k=1: spline((hc + 26 * sin(spin_(f)), hy - 84), (hc + 34 * sin(spin_(f)), hy - 66), (hc + 38 * sin(spin_(f)), hy - 50), closed=False), turns), felt.dark, 7,
               o=B(lambda f: 42 * clamp(cos(spin_(f)) * 2), 2) if t.enters else 42)
    bandp = spline((hc - 79, hy - 30, 0), (hc, hy - 18), (hc + 79, hy - 30, 0), (hc + 80, hy, 0), (hc, hy + 8), (hc - 80, hy, 0))
    hat.fill(bandp, lin((hc - 80, hy - 28), (hc + 80, hy + 2), "#5a1420", "#c22a3c", "#8a1a2a", "#5a1420"))
    hat.stroke(bandp, felt.dark, 5)
    plume(True)
    body(hat, brim, felt, w=7, edge=6, ang=80)
    if t.enters:
        spark(t, 128, 196, found + 24, 42, parent=root, dur=36)
    else:
        if t.plays:
            # Its bald head shines.
            spark(t, 188, 128, 28, 42, parent=root, dur=40)
        else:
            spark(t, 130, 186, 18, 40, parent=root, dur=38)
        spark(t, 330, 336, 134, 38, parent=root, dur=38)


@trophy("author", fit=(0.97, (190, 486)), acts=True, plays=True)
def author(t):
    """A rolled-up scroll drops in and springs open, the pen puts a name under it, and the seal comes down.
    Under the pointer the pen shows off: it is twirled like a drumstick, thrown up over the sheet and caught where it was."""
    paper = Mat(["#7a4a1c", "#a5702f", "#7a4a1c"], ["#fffaea", "#fdeabf", "#f0cf8f"], "#ffffff", "#c99a56")
    fall, up_, sign, stamp = 24, 38, (76, 106), 122
    X, TOP, FOOT, SIDE = 236, 76, 444, 140
    # Seen a little from the left, so that one end of its rolls always shows.
    yaw = add(come(t, (0, 52, "out"), (fall, 26), (up_ + 10, 14), (up_ + 34, 22), (END, 22)), t.live(sway(10)))
    step = grid(t, yaw, up_ + 34)
    length = come(t, (0, 0.13), (fall, 0.13), (fall + 5, 0.15), (up_, 0.12, "out"), (up_ + 11, 1.05), (up_ + 20, 0.975), (up_ + 30, 1.01), (up_ + 38, 1), (stamp, 1), (stamp + 5, 0.985), (stamp + 14, 1), (END, 1))
    head = cache(lambda f: FOOT - (FOOT - TOP) * length(f))
    high = come(t, (0, -150, "out"), (8, -160, "in"), (fall, 0, "out"), (fall + 6, -18, "in"), (fall + 12, 0), (END, 0))
    size = come(t, (0, 0, "out"), (fall - 6, 0.95), (fall, 1), (END, 1))
    roll_ = come(t, (0, -44), (fall - 2, 5), (fall + 5, -4), (fall + 12, 0), (END, 0))
    squash = come(t, (0, 0), (fall, 0, "out"), (fall + 3, 0.05), (fall + 8, -0.02), (fall + 13, 0.03), (up_ - 1, 0.05, "out"), (up_ + 6, -0.02), (up_ + 16, 0), (stamp, 0, "out"), (stamp + 5, 0.035), (stamp + 14, -0.012), (stamp + 24, 0), (END, 0))
    if t.enters:
        shadow_of(t, 482, 182, cx=X, height=lambda f: 1.1 * high(f) - 60 * (1 - size(f)))
        for s in (-1, 1):
            dust(t, None, X + s * 110, 476, fall, 0.9, s, dur=26)
    else:
        shadow_of(t, 482, 182, cx=X)
    root = pose(t, "body", None, (X, 474), d=lambda f: (0, high(f)), r=roll_, k=size, squash=squash, step=beats(t, 0, stamp + 26, 2))
    s = Upright(yaw, c=(X, 300), step=step)

    # The sheet stands behind its rolls and bellies out to the eye, which shows at its edges when it turns.
    live = beats(t, up_, stamp + 26, 3, swing(2))
    belly = add(come(t, (0, 0), (up_ + 4, 0), (up_ + 13, 34), (up_ + 23, -12), (up_ + 34, 7), (up_ + 46, 0), (stamp, 0, "out"), (stamp + 5, -8), (stamp + 14, 5), (stamp + 24, 0), (END, 0)), t.live(sway(2.2, 2)))
    thrown, caught = 56, 108
    if t.plays:
        # The sheet gives way to the wind of the pen, and to the catch.
        belly = add(belly, act(t, (0, 0), (14, 0), (28, -7), (42, 6), (thrown, -5), (thrown + 14, 9), (thrown + 34, -6), (caught, 0, "out"), (caught + 6, -13), (caught + 17, 8), (caught + 30, -4), (caught + 44, 0), (END, 0)))
        squash = act(t, (0, 0), (caught, 0, "out"), (caught + 5, 0.03), (caught + 14, -0.012), (caught + 24, 0), (END, 0))
        live = beats(t, 0, 0, 4)

    @cache
    def bow(f):
        return 26 * clamp(length(f)) * math.tan(math.radians(yaw(f))) + belly(f) - 8

    def side(f, y):
        return bow(f) * math.sin(math.pi * clamp((y - head(f)) / max(FOOT - head(f), 60)))

    def edge(f, i=0):
        y0, b = head(f), bow(f)
        m, q, x0, x1 = (y0 + FOOT) / 2, (FOOT - y0) * 0.22, X - SIDE + i, X + SIDE - i
        return Path([(x0, y0) * 3, (x1, y0, x1, y0, x1 + b * 0.55, y0 + q * 0.9), (x1 + b, m, x1 + b, m - q, x1 + b, m + q), (x1, FOOT, x1 + b * 0.55, FOOT - q * 0.9, x1, FOOT),
                     (x0, FOOT, x0, FOOT, x0 + b * 0.55, FOOT - q * 0.9), (x0 + b, m, x0 + b, m + q, x0 + b, m - q), (x0, y0, x0 + b * 0.55, y0 + q * 0.9, x0, y0)])
    l = t.layer("paper", root)
    pl = s.plane(l, 0)
    sheet = Morph(edge, live)
    pl.stroke(sheet, paper.dark, 16)
    pl.paint(sheet, lin((96, 76), (376, 444), *paper.fill), Grad(1, (X - SIDE, 0), (X + SIDE, 0), [(0, "#a86a24", 0.34), (0.16, "#a86a24", 0.04), (0.42, "#ffffff", 0.5), (0.66, "#a86a24", 0.02), (1, "#a86a24", 0.36)]))
    for i, col, w, o in ((14, "#dfb06a", 4.5, 85), (24, "#b67a32", 2.4, 60)):
        for a, b in ((4, 7), (1, 4)):
            pl.stroke(Morph(lambda f, i=i, a=a, b=b: Path(edge(f, i).pts[a:b], False), live), col, w, o=o)
    ink = s.sheet(t, "ink", root, 0).clip(Morph(lambda f: poly((40, head(f)), (440, head(f)), (440, 500), (40, 500)), beats(t, up_, up_ + 38, 2)))
    for x in (120, 352):
        for y in (116, 404):
            ink.group(d=B(lambda f, y=y: (side(f, y), 0), live)).fill(spark_path(17, 0.37).move(x, y), "#d19435")
    # A title and three lines are on it; the name is not.
    for q, col, w in ((poly((134, 142), (258, 142), closed=False), "#3b5bd9", 17), (poly((134, 190), (326, 190), closed=False), "#8c7657", 10),
                      (poly((134, 228), (320, 228), closed=False), "#8c7657", 10), (poly((134, 266), (250, 266), closed=False), "#8c7657", 10)):
        ink.group(d=B(lambda f, y=q.pts[0][1]: (side(f, y), 0), live)).stroke(q, col, w)
    name = spline((136, 372), (154, 322), (168, 346), (158, 382), (184, 350), (204, 340), (200, 372), (226, 346), (246, 340), (244, 370), (266, 352), (290, 360), closed=False)
    a, b = sign
    ink.group(d=B(lambda f: (side(f, 356), 0), live)).stroke(name, "#1f2f8a", 9.5, trim=(0, K((0, 0, "hold"), (a, 0, "lin"), (b, 100, "hold"), (END, 100))) if t.enters else None)
    # The sheet darkens where it goes round its rolls.
    ink.group(d=B(lambda f: (0, head(f) - TOP), beats(t, up_, up_ + 38, 2))).fill(poly((X - SIDE, TOP), (X + SIDE, TOP), (X + SIDE, TOP + 66), (X - SIDE, TOP + 66)),
                                                                                 lin((X, TOP + 14), (X, TOP + 62), (0, "#8a4f17", 0.62), (0.4, "#8a4f17", 0.22), (1, "#8a4f17", 0)))
    ink.fill(poly((X - SIDE, FOOT - 54), (X + SIDE, FOOT - 54), (X + SIDE, FOOT), (X - SIDE, FOOT)), lin((X, FOOT - 54), (X, FOOT - 16), (0, "#8a4f17", 0), (1, "#8a4f17", 0.34)))

    def rod(name_, y, at, thick):
        """One of the two rolls: a turned rod with gold knobs, the paper wound on it, its near end open."""
        lay = t.layer(name_, root)
        r = s.plane(lay, 12).group(pivot=(X, y), d=B(at, beats(t, up_, up_ + 38, 2)), s=B(thick, beats(t, up_, up_ + 38, 3)))
        long, rr = 166, 24
        wide = (lambda k: (lambda f: rr * k * math.tan(math.radians(clamp(yaw(f), 1, 60)))))

        def ring_at(x, k, dx=0.0):
            return Morph(lambda f: ell(x + dx * math.tan(math.radians(yaw(f))), y, max(wide(k)(f), 0.6), rr * k), step)
        # The far knob, the wound paper, the near end with its turns, the near knob.
        far = ell(X + long + 9, y, 14, 12)
        r.stroke(far, GOLD.dark, 14)
        r.fill(far, rad((X + long + 6, y - 5), 18, *GOLD.fill[3:6]))

        def hull_(f):
            w = max(wide(1)(f), 0.6)
            return join(arc(X + long, y, w, rr, -90, 90, 4), arc(X - long, y, w, rr, 90, 270, 4))
        b_ = Morph(hull_, step)
        r.stroke(b_, paper.dark, 16)
        r.fill(b_, lin((0, y - rr), (0, y + rr), "#fffdf4", "#ffefc9", "#ebc684", "#b98139"))
        r.stroke(poly((X - long + 26, y - 11), (X + long - 40, y - 11), closed=False), "#ffffff", 5.5, o=95)
        r.stroke(Morph(lambda f: arc(X + long - 12, y, max(wide(1)(f), 0.6), rr - 3, -80, 80, 4), step), "#a86a24", 3, o=55)
        cap = ring_at(X - long, 1)
        r.paint(cap, (paper.dark, 100, 7), lin((0, y - 22), (0, y + 22), "#fbe3b0", "#c08d4a"))
        r.stroke(ring_at(X - long, 0.66), paper.dark, 3, o=75)
        r.stroke(ring_at(X - long, 0.40), GOLD.dark, 7)
        near = ell(X - long - 13, y + 1, 13, 11)
        r.stroke(near, GOLD.dark, 14)
        r.fill(near, rad((X - long - 16, y - 4), 16, *GOLD.fill[3:6]))
    rod("foot roll", FOOT, lambda f: (0, 0), lambda f: (100, 100))
    # The more of the sheet is wound up, the thicker the roll.
    rod("head roll", TOP, lambda f: (0, head(f) - TOP), lambda f: (100, 100 + 46 * clamp(1 - length(f))))

    # The pen: its tip runs along the name, by the length of the line, as the player trims it.
    line = name.flat(20)
    far = [0.0]
    for u, v in zip(line, line[1:]):
        far.append(far[-1] + math.dist(u, v))

    def writes(f):
        want = far[-1] * clamp((f - a) / (b - a))
        j = next((n for n in range(1, len(far)) if far[n] >= want), len(far) - 1)
        k = (want - far[j - 1]) / ((far[j] - far[j - 1]) or 1)
        return lerp(line[j - 1][0], line[j][0], k), lerp(line[j - 1][1], line[j][1], k)
    rest, in_ = (318, 336), a - 26
    near = come(t, (0, 0), (in_, 0), (a, 0), (b + 1, 0), (b + 14, 1), (END, 1))
    float_ = t.live(sway(5, 1, 0.1))
    comes = come(t, (0, 1), (in_, 1, "out"), (a, 0), (END, 0))

    @cache
    def tip(f):
        """Where the tip is on the sheet, and how far before it."""
        x, y = writes(f) if t.enters else rest
        n, q_ = near(f), comes(f)
        x, y = lerp(x + side(f, y), rest[0], n), lerp(y, rest[1], n)
        # It flies in from far behind, round the edge of the sheet.
        return x + 322 * q_ + 20 * math.sin(math.pi * q_), y - 236 * q_ - 34 * math.sin(math.pi * q_), 50 * n + 60 * math.sin(math.pi * q_) + float_(f) * 0.6
    aim = add(come(t, (0, 150), (in_, 150, "out"), (a, 42), (b, 30), (b + 14, 33), (stamp, 33, "out"), (stamp + 6, 38), (stamp + 16, 32), (stamp + 26, 33), (END, 33)), t.live(sway(2.5, 1, -0.05)),
              (lambda f: 3.4 * math.sin((f - a) * 0.62) * during(f, a, b, 5)) if t.enters else (lambda f: 0.0))
    big = come(t, (0, 0), (in_, 0, "out"), (in_ + 18, 0.86), (a, 0.84), (b, 0.86), (b + 14, 1), (END, 1))
    fast = [in_, *range(in_, b + 16, 2 if t.enters else 9), *range(b + 16, stamp + 30, 4), 158, 168, END] if t.enters else 7.5
    ip = in_ if t.enters else 0
    sh = s.sheet(t, "pen shadow", root, 0, ip=ip).clip(poly((X - SIDE, TOP), (X + SIDE, TOP), (X + SIDE, FOOT), (X - SIDE, FOOT)))
    sh = sh.group(d=B(lambda f: (tip(f)[0] + 8 + 0.3 * tip(f)[2], tip(f)[1] + 8 + 0.22 * tip(f)[2]), fast), r=B(aim, fast), s=B(lambda f: (100 * big(f),) * 2, fast), o=B(lambda f: 26 * (1 - clamp(1.4 * comes(f))), fast))
    sh.fill(poly((0, 0), (15, -42), (24, -100), (24, -228, 20), (-24, -228, 20), (-24, -100), (-15, -42), r=6), "#4a2a08")

    def pen_at(f):
        x, y, z = tip(f)
        x, y = s.at(f, x, y, z)
        return x, y + float_(f)
    if t.plays:
        rests, calm_aim = pen_at, aim
        HALF = 119                                  # from its tip to its middle: it turns about that
        # Wound up, round and round in the fingers, down for the throw, once round in the air, and into its place.
        twirl = act(t, (0, 0), (12, -26, "in"), (22, 70, "lin"), (44, 610, "out"), (thrown - 2, 706), (thrown, 712, "lin"), (caught - 6, 1056, "out"), (caught + 4, 1096), (caught + 15, 1072), (caught + 27, 1083), (caught + 40, 1080), (END, 1080))
        gx = act(t, (0, 0), (12, 6), (30, -46), (thrown - 5, -58), (80, -150), (caught, 0), (END, 0))
        gy = act(t, (0, 0), (12, 8), (30, -14), (thrown - 5, 36, "out"), (80, -48, "in"), (caught, 6, "out"), (caught + 7, 17), (caught + 19, -6), (caught + 32, 2), (caught + 44, 0), (END, 0))
        big = act(t, (0, 1), (30, 0.98), (thrown - 5, 0.94), (80, 1.4), (caught, 1), (END, 1))
        aim = add(calm_aim, twirl)

        def pen_at(f):
            x0, y0 = rests(f)
            a, b = calm_aim(f), aim(f)
            return x0 + HALF * sin(a) + gx(f) - HALF * big(f) * sin(b), y0 - HALF * cos(a) + gy(f) + HALF * big(f) * cos(b)
        far_ = act(t, (0, 0), (30, 0.35), (thrown - 5, 0.2), (80, 1), (caught, 0), (END, 0))
        x0, y0 = rests(0)
        sh.tr.update(d=B(lambda f: (tip(f)[0] + 8 + 0.3 * tip(f)[2] + (pen_at(f)[0] - rests(f)[0]) / cos(yaw(f)) + 34 * far_(f), tip(f)[1] + 8 + 0.22 * tip(f)[2] + pen_at(f)[1] - rests(f)[1] + 46 * far_(f)), 2),
                     r=B(aim, 2), s=B(lambda f: (100 * big(f),) * 2, 3), o=B(lambda f: 26 - 12 * far_(f), 4))
        fast = 1.5
    pen = t.layer("pen", root, pivot=(0, 0), ip=ip, d=B(pen_at, fast), r=B(aim, fast), s=B(lambda f: (100 * big(f),) * 2, fast))
    navy = enamel("#2b4fd0")
    nib = spline((0, 0, 0), (14, -30), (17, -58, 0), (-17, -58, 0), (-14, -30))
    grip_ = poly((-19, -56), (19, -56), (23, -98), (-23, -98), r=4)
    barrel = poly((-25, -96), (25, -96), (26, -238, 22), (-26, -238, 22), r=3)
    for q, m in ((nib, GOLD), (grip_, navy), (barrel, navy)):
        pen.stroke(q, m.dark, 15)
    # It is round, so what sits on its side goes along as it turns.
    turns = (lambda f, r, az: (r * (sin(az + yaw(f) - 22) - sin(az)), 0))
    body(pen, nib, GOLD, w=5, edge=4, ang=20)
    cut_ = pen.group(d=B(lambda f: turns(f, 15, 0), step))
    cut_.stroke(poly((0, -5), (0, -36), closed=False), GOLD.dark, 3.4)
    cut_.fill(ell(0, -38, 4.4), GOLD.dark)
    body(pen, grip_, navy, w=5, edge=5, ang=10)
    body(pen, barrel, navy, w=6, edge=6, ang=8)
    jewel(pen.group(d=B(lambda f: turns(f, 24, 0), step)), 0, -214, 10, "#1cdeff")
    for y, h in ((-106, 13), (-192, 11)):
        q = rrect(-28, y, 56, h, 4)
        pen.stroke(q, GOLD.dark, 10)
        pen.fill(q, lin((-28, 0), (28, 0), *round_bands(GOLD)))
    clip_ = poly((13, -226), (24, -226), (24, -134), (15, -126), r=4)
    cl = pen.group(d=B(lambda f: turns(f, 26, 46), step))
    cl.stroke(clip_, GOLD.dark, 9)
    cl.fill(clip_, lin((13, 0), (26, 0), *GOLD.fill[:4]))
    pen.stroke(poly((-13, -120), (-13, -180), closed=False), "#cfe0ff", 7, o=85)
    # The seal comes down as a stamp and stays; its ribbons are late.
    wax, (sx, sy) = enamel("#e0263a"), (322, 402)
    b0 = stamp - 20
    if t.enters:
        mark = s.sheet(t, "seal shadow", root, 36).group(pivot=(sx, sy + 6), s=B(lambda f: (118 - 18 * smooth((f - b0) / 18),) * 2, [b0, *range(b0, stamp + 2, 3)]), o=B(lambda f: 34 * smooth((f - b0 - 4) / 8) * (f <= stamp), [b0, *range(b0, stamp + 2, 1)]))
        mark.fill(ell(sx, sy + 6, 46, 42), rad((sx, sy + 6), 46, (0, "#4a2008", 1), (0.6, "#4a2008", 0.8), (1, "#4a2008", 0)))
        burst(t, root, (sx + 12, sy), 5, stamp, drops(10, "#ff4a5e", "#8a0a34"), power=92, up=0.8, spread_=230, dur=30, seed=4, stagger=0.4, fall=0.45)
    grow = come(t, (0, 0), (b0, 0, "out"), (b0 + 10, 1.05), (stamp - 5, 1.34, "in"), (stamp, 0.93, "out"), (stamp + 6, 1.06), (stamp + 14, 0.98), (stamp + 22, 1), (END, 1))
    drop = come(t, (0, 1), (b0, 1), (stamp, 0), (END, 0))
    apart, hang = come(t, (0, 0), (b0 + 8, 0), (stamp - 5, -26, "in"), (stamp, -22, "out"), (stamp + 7, 17), (stamp + 16, -6), (stamp + 26, 2), (stamp + 36, 0), (END, 0)), t.live(sway(4, 1, -0.16))
    if t.plays:
        hang = add(hang, act(t, (0, 0), (16, 0), (30, 9), (46, -8), (62, 6), (78, -5), (caught, 0, "out"), (caught + 8, 13), (caught + 21, -9), (caught + 34, 5), (caught + 47, -2), (caught + 60, 0), (END, 0)))
    down = beats(t, b0, stamp + 24, 1)
    lay = t.layer("seal", root, ip=b0 if t.enters else 0)
    q = s.plane(lay, 36).group(pivot=(sx, sy), d=B(lambda f: (96 * drop(f), -310 * drop(f)), down), s=B(lambda f: (100 * grow(f),) * 2, down), r=B(come(t, (0, -40), (b0, -40), (stamp - 4, 6), (stamp, -8), (END, -8)), down))
    blob = spline(*[(sx + (41 + 4 * math.sin(i * 2.3)) * math.cos(TAU * i / 11), sy + (41 + 4 * math.sin(i * 2.3)) * math.sin(TAU * i / 11)) for i in range(11)])
    for e in (-1, 1):
        u = q.group(pivot=(sx, sy), r=B(lambda f, e=e: e * apart(f) + hang(f), beats(t, b0 + 6, stamp + 38, 2)))
        tail = poly((sx, sy), (sx + e * 33, sy), (sx + e * 52, sy + 72), (sx + e * 31, sy + 61), (sx + e * 16, sy + 76))
        u.stroke(tail, wax.dark, 13)
        u.fill(tail, lin((sx, sy), (sx, sy + 74), "#8a0a34", "#f82448"))
    s.block(q, blob, 36, 48, wax, w=14, n=4, at=36)
    q = s.deep(q, 48, 36)
    body(q, blob, wax, w=5, edge=5)
    q.stroke(ell(sx, sy, 26), wax.dark, 5, o=70)
    q.fill(poly((sx, sy - 20), (sx + 18, sy), (sx + 7, sy), (sx + 7, sy + 17), (sx - 7, sy + 17), (sx - 7, sy), (sx - 18, sy), r=2), "#ffe1dc")
    if t.enters:
        spark(t, 366, 372, stamp + 4, 40, parent=root, dur=38)
    else:
        shine(pen, barrel, barrel.bbox(), *((20, 66) if not t.plays else (120, 164)), 0.7)
        if not t.plays:
            spark(t, 104, 142, 70, 34, parent=root, dur=40)
            spark(t, 352, 376, 128, 32, parent=root, dur=40)
        else:
            spark(t, *pen_at(caught), caught - 1, 42, parent=root, dur=34)


@trophy("timetable", fit=(0.97, (256, 486)), acts=True, plays=True)
def timetable(t):
    """A bare dial rolls in like a wheel, puts out its legs and its bells, the hands race to the hour, and it rings.
    Under the pointer it is late: it runs on the spot as fast as its legs go, its hands whirling, and brakes."""
    c, R, F = (256, 288), 140, 40.0
    stand, bells, hour = 38, (54, 60), 90
    yaw = add(come(t, (0, 58, "out"), (stand - 4, -10), (stand + 14, 5), (stand + 32, 0), (END, 0)), t.live(sway(16)))
    # While it rolls it goes on the floor; the legs lift it to its height.
    size = come(t, (0, 0, "lin"), (20, 0.74, "out"), (stand - 4, 1), (END, 1))
    x = come(t, (0, -178, "lin"), (20, -44, "out"), (stand - 6, 8), (stand + 6, -2), (stand + 18, 0), (END, 0))
    y = come(t, (0, -70, "lin"), (20, 22, "out"), (stand - 6, 42), (stand, 44, "out"), (stand + 9, -22, "in"), (stand + 17, 0), (END, 0))
    legs = come(t, (0, 0), (stand - 1, 0, "out"), (stand + 7, 1), (END, 1))
    rolls = come(t, (0, -600, "lin"), (20, -150, "out"), (stand - 6, 9), (stand + 4, -3), (stand + 14, 0), (END, 0))
    down = stand + 17
    ringing = (lambda f: during(f, hour, hour + 34, 7) if t.enters else 0.0)
    starts, brakes = 16, 100
    if t.plays:
        runs_ = (lambda f: smooth((f - starts) / 9) * (1 - smooth((f - brakes) / 5)))
        ringing = (lambda f: 0.42 * runs_(f))
        stride = (lambda f: TAU * (f - starts) / 21)
        yaw = add(yaw, act(t, (0, 0), (13, -10), (32, 16), (brakes - 4, 18), (brakes + 14, 8), (brakes + 40, 0), (END, 0)))
        x = act(t, (0, 0), (starts, -15, "io"), (starts + 20, 2), (brakes, 8, "out"), (brakes + 11, 22), (brakes + 32, 0), (END, 0))
        slants = act(t, (0, 0), (starts - 3, -5), (starts + 11, 9), (brakes - 2, 10, "out"), (brakes + 9, -11), (brakes + 25, 4), (brakes + 40, -1.4), (brakes + 54, 0), (END, 0))

        def leg(f, s):
            """How a leg is turned, and how much it is drawn up: under the body and to and fro."""
            a = stride(f) + (math.pi if s > 0 else 0)
            brace = act(t, (0, 0), (brakes, 0, "out"), (brakes + 9, 15), (brakes + 24, -4), (brakes + 38, 0), (END, 0))(f)
            return runs_(f) * (s * 29 + 40 * math.sin(a)) - s * brace, -24 * runs_(f) * max(0.0, math.cos(a))
        bends = act(t, (0, 0), (starts - 3, 0.06), (starts + 8, -0.02), (starts + 16, 0), (brakes, 0, "out"), (brakes + 8, 0.06), (brakes + 20, -0.03), (brakes + 32, 0.012), (brakes + 44, 0), (END, 0))

        def y(f):
            """It stands on the leg that reaches lowest."""
            low = max(103 * cos(29 - s * leg(f, s)[0]) + leg(f, s)[1] for s in (-1, 1))
            return -(8 + 0.55 * (low - 98)) * runs_(f)
    buzz = (lambda f: math.sin(f * 0.66) * ringing(f))
    flat = add(come(t, (0, 0), (stand - 2, 0.02), (stand + 6, -0.05), (down - 1, -0.02, "out"), (down + 4, 0.075), (down + 14, -0.03), (down + 24, 0.012), (down + 34, 0), (hour - 9, 0), (hour - 1, 0.035, "out"), (hour + 6, -0.02), (hour + 16, 0), (END, 0)))
    step = grid(t, yaw, stand + 34)
    if t.plays:
        flat = bends
        for i in range(4):
            dust(t, None, 196, 478, starts + 10 + 21 * i, 0.72, side=-1, dur=24)
        dust(t, None, 350, 478, brakes + 3, 0.95, side=1, dur=28)
    shadow_of(t, 484, 146, height=lambda f: 1.2 * min(y(f), 0) - 170 * (1 - size(f)) - 40 * (1 - legs(f)) if t.enters else 0)
    if t.enters:
        dust(t, None, 256, 478, down, 0.8, dur=26)
        for s in (-1, 1):
            burst(t, None, (256 + s * 150, 112), 3, hour + 3, stars(22, GOLD), power=84, up=0.9, spread_=110, lead=-90 + s * 70, dur=46, seed=23 + s, stagger=6, fall=0.35)
    root = pose(t, "body", None, (256, 478), d=lambda f: (x(f), y(f) - 8 * abs(math.sin(f * 0.33)) * ringing(f)), k=size, squash=flat, r=lambda f: 2.2 * math.sin(f * 0.33) * ringing(f), step=beats(t, 0, hour + 40, 2)) if not t.plays else \
        pose(t, "body", None, (256, 478), d=lambda f: (x(f), y(f)), squash=flat, r=slants, step=2)
    s_ = Upright(yaw, c=c, front=F, step=step)
    red = enamel("#f0323e")

    under = t.layer("legs", root)
    pl = s_.plane(under, 0)
    for s in (-1, 1):
        # Out of the case along their own line, and a little apart when it bends its knees.
        a, b = (256 + s * 66, 372), (256 + s * 116, 462)
        g = pl.group(pivot=a, d=B(lambda f, s=s: (-s * 46 * (1 - legs(f)), -83 * (1 - legs(f))), beats(t, stand - 1, down, 2)), r=B(lambda f, s=s: -s * 60 * max(0.0, flat(f)), beats(t, stand, hour + 16, 3))) if not t.plays else \
            pl.group(pivot=a, d=B(lambda f, s=s: (0, leg(f, s)[1]), 2), r=B(lambda f, s=s: leg(f, s)[0] - s * 60 * max(0.0, flat(f)), 2))
        p = poly(a, b, closed=False)
        g.stroke(p, SILVER.dark, 38)
        g.stroke(p, lin((a[0] - 14, a[1] + 8), (a[0] + 14, a[1] - 8), *SILVER.fill[:6]), 23)
        g.stroke(p.move(-5, 0), "#ffffff", 4.5, o=75)
        q = ell(b[0] + s * 2, b[1] + 5, 25, 14)
        g.stroke(q, red.dark, 14)
        g.fill(q, lin((0, b[1] - 9), (0, b[1] + 19), "#ff8a86", "#f0323e", "#a80d26"))

    l = t.layer("case", root)
    case = ell(*c, R)
    tube = s_.plane(l)
    s_.block(tube, case, -F, F, red, lin((150, 170), (350, 420), (0, "#ff9a8e"), (0.16, "#ff6a62"), (0.38, "#d31f30"), (0.7, "#9a0f24"), (1, "#6e0a1e")), n=9)
    # On top, in the middle of its thickness: the hammer, the stems and the bells.
    lid = s_.deep(tube, 0)
    peep = [come(t, (0, 0.0), (b, 0.0, "out"), (b + 7, 1.16), (b + 14, 0.93), (b + 21, 1), (END, 1)) for b in (*bells, bells[1] + 6)]
    knock = add(lambda f: 27 * buzz(f), t.live(sway(2.2, 1, -0.15)))
    h = lid.group(pivot=(256, 162), r=B(knock, beats(t, hour - 2, hour + 36, 1) if not t.plays else 2), s=B(lambda f: (100 * peep[2](f),) * 2, beats(t, bells[1] + 6, bells[1] + 28, 2)))
    h.stroke(poly((256, 160), (256, 88), closed=False), SILVER.dark, 20)
    h.stroke(poly((256, 160), (256, 88), closed=False), lin((252, 0), (260, 0), "#f4f8ff", "#a9b8d2"), 8)
    knob = rrect(233, 54, 46, 38, 13)
    h.stroke(knob, SILVER.dark, 15)
    body(h, knob, SILVER, w=5, edge=4)
    for i, s in enumerate((-1, 1)):
        axis, bx = s * 34, 256 + s * 98
        g = lid.group(pivot=(bx, 154), r=axis).group(pivot=(bx, 190), s=B(lambda f, i=i: (100 * peep[i](f),) * 2, beats(t, bells[i], bells[i] + 22, 2)))
        g.stroke(poly((bx, 100), (bx, 184), closed=False), SILVER.dark, 23)
        g.stroke(poly((bx, 100), (bx, 184), closed=False), "#c3cfe0", 9)
        # It is struck on every other beat, jumps on its stem and rings on.
        hit = (lambda f, s=s: ringing(f) * max(0.0, math.sin(f * 0.66 - 0.9) * s))
        b = Path([(bx - 71, 134, bx - 71, 134, bx - 69, 82), (bx, 64, bx - 42, 64, bx + 42, 64), (bx + 71, 134, bx + 69, 82, bx + 71, 134), (bx, 147, bx + 42, 147, bx - 42, 147)])
        q = g.group(pivot=(bx, 140), d=B(lambda f, hit=hit: (0, -10 * hit(f)), beats(t, hour - 2, hour + 36, 2)),
                    r=B(add(lambda f, hit=hit, s=s: 7 * s * hit(f), t.live(sway(1.6, 1, -0.1 - 0.05 * i))), beats(t, hour - 2, hour + 36, 2)))
        q.stroke(b, GOLD.dark, 16)
        body(q, b, GOLD, w=6, edge=7)
        q.stroke(arc(bx, 130, 65, 13, 14, 166, 5), GOLD.hi, 4, o=85)
        tip_ = ell(bx, 60, 13)
        q.stroke(tip_, GOLD.dark, 13)
        q.fill(tip_, rad((bx - 4, 55), 18, *GOLD.fill[3:6]))

    # The light stays where it is while the dial rolls: only what is drawn on it goes round.
    wheel = beats(t, 0, stand + 14, 2)
    fr = s_.plane(l)
    body(fr, case, red, w=7, edge=8)
    turn_ = fr.group(pivot=c, r=B(rolls, wheel))
    for angle in range(0, 360, 30):
        a = math.radians(angle)
        jewel(turn_, c[0] + 124 * math.cos(a), c[1] + 124 * math.sin(a), 6, "#ffc62b")
    fr.stroke(arc(*c, R - 13, R - 13, 190, 258, 5), "#ffd9d6", 8, o=85)
    face = ell(*c, 106)
    fr.stroke(face, red.dark, 18)
    fr.stroke(face, lin((150, 180), (362, 390), *SILVER.fill), 8)
    deep = s_.deep(fr, F - 9)
    deep.fill(ell(*c, 104), rad((236, 254), 150, (0, "#ffffff"), (0.65, "#f3f6fb"), (1, "#c9d5e6")))
    deep = deep.group(pivot=c, r=B(rolls, wheel))
    race = come(t, (0, -1130), (stand + 4, -1130, "in"), (stand + 22, -860, "lin"), (hour - 12, -190, "out"), (hour, 5), (hour + 7, -2), (hour + 14, 0), (END, 0))
    if t.plays:
        race = act(t, (0, 0), (starts - 2, -34, "in"), (starts + 20, 170, "lin"), (brakes - 6, 960, "out"), (brakes + 11, 1098), (brakes + 22, 1070), (brakes + 34, 1084), (brakes + 46, 1080), (END, 1080))
    # The schedule itself: full speed, half speed, the quiet hours. Each lights up as the hand runs over it.
    for i, (a0, a1, col) in enumerate(((-90, 30, "#34c77b"), (34, 146, "#ffb52e"), (150, 266, "#3b82f6"))):
        zone = arc(*c, 86, 86, a0 + 6, a1 - 6, 6)
        deep.stroke(zone, tone(col, -0.16), 19)
        deep.stroke(zone, col, 13)
        mid = (a0 + a1) / 2

        def lit_(f, mid=mid, i=i):
            if t.plays:
                return 100 * smooth((cos(race(f) + 52 - 90 - mid) - 0.35) / 0.4) * during(f, starts, brakes + 16, 9)
            if not t.enters:
                # In the calm one hour after another breathes in light.
                return 62 * during(f, 12 + 56 * i, 62 + 56 * i, 22)
            return 100 * smooth((cos(race(f) + 52 - 90 - mid) - 0.35) / 0.4) * during(f, stand + 8, hour + 4, 6) + 100 * during(f, hour + 4 + 9 * i, hour + 24 + 9 * i, 7)
        deep.stroke(zone, mix(col, "#ffffff", 0.72), 9, o=B(lambda f, lit_=lit_: min(100, lit_(f)), beats(t, stand + 6, hour + 48, 3, 6)))
    for i in range(12):
        a = TAU * i / 12
        r0, r1 = (62, 70) if i % 3 else (55, 70)
        deep.stroke(poly((c[0] + r0 * math.cos(a), c[1] + r0 * math.sin(a)), (c[0] + r1 * math.cos(a), c[1] + r1 * math.sin(a)), closed=False), "#34405c", 5 if i % 3 else 8)
    # The hands stand over the dial, one over the other.
    runs = beats(t, stand + 2, hour + 14, 2) if not t.plays else 2
    for z, long, tail, w, home, k in ((F - 5, 42, 10, 15, -52, 1 / 3), (F - 1, 70, 14, 11, 52, 1)):
        g = s_.deep(fr, z).group(pivot=c, r=B(rolls, wheel)).group(pivot=c, r=B(lambda f, home=home, k=k: home + k * race(f) + 3 * buzz(f + 2), runs))
        g.stroke(poly((c[0], c[1] + tail), (c[0], c[1] - long), closed=False), "#27314a", w)
        if k == 1:
            g.stroke(poly((c[0], c[1] - 10), (c[0], c[1] - 66), closed=False), "#7484a6", 3)
    g = s_.deep(fr, F + 2)
    g.fill(ell(*c, 13), "#27314a")
    g.fill(ell(*c, 7), "#f0323e")
    # The glass.
    pane = join(arc(*c, 98, 98, 172, 306, 5), Path([(c[0] + 58, c[1] - 79, c[0] + 58, c[1] - 79, c[0] + 10, c[1] - 66), (c[0] - 97, c[1] + 14, c[0] - 62, c[1] - 30, c[0] - 97, c[1] + 14)], False))
    fr.fill(pane, lin((c[0] - 90, c[1] - 80), (c[0] + 10, c[1] - 20), (0, "#ffffff", 0.5), (1, "#ffffff", 0.06)))
    if t.enters:
        spark(t, 330, 108, bells[1] + 10, 36, parent=root, dur=30)
    else:
        if t.plays:
            # In a sweat: three drops fly off behind it.
            for i, a in enumerate((34, 55, 76)):
                burst(t, root, (140, 226), 1, a, drops(17), power=88 + 10 * i, up=1.0, lead=-158 + 12 * i, spread_=10, dur=28, fall=0.7, seed=3 + i, turn=0)
        else:
            shine(fr, face, face.bbox(), 26, 84, 0.6)
            spark(t, 128, 100, 74, 36, parent=root, dur=40)
        spark(t, 366, 372, 130, 32, parent=root, dur=40)


class Hung(View):
    """A thing on a string: it twists round its own string, `z` in front of the others, before the whole bunch turns."""

    def __init__(self, twist, fan, z, yaw, pitch, c):
        super().__init__(yaw, pitch, fan, c)
        self.w, self.z = math.radians(twist), z

    def turn(self, x, y, z):
        a, b = math.cos(self.w), math.sin(self.w)
        return super().turn(x * a + z * b, y, -x * b + z * a + self.z)


@trophy("order", fit=(0.95, (256, 250)), acts=True, plays=2)
def order(t):
    """Three labels on one ring: they swing in as one stack, open like a fan, and the last one gets its tick.
    Under the pointer they are a Newton's cradle: the blue one swings against the gold one, the red one flies off on the other
    side and comes back, to and fro, until they hang in a fan again.
    Or the signs get muddled: the tick, the star and the heart jump off and land each on somebody else's label; the labels will not have
    it and shake their heads, and all three jump home, the tick last, with a stamp."""
    HOOK = (256, 100)
    fan_, tick = 36, 66
    # From the back: the red one to the right, the blue one to the left, the gold one before them.
    data = ((-30, "#ff4d5e", "heart", fan_ + 7, -17), (30, "#2f8cff", "star", fan_, -17), (0, "#ffb52e", "check", fan_, 17))
    yaw = add(come(t, (0, -88), (14, -76, "io"), (40, 27), (62, -15), (84, 6), (104, -1), (120, 0), (END, 0)), t.live(sway(15)))
    keys = Glide([*range(0, 84, 6), 84, 94, 104, 118, 138, 160], yaw, 74) if t.enters else swing()
    size = come(t, (0, 0.0, "out"), (16, 1.06), (28, 0.985), (40, 1), (END, 1))
    hang = add(come(t, (0, 26), (12, 20, "io"), (32, -13), (56, 4), (78, -3), (100, 1.4), (120, 0), (END, 0)), t.live(sway(2.2, 1, 0.12)))
    drop_ = come(t, (0, -26), (16, 9), (30, -4), (44, 0), (END, 0))
    # When a label strikes the gold one; how far each has swung from its place then.
    knocks = ((26, 1.0, 1), (54, 1.0, -1), (80, 0.8, 1), (103, 0.6, -1))
    swings = {"star": act(t, (0, 0), (13, 9.5, "in"), (26, -21), (54, -21, "out"), (67, 11.5, "in"), (80, -21), (103, -21, "out"), (117, 5), (131, -3), (144, 1), (156, 0), (END, 0)),
              "heart": act(t, (0, 0), (9, -4), (20, 19, "in"), (24, 21), (26, 21, "out"), (40, -16, "in"), (54, 21), (80, 21, "out"), (92, -8, "in"), (103, 20, "out"), (119, -1.5), (133, 3), (146, -1), (158, 0), (END, 0)),
              "check": (lambda f: sum(3.6 * k * way * ring(f, a, 1, 17, 0.11) for a, k, way in knocks) * (1 - smooth((f - 150) / 24)))}
    # Who jumps when and where to, and when back; so long is each in the air.
    muddle, air = {"check": (9, "heart", 97), "star": (15, "check", 85), "heart": (21, "star", 91)}, 22
    lands_ = {"heart": 9 + air, "check": 15 + air, "star": 21 + air}
    if t.again:
        no_ = lambda f, a, b, amp, ph=0.0: amp * during(f, a, b, 7) * math.sin(0.55 * (f - a) + ph)
        for q, (off, _, home_) in muddle.items():
            way_ = {"star": 1, "heart": -1, "check": 0.6}[q]
            swings[q] = (lambda f, q=q, off=off, home_=home_, w=way_: (ring(f, off, 4.6 * w, 22, 0.1) + ring(f, lands_[q], -6.5 * w, 24, 0.085) + no_(f, 50 + 3 * abs(w), 82, 5.2, w) + ring(f, home_ + air, 6.0 * w, 24, 0.09)) * (1 - smooth((f - 150) / 26)))
        hang = add(hang, anew(t, (0, 0), (9, 1.4), (24, -1.6), (44, 0.8), (84, -1.2), (112, 1.4), (119, 1, "out"), (126, -2.2), (142, 0.8), (158, 0), (END, 0)))
        drop_ = anew(t, (0, 0), (8, 7, "out"), (20, -4), (36, 3), (50, 0), (84, 5, "out"), (96, -4), (118, -2, "out"), (124, 11), (136, -3), (150, 0), (END, 0))
        size = anew(t, (0, 1), (10, 0.965), (118, 0.965, "out"), (125, 0.99), (140, 1), (END, 1))
    if t.plays:
        # The ring gives a little to each side after the label that is out.
        hang = add(hang, act(t, (0, 0), (12, 1.2), (26, -1), (40, -3.4), (54, 1), (67, 3), (80, -0.5), (92, -2), (106, 0.8), (122, -0.8), (138, 0), (END, 0)))
        drop_ = act(t, (0, 0), (10, 5), (26, 0), (40, 6), (54, 0), (67, 5), (80, 0), (92, 3), (103, 0), (END, 0))
        # A little further from the eye, so that they have room to swing.
        size = act(t, (0, 1), (9, 0.93), (15, 0.915), (92, 0.915), (130, 1), (END, 1))
    root = pose(t, "root", None, (256, 62), d=lambda f: (0, drop_(f)), r=hang, k=size)
    if t.enters:
        burst(t, root, (256, 262), 12, tick + 8, stars(16, GOLD), power=235, up=0.8, spread_=350, dur=42, seed=6, stagger=0.2, fall=0.2)

    p = poly((-34, 62, 10), (34, 62, 10), (74, 114, 14), (74, 344, 22), (-74, 344, 22), (-74, 114, 14))
    cy, thick = 236, 24

    def within(d):
        return poly((-34 + d * 0.45, 62 + d, 9), (34 - d * 0.45, 62 + d, 9), (74 - d, 114 + d * 0.4, 12), (74 - d, 344 - d, 22 - d * 0.5), (-74 + d, 344 - d, 22 - d * 0.5), (-74 + d, 114 + d * 0.4, 12))

    seats = {}

    def tag(i, side, colour, sign, t0, z):
        mat = enamel(colour)
        way = 1 if side > 0 else -1
        fan = add(come(t, (0, 0), (t0, 0, "out"), (t0 + 15, side * 1.07), (t0 + 28, side * 0.93), (t0 + 42, side * 1.04), (t0 + 56, side), (END, side)), t.live(sway(1.7 * (way if side else 0), 1, 0.42)))
        twist = add(come(t, (0, 0), (t0, 0, "out"), (t0 + 10, -way * 20 * bool(side)), (t0 + 26, way * 9 * bool(side)), (t0 + 44, 0), (END, 0)), t.live(sway((9, 9, 6)[i], 1, (0.80, 0.70, 0.88)[i])))

        def view(f):
            return Hung(twist(f), fan(f), z, yaw(f), 5, HOOK)
        g = t.layer(sign, root) if not (t.plays or t.again) else t.layer(sign, root, pivot=HOOK, r=B(swings[sign], 2))
        seats[sign] = view, mat, colour
        gone = B(lambda f: 0 if muddle[sign][0] <= f < muddle[sign][2] + air else 100, 1) if t.again else 100
        own = late(keys, t0 - 2) if t.enters and side else keys       # until then it is behind the gold one
        lay = slab3(g, p, thick, view, Mat(mat.line, mat.fill, mat.hi, mat.lo, side=[mix(mat.lo, mat.dark, k) for k in (0.0, 0.35, 0.6)]), step=keys, n=3 if t.enters else 4, w=14)

        def lay(q, h=thick / 2):
            return [Morph(lambda f, a=a: a.map(lambda x, y, v=view(f): v.at(x, y, h)), own) for a in (q if isinstance(q, list) else [q])]
        x0, y0, x1, y1 = lay(p)[0].bbox()
        face = lay(p)[0]
        g.paint(face, lin((x0, y0), (x1, y1), *mat.fill), (mat.dark, 55, 3))
        g.stroke(lay(within(8))[0], lin((x0, y0), (x1, y1), (0, mat.hi, 1), (0.5, mat.hi, 0.25), (1, mat.hi, 0.05)), 5)
        g.stroke(lay(within(20))[0], mat.hi, 3.4, o=50)
        notch = {"heart": "#ad1247", "star": "#14379f", "check": "#b0450c"}[sign]
        g.fill(lay([spark_path(12 if j == 1 else 8, 0.48).move(24 * (j - 1), 306) for j in range(3)]), notch)
        if t.enters:
            a = tick + 8 + (0 if sign == "check" else 6)
            shine(g, face, face.bbox(), a + 8, a + 46, 0.55)
        elif sign == "check":
            shine(g, face, face.bbox(), *((78, 122) if not t.plays else (122, 164)), 0.5)
        # The eyelet: a gold ring that stands on the face, dark inside.
        top = thick / 2
        g.stroke(lay(ell(0, 104, 20), top + 1)[0], mat.dark, 15)
        g.fill(lay(ell(0, 104, 14), top)[0], "#15151b")
        g.stroke(lay(ell(0, 104, 19), top + 4)[0], lin((HOOK[0] - 22, HOOK[1] + 82), (HOOK[0] + 22, HOOK[1] + 126), *GOLD.fill[:6]), 8)
        # What it is filed under, raised from the card.
        jump = come(t, (0, 1), (tick + 6, 1, "out"), (tick + 13, 1.2), (tick + 23, 0.95), (tick + 33, 1.02), (tick + 42, 1), (END, 1))
        if sign == "check":
            s = poly((-41, cy + 4), (-11, cy + 34), (45, cy - 32), closed=False)
            trim = (0, B(come(t, (0, 0), (tick - 3, 0, "io"), (tick + 11, 100), (END, 100)), 2)) if t.enters else None
            on = B(lambda f: 100 if f >= tick - 2 else 0, 1) if t.enters else gone
            shade_ = g.group(o=gone) if t.again else g
            shade_.stroke(lay(s, top)[0], mat.dark, 34, o=30)
            h = g.group(o=on)
            for q in (6,) if t.enters else (3, 8):
                h.stroke(lay(s, top + q)[0], mat.dark, 34, trim=trim)
            h.stroke(lay(s, top + 12)[0], "#ffffff", 20, trim=trim)
        else:
            if sign == "star":
                s = star(0, cy + 4, 54, 27, 5, round_out=9, round_in=4)
            else:
                s = Path([(0, cy + 49, -12, cy + 37, 12, cy + 37), (53, cy - 12, 53, cy + 12, 53, cy - 49), (0, cy - 23, 10, cy - 47, -10, cy - 47), (-53, cy - 12, -53, cy - 49, -53, cy + 12)])

            def raised(q):
                base = view

                def now(f):
                    k = jump(f)
                    return s.map(lambda x, y, v=base(f): v.at(x * k, cy + (y - cy) * k, top + q))
                return Morph(now, own)
            here = g.group(o=gone) if t.again else g
            for q in (5,) if t.enters else (2, 7):
                here.stroke(raised(q), mat.dark, 13)
            u = raised(12)
            b = u.bbox()
            here.paint(u, lin(b[:2], b[2:], "#ffffff", "#f6f8ff", mix(colour, "#ffffff", 0.66)), (mat.dark, 60, 2.5))
        # The cord goes in at the hole and up to the ring.

        def cord(f):
            v = view(f)
            q = v.at(0, 104, top)
            return spline((HOOK[0], HOOK[1] - 8), (lerp(HOOK[0], q[0], 0.5) - 7, lerp(HOOK[1], q[1], 0.5)), (q[0], q[1] + 2), closed=False)
        c = Morph(cord, keys)
        g.paint(c, ("#6d4a24", 100, 15), ("#f1dcae", 100, 7))
    for i, row in enumerate(data):
        tag(i, *row)
    if t.again:
        def seat(f, q):
            """The middle of a label on the canvas, and how it is turned."""
            v, a = seats[q][0](f), swings[q](f)
            p, u = (v.at(0, y, thick / 2 + 12) for y in (cy, cy + 60))
            d = math.degrees(math.atan2(u[1] - p[1], u[0] - p[0])) - 90 + a
            x, y = p[0] - HOOK[0], p[1] - HOOK[1]
            return HOOK[0] + x * cos(a) - y * sin(a), HOOK[1] + x * sin(a) + y * cos(a), d
        for q, (off, other, back) in sorted(muddle.items(), key=lambda m: m[0] != "check"):
            _, mat, colour = seats[q]
            high, way_ = {"check": (150, 1), "star": (118, 1), "heart": (-128, -1)}[q]

            def flight(f, q=q, off=off, other=other, back=back):
                """How far it is on its way, from which label to which."""
                return ((f - off) / air, q, other) if f < off + air else (1.0, q, other) if f < back else ((f - back) / air, other, q)

            def at(f, flight=flight, high=high):
                k, a, b = flight(f)
                k = clamp(k)
                p, n, e = seat(f, a), seat(f, b), smooth(k)
                return lerp(p[0], n[0], e), lerp(p[1], n[1], e) - high * 4 * k * (1 - k)

            def turn_(f, flight=flight, way_=way_, off=off, back=back):
                k, a, b = flight(f)
                e = smooth(k)
                lies = 13 * way_ * (e if f < back else 1 - e)              # it does not lie quite straight on what is not its own
                return lerp(seat(f, a)[2], seat(f, b)[2], e) + 360 * way_ * e + lies

            def big(f, flight=flight, off=off, back=back):
                k = clamp(flight(f)[0])
                hit = off + air if f < back else back + air
                q_ = 1 + 0.55 * math.sin(math.pi * k) + 0.16 * ring(f, off + air, 1, 16, 0.12)
                return 100 * q_ * cos(yaw(f)), 100 * q_
            l = t.layer("sign " + q, root, pivot=(0, 0), ip=off, op=back + air, d=B(at, 2, off, back + air), r=B(turn_, 2, off, back + air), s=B(big, 2, off, back + air))
            if q == "check":
                s = poly((-41, 4), (-11, 34), (45, -32), closed=False)
                l.stroke(s, mat.dark, 34)
                l.stroke(s, "#ffffff", 20)
            else:
                s = star(0, 4, 54, 27, 5, round_out=9, round_in=4) if q == "star" else \
                    Path([(0, 49, -12, 37, 12, 37), (53, -12, 53, 12, 53, -49), (0, -23, 10, -47, -10, -47), (-53, -12, -53, -49, -53, 12)])
                b = s.bbox()
                l.stroke(s, mat.dark, 15)
                l.paint(s, lin(b[:2], b[2:], "#ffffff", "#f6f8ff", mix(colour, "#ffffff", 0.66)), (mat.dark, 60, 2.5))
        x, y, _ = seat(119, "check")
        stamp = t.layer("stamp", root, pivot=(0, 0), ip=118, op=138, d=(x, y), r=K((118, -10, "out"), (138, 22)), s=K((118, (20, 20), "out"), (124, (100, 100)), (138, (0, 0))))
        glow(stamp, (0, 0), 92, "#ffe08a", 0.7)
        stamp.fill([spark_path(84, 0.14), spark_path(52, 0.18).rot(45, (0, 0))], "#fffbe6")
        t.layers.remove(stamp)
        t.layers.insert(t.layers.index(next(m for m in t.layers if m.name == "sign check")), stamp)

    # ---- the ring: a round bar, turned a little more than the labels
    spin = (lambda f: 24 + 1.25 * yaw(f))

    def hoop(dx=0.0, dy=0.0, a0=0, a1=360):
        return Morph(lambda f: arc(256 + dx, 62 + dy, 40 * (abs(cos(spin(f))) + 0.02), 40, a0, a1, 8 if a1 - a0 >= 360 else 3), keys)
    r_ = t.layer("ring", root)
    whole = hoop()
    r_.paint(whole, (SILVER.dark, 100, 29), (lin((216, 22), (296, 102), *SILVER.fill), 100, 15))
    r_.stroke(hoop(-2.5, -3.5), "#ffffff", 3.8, o=85)
    r_.stroke(hoop(3, 4), SILVER.lo, 3.4, o=40)
    knot = t.layer("knot", root)
    for k in (-9, 9, 0):
        w = poly((256 + k, 88), (256 + k * 0.7, 120), closed=False)
        knot.stroke(w, "#6d4a24", 14)
        knot.stroke(w, "#f1dcae", 6.5)
    if t.enters:
        spark(t, 330, 148, tick + 26, 40, parent=root, dur=40)
    else:
        if t.plays:
            for a, k, way in knocks[:3]:
                # Where the edges meet.
                x, y = 256 + way * -78, 316
                l = t.layer("knock", root, pivot=(0, 0), ip=a - 1, op=a + 14, d=(x, y), r=K((a - 1, -15, "out"), (a + 14, 25)), s=K((a - 1, (10, 10), "out"), (a + 3, (100 * k, 100 * k)), (a + 14, (0, 0))))
                glow(l, (0, 0), 56, "#ffe08a", 0.75)
                l.fill([spark_path(46, 0.18), spark_path(28, 0.22).rot(45, (0, 0))], "#fffbe6")
        elif not t.again:
            spark(t, 232, 36, 16, 36, parent=root, dur=40)
        spark(t, 324, 176, 126 if not t.again else 138, 40, parent=root, dur=40)
