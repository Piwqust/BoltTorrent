"""What grows and what is saved: the first copy, the old-timer, the rescuer, the last seed."""
from art import trophy
from parts import *  # noqa: F403

LEAF = enamel("#4cc33f")


def big_leaf(g, x, y, l, w, ang, mat=LEAF, curl=0.0, line=8):
    """A leaf from its foot, with its vein; `ang` 0 points up."""
    p = Path([(0, 0, -w * 0.25, -l * 0.08, w * 0.25, -l * 0.08), (w * 0.52, -l * 0.48, w * 0.56, -l * 0.22, w * 0.48, -l * 0.78),
              (curl * w, -l, w * 0.16 + curl * w, -l * 0.94, -w * 0.16 + curl * w, -l * 0.94),
              (-w * 0.52, -l * 0.48, -w * 0.48, -l * 0.78, -w * 0.56, -l * 0.22)]).rot(ang, (0, 0)).move(x, y)
    vein = spline((0, -l * 0.04), (curl * w * 0.2, -l * 0.45), (curl * w * 0.8, -l * 0.86), closed=False).rot(ang, (0, 0)).move(x, y)
    g.stroke(p, mat.dark, line * 2 - 1)
    body(g, p, mat, w=line - 2, edge=5, ang=ang * 0.4 + 60)
    g.stroke(vein, mat.dark, 5, o=70)
    g.stroke(vein.move(2, 2), mat.hi, 2.6, o=55)
    return p


@trophy("first_copy", fit=(0.95, (256, 490)))
def sprout(t):
    ground(t, y=482, r=130)
    up = 70
    clay = enamel("#d8703a")
    sq = B(lambda f: (100 - ring(f, 26, 2.4, 14, 0.06) + ring(f, up, 7, 30, 0.05), 100 + ring(f, 26, 2.4, 14, 0.06) - ring(f, up, 9, 30, 0.05)), 2)
    root = t.null("root", pivot=(256, 476), s=sq, r=B(lambda f: 2.6 * math.sin(TAU * f / 14) * smooth((f - 34) / 12) * (1 - smooth((f - 62) / 8)), 2))
    back = t.layer("pot back", root)
    e = ell(256, 322, 112, 27)
    back.stroke(e, clay.dark, 16)
    back.fill(e, lin((144, 300), (368, 346), "#6a2c12", "#8d4320", "#b45c30"))
    soil = ell(256, 326, 96, 20)
    back.fill(soil, lin((160, 306), (352, 346), "#5a3420", "#7a4a2c", "#42241a"))
    for x, y, r in ((200, 322, 7), (232, 334, 5), (300, 320, 6), (322, 332, 7), (270, 338, 5)):
        back.fill(ell(x, y, r, r * 0.6), "#a06a44", o=80)
    # It hides in the earth, then shoots up and opens its leaves.
    grow = keyed((0, 1), (20, 1.05, "in"), (40, 0.0, "hold"), (up, 0.0, "out"), (up + 22, 1.18), (up + 42, 0.94), (up + 60, 1.03), (up + 78, 1), (END, 1))
    open_ = keyed((0, 0), (20, -6, "in"), (38, 62, "hold"), (up, 62, "lin"), (up + 10, 52, "out"), (up + 34, -16), (up + 54, 8), (up + 74, 0), (END, 0))
    show = B(lambda f: 0 if 39 <= f < up else 100, 1)
    clipped = t.null("plant", root, pivot=(256, 330), s=B(lambda f: (100 * clamp(0.4 + 0.6 * grow(f), 0, 1.2), 100 * max(grow(f), 0.01)), 2),
                     r=B(lambda f: 3 * math.sin(TAU * 2 * f / END), 4))
    stem = t.layer("stem", clipped, o=show)
    s = spline((256, 334), (262, 276), (250, 222), (256, 176), closed=False)
    stem.stroke(s, LEAF.dark, 31)
    stem.stroke(s, lin((246, 180), (270, 330), *LEAF.fill), 17)
    stem.stroke(s.move(-4, 0), LEAF.hi, 4, o=85)
    for side, l, w, a, ph in ((1, 178, 112, 58, 0.0), (-1, 196, 122, -54, 0.15)):
        g = t.layer("leaf", clipped, pivot=(256, 180), o=show,
                    r=B(lambda f, side=side, ph=ph: side * (-open_(f) + 3.4 * math.sin(TAU * (2 * f / END + ph))), 3))
        big_leaf(g, 256, 184, l, w, a, curl=side * 0.12)
    bud = t.layer("bud", clipped, pivot=(256, 180), o=show)
    big_leaf(bud, 256, 186, 92, 50, 4, enamel("#8be04e"))
    # The shell of the seed it came from.
    shell = t.layer("seed", root, pivot=(316, 318), r=B(lambda f: 14 + ring(f, up, 26, 36, 0.05), 3), d=B(lambda f: (0, -24 * abs(ring(f, up, 1, 44, 0.05))), 3))
    nut = enamel("#e8b25a")
    half = spline((286, 318), (300, 292), (326, 288), (350, 304), (352, 322, 0), (318, 328), (288, 326, 0))
    shell.stroke(half, nut.dark, 14)
    body(shell, half, nut, w=5, edge=4)
    front = t.layer("pot", root)
    pot = poly((154, 350), (358, 350), (334, 470, 20), (178, 470, 20), r=2)
    front.stroke(pot, clay.dark, 16)
    front.fill(pot, lin((154, 360), (358, 380), "#b4552a", "#f39a5e", "#ffb57e", "#e07a42", "#b8552a", "#93401e"))
    front.fill(pot, lin((256, 350), (256, 470), (0, "#5a1f08", 0.55), (0.25, "#5a1f08", 0), (1, "#5a1f08", 0.3)))
    rim = join(arc(256, 322, 118, 29, 0, 180, 8), arc(256, 356, 112, 26, 180, 0, 8))
    front.stroke(rim, clay.dark, 16)
    front.fill(rim, lin((138, 330), (374, 350), "#c05c2e", "#ffab70", "#ffcfa6", "#ec8a50", "#c05c2e", "#9c4522"))
    front.stroke(arc(256, 327, 112, 28, 14, 166, 8), "#ffe6d0", 5, o=90)
    # An arrow up: it was given, not taken.
    sign = poly((256, 384), (286, 416), (268, 416), (268, 446), (244, 446), (244, 416), (226, 416), r=5)
    front.stroke(sign, clay.dark, 11, o=80)
    front.fill(sign, lin((226, 384), (286, 446), "#fff3e4", "#ffe0c2"))
    for a, b in ((8, 44), (124, 164)):
        shine(front, pot, pot.bbox(), a, b, 0.5)
    for i in range(8):
        q = math.radians(-165 + 150 * i / 7)
        far = 110 + 34 * (i % 3)
        mote(t, [(256 + far * k * math.cos(q), 318 + far * k * math.sin(q) * 0.9 + 70 * k * k) for k in (0, 0.35, 0.7, 1)], up, up + 34 + i % 3 * 5, 6 + i % 2 * 3,
             ("#7a4a2c", "#a8f07a", "#ffd66b")[i % 3])
    spark(t, 150, 190, 4, 42)
    spark(t, 372, 150, 108, 46)
    spark(t, 286, 96, 134, 34)


@trophy("veteran")
def oak(t):
    ground(t, y=486, r=176)
    hill = t.layer("hill")
    grass = enamel("#58b947")
    h = spline((60, 474, 0), (100, 424), (180, 396), (256, 388), (332, 396), (412, 424), (452, 474, 0), (256, 490))
    hill.stroke(h, grass.dark, 16)
    body(hill, h, grass, ang=80, w=7, edge=7)
    for x, y in ((120, 446), (168, 424), (350, 430), (398, 452)):
        hill.stroke(svg(f"M{x - 9} {y} L{x - 4} {y - 14} L{x} {y} L{x + 6} {y - 17} L{x + 10} {y}"), grass.dark, 5, o=70)
    bark = enamel("#8a5a34")
    sw = (lambda f, k=1.0, p=0.0: k * math.sin(TAU * (f / END + p)))
    tree = t.null("tree", pivot=(256, 420), r=B(lambda f: sw(f, 1.6), 6))
    tr = t.layer("trunk", tree)
    trunk = spline((196, 424, 0), (222, 398), (226, 330), (196, 262), (174, 226, 0), (196, 214, 0), (232, 254), (250, 270), (262, 220, 0), (284, 220, 0),
                   (282, 270), (312, 246), (338, 214, 0), (354, 230, 0), (308, 294), (290, 340), (294, 398), (322, 424, 0), (286, 416), (256, 428), (226, 416))
    tr.stroke(trunk, bark.dark, 16)
    body(tr, trunk, bark, ang=15, w=7, edge=6)
    for p in (spline((246, 300), (240, 346), (246, 396), closed=False), spline((272, 320), (276, 360), (270, 402), closed=False)):
        tr.stroke(p, bark.dark, 5.5, o=70)
    hole = ell(260, 342, 14, 20)
    tr.stroke(hole, bark.dark, 9)
    tr.fill(hole, lin((250, 322), (270, 362), "#1f0f06", "#4a2a14"))
    # A lodger looks out of the hollow now and then.
    eyes = B(lambda f: (100, 100 * (smooth((f - 58) / 6) * (1 - smooth((f - 92) / 5)) * (1 - 0.95 * smooth((f - 74) / 3) * (1 - smooth((f - 79) / 3))) + 0.001)), 2)
    g = tr.group(pivot=(260, 342), s=eyes)
    for x in (254, 266):
        g.fill(ell(x, 342, 5.4, 6.4), "#ffe26b")
        g.fill(ell(x + 0.6, 342, 2.4, 3.6), "#1f0f06")

    def tuft(name, cx, cy, r, col, ph, k=1.0, n=9):
        """A round of leaves with a scalloped edge that breathes."""
        mat = enamel(col)

        def at(f):
            pts = []
            for i in range(n * 2):
                a = TAU * i / (n * 2) + 0.2
                q = r * (1.0 if i % 2 else 0.86) * (1 + 0.02 * math.sin(TAU * 2 * f / END + i * 1.9 + ph))
                pts.append((cx + q * 1.12 * math.cos(a), cy + q * 0.94 * math.sin(a), *(() if i % 2 else ())))
            return spline(*pts, k=0.66)
        l = t.layer(name, tree, pivot=(cx, cy), d=B(lambda f: (sw(f, 5 * k, ph / 9), sw(f, 3 * k, ph / 9 + 0.3)), 6), r=B(lambda f: sw(f, 2.4, ph / 7), 6))
        m = Morph(at, 9)
        l.stroke(m, mat.dark, 16)
        l.fill(m, rad((cx - r * 0.4, cy - r * 0.5), r * 1.9, (0, mat.fill[0]), (0.4, col), (1, mat.lo)))
        for i, (dx, dy) in enumerate(((-0.45, -0.35), (0.1, -0.5), (0.5, -0.15), (-0.15, 0.05), (-0.55, 0.2), (0.3, 0.35))):
            x, y, q = cx + dx * r, cy + dy * r, r * 0.17
            l.stroke(arc(x, y, q, q * 0.8, 195, 330, 3), mat.hi if i < 3 else mat.dark, 6, o=75 if i < 3 else 45)
        return l
    tuft("leaves back l", 150, 206, 76, "#3c9a3a", 0.5)
    tuft("leaves back r", 366, 208, 78, "#379338", 1.6)
    tuft("leaves back m", 256, 110, 86, "#41a43d", 2.8)
    tuft("leaves l", 178, 150, 82, "#57b93f", 3.7, 1.2)
    tuft("leaves r", 338, 150, 84, "#4fb13c", 4.9, 1.2)
    tuft("leaves m", 256, 186, 80, "#6cca48", 6.1, 1.3)

    def acorn(g, x, y, k=1.0):
        a = g.group(pivot=(x, y), s=(100 * k, 100 * k))
        nut, hat = enamel("#e09a3e"), enamel("#8a5228")
        b = Path([(x - 15, y - 2) * 3, (x, y + 30, x - 16, y + 22, x + 16, y + 22), (x + 15, y - 2) * 3])
        a.stroke(b, hat.dark, 12)
        a.fill(b, lin((x - 15, y), (x + 15, y + 22), *nut.fill))
        a.stroke(poly((x - 6, y + 4), (x - 4, y + 14), closed=False), "#fff0cc", 4, o=90)
        c = Path([(x - 19, y) * 3, (x, y - 17, x - 18, y - 16, x + 18, y - 16), (x + 19, y) * 3])
        a.stroke(c, hat.dark, 12)
        a.fill(c, lin((x - 19, y - 16), (x + 19, y), *hat.fill))
        a.stroke(poly((x, y - 17), (x + 3, y - 27), closed=False), hat.dark, 6)
    for x, y, ph in ((132, 246, 0.0), (206, 232, 0.3), (304, 226, 0.55), (384, 244, 0.8)):
        l = t.layer("acorn", tree, pivot=(x, y - 24), r=B(lambda f, ph=ph: 12 * math.sin(TAU * (2 * f / END + ph)), 5))
        acorn(l, x, y)
    # One falls, bounces and is gone in the grass; that is how the next tree starts.
    fall_ = t.layer("falling", pivot=(0, 0), ip=84, op=158,
                    d=K((84, (348, 236), "in"), (112, (352, 408), "out"), (124, (366, 372), "in"), (136, (378, 416), "out"), (142, (384, 404), "in"), (148, (388, 420))),
                    r=K((84, 0, "in"), (112, 60, "lin"), (148, 290)), s=K((84, (0, 0), "out"), (92, (100, 100), "hold"), (146, (100, 100), "in"), (158, (0, 0))))
    acorn(fall_, 0, 0)
    for i, (x, y, t0) in enumerate(((120, 210, 6), (300, 236, 48), (392, 200, 100))):
        pts = [(x + 26 * math.sin(k * 5 + i) + 22 * k, y + 210 * k) for k in (0, 0.2, 0.4, 0.6, 0.8, 1)]
        l = t.layer("leaf", pivot=(0, 0), ip=t0, op=t0 + 78, d=K(*[(t0 + round(78 * j / 5), p, "lin") for j, p in enumerate(pts)]),
                    r=B(lambda f, i=i: 60 * math.sin(f * 0.1 + i), 5, t0, t0 + 78), s=K((t0, (0, 0), "out"), (t0 + 12, (100, 100), "hold"), (t0 + 64, (100, 100), "in"), (t0 + 78, (0, 0))))
        q = leaf(0, 12, 0, 26, 15)
        l.stroke(q, "#1c5a1c", 8)
        l.fill(q, ("#8be04e", "#ffc24a", "#6cca48")[i])
    spark(t, 160, 116, 16, 34)
    spark(t, 330, 92, 70, 40)
    spark(t, 236, 160, 128, 36)


@trophy("rescuer")
def lifebuoy(t):
    c = (256, 232)
    sea = enamel("#2f9be8")

    def water(name, y, amp, n, ph, mat, o=100, deep=70):
        l = t.layer(name)
        w0, w1 = 46, 466

        def at(f):
            top = [(lerp(w0, w1, i / 10), y + amp * math.sin(TAU * (n * i / 10 - 2 * f / END) + ph) * math.sin(math.pi * i / 10) ** 0.4) for i in range(11)]
            return join(spline(*top, closed=False), Path([(w1, y, w1, y, w1 - 6, y + deep), (256, y + deep + 22, 360, y + deep + 22, 152, y + deep + 22), (w0, y, w0 + 6, y + deep, w0, y)], False))
        m = Morph(at, 5)
        l.stroke(m, mat.dark, 15)
        l.fill(m, lin((256, y - amp), (256, y + deep + 16), mat.fill[0], mat.fill[1], mat.fill[2]), o=o)

        def crest(f):
            return spline(*[(lerp(w0 + 14, w1 - 14, i / 10), y + 11 + amp * math.sin(TAU * (n * i / 10 - 2 * f / END) + ph) * math.sin(math.pi * i / 10) ** 0.4) for i in range(11)], closed=False)
        l.stroke(Morph(crest, 5), "#ffffff", 7, o=85)
        return l
    water("water back", 372, 13, 2, 0.6, enamel("#1f7fd0"), deep=52)
    bob_ = t.null("bob", pivot=c, d=B(lambda f: (6 * math.sin(TAU * f / END), 13 * math.sin(TAU * 2 * f / END)), 4),
                  r=B(lambda f: 9 * math.sin(TAU * f / END + 0.7) + 3 * math.sin(TAU * 2 * f / END), 4))
    R, r = 168, 80
    mid, w = (R + r) / 2, R - r
    back = t.layer("rope back", bob_)

    def rope(g, dark, light):
        for i in range(4):
            a0 = 45 + 90 * i + 14
            p = spline(*[(c[0] + q * math.cos(math.radians(a)), c[1] + q * math.sin(math.radians(a))) for a, q in
                         ((a0, R - 2), (a0 + 12, R + 16), (a0 + 31, R + 21), (a0 + 50, R + 16), (a0 + 62, R - 2))], closed=False)
            g.stroke(p, dark, 23)
            g.stroke(p, light, 11)
            n = 9
            for j in range(1, n):
                f0 = p.flat(4)
                x, y = f0[round(j * (len(f0) - 1) / n)]
                g.stroke(poly((x - 4, y - 4), (x + 4, y + 4), closed=False), dark, 3.6, o=70)
    rope(back, "#7a4a20", "#f3d9a4")
    l = t.layer("buoy", bob_, pivot=c)
    ring_ = [ell(*c, R), ell(*c, r).reverse()]
    red = enamel("#f0303c")
    l.stroke(ring_, "#7a0f1c", 16)
    l.fill(ring_, lin((110, 80), (400, 390), "#ffffff", "#f2f5fb", "#cfd8e8"))
    for i in range(4):
        a0, a1 = 45 + 90 * i - 24, 45 + 90 * i + 24
        sec = join(arc(*c, R, R, a0, a1, 3), arc(*c, r, r, a1, a0, 3))
        l.fill(sec, lin((110, 80), (400, 390), *red.fill))
        for a in (a0, a1):
            q = math.radians(a)
            l.stroke(poly((c[0] + r * math.cos(q), c[1] + r * math.sin(q)), (c[0] + R * math.cos(q), c[1] + R * math.sin(q)), closed=False), "#7a0f1c", 6, o=80)
    # Round like a tyre: light on the upper left of the tube, shade inside and below.
    l.fill(ring_, rad(c, R, (r / R, "#3a0a18", 0.55), (r / R + 0.14, "#3a0a18", 0.06), (0.74, "#ffffff", 0.28), (0.86, "#3a0a18", 0.0), (1, "#3a0a18", 0.5)))
    l.stroke(arc(*c, mid + 14, mid + 14, 186, 290, 6), "#ffffff", 13, o=80)
    l.stroke(arc(*c, mid + 14, mid + 14, 302, 314, 3), "#ffffff", 13, o=80)
    l.stroke(arc(*c, R - 9, R - 9, 20, 110, 6), "#ffb3b3", 5, o=50)
    l.stroke(ring_, lin((110, 80), (400, 390), "#a3182a", "#7a0f1c", "#5a0812"), 8)
    for a, b in ((20, 64), (110, 156)):
        l.fill(ring_, Grad(1, K((0, (40, 60), "hold"), (a, (40, 60), "soft"), (b, (420, 330), "hold"), (END, (420, 330))),
                           K((0, (130, 130), "hold"), (a, (130, 130), "soft"), (b, (510, 400), "hold"), (END, (510, 400))),
                           [(0, "#ffffff", 0), (0.3, "#ffffff", 0.2), (0.45, "#ffffff", 0.75), (0.6, "#ffffff", 0.75), (0.66, "#ffffff", 0.15), (1, "#ffffff", 0)]))
    water("water", 396, 15, 2, 0.0, sea, deep=62)
    foam = t.layer("foam")
    for i, (x, y, r_) in enumerate(((150, 414, 8), (226, 440, 6), (330, 424, 9), (398, 440, 6), (110, 446, 5))):
        g = foam.group(pivot=(x, y), d=B(lambda f, i=i: (10 * math.sin(TAU * (f / END + i * 0.2)), 4 * math.sin(TAU * (2 * f / END + i * 0.3))), 6))
        g.stroke(ell(x, y, r_), "#e8f7ff", 4, o=85)
    for i, (x, t0, h) in enumerate(((110, 24, 74), (394, 30, 80), (134, 112, 66), (376, 118, 72), (88, 116, 50), (420, 26, 54))):
        side = -1 if x < 256 else 1

        def dropp(g):
            p = Path([(0, -13, 0, -13, 0, -13), (8, 4, 8, -3, 8, 10), (0, 12, 5, 12, -5, 12), (-8, 4, -8, 10, -8, -3)])
            g.stroke(p, sea.dark, 9)
            g.fill(p, lin((-8, -12), (8, 12), "#e9faff", "#7fd0ff", "#2f9be8"))
        pts = [(x + side * 46 * k, 392 - h * 4 * k * (1 - k) + 14 * k) for k in (0, 0.2, 0.4, 0.6, 0.8, 1)]
        mote(t, pts, t0, t0 + 40, shape=dropp)
    spark(t, 152, 138, 4, 44, parent=bob_)
    spark(t, 366, 180, 66, 36, parent=bob_)
    spark(t, 322, 344, 126, 34, parent=bob_)


@trophy("last_seed")
def cloche(t):
    ground(t, y=482, r=160)
    back = t.layer("glow", pivot=(256, 270), s=B(lambda f: (100 + 7 * math.sin(TAU * 2 * f / END),) * 2, 6))
    glow(back, (256, 270), 222, "#7dffb0", 0.42)
    base = t.layer("base")
    plinth(base, 256, 436, 336, 30, enamel("#6a3f7a"), k=0.17, r=10)
    plinth(base, 256, 420, 304, 18, GOLD, k=0.17, r=4)
    g = t.layer("glass back")
    dome = join(Path([(116, 412, 116, 412, 116, 300)], False), Path([(116, 190, 116, 250, 116, 92), (256, 62, 180, 62, 332, 62), (396, 190, 396, 92, 396, 250), (396, 412, 396, 300, 396, 412)], False),
                arc(256, 412, 140, 24, 0, 180, 6))
    g.fill(dome, lin((116, 60), (396, 430), (0, "#c8fff0", 0.34), (0.5, "#4ad6b0", 0.10), (1, "#c8fff0", 0.26)))
    g.stroke(arc(256, 412, 140, 24, 180, 360, 6), "#a6f3e0", 5, o=60)
    soil = enamel("#7a4a2c")
    m = t.layer("mound")
    p = spline((170, 420, 0), (196, 396), (256, 380), (316, 396), (342, 420, 0), (256, 434))
    m.stroke(p, soil.dark, 14)
    body(m, p, soil, ang=80, w=5, edge=5)
    for x, y in ((214, 408), (250, 400), (292, 410), (270, 418)):
        m.fill(ell(x, y, 6, 3.6), "#b07c52", o=85)
    breath = (lambda f: math.sin(TAU * 2 * f / END))
    plant = t.null("plant", pivot=(256, 404), r=B(lambda f: 3.2 * math.sin(TAU * f / END), 6), s=B(lambda f: (100 - 1.2 * breath(f), 100 + 1.6 * breath(f)), 6))
    st = t.layer("stem", plant)
    s = spline((256, 404), (264, 350), (248, 296), (256, 246), closed=False)
    st.stroke(s, LEAF.dark, 26)
    st.stroke(s, lin((246, 246), (268, 400), "#b6ff8a", "#57c84a", "#2f8f3a"), 13)
    for side, y, l_, w, a, ph in ((1, 340, 96, 58, 62, 0.1), (-1, 316, 104, 62, -60, 0.3)):
        lf = t.layer("leaf", plant, pivot=(256, y), r=B(lambda f, side=side, ph=ph: side * 4 * math.sin(TAU * (2 * f / END + ph)), 5))
        big_leaf(lf, 256 + side * 2, y, l_, w, a, curl=side * 0.1)
    # The last seed itself, a drop of light at the tip.
    halo = t.layer("seed light", plant, pivot=(256, 210), s=B(lambda f: (100 + 14 * breath(f),) * 2, 5))
    glow(halo, (256, 206), 108, "#fff3a0", 0.95)
    sd = t.layer("seed", plant, pivot=(256, 236), r=B(lambda f: 5 * math.sin(TAU * f / END + 1), 6))
    seed = Path([(256, 152, 250, 164, 262, 164), (294, 214, 294, 186, 294, 240), (256, 254, 280, 254, 232, 254), (218, 214, 218, 240, 218, 186)])
    gold = enamel("#ffc531")
    sd.stroke(seed, "#9a5a08", 15)
    body(sd, seed, gold, w=5, edge=6)
    sd.fill(seed, rad((246, 206), 56, (0, "#ffffff", 0.95), (0.5, "#fff6b8", 0.4), (1, "#fff6b8", 0)), o=B(lambda f: 75 + 25 * breath(f), 5))
    sd.stroke(spline((256, 166), (262, 206), (256, 244), closed=False), "#b8720e", 5, o=70)
    for i in range(9):
        t0 = (i * 37) % 112
        x = 180 + (i * 59) % 152
        y = 372 - (i * 31) % 90
        mote(t, [(x, y), (x + 12 * math.sin(i), y - 44), (x - 10 * math.cos(i), y - 90), (x + 8, y - 132)], t0, t0 + 66, 4.5 + i % 3, ("#fff3a0", "#b8ffcf", "#ffffff")[i % 3])
    f = t.layer("glass")
    f.stroke(dome, "#1f7f74", 15, o=70)
    f.stroke(dome, lin((116, 60), (396, 430), "#eafffa", "#8fe9d8", "#5fcdbb", "#d8fff6"), 8)
    f.stroke(Path([(142, 372, 142, 372, 142, 290), (142, 200, 142, 240, 142, 152), (186, 106, 158, 120, 186, 106)], False), "#ffffff", 13, o=75)
    f.stroke(Path([(206, 96, 206, 96, 214, 92), (232, 88, 224, 89, 232, 88)], False), "#ffffff", 12, o=75)
    f.stroke(Path([(372, 390, 372, 390, 372, 320), (372, 250, 372, 280, 372, 250)], False), "#ffffff", 7, o=45)
    for a, b in ((26, 72), (118, 162)):
        shine(f, dome, dome.bbox(), a, b, 0.42)
    knob = ell(256, 46, 19)
    neck = rrect(244, 54, 24, 16, 5)
    for q in (neck, knob):
        f.stroke(q, GOLD.dark, 14)
    body(f, neck, GOLD, w=4, edge=0.1, hi=0, lo=0)
    body(f, knob, GOLD, w=5, edge=4)
    hoop = join(arc(256, 412, 145, 26, 0, 180, 8), arc(256, 424, 145, 26, 180, 0, 8))
    f.stroke(hoop, GOLD.dark, 11)
    f.fill(hoop, lin((112, 412), (400, 440), *round_bands(GOLD)))
    spark(t, 160, 140, 2, 42)
    spark(t, 366, 120, 60, 34)
    spark(t, 352, 426, 122, 40)
