"""What grows and what is saved: the first copy, the old-timer, the rescuer, the last seed."""
from art import trophy
from parts import *  # noqa: F403

LEAF = enamel("#41c942")


def big_leaf(g, x, y, l, w, ang, mat=LEAF, curl=0.0, line=8):
    """A leaf from its foot, with its vein; `ang` 0 points up."""
    p = Path([(0, 0, -w * 0.25, -l * 0.08, w * 0.25, -l * 0.08), (w * 0.52, -l * 0.48, w * 0.56, -l * 0.22, w * 0.48, -l * 0.78),
              (curl * w, -l, w * 0.16 + curl * w, -l * 0.94, -w * 0.16 + curl * w, -l * 0.94),
              (-w * 0.52, -l * 0.48, -w * 0.48, -l * 0.78, -w * 0.56, -l * 0.22)]).rot(ang, (0, 0)).move(x, y)
    vein = spline((0, -l * 0.04), (curl * w * 0.2, -l * 0.45), (curl * w * 0.8, -l * 0.86), closed=False).rot(ang, (0, 0)).move(x, y)
    g.stroke(p, mat.dark, line * 2 - 1)
    body(g, p, mat, w=line - 2, edge=5, ang=ang * 0.4 + 60)
    if l > 90:
        # A broad highlight along one fold of the leaf and a bead of dew.
        fold = join(vein, Path([p.pts[2], p.pts[3], p.pts[0]], False))
        g.fill(fold, lin(*diag(p.bbox(), 80), (0, "#ffff92", 0.49), (1, "#b3ff4b", 0.04)))
        px, py = p.pts[1][:2]
        dx, dy = lerp(x, px, 0.54), lerp(y, py, 0.54)
        q = w * 0.098
        g.fill(ell(dx, dy+1, q, q*0.92), rad((dx, dy-q*0.6), q*1.6, "#d8ffff", "#3cae8c", "#dbff84"))
        g.fill(ell(dx-q*0.27, dy-q*0.35, q*0.38, q*0.25, -25), "#ffffff")
    g.stroke(vein, mat.dark, 5, o=70)
    g.stroke(vein.move(2, 2), mat.hi, 2.6, o=55)
    return p


@trophy("first_copy", fit=(0.95, (256, 490)))
def sprout(t):
    ground(t, y=482, r=130)
    up = 54
    clay = enamel("#137f90")
    pulse = keyed((0, 0), (31, 0.1), (52, -1), (71, 0.8), (92, -0.3), (116, 0))
    root = t.null("root", pivot=(256, 476), s=B(lambda f: (100 - 3*pulse(f), 100 + 4*pulse(f)), 3),
                  r=K((0, 0), (33, -3), (64, 3), (105, -1.5), (154, 0)))
    back = t.layer("pot back", root)
    e = ell(256, 322, 112, 27)
    back.stroke(e, clay.dark, 16)
    back.fill(e, lin((144, 300), (368, 346), "#6a2c12", "#8d4320", "#b45c30"))
    soil = ell(256, 326, 96, 20)
    back.fill(soil, lin((160, 306), (352, 346), "#5a3420", "#7a4a2c", "#42241a"))
    for x, y, r in ((200, 322, 7), (232, 334, 5), (300, 320, 6), (322, 332, 7), (270, 338, 5)):
        back.fill(ell(x, y, r, r * 0.6), "#a06a44", o=80)
    # Fold in to protect the bud, then unfurl into a five-petalled flower.
    grow = keyed((0, 1), (20, 1.025), (46, 0.72), (77, 1.02), (103, 0.97), (140, 1))
    open_ = keyed((0, 0), (22, -5), (51, 35), (86, -15), (118, 5), (158, 0))
    plant = t.null("plant", root, pivot=(256, 330), s=B(lambda f: (100, 100*grow(f)), 2),
                   r=K((0, 0), (36, 6), (81, -4), (121, 2), (END, 0)))
    stem = t.layer("stem", plant)
    s = spline((256, 334), (262, 276), (250, 222), (256, 176), closed=False)
    stem.stroke(s, LEAF.dark, 31)
    stem.stroke(s, lin((246, 180), (270, 330), *LEAF.fill), 17)
    stem.stroke(s.move(-4, 0), LEAF.hi, 4, o=85)
    for side, l, w, a, ph in ((1, 178, 112, 58, 0.0), (-1, 196, 122, -54, 0.15)):
        g = t.layer("leaf", plant, pivot=(256, 203),
                    r=B(lambda f, side=side, ph=ph: side * (-open_(f) + 3.4 * math.sin(TAU * (2 * f / END + ph))), 3))
        big_leaf(g, 256, 207, l, w, a, curl=side * 0.12)
    bud = t.layer("bud", plant, pivot=(256, 184))
    big_leaf(bud, 256, 192, 97, 63, 4, enamel("#9fea38"))
    bloom = t.null("bloom", plant, pivot=(256, 142), r=K((0, -26), (63, -26), (120, 10), (168, 34)),
                   d=K((0, (0, 0)), (54, (0, 0)), (84, (0, -26)), (124, (0, -23)), (165, (0, 0))))
    pink = enamel("#fb4a65")
    for i in range(5):
        start = 48 + i*3
        p = t.layer("petal", bloom, pivot=(256, 142), r=i*72,
                    s=K((start, (0, 0)), (start+21, (106, 109)), (start+31, (100, 100)),
                        (129+i*2, (100, 100)), (158+i*2, (0, 0))))
        shape = spline((256, 144), (227, 112), (231, 82), (256, 73), (281, 82), (285, 112))
        body(p, shape, pink, w=6, edge=4, fill=["#ffc8b4", "#ff6784", "#d92157"])
        p.fill(ell(245, 87, 10, 5, -24), "#fff8df", o=82)
    heart = t.layer("pollen", bloom, pivot=(256, 142),
                    s=K((42, (0, 0)), (66, (110, 110)), (84, (100, 100)), (142, (100, 100)), (169, (0, 0))))
    jewel(heart, 256, 142, 25, "#ffb300")
    spark(t, 275, 134, 83, 34, parent=bloom, drift=(0, 0))
    # The shell of the seed it came from.
    shell = t.layer("seed", root, pivot=(316, 318), r=B(lambda f: 14 + ring(f, up, 26, 36, 0.05), 3), d=B(lambda f: (0, -24 * abs(ring(f, up, 1, 44, 0.05))), 3))
    nut = enamel("#e8b25a")
    half = spline((286, 318), (300, 292), (326, 288), (350, 304), (352, 322, 0), (318, 328), (288, 326, 0))
    shell.stroke(half, nut.dark, 14)
    body(shell, half, nut, w=5, edge=4)
    front = t.layer("pot", root)
    pot = poly((154, 350), (358, 350), (334, 470, 20), (178, 470, 20), r=2)
    front.stroke(pot, clay.dark, 16)
    front.fill(pot, lin((154, 360), (358, 380), "#0e7993", "#25d1cb", "#87fff1", "#1bbeba", "#08718f", "#074473"))
    front.fill(pot, lin((256, 350), (256, 470), (0, "#14255c", 0.7), (0.38, "#14255c", 0), (1, "#14255c", 0.38)))
    rim = join(arc(256, 322, 118, 29, 0, 180, 8), arc(256, 356, 112, 26, 180, 0, 8))
    front.stroke(rim, GOLD.dark, 16)
    front.fill(rim, lin((138, 330), (374, 350), *round_bands(GOLD)))
    front.stroke(arc(256, 327, 112, 28, 14, 166, 8), "#ffe6d0", 5, o=90)
    # An arrow up: it was given, not taken.
    sign = poly((256, 384), (286, 416), (268, 416), (268, 446), (244, 446), (244, 416), (226, 416), r=5)
    jewel(front, 256, 419, 29, "#036995")
    for sx in (-1, 1):
        side = 256 + sx * 60
        front.fill(poly((side, 398), (side + 9, 414), (side, 430), (side - 9, 414), r=3), "#ffe2a6")
    sign = sign.scale(0.73, c=(256, 416)).move(0, 2)
    front.stroke(sign, clay.dark, 8, o=80)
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
    spark(t, 292, 117, 129, 34)


def tuft(t, tree, name, cx, cy, r, col, ph, k=1.0, n=9):
    """A round of leaves with a scalloped edge that breathes."""
    # The tree house grows in blue-green foliage. The high island catches the sunset.
    if t.key == "veteran_2":
        col = tone(col, -0.035, 1, 34)
    elif t.key == "veteran_3":
        col = tone(col, 0, 1.08, -14 if ph < 5 else 0)
    mat = enamel(col)
    sw = (lambda f, k=1.0, p=0.0: k * math.sin(TAU * (f / END + p)))

    def at(f):
        pts = []
        for i in range(n * 2):
            a = TAU * i / (n * 2) + 0.2
            q = r * (1.0 if i % 2 else 0.86) * (1 + 0.02 * math.sin(TAU * 2 * f / END + i * 1.9 + ph))
            pts.append((cx + q * 1.12 * math.cos(a), cy + q * 0.94 * math.sin(a)))
        return spline(*pts, k=0.66)
    l = t.layer(name, tree, pivot=(cx, cy), d=B(lambda f: (sw(f, 5 * k, ph / 9), sw(f, 3 * k, ph / 9 + 0.3)), 6), r=B(lambda f: sw(f, 2.4, ph / 7), 6))
    m = Morph(at, 9)
    l.stroke(m, mat.dark, 16)
    l.fill(m, rad((cx - r * 0.4, cy - r * 0.5), r * 1.9, (0, mat.fill[0]), (0.4, col), (1, mat.lo)))
    # Clusters of new leaves catch the light above the dark canopy.
    for j in range(3):
        x = cx + (j-1)*r*0.48
        y = cy - (0.22 if j != 1 else 0.46)*r
        sprig = l.group(pivot=(x, y), r=B(wave(10, 2, ph + j*0.17), 6))
        for side in (-1, 1):
            sprig.fill(leaf(x, y, side * 50, 0.31*r, 0.16*r), mix(col, mat.hi, 0.78), o=91)
    for dx, dy in ((-0.15, 0.05), (-0.55, 0.2), (0.3, 0.35)):
        x, y, q = cx + dx * r, cy + dy * r, r * 0.17
        l.stroke(arc(x, y, q, q * 0.8, 195, 330, 3), mat.dark, 5, o=42)
    return l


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
    for dx in (-6, 6):
        peek = tr.group(pivot=(260+dx, 342), s=K((0, (100, 8)), (44, (100, 8)), (53, (100, 100)),
                        (98, (100, 100)), (102, (100, 5)), (108, (100, 100)), (130, (100, 100)), (142, (100, 8))))
        peek.fill(ell(260+dx, 342, 4, 6), "#ffef9a")
    for x, y, size in ((146, 446, 14), (186, 456, 9), (347, 439, 13)):
        hill.fill(star(x, y, size, size*0.46, 6, round_out=4), "#ffffed")
        hill.fill(ell(x, y, size*0.34), "#ffb400")
    # A lodger looks out of the hollow now and then.
    eyes = B(lambda f: (100, 100 * (smooth((f - 58) / 6) * (1 - smooth((f - 92) / 5)) * (1 - 0.95 * smooth((f - 74) / 3) * (1 - smooth((f - 79) / 3))) + 0.001)), 2)
    g = tr.group(pivot=(260, 342), s=eyes)
    for x in (254, 266):
        g.fill(ell(x, 342, 5.4, 6.4), "#ffe26b")
        g.fill(ell(x + 0.6, 342, 2.4, 3.6), "#1f0f06")

    tuft(t, tree, "leaves back l", 150, 206, 76, "#3c9a3a", 0.5)
    tuft(t, tree, "leaves back r", 366, 208, 78, "#379338", 1.6)
    tuft(t, tree, "leaves back m", 256, 110, 86, "#41a43d", 2.8)
    tuft(t, tree, "leaves l", 178, 150, 82, "#57b93f", 3.7, 1.2)
    tuft(t, tree, "leaves r", 338, 150, 84, "#4fb13c", 4.9, 1.2)
    tuft(t, tree, "leaves m", 256, 186, 80, "#6cca48", 6.1, 1.3)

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
    # Blue piping and brass eyelets at the four rope attachments.
    for a in range(0, 360, 90):
        tab = l.group(pivot=c, r=a)
        tab.stroke(arc(*c, mid, mid, -13, 13), "#104799", 29)
        tab.stroke(arc(*c, mid, mid, -13, 13), "#369ef8", 19)
        jewel(tab, c[0] + mid, c[1], 12, "#2063cb")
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
    for side in (-1, 1):
        petals = t.layer("golden husk", plant, pivot=(256, 248), r=B(wave(side * 9, 2, 0.2), 3))
        for j in range(2):
            p = leaf(256, 248, side * (38 + j * 26), 95 - 22 * j, 32 - 6 * j)
            body(petals, p, GOLD, w=6, edge=4)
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
