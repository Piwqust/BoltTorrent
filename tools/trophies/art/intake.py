"""Intake: the first download, 10 and 100 of them, 100 GB and 1 TB taken in."""
from art import trophy
from parts import *  # noqa: F403

BLUE = enamel("#2f8cff")
CARD = enamel("#c98a4b")


def arrow_down(cx, cy, k=1.0, r=10):
    p = [(-30, -92), (30, -92), (30, -8), (72, -8), (0, 78), (-72, -8), (-30, -8)]
    return poly(*[(cx + x * k, cy + y * k) for x, y in p], r=r * k)


def cube(g, cx, cy, s, mat, edge=3, w=9):
    """A small block of data seen from a corner."""
    h = s * 0.56
    top = poly((cx, cy - s), (cx + s, cy - s + h), (cx, cy - s + 2 * h), (cx - s, cy - s + h), r=2)
    left = poly((cx - s, cy - s + h), (cx, cy - s + 2 * h), (cx, cy + s * 0.94 + h * 0.2), (cx - s, cy + s * 0.94 - h * 0.8), r=2)
    right = left.mirror(cx)
    g.stroke([top, left, right], mat.dark, w * 2 - 2)
    g.fill(left, lin((cx - s, cy), (cx, cy + s), mat.fill[0], mat.fill[1]))
    g.fill(right, lin((cx, cy), (cx + s, cy + s), mat.fill[-1], mix(mat.fill[-1], mat.dark, 0.35)))
    g.fill(top, lin((cx - s, cy - s), (cx + s, cy), mat.hi, mat.fill[0]))
    g.stroke(poly((cx - s, cy - s + h), (cx, cy - s + 2 * h), (cx + s, cy - s + h), closed=False), mat.hi, edge, o=85)
    g.stroke(poly((cx, cy - s + 2 * h), (cx, cy + s * 0.9), closed=False), mat.hi, edge, o=60)


@trophy("first_download")
def first_download(t):
    L, C, R, K_ = (88, 262), (256, 326), (424, 262), (256, 204)
    L2, C2, R2 = (104, 402), (256, 474), (408, 402)
    hit = 58                        # the arrow lands in the box
    ground(t, y=468, r=170, o=40)
    sq = B(lambda f: (100 + ring(f, hit, 7, 30, 0.05), 100 - ring(f, hit, 9, 30, 0.05)), 3)
    box = t.null("box", pivot=(256, 472), s=sq)
    flap = (lambda f: 10 * math.sin(TAU * f / END) + ring(f, hit, 46, 34, 0.042) * clamp((END - f) / 24))

    def wing(a, b, out, up):
        """A flap on the edge a-b; `out`: which way it leans, `up`: how high it stands."""
        def at(f):
            q = flap(f)
            dx, dy = out * (74 - abs(q) * 0.25), -up - q
            s = 0.10
            a1, b1 = (a[0] + dx + (b[0] - a[0]) * s, a[1] + dy + (b[1] - a[1]) * s), (b[0] + dx - (b[0] - a[0]) * s, b[1] + dy - (b[1] - a[1]) * s)
            return poly(a, b, (*b1, 9), (*a1, 9))
        return Morph(at, 3)
    back = t.layer("back", box)
    for m, sh in ((wing(L, K_, -0.55, 62), 0.12), (wing(K_, R, 0.55, 62), 0.3)):
        back.stroke(m, CARD.dark, 15)
        back.fill(m, lin((90, 150), (420, 300), *[mix(c, CARD.dark, sh) for c in CARD.fill]))
    hole = poly(L, K_, R, C)
    back.stroke(hole, CARD.dark, 15)
    back.fill(hole, lin((256, 204), (256, 326), "#2e1606", "#5b3112", "#7d4a20"))
    glow(back, (256, 270), 150, "#49b4ff", 0.6, opacity=B(lambda f: 45 + 55 * smooth((f - 40) / 18) * smooth((126 - f) / 50), 4))

    y = keyed((0, 0), (20, -26, "in"), (hit, 244, "hold"), (104, -190, "out"), (134, 12), (156, -4), (END, 0))
    turn = keyed((0, 0), (hit, 0, "hold"), (104, -150, "out"), (150, 0), (END, 0))
    arrow = t.layer("arrow", pivot=(256, 140), d=B(lambda f: (0, y(f) + 5 * math.sin(TAU * 2 * f / END) * (1 if f < 20 or f > 150 else 0)), 2),
                    s=B(lambda f: ((92 if f < 88 else 92 * smooth((f - 92) / 26)) * (1 - 0.1 * smooth((f - 30) / 20) * (f < 80)),
                                   (92 if f < 88 else 92 * smooth((f - 92) / 26)) * (1 + 0.14 * smooth((f - 30) / 20) * (f < 80))), 2))
    arrow.clip(None)
    yaw = (lambda f: turn(f) + 9 * math.sin(TAU * f / END) * (1 if f < 20 or f > 120 else 0.3))
    a = arrow_down(256, 140)
    face = slab(arrow, (256, 140), a, 34, yaw, BLUE, w=15, n=5, step=2)
    body(face, a, BLUE, w=5, edge=7)
    face.stroke(poly((240, 64), (240, 130), closed=False), "#ffffff", 8, o=85)
    for p, q in ((4, 34), (140, 172)):
        shine(face, a, a.bbox(), p, q, 0.8)

    front = t.layer("front", box)
    left, right = poly(L, C, C2, (*L2, 12)), poly(C, R, (*R2, 12), C2)
    front.stroke([left, right], CARD.dark, 15)
    front.fill(left, lin(L, C2, "#e9b071", "#cf8f4e", "#b87638"))
    front.fill(right, lin(C, R2, "#b3743a", "#96592a", "#7b451e"))
    front.stroke(poly((L[0] + 8, L[1] + 12), (C[0], C[1] + 9), (R[0] - 8, R[1] + 12), closed=False), "#ffe2b5", 5, o=90)
    front.stroke(poly((256, 336), (256, 464), closed=False), "#ffdcaa", 4, o=60)
    # The tape, and the mark of what came.
    front.fill(poly((146, 286), (192, 303), (192, 350), (178, 338), (164, 344), (146, 328)), "#f7e3bd", o=90)
    badge = arrow_down(0, 0, 0.42, 4)
    front.fill(badge.map(lambda x, y: (336 + x * 0.94, 380 + y * 0.98 - x * 0.40)), "#5c3112", o=70)
    front.stroke(poly((296, 452), (296, 447), (376, 413), (376, 418), closed=False), "#5c3112", 5, o=65)
    for m, sh in ((wing(L, C, -0.75, -30), 0.0), (wing(C, R, 0.75, -30), 0.22)):
        front.stroke(m, CARD.dark, 15)
        front.fill(m, lin((40, 260), (460, 380), *[mix(c, CARD.dark, sh) for c in ("#f5c284", "#dc9c59", "#b97839")]))
        front.stroke(m.inset(7), lin((40, 250), (300, 420), (0, "#fff0d2", 0.95), (1, "#fff0d2", 0.1)), 4)
    for i in range(9):
        q = math.radians(-150 + 120 * i / 8)
        far = 150 + 34 * (i % 3)
        mote(t, [(256 + far * k * math.cos(q) * 0.9, 250 + far * k * math.sin(q) + 60 * k * k) for k in (0, 0.4, 0.75, 1)],
             hit + 3, hit + 40 + i % 3 * 5, 6 + i % 3 * 2, ("#8fe0ff", "#ffffff", "#ffd66b")[i % 3])
    spark(t, 226, 84, 6, 36)
    spark(t, 300, 196, 140, 34)


def horseshoe(cx, cy, r, w, leg):
    """The outline of a U of width w open at the top: its arms, then the bend."""
    o, i = r + w / 2, r - w / 2
    return join(Path([(cx - o, cy - leg) * 3, (cx - i, cy - leg) * 3], False),
                arc(cx, cy, i, i, 180, 0, 6), Path([(cx + i, cy - leg) * 3, (cx + o, cy - leg) * 3], False), arc(cx, cy, o, o, 0, 180, 6))


def magnet(t, mat, tip, root, r=104, w=76, leg=118, cy=318, coil=None):
    cx = 256
    l = t.layer("magnet", root)
    u = horseshoe(cx, cy, r, w, leg)
    # Its thickness shows below and to the right.
    for k in (1, 0.5):
        l.stroke(u.move(9 * k, 13 * k), mat.dark, 15)
    l.fill(u.move(9, 13), mix(mat.lo, mat.dark, 0.5))
    l.stroke(u, mat.dark, 15)
    body(l, u, mat, w=5, edge=7, ang=62)
    l.stroke(arc(cx, cy, r, r, 24, 150, 6), mat.hi, 7, o=32)
    if coil:
        coil(l)
    for side in (-1, 1):
        x = cx + side * r
        p = poly((x - w / 2, cy - leg - 44), (x + w / 2, cy - leg - 44), (x + w / 2, cy - leg + 22), (x - w / 2, cy - leg + 22), r=7)
        l.stroke(p, tip.dark, 15)
        body(l, p, tip, ang=20, w=5, edge=5)
    for a, b in ((34, 76), (122, 162)):
        shine(l, u, u.bbox(), a, b, 0.75)
    return l


def fall(t, root, items, mats, aim, size=19, dur=58):
    """Blocks that fly into the magnet and vanish in its jaws."""
    for i, (x, y, t0) in enumerate(items):
        m = mats[i % len(mats)]
        n = 6
        pts = [(lerp(x, aim[0] + (x - aim[0]) * 0.12, k ** 1.6), lerp(y, aim[1], k ** 2.1)) for k in [j / n for j in range(n + 1)]]
        l = t.layer("block", root, pivot=(0, 0), ip=t0, op=min(END, t0 + dur),
                    d=K(*[(round(t0 + dur * j / n), p, "lin") for j, p in enumerate(pts)]),
                    r=K((t0, -30 + 25 * (i % 3), "in"), (t0 + dur, 60 - 45 * (i % 3))),
                    s=K((t0, (0, 0), "pop"), (t0 + 14, (100, 100), "hold"), (t0 + dur - 14, (100, 100), "in"), (t0 + dur, (20, 20))))
        cube(l, 0, 0, size, m)


def pull_waves(t, root, cx, y, colour, n=3):
    for i in range(n):
        for rep in (0, 90):
            t0 = rep + i * 14
            l = t.layer("pull", root, pivot=(cx, y), ip=t0, op=min(END, t0 + 62),
                        s=K((t0, (150, 150), "soft"), (t0 + 60, (46, 46))), o=K((t0, 0, "out"), (t0 + 20, 85, "in"), (t0 + 60, 0)))
            l.stroke(arc(cx, y, 108, 108, 222, 318, 4), colour, 9)


def recoil(f, beats=(58, 100, 148)):
    """The magnet jerks as each block lands."""
    return sum(ring(f, b, 1, 24, 0.09) for b in beats) * clamp((END - f) / 18)


@trophy("downloads_10")
def downloads_10(t):
    t.poster = 30
    ground(t, y=486, r=128)
    root = t.null("root", pivot=(256, 440), d=B(lambda f: (0, 9 * recoil(f)), 3), r=B(lambda f: -14 + 2.5 * math.sin(TAU * f / END) + 5 * recoil(f), 3), s=(100, 100))
    pull_waves(t, root, 256, 250, "#ffb27a", 2)
    fall(t, root, ((150, 20, 0), (330, -10, 42), (244, 0, 90), (372, 30, 118)), (BLUE, enamel("#34c77b"), enamel("#ffb52e")), (256, 300), 25)
    magnet(t, BRONZE, SILVER, root)
    spark(t, 130, 178, 8, 36, parent=root)
    spark(t, 398, 372, 112, 36, parent=root)


@trophy("downloads_100")
def downloads_100(t):
    t.poster = 98
    ground(t, y=486, r=128)
    root = t.null("root", pivot=(256, 440), d=B(lambda f: (0, 8 * recoil(f, (44, 74, 104, 134, 158))), 3),
                  r=B(lambda f: 12 + 2.5 * math.sin(TAU * f / END) - 4 * recoil(f, (44, 74, 104, 134, 158)), 3), s=(100, 100))

    def coil(g):
        for side in (-1, 1):
            x = 256 + side * 104
            for j in range(5):
                y = 246 + j * 19
                p = rrect(x - 47, y, 94, 20, 10).rot(side * -4, (x, y))
                g.stroke(p, "#6a2c08", 8)
                g.fill(p, lin((x - 47, y), (x + 47, y + 20), "#f7a160", "#ffd9b0", "#e07b34", "#a04a14"))
                g.stroke(poly((x - 34, y + 6), (x + 6, y + 6), closed=False), "#fff1de", 3.4, o=90)
    fall(t, root, ((120, 0, 0), (300, -30, 24), (400, 30, 46), (210, -20, 72), (350, -10, 96), (140, 20, 118)),
         (BLUE, enamel("#b65cff"), enamel("#34c77b"), enamel("#ff5a6b")), (256, 300), 22, 50)
    # Sparks of current jump between the poles.
    for j, (a, b) in enumerate(((0, 20), (30, 50), (64, 84), (96, 116), (126, 146), (154, 178))):
        l = t.layer("arc", root, pivot=(256, 178), ip=a, op=b, o=K((a, 100, "hold"), (a + 5, 35, "hold"), (a + 8, 100, "soft"), (b, 0)))
        pts = [(192 + 128 * i / 7, 178 + (0 if i in (0, 7) else (17 if (i + j) % 2 else -17) * (0.6 + 0.4 * math.sin(i * 3 + j * 2)))) for i in range(8)]
        z = poly(*pts, closed=False)
        glow(l, (256, 178), 92, "#58b8ff", 0.75)
        l.stroke(z, "#2f7dff", 13, o=80)
        l.stroke(z, "#a9ecff", 8)
        l.stroke(z, "#ffffff", 4)
    magnet(t, SILVER, enamel("#3b63d8"), root, coil=coil)
    spark(t, 356, 196, 22, 38, parent=root)
    spark(t, 138, 360, 84, 34, parent=root)
    spark(t, 330, 420, 136, 38, parent=root)


@trophy("down_100g")
def barrel(t):
    ground(t, y=480, r=142)
    d, s = hop(14, 70, 24, 6)
    root = t.null("root", pivot=(256, 470), d=d, s=s, r=B(lambda f: ring(f, 94, 3.2, 30, 0.05) * clamp((END - f) / 24), 3))
    wood = enamel("#b5733a")
    prof = [(118, 196, 0), (140, 262), (146, 320), (138, 386), (116, 448, 0)]
    mats = (BLUE, enamel("#34c77b"), enamel("#ffb52e"), enamel("#ff5a6b"), enamel("#9a6bff"))
    back = t.layer("mouth", root)
    e = ell(256, 196, 118, 32)
    back.stroke(e, wood.dark, 15)
    back.fill(e, lin((138, 170), (374, 222), "#3a1c08", "#5a3013", "#8a5526"))
    for i, (x, y) in enumerate(((190, 178), (318, 176), (256, 160), (222, 190), (292, 192))):
        l = t.layer("stock", root, pivot=(x, y), d=B(lambda f, i=i: (0, -12 * abs(ring(f, 94, 1, 40, 0.05)) - (2 * math.sin(TAU * 2 * f / END + i))), 4),
                    r=B(lambda f, i=i: (-12, 14, 4, 10, -10)[i] + ring(f, 94, 10 * (-1) ** i, 36, 0.06) * clamp((END - f) / 24), 4))
        cube(l, x, y, (31, 30, 34, 30, 30)[i], mats[i])
    # One block jumps out, turns over and drops back.
    path = [(256, 150), (262, 70), (268, 36), (274, 48), (278, 96), (276, 176)]
    l = t.layer("jump", root, pivot=(0, 0), ip=82, op=140, d=K(*[(82 + round(58 * i / 5), p, "lin") for i, p in enumerate(path)]),
                r=K((82, 0, "soft"), (140, 300)), s=K((82, (80, 80), "out"), (92, (100, 100), "hold"), (140, (100, 100))))
    cube(l, 0, 0, 28, mats[2])
    side = t.layer("barrel", root)
    shape = join(spline(*[(256 + r, *q) for r, *q in prof], closed=False), arc(256, 448, 116, 26, 0, 180, 6),
                 spline(*[(256 + r, *q) for r, *q in prof], closed=False).mirror(256), arc(256, 196, 118, 32, 180, 0, 6))
    side.stroke(shape, wood.dark, 15)
    side.fill(shape, lin((110, 300), (402, 320), "#8a4f20", "#c98747", "#eab477", "#d39452", "#b06e34", "#8a4f20", "#6d3a14"))
    for k in (-0.82, -0.52, -0.18, 0.18, 0.52, 0.82):
        side.stroke(spline(*[(256 + r * k, y + 30 * math.sqrt(1 - k * k) * (1 if i != 4 else 0.85)) for i, (r, y, *_) in enumerate(prof)], closed=False), "#5c2f10", 5, o=75)
        side.stroke(spline(*[(256 + r * k + 5, y + 30 * math.sqrt(1 - k * k) * (1 if i != 4 else 0.85)) for i, (r, y, *_) in enumerate(prof)], closed=False), "#ffd9a3", 2.4, o=45)
    side.fill(shape, lin((256, 200), (256, 474), (0, "#fff0d0", 0.2), (0.4, "#000000", 0), (1, "#3a1604", 0.55)))
    for y0, y1, r0, r1 in ((232, 262, 131, 140), (376, 406, 140, 132)):
        hoop = join(arc(256, y0, r0 + 3, 32, 0, 180, 6), arc(256, y1, r1 + 3, 31, 180, 0, 6))
        side.stroke(hoop, BRONZE.dark, 13)
        side.fill(hoop, lin((112, y0), (400, y1), *round_bands(BRONZE)))
        side.stroke(arc(256, y0 + 6, r0, 31.5, 14, 166, 6), BRONZE.hi, 3.4, o=85)
        for a in (40, 90, 140):
            q = math.radians(a)
            x, y = 256 + r0 * math.cos(q), (y0 + y1) / 2 + 31 * math.sin(q)
            side.fill(ell(x, y, 6.4), BRONZE.dark)
            side.fill(ell(x - 1, y - 1.4, 3.6), BRONZE.hi)
    rim = arc(256, 196, 118, 32, 0, 180, 8)
    side.stroke(rim, wood.dark, 22)
    side.stroke(rim, lin((138, 196), (374, 200), "#a8662d", "#f0bd80", "#ffd9a6", "#d39452", "#8a4f20"), 9)
    for a, b in ((20, 58), (120, 160)):
        shine(side, shape, shape.bbox(), a, b, 0.45)
    spark(t, 246, 132, 4, 42, parent=root)
    spark(t, 150, 262, 104, 30, parent=root)
    spark(t, 338, 166, 138, 36, parent=root)


@trophy("down_1t")
def chest(t):
    ground(t, y=478, r=180)
    wood = enamel("#8a4a2c")
    # The lid: shut for a moment, then thrown open.
    op = keyed((0, 1), (22, 1.04, "in"), (44, 0.0, "hold"), (62, 0.0, "in"), (70, -0.05, "out"), (92, 1.16), (112, 0.94), (130, 1.02), (148, 1), (END, 1))
    sq = B(lambda f: (100 + ring(f, 44, 5, 24, 0.09) + ring(f, 70, -6, 30, 0.06) * clamp((END - f) / 24),
                      100 - ring(f, 44, 6, 24, 0.09) - ring(f, 70, -7, 30, 0.06) * clamp((END - f) / 24)), 3)
    root = t.null("root", pivot=(256, 470), s=sq)
    x0, x1, hinge = 84, 428, 262
    shine_o = B(lambda f: 100 * clamp(op(f)), 4)
    rays = t.layer("rays", root, pivot=(256, 270), o=shine_o)
    glow(rays, (256, 240), 220, "#ffd24a", 0.6)

    def lid(f, inner=False, rim=0.0):
        """Seen from the front and a little above: the round top swings back on its hinge."""
        a = clamp(op(f), -0.1, 1.2) * 108
        pts = [View(0, 24 + a, c=(0, hinge)).at(0, -0.0 - 92 * math.sin(math.radians(q)) * 1.0, 150 - 150 * (1 - math.cos(math.radians(q))) / 1.0)[1]
               for q in range(0, 181, 15)]
        return min(pts), min(max(pts), 300)

    def top(f):
        y0, y1 = lid(f)
        k = clamp(op(f))
        out = 10 * k
        return poly((x0 - out, y0, 34), (x1 + out, y0, 34), (x1, max(y1, y0 + 30), 8), (x0, max(y1, y0 + 30), 8))
    back = t.layer("lid", root)
    m = Morph(top, 2)
    back.stroke(m, SILVER.dark, 17)
    back.fill(m, lin((84, 120), (428, 280), *wood.fill))

    def hollow(f):
        y0, y1 = lid(f)
        k = smooth(clamp(op(f)) * 1.5)
        return poly((x0 + 26, lerp(y1 - 2, y0 + 30, k), 22), (x1 - 26, lerp(y1 - 2, y0 + 30, k), 22), (x1 - 22, y1, 2), (x0 + 22, y1, 2))
    h = Morph(hollow, 2)
    # The straps of the outside, while it is shut.
    for x in (118, 394):
        def strap(f, x=x):
            y0, y1 = lid(f)
            return poly((x - 19, y0 + 4, 6), (x + 19, y0 + 4, 6), (x + 19, y1), (x - 19, y1))
        s = Morph(strap, 2)
        back.stroke(s, SILVER.dark, 8, o=B(lambda f: 100 if op(f) < 0.25 else 0, 2))
        back.fill(s, lin((x - 19, 0), (x + 19, 40), *SILVER.fill[:6]), o=B(lambda f: 100 if op(f) < 0.25 else 0, 2))
    back.stroke(m.inset(9), lin((84, 100), (300, 280), *SILVER.fill[:6]), 14)
    back.stroke(m, SILVER.dark, 5)
    back.fill(h, lin((256, 130), (256, 270), "#2a1006", "#4a1f0d", "#b0641a"), o=B(lambda f: 100 * smooth(clamp(op(f)) * 3), 3))
    back.stroke(h, SILVER.dark, 5, o=B(lambda f: 100 * smooth(clamp(op(f)) * 3), 3))
    pile = t.layer("pile", root, pivot=(256, 290), s=B(lambda f: (100, 100 * clamp(0.15 + 0.85 * op(f), 0.1, 1.1)), 3), o=B(lambda f: 100 if op(f) > 0.04 else 0, 2))
    heap = spline((112, 292, 0), (130, 250), (176, 228), (220, 206), (262, 196), (306, 208), (350, 232), (386, 256), (400, 292, 0))
    pile.stroke(heap, GOLD.dark, 12)
    pile.fill(heap, lin((120, 200), (400, 290), *GOLD.fill))
    for i, (x, y) in enumerate(((150, 262), (192, 240), (240, 220), (290, 216), (334, 240), (372, 266), (214, 262), (270, 250), (316, 268), (172, 280), (252, 280))):
        c = ell(x, y, 20, 12, (-14, 12, -6, 18)[i % 4])
        pile.stroke(c, GOLD.dark, 7)
        pile.fill(c, lin((x - 18, y - 10), (x + 18, y + 10), *GOLD.fill[:6]))
        pile.stroke(ell(x, y, 12, 6.4, (-14, 12, -6, 18)[i % 4]), GOLD.line[1], 2.4)
    for i, (x, y, s, c) in enumerate(((206, 206, 25, "#2f8cff"), (312, 202, 27, "#ff4d63"), (258, 178, 29, "#34c77b"), (356, 238, 20, "#9a6bff"), (160, 238, 19, "#ffffff"))):
        g = pile.group(pivot=(x, y), r=(-14, 12, 3, 20, -20)[i])
        cube(g, x, y, s, enamel(c) if c != "#ffffff" else SILVER)
    for i in range(10):
        q = math.radians(-160 + 140 * i / 9)
        far = 170 + 40 * (i % 3)
        mote(t, [(256 + far * k * math.cos(q), 230 + far * k * math.sin(q) + 80 * k * k) for k in (0, 0.35, 0.7, 1)], 76 + i % 4 * 2, 118 + i % 3 * 8,
             7 + i % 3 * 2, ("#ffd84f", "#ffffff", "#7fd0ff")[i % 3], parent=root)
    front = t.layer("chest", root)
    b = poly((x0, 282, 6), (x1, 282, 6), (x1 - 16, 466, 16), (x0 + 16, 466, 16))
    front.stroke(b, SILVER.dark, 17)
    front.fill(b, lin((84, 282), (428, 466), "#b86a41", "#9a5230", "#6f3419"))
    for y in (328, 374, 420):
        front.stroke(poly((92, y), (420, y), closed=False), wood.dark, 5, o=80)
        front.stroke(poly((92, y + 5), (420, y + 5), closed=False), "#f0b083", 2.4, o=45)
    front.fill(b, lin((256, 282), (256, 466), (0, "#ffd8a0", 0.3), (0.35, "#000000", 0), (1, "#2a0d02", 0.5)))
    lip = poly((x0 - 6, 272), (x1 + 6, 272), (x1 + 4, 306), (x0 - 4, 306), r=8)
    for p in (poly((98, 300), (138, 300), (146, 468), (112, 468), r=4), poly((374, 300), (414, 300), (400, 468), (366, 468), r=4), lip,
              poly((102, 440), (410, 440), (408, 470), (104, 470), r=8)):
        front.stroke(p, SILVER.dark, 13)
        body(front, p, SILVER, w=4, edge=4, ang=30)
    for x, y in ((120, 340), (124, 400), (392, 340), (388, 400), (170, 289), (342, 289), (170, 455), (342, 455)):
        front.fill(ell(x, y, 7), SILVER.dark)
        front.fill(ell(x - 1.2, y - 1.6, 4), "#ffffff")
    lock = poly((222, 278), (290, 278), (290, 336), (256, 360), (222, 336), r=10)
    front.stroke(lock, GOLD.dark, 14)
    body(front, lock, GOLD, w=5, edge=5)
    front.fill(join(arc(256, 309, 9.5, 9.5, 130, 410, 5), Path([(264, 338) * 3, (248, 338) * 3], False)), GOLD.dark)
    for a, c in ((18, 46), (108, 150)):
        shine(front, b, b.bbox(), a, c, 0.5)
    spark(t, 262, 150, 2, 46, parent=root, dur=40)
    spark(t, 330, 188, 112, 40, parent=root)
    spark(t, 182, 208, 134, 44, parent=root)
    spark(t, 284, 290, 56, 30, parent=root)
