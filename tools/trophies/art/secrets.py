"""The secret ones, and the covered trophy that stands for a secret not found yet."""
from art import trophy
from art.flames import embers
from parts import *  # noqa: F403


@trophy("phoenix")
def phoenix(t):
    flap = keyed((0, 0), (25, 0.79), (64, -1), (102, 0.98), (127, 0.63), (156, -0.5), (END, 0))
    halo = t.layer("halo", pivot=(256, 250), s=B(lambda f: (100 + 7 * flap(f),) * 2, 5))
    glow(halo, (256, 250), 250, "#ff8a1e", 0.55)
    # A solar eclipse. Its corona opens behind the bird, follows the slower
    # second beat, then withdraws into the wings.
    eclipse = t.layer("eclipse", pivot=(256, 219),
                      s=K((0, (92, 92)), (30, (81, 81)), (70, (110, 110)), (116, (98, 98)), (END, (92, 92))))
    disc = ell(256, 219, 143)
    eclipse.fill(disc, rad((256, 145), 207, "#62207c", "#ac185a", "#ff5029", "#ffaf31"))
    eclipse.stroke(disc, "#ff952e", 12)
    eclipse.stroke(disc, "#fff1a7", 6)
    orbit = eclipse.group(pivot=(256, 219), r=K((0, 0, "lin"), (END, 60)))
    for i in range(12):
        ray = orbit.group(pivot=(256, 219), r=i*30)
        ray.fill(poly((249, 62), (256, 37 if i%2 else 23), (263, 62), r=3), "#ffb438")
    root = t.null("bird", pivot=(256, 280), s=(92, 92),
                  d=K((0, (0, 2)), (26, (0, -14)), (64, (0, 16)), (112, (0, -22)), (158, (0, 8)), (END, (0, 2))))
    # The tail: long plumes of fire that trail behind each beat.
    for i, (a, l_, w, c0, c1) in enumerate(((-36, 152, 44, "#ff5a1c", "#ffb52e"), (36, 152, 44, "#ff5a1c", "#ffb52e"), (-17, 176, 48, "#ff7a1e", "#ffd23f"), (17, 176, 48, "#ff7a1e", "#ffd23f"), (0, 190, 52, "#ff9a2a", "#fff0a0"))):
        g = t.layer("tail", root, pivot=(256, 318))

        def plume(f, a=a, l_=l_, w=w, i=i):
            bend = 24 * math.sin(TAU * (2 * f / END - 0.22 + i * 0.07)) + a * 0.8
            p = Path([(0, 0, -w * 0.42, l_ * 0.16, w * 0.42, l_ * 0.16), (w * 0.46 + bend * 0.5, l_ * 0.5, w * 0.6 + bend * 0.25, l_ * 0.30, w * 0.34 + bend * 0.8, l_ * 0.74),
                      (bend * 1.5, l_, bend * 1.2 + w * 0.1, l_ * 0.92, bend * 1.2 - w * 0.1, l_ * 0.92), (-w * 0.46 + bend * 0.5, l_ * 0.5, -w * 0.34 + bend * 0.8, l_ * 0.74, -w * 0.6 + bend * 0.25, l_ * 0.30)])
            return p.rot(-a, (0, 0)).move(256, 306)
        m = Morph(plume, 5)
        g.stroke(m, "#a11d08", 15)
        g.fill(m, lin((256, 306), (256, 306 + l_), "#d8290f", c0, c1))
        g.stroke(m.inset(6), lin((236, 310), (276, 306 + l_), (0, "#fff0a0", 0.1), (1, "#fff6c4", 0.95)), 4)
        eye = B(lambda f, p=plume: ((p(f).pts[2][0] * 0.72 + p(f).pts[0][0] * 0.28) - 256, (p(f).pts[2][1] * 0.72 + p(f).pts[0][1] * 0.28) - 306), 5)
        d = g.group(pivot=(256, 306), d=eye)
        d.fill(ell(256, 306, 12, 15), "#a11d08")
        d.fill(ell(256, 306, 7, 9.5), "#8be4ff" if i == 4 else "#fff6c4")

    def wing(s):
        """Three rows of feathers on one shoulder; the whole fan opens and shuts with the beat."""
        sh = (256 + s * 40, 232)
        w = t.null("shoulder", root, pivot=sh, r=B(lambda f: s * (6 + 21 * flap(f)), 3))
        rows = ((7, 231, 52, 44, 118, ("#7d1348", "#ff2048", "#ff7917")), (6, 164, 50, 46, 114, ("#ba1042", "#ff6910", "#ffc324")), (4, 102, 47, 52, 108, ("#f54112", "#ffd639", "#ffffbd")))
        for r, (n, l_, wd, a0, a1, cols) in enumerate(rows):
            for j in range(n):
                k = j / (n - 1)
                a = lerp(a1, a0 - 26, k)
                ln = l_ * (1 - 0.46 * (1 - k) ** 1.2) * (1 - 0.14 * max(0, k - 0.75) * 4)
                fe = t.layer("feather", w, pivot=sh, r=B(lambda f, k=k, r=r: s * (12 * (1 - k) - 6) * math.sin(TAU * (2 * f / END - 0.09 - 0.03 * r)), 4))
                p = Path([(0, 0, -wd * 0.22, -ln * 0.1, wd * 0.22, -ln * 0.1), (wd * 0.5, -ln * 0.62, wd * 0.5, -ln * 0.3, wd * 0.5, -ln * 0.84), (-wd * 0.10, -ln, wd * 0.24, -ln * 0.98, -wd * 0.26, -ln * 0.93),
                          (-wd * 0.44, -ln * 0.56, -wd * 0.48, -ln * 0.78, -wd * 0.42, -ln * 0.3)]).rot(a, (0, 0))
                p = (p if s > 0 else p.map(lambda x, y: (-x, y))).move(*sh)
                e = p.pts[2][:2]
                fe.stroke(p, "#a11d08", 13)
                fe.fill(p, lin(sh, e, *cols))
                fe.stroke(poly((lerp(sh[0], e[0], 0.35), lerp(sh[1], e[1], 0.35)), (lerp(sh[0], e[0], 0.9), lerp(sh[1], e[1], 0.9)), closed=False), "#fff3b8", 3.6, o=65)
        return w
    wing(-1)
    wing(1)
    b = t.layer("body", root)
    red = enamel("#f2451c")
    torso = spline((256, 148), (296, 186), (306, 246), (284, 312), (256, 346), (228, 312), (206, 246), (216, 186))
    b.stroke(torso, "#8f1606", 16)
    b.fill(torso, lin((206, 150), (306, 340), "#ff8a3c", "#f2451c", "#c4200c"))
    chest = spline((256, 196), (284, 224), (280, 276), (256, 312), (232, 276), (228, 224))
    b.fill(chest, lin((256, 196), (256, 312), "#fff3a8", "#ffd23f", "#ff9a2a"))
    for r in range(4):
        for k in (-1, 0, 1):
            x, y = 256 + k * 19 + (9 if r % 2 else 0) - (4 if r % 2 else 0), 226 + r * 21
            b.stroke(Path([(x - 9, y) * 3, (x, y + 10, x - 8, y + 9, x + 8, y + 9), (x + 9, y) * 3], False), "#d8620c", 4, o=80)
    # A pulse travels out from the phoenix's heart after each downstroke.
    jewel(b, 256, 244, 22, "#fb1844", GOLD, 1.24)
    glow(b, (256, 245), 98, "#ffe957", 0.9, opacity=B(lambda f: 33 - 31*flap(f), 4))
    b.fill(spark_path(29, 0.20).move(256, 244), "#fffeb5", o=B(lambda f: 64 - 34*flap(f), 4))
    b.stroke(torso, "#8f1606", 7)
    nod = t.null("nod", root, pivot=(256, 176), r=B(lambda f: 4 * math.sin(TAU * f / END) - 4 * flap(f) * 0.4, 5))
    c = t.layer("crest", nod)
    for i, (a, l_) in enumerate(((-34, 70), (-12, 88), (12, 92), (36, 76))):
        g = c.group(pivot=(258, 100), r=B(lambda f, i=i: 7 * math.sin(TAU * (2 * f / END - 0.15 - 0.06 * i)), 4))
        p = Path([(0, 0, -10, -l_ * 0.2, 10, -l_ * 0.2), (0, -l_, 13, -l_ * 0.7, -13, -l_ * 0.7)]).rot(a, (0, 0)).move(258, 104)
        g.stroke(p, "#a11d08", 12)
        g.fill(p, lin((258, 104), p.pts[1][:2], "#ff5a1c", "#ffb52e", "#fff0a0"))
    h = t.layer("head", nod)
    hd = spline((197, 102, 0), (231, 110), (256, 98), (281, 110), (315, 102, 0),
                (301, 142), (285, 167), (256, 184), (227, 167), (211, 142))
    h.stroke(hd, "#8f1606", 16)
    body(h, hd, red, w=6, edge=6)
    beak = Path([(256, 142, 246, 142, 266, 142), (270, 158, 272, 150, 268, 168), (256, 184, 260, 178, 252, 178), (242, 158, 244, 168, 240, 150)])
    h.stroke(beak, GOLD.dark, 13)
    body(h, beak, GOLD, w=5, edge=3)
    bl = B(lambda f: (100, 100 * (1 - 0.94 * smooth((f - 70) / 3) * (1 - smooth((f - 76) / 5)))), 2)
    for s in (-1, 1):
        brow = spline((257, 143, 0), (269, 119), (295, 119), (316, 110, 0), (299, 139), (275, 151))
        h.fill(brow if s > 0 else brow.mirror(), "#ffda63")
        g = h.group(pivot=(256 + s * 23, 132), s=bl)
        g.fill(ell(256 + s * 23, 132, 12.5, 14.5), "#4a0c06")
        g.fill(ell(256 + s * 23, 132, 9, 11), "#ffe26b")
        g.fill(ell(256 + s * 21, 133, 5, 8), "#2a0604")
        g.fill(ell(256 + s * 23 - 3, 127, 3.4), "#ffffff")
        h.stroke(poly((256 + s * 38, 110), (256 + s * 14, 118), closed=False), "#8f1606", 7)
    embers(t, None, 256, 420, 9, 150, 190, r=8)
    spark(t, 108, 140, 12, 38)
    spark(t, 410, 190, 64, 42)
    spark(t, 300, 84, 118, 40)


@trophy("super_seed")
def super_seed(t):
    up = keyed((0, 0), (22, 16, "soft"), (49, -24, "soft"), (84, -6), (122, -16), (158, 5), (END, 0))
    ground(t, y=488, r=104)
    for i, (x, t0, l_) in enumerate(((150, 30, 70), (366, 36, 84), (118, 52, 54), (396, 60, 58), (186, 44, 46), (330, 50, 48))):
        # It takes off: lines of speed fall past it.
        g = t.layer("speed", pivot=(0, 0), ip=t0, op=t0 + 34, d=K((t0, (x, 120), "in"), (t0 + 34, (x, 420))), o=K((t0, 0, "out"), (t0 + 8, 85, "in"), (t0 + 34, 0)))
        g.stroke(poly((0, 0), (0, l_), closed=False), "#cfe6ff", 8)
    root = t.null("hero", pivot=(256, 300), d=B(lambda f: (4 * math.sin(TAU * f / END), up(f) + 24), 3), r=B(lambda f: 5 * math.sin(TAU * f / END + 0.5), 4),
                  s=B(lambda f: (94 - 0.35 * (up(max(f - 3, 0)) - up(f)), 94 + 0.35 * (up(max(f - 3, 0)) - up(f))), 3))
    red = enamel("#ec2f3d")

    def cape(f, inner=False):
        pts = []
        for i in range(7):
            k = i / 6
            x = lerp(96, 416, k) + 12 * math.sin(TAU * (2 * f / END) + k * 4)
            y = 408 + 24 * math.sin(TAU * (3 * f / END) + k * 7.5) - 28 * math.sin(math.pi * k) + 0.5 * up(f) * -1
            pts.append((x, y))
        return join(spline((188, 166), (136, 270), pts[0], closed=False), spline(*pts, closed=False), spline(pts[-1], (376, 270), (324, 166), closed=False))
    cp = t.layer("cape", root)
    m = Morph(cape, 4)
    cp.stroke(m, red.dark, 16)
    cp.fill(m, lin((120, 170), (400, 430), "#ff6a68", "#ec2f3d", "#c01228", "#8a0a1c"))
    for k in (0.2, 0.42, 0.62, 0.82):
        def fold(f, k=k):
            x = lerp(96, 416, k) + 12 * math.sin(TAU * (2 * f / END) + k * 4)
            y = 396 + 24 * math.sin(TAU * (3 * f / END) + k * 7.5) - 28 * math.sin(math.pi * k)
            return spline((lerp(200, 312, k), 200), (lerp(150, 362, k), 310), (x, y), closed=False)
        cp.stroke(Morph(fold, 4), red.dark, 6, o=55)
        cp.stroke(Morph(lambda f, g=fold: g(f).move(8, 0), 4), "#ff9a94", 4, o=45)
    shell = Mat(["#6a3a10", "#9a5e1e", "#6a3a10"], ["#ffdf9a", "#f3b552", "#cf7f26"], "#fff8dc", "#a85a12")
    l = t.layer("seed", root)
    sd = Path([(256, 64, 238, 96, 274, 96), (366, 268, 362, 168, 368, 356), (256, 424, 326, 424, 186, 424), (146, 268, 144, 356, 150, 168)])
    l.stroke(sd, shell.dark, 16)
    body(l, sd, shell, w=7, edge=8)
    sk = t.layer("stripes", root)
    sk.clip(sd)
    for x0, x1, x2 in ((250, 196, 226), (262, 316, 286), (244, 146, 178), (268, 366, 334)):
        p = spline((256, 70), (x1, 250), (x2, 430), closed=False)
        sk.stroke(p, "#7a4312", 12, o=75)
        sk.stroke(p.move(7, 0), "#fff0c4", 4, o=60)
    sk.fill(sd, rad((214, 170), 250, (0, "#ffffff", 0.45), (0.4, "#ffffff", 0), (1, "#5a2404", 0.5)))
    face = t.layer("face", root)
    blue = enamel("#2f6cf0")
    mask = spline((150, 206), (200, 190), (256, 204), (312, 190), (362, 206), (356, 250), (314, 268), (270, 248), (256, 244), (242, 248), (198, 268), (156, 250))
    ties = spline((356, 214, 0), (404, 196), (424, 208), (396, 224), (430, 240), (404, 250), (358, 238, 0))
    knot_tail = face.group(pivot=(356, 225), r=B(wave(12, 4), 4), s=B(lambda f: (94+8*math.sin(TAU*f/45), 100), 4))
    knot_tail.stroke(ties, blue.dark, 13)
    body(knot_tail, ties, blue, w=5, edge=4)
    face.stroke(mask, blue.dark, 15)
    body(face, mask, blue, w=6, edge=6)
    face.fill(poly((238, 204), (256, 218), (274, 204), (256, 233), r=3), "#ffe148")
    look = keyed((0, 0), (40, 0), (56, 6), (110, 6), (128, -7), (156, -7), (172, 0), (END, 0))
    blink = B(lambda f: (100, 100 * (1 - 0.94 * smooth((f - 92) / 3) * (1 - smooth((f - 98) / 5)))), 2)
    for s in (-1, 1):
        x = 256 + s * 47
        g = face.group(pivot=(x, 228), s=blink)
        g.fill(ell(x, 228, 25, 23), blue.dark)
        g.fill(ell(x, 228, 20, 18.5), "#ffffff")
        q = g.group(pivot=(x, 228), d=B(lambda f: (look(f), 0), 3))
        q.fill(ell(x + 1, 229, 10.5, 12.5), "#1d1426")
        q.fill(ell(x - 3, 223, 4.4), "#ffffff")
    grin = Path([(222, 290) * 3, (256, 300, 238, 299, 274, 299), (290, 290) * 3, (256, 326, 284, 326, 228, 326)])
    face.stroke(grin, "#6a2a08", 9)
    face.fill(grin, "#ffffff")
    face.stroke(arc(202, 284, 12, 7, 190, 350, 3), "#e8763c", 7, o=55)
    face.stroke(arc(310, 284, 12, 7, 190, 350, 3), "#e8763c", 7, o=55)
    knot = t.layer("knot", root)
    col = spline((172, 344), (214, 362), (256, 368), (298, 362), (340, 344), (336, 366), (296, 386), (256, 391), (216, 386), (176, 366))
    knot.stroke(col, red.dark, 15)
    body(knot, col, red, w=6, edge=5, ang=80)
    badge = poly((256, 342, 6), (292, 366, 8), (280, 410, 10), (256, 424, 8), (232, 410, 10), (220, 366, 8))
    knot.stroke(badge, GOLD.dark, 14)
    body(knot, badge, GOLD, w=5, edge=4)
    ar = poly((256, 358), (276, 382), (264, 382), (264, 406), (248, 406), (248, 382), (236, 382), r=2)
    knot.fill(ar, red.dark)
    for s in (-1, 1):
        # Fists on the hips.
        arm = t.layer("arm", root, pivot=(256 + s * 106, 300), r=B(lambda f, s=s: s * 4 * math.sin(TAU * 2 * f / END), 5))
        p = spline((256 + s * 104, 292), (256 + s * 158, 306), (256 + s * 130, 350), closed=False)
        arm.stroke(p, shell.dark, 33)
        arm.stroke(p, lin((120, 290), (392, 350), *shell.fill), 18)
        g = ell(256 + s * 124, 354, 23, 21)
        arm.stroke(g, red.dark, 15)
        body(arm, g, red, w=5, edge=5)
    tuft = t.layer("sprout", root, pivot=(256, 78), r=B(lambda f: 9 * math.sin(TAU * (2 * f / END) + 1) + 0.4 * (up(max(f - 5, 0)) - up(f)), 4))
    green = enamel("#4cc33f")
    tuft.stroke(poly((256, 80), (256, 46), closed=False), green.dark, 19)
    tuft.stroke(poly((256, 80), (256, 46), closed=False), green.fill[0], 8)
    for a, ln in ((58, 62), (-58, 62)):
        q = leaf(256, 50, a, ln, 34)
        tuft.stroke(q, green.dark, 14)
        body(tuft, q, green, w=5, edge=4)
    for a, b in ((6, 40), (126, 166)):
        shine(sk, sd, sd.bbox(), a, b, 0.5)
    spark(t, 186, 138, 2, 44, parent=root)
    spark(t, 278, 352, 70, 36, parent=root)
    spark(t, 346, 330, 132, 38, parent=root)


@trophy("hush")
def lotus(t):
    water = enamel("#2aa7c9")
    pond = t.layer("pond")
    e = ell(256, 400, 222, 78)
    pond.stroke(e.move(0, 10), water.dark, 16)
    pond.stroke(e, water.dark, 16)
    pond.fill(e.move(0, 10), mix(water.dark, water.fill[2], 0.4))
    pond.fill(e, rad((256, 380), 226, (0, "#b8f6ff"), (0.35, "#58d2ea"), (0.8, "#1f93bd"), (1, "#166f9c")))
    pond.stroke(ell(256, 399, 210, 70), "#d9fbff", 4, o=70)
    rp = t.layer("ripples")
    rp.clip(ell(256, 400, 216, 73))
    for i in range(3):
        a = i * 60
        g = rp.group(pivot=(256, 404), s=B(lambda f, a=a: ((34 + 86 * clamp(((f - a) % 180) / 170),) * 2), 4), o=B(lambda f, a=a: 85 * (1 - clamp(((f - a) % 180) / 160)), 4))
        g.stroke(ell(256, 404, 190, 62), "#ffffff", 7)
    sway = (lambda f: math.sin(TAU * f / END))
    green = enamel("#3fae5a")
    pads = t.layer("pads", pivot=(256, 410), d=B(lambda f: (2.5 * sway(f), 1.5 * math.sin(TAU * 2 * f / END)), 6))
    for cx, cy, rx, ry, a0 in ((128, 414, 74, 25, 24), (392, 424, 66, 22, 196)):
        p = join(arc(cx, cy, rx, ry, a0, a0 + 318, 8), Path([(cx, cy) * 3], False))
        pads.stroke(p.move(0, 5), green.dark, 13)
        pads.stroke(p, green.dark, 13)
        pads.fill(p, lin((cx - rx, cy - ry), (cx + rx, cy + ry), "#8fe58a", "#3fae5a", "#237d46"))
        for j in range(6):
            q = math.radians(a0 + 30 + 52 * j)
            pads.stroke(poly((cx, cy), (cx + rx * 0.78 * math.cos(q), cy + ry * 0.78 * math.sin(q)), closed=False), "#d2ffc8", 3, o=55)
    # The flower breathes: it opens as you breathe in, and closes as you breathe out.
    br = (lambda f: 0.5 - 0.5 * math.cos(TAU * f / END + 2.6))
    root = t.null("flower", pivot=(256, 396), d=B(lambda f: (0, 4 * math.sin(TAU * 2 * f / END)), 5), r=B(lambda f: 1.6 * sway(f), 6))
    halo = t.layer("halo", root, pivot=(256, 270), o=B(lambda f: 60 + 40 * br(f), 5))
    glow(halo, (256, 270), 210, "#ff9ad8", 0.5)

    def petal(a, l_, w, spread_, mat, tipc, y=396, ph=0.0):
        g = t.layer("petal", root, pivot=(256, y), r=B(lambda f: a * (0.80 + spread_ * br(f - ph * END)), 5))
        p = Path([(256, y, 256 - w * 0.5, y - l_ * 0.10, 256 + w * 0.5, y - l_ * 0.10), (256 + w * 0.5, y - l_ * 0.52, 256 + w * 0.58, y - l_ * 0.32, 256 + w * 0.40, y - l_ * 0.76),
                  (256, y - l_, 256 + w * 0.10, y - l_ * 0.92, 256 - w * 0.10, y - l_ * 0.92), (256 - w * 0.5, y - l_ * 0.52, 256 - w * 0.40, y - l_ * 0.76, 256 - w * 0.58, y - l_ * 0.32)])
        g.stroke(p, mat.dark, 14)
        g.fill(p, lin((256, y - l_), (256, y), tipc, mat.fill[0], mat.fill[1], mat.fill[2]))
        g.fill(Path([p.pts[0], p.pts[1], p.pts[2]]),
               lin((256, y-l_), (256, y), (0, "#fd55a1", 0.08), (1, "#9436c5", 0.50)))
        g.stroke(p.inset(6), lin((256 - w / 2, y - l_), (256 + w / 2, y), (0, "#ffffff", 0.95), (0.6, "#ffffff", 0.15), (1, "#ffffff", 0)), 4.5)
        for dx in (-0.16, 0.16):
            g.stroke(spline((256 + w * dx * 0.5, y - l_ * 0.2), (256 + w * dx, y - l_ * 0.5), (256 + w * dx * 0.5, y - l_ * 0.8), closed=False), mat.dark, 3, o=35)
    back, mid, near = enamel("#e0489f"), enamel("#f26ab6"), enamel("#ff8fcb")
    for a in (-50, 50, -26, 26, 0):
        petal(a, 252, 92, 0.30, back, "#ffc6e8")
    core = t.layer("core", root, pivot=(256, 330), s=B(lambda f: (92 + 10 * br(f),) * 2, 5))
    glow(core, (256, 296), 92, "#fff0a0", 0.95)
    for i in range(9):
        a = math.radians(-160 + 140 * i / 8)
        x, y = 256 + 44 * math.cos(a), 320 + 50 * math.sin(a)
        core.stroke(poly((256, 336), (x, y), closed=False), "#e09a1c", 5)
        core.fill(ell(x, y, 7), "#9a5a08")
        core.fill(ell(x, y, 4.6), "#ffe26b")
    for a in (-74, 74, -42, 42, -14, 14):
        petal(a, 196, 88, 0.34, mid, "#ffd9f0", ph=0.03)
    for a in (-92, 92, -62, 62, -32, 32, 0):
        petal(a, 138, 84, 0.22, near, "#fff0fa", ph=0.06)
    for i, (x, y, r) in enumerate(((250, 304, 12), (259, 324, 6), (199, 343, 8), (322, 351, 7))):
        drop = t.layer("dew", root, pivot=(x, y), d=B(lambda f, i=i: (0, 10 * br(f-i*5)), 5))
        drop.fill(ell(x, y, r), rad((x, y-r*0.4), r*1.35, "#fffeff", "#e483ce", "#a84f9c"))
        drop.fill(ell(x-r*0.33, y-r*0.33, r*0.32), "#ffffff")
    # A dragonfly comes, rests on the tip and leaves.
    fly = t.null("fly", pivot=(0, 0), d=K((0, (404, 128), "io"), (26, (430, 92), "io"), (62, (338, 70), "io"), (92, (262, 116), "soft"), (128, (262, 118), "io"), (156, (350, 88), "io"), (END, (404, 128))),
                 r=K((0, -18), (40, 14), (92, 0), (128, 0), (150, -26), (END, -18)), s=(92, 92))
    w = t.layer("fly wings", fly)
    for s in (-1, 1):
        for a, l_ in ((64, 74), (104, 62)):
            g = w.group(pivot=(0, -8), s=B(lambda f, s=s, a=a: (100, 62 + 38 * math.sin(TAU * f / 6 + a)), 1))
            p = leaf(0, -8, s * a, l_, 24)
            g.stroke(p, "#1f6f86", 8, o=80)
            g.fill(p, lin((-40, -40), (40, 20), "#ffffff", "#bff3ff", "#7fd6ee"), o=80)
    b_ = t.layer("fly body", fly)
    tail = poly((0, 0), (0, 60), closed=False)
    b_.stroke(tail, "#124a66", 18)
    b_.stroke(tail, lin((0, 0), (0, 60), "#4fe0d0", "#2a9ad8"), 9)
    for y in (18, 32, 46):
        b_.stroke(poly((-5, y), (5, y), closed=False), "#124a66", 3.4)
    for q, c_ in ((ell(0, -8, 11, 14), "#35c9c0"), (ell(0, -28, 12, 10), "#4fe0d0")):
        b_.stroke(q, "#124a66", 11)
        b_.fill(q, lin((-10, -30), (10, 6), "#d2fff6", c_, "#1d8f9a"))
    for s in (-1, 1):
        b_.fill(ell(s * 7, -31, 5, 6), "#1d1426")
        b_.fill(ell(s * 7 - 1.4, -33, 1.9), "#ffffff")
    spark(t, 176, 208, 8, 36, parent=root)
    spark(t, 330, 226, 76, 36, parent=root)
    spark(t, 108, 388, 126, 34)


@trophy("lightspeed")
def bolt(t):
    c = (256, 256)
    back = t.layer("core", pivot=c, s=B(lambda f: (100 + 8 * math.sin(TAU * 3 * f / END),) * 2, 5))
    glow(back, c, 250, "#4f7bff", 0.6)
    for i in range(22):
        # Stars stretched by speed: out of the middle, faster and longer as they go.
        a = TAU * i / 22 + 0.12 * math.sin(i * 5)
        t0 = round((i * 53) % 90)
        for rep in (0, 90):
            s0 = t0 + rep
            if s0 + 44 > END:
                continue
            k, kk = math.cos(a), math.sin(a)
            l = t.layer("star", pivot=(0, 0), ip=s0, op=s0 + 44, d=K((s0, (256 + 120 * k, 256 + 120 * kk), "in"), (s0 + 44, (256 + 244 * k, 256 + 244 * kk))), r=math.degrees(a),
                        s=K((s0, (20, 60), "in"), (s0 + 44, (170, 115))), o=K((s0, 0, "out"), (s0 + 12, 100, "hold"), (s0 + 31, 100, "in"), (s0 + 44, 0)))
            col = ("#8fd0ff", "#ffffff", "#c9b4ff", "#ffe08a")[i % 4]
            l.stroke(poly((-58, 0), (0, 0), closed=False), lin((-58, 0), (0, 0), (0, col, 0), (0.5, col, 0.8), (1, col, 1)), 9)
    ring_tilt = t.null("ring", pivot=c, r=B(lambda f: -24 + 6 * math.sin(TAU * f / END), 5), s=B(lambda f: (100 + 3 * math.sin(TAU * 2 * f / END),) * 2, 5))
    blue = enamel("#3f6bff")

    def half(name, a0, a1):
        g = t.layer(name, ring_tilt)
        p = arc(*c, 222, 74, a0, a1, 8)
        g.stroke(p, blue.dark, 37)
        g.stroke(p, lin((34, 220), (478, 300), "#7fe3ff", "#3f6bff", "#b98cff", "#ffffff", "#5ba8ff", "#3f49d8", "#8fe9ff"), 21)
        g.stroke(p.move(0, -5), "#ffffff", 5, o=85)
        return g
    half("ring back", 180, 360)

    def runner(name, front):
        for j in range(2):
            def an(f, j=j):
                return math.radians((360 * 2 * f / END + 180 * j) % 360)
            g = t.layer(name, ring_tilt, pivot=(0, 0), d=B(lambda f, an=an: (c[0] + 222 * math.cos(an(f)), c[1] + 74 * math.sin(an(f))), 2), o=B(lambda f, an=an: 100 if (math.sin(an(f)) >= 0) == front else 0, 1))
            glow(g, (0, 0), 44, "#a9f0ff", 0.95)
            g.fill(ell(0, 0, 12), "#ffffff")
    runner("run back", False)
    shake = (lambda f: 0.8 * math.sin(TAU * f / 12))
    yaw = keyed((0, 0), (30, -24), (66, 28), (100, -14), (136, 10), (164, 0), (END, 0))
    hit = t.null("bolt", pivot=c, d=B(lambda f: (shake(f), -shake(f) * 0.6 - 8 * math.sin(TAU * f / END)), 1), r=8)
    l = t.layer("bolt", hit, pivot=c, s=(96, 96))
    z = poly((300, 22), (132, 282), (238, 282), (196, 490), (384, 204), (276, 204), r=12)
    f_ = slab(l, c, z, 46, yaw, GOLD, w=17, n=6, step=3)
    body(f_, z, GOLD, w=6, edge=8, fill=["#fffbd0", "#ffe45c", "#ffc927", "#fff3a0", "#ffb81e", "#f79411"])
    f_.fill(poly((288, 68), (259, 237), (212, 264), (170, 265)), "#fffdb4")
    f_.fill(poly((258, 240), (352, 224), (220, 447)), lin((265, 233), (272, 406), "#ff8616", "#f25119"))
    f_.stroke(poly((284, 87), (259, 237), (223, 420), closed=False), "#ffffed", 5, o=88)
    # Cut like a stone: a ridge runs down it.
    for tri, col, o in ((poly((288, 58), (146, 276), (206, 250)), "#ffffff", 45), (poly((278, 210), (364, 212), (286, 244)), "#ffffff", 50), (poly((240, 288), (212, 440), (272, 300)), "#ffffff", 30),
                        (poly((366, 218), (216, 448), (286, 262)), "#d8620c", 40)):
        f_.fill(tri.scale(0.92, None, (sum(p[0] for p in tri.pts) / 3, sum(p[1] for p in tri.pts) / 3)), col, o=o)
    for a, b in ((12, 40), (60, 88), (130, 164)):
        shine(f_, z, z.bbox(), a, b, 0.85)
    half("ring front", 0, 180)
    runner("run front", True)
    for j, (a, b) in enumerate(((6, 24), (44, 62), (82, 100), (118, 136), (150, 170))):
        g = t.layer("arc", hit, ip=a, op=b, o=K((a, 0, "soft"), (a + 6, 100), (a + 9, 70), (a + 12, 94), (b, 0)))
        x0, y0 = ((330, 120), (170, 330), (350, 260), (160, 240), (270, 420))[j]
        dx, dy = ((74, -34), (-76, 40), (84, 30), (-80, -36), (70, 34))[j]
        p = poly(*[(x0 + dx * k + (0 if k in (0, 1) else (-1) ** n * 13 * dy / 60), y0 + dy * k + (0 if k in (0, 1) else (-1) ** n * 13)) for n, k in enumerate((0, 0.25, 0.5, 0.75, 1))], closed=False)
        g.stroke(p, "#2f7dff", 14, o=75)
        g.stroke(p, "#c9f3ff", 7)
    spark(t, 250, 130, 4, 46, parent=hit)
    spark(t, 330, 224, 70, 40, parent=hit)
    spark(t, 222, 408, 124, 42, parent=hit)


@trophy("new_year", fit=(0.96, (256, 250)))
def globe(t):
    c, R = (256, 220), 170
    tip = keyed((0, 0), (21, -8, "soft"), (47, 10, "soft"), (71, -6, "soft"), (94, 3), (116, -1), (138, 0), (END, 0))
    ground(t, y=486, r=150)
    root = t.null("globe", pivot=(256, 474), r=B(tip, 2))
    back = t.layer("glass back", root)
    ball = ell(*c, R)
    back.stroke(ball, "#1f4f8a", 16)
    back.fill(ball, rad((230, 170), 240, (0, "#4a78c9"), (0.5, "#27488f"), (1, "#152a5e")))
    glow(back, (256, 250), 150, "#ffe08a", 0.3)
    sc = t.layer("scene", root)
    sc.clip(ell(*c, R - 4))
    for cx, cy, rx, ry, col in ((140, 372, 130, 66, "#b9cdf0"), (370, 376, 140, 70, "#cbdcf6"), (256, 392, 220, 70, "#ffffff")):
        sc.fill(ell(cx, cy, rx, ry), lin((cx, cy - ry), (cx, cy + ry * 0.4), "#ffffff", col, tone(col, -0.1)))
    # A warm cabin behind the tree in the snow globe.
    cabin = sc.group(pivot=(151, 312), r=-5)
    body(cabin, rrect(110, 255, 88, 63, 9), enamel("#a86249"), w=7, edge=3)
    roof = poly((99, 261), (153, 213), (209, 261), closed=False)
    cabin.stroke(roof, "#51447d", 31)
    cabin.stroke(roof, "#fffaff", 19)
    cabin.stroke(roof.move(0, 6), "#b3e8ff", 6)
    for x in (132, 164):
        glow(cabin, (x, 286), 42, "#ffc831", 0.8, opacity=B(wave(26, 2, 0, 72), 5))
        cabin.fill(rrect(x-9, 273, 18, 24, 4), "#fff9b8")
    sc.fill(ell(164, 330, 76, 22), "#edfaff")
    tree = t.null("tree", root, pivot=(256, 344), d=(22, -22), s=(84, 100), r=B(lambda f: -0.55 * tip(max(f - 5, 0)) + 1.2 * math.sin(TAU * f / END), 3))
    tr = t.layer("fir", tree)
    tr.stroke(poly((256, 318), (256, 350), closed=False), "#4a2410", 36)
    tr.stroke(poly((256, 318), (256, 350), closed=False), "#9a5a30", 20)
    green = enamel("#2fa655")
    for y, w, h in ((332, 108, 92), (276, 88, 84), (222, 66, 78)):
        p = Path([(256, y - h, 244, y - h * 0.7, 268, y - h * 0.7), (256 + w, y - 4, 256 + w * 0.5, y - h * 0.26, 256 + w + 2, y + 8), (256 + w * 0.5, y + 8, 256 + w * 0.76, y + 12, 256 + w * 0.36, y - 2),
                  (256, y + 8, 256 + w * 0.22, y + 14, 256 - w * 0.22, y + 14), (256 - w * 0.5, y + 8, 256 - w * 0.36, y - 2, 256 - w * 0.76, y + 12), (256 - w, y - 4, 256 - w - 2, y + 8, 256 - w * 0.5, y - h * 0.26)])
        tr.stroke(p, green.dark, 15)
        body(tr, p, green, w=6, edge=5, ang=64)
        for dx in (-0.62, 0.05, 0.66):
            q = arc(256 + w * dx, y - 6 - (1 - abs(dx)) * 12, 18, 8, 200, 340, 3)
            tr.stroke(q, "#ffffff", 8, o=92)
    cols = ("#ff4d5e", "#ffd23f", "#4fb6ff", "#ff8ad0", "#ffffff")
    for i, (x, y) in enumerate(((210, 312), (256, 322), (304, 310), (228, 262), (284, 264), (244, 212), (270, 208), (180, 326), (332, 324))):
        g = t.layer("light", tree, pivot=(x, y))
        col = cols[i % 5]
        glow(g, (x, y), 26, col, 0.95, opacity=B(lambda f, i=i: 50 + 50 * math.sin(TAU * (3 * f / END + i * 0.37)), 5))
        g.fill(ell(x, y, 11), green.dark)
        g.fill(ell(x, y, 8), B(lambda f, col=col, i=i: mix(tone(col, -0.16), tone(col, 0.06), 0.5 + 0.5 * math.sin(TAU * (3 * f / END + i * 0.37))), 5))
        g.fill(ell(x - 2.4, y - 2.8, 2.6), "#ffffff", o=95)
    top = t.layer("star", tree, pivot=(256, 140), r=B(lambda f: 10 * math.sin(TAU * f / END), 6), s=B(lambda f: (100 + 8 * math.sin(TAU * 3 * f / END),) * 2, 5))
    glow(top, (256, 140), 66, "#ffe26b", 0.9)
    s = star(256, 140, 29, 13, 5, round_out=3)
    top.stroke(s, GOLD.dark, 13)
    top.fill(s, lin((230, 112), (282, 168), *GOLD.fill[1:6]))
    snow = t.layer("snow", root)
    snow.clip(ell(*c, R - 6))
    for i in range(26):
        x = 100 + (i * 73) % 312
        v = 1 if i % 3 else 2
        y0 = (i * 97) % 360
        r = 3.4 + (i * 7) % 4

        def at(f, x=x, v=v, y0=y0, i=i):
            y = 40 + (y0 + 360 * v * f / END) % 360
            # Shaken snow flies about more than it falls.
            return x - 256 + 14 * math.sin(TAU * (2 * f / END) + i) + 1.4 * tip(max(f - 4, 0)) * math.sin(i), y - 220

        def seen(f, v=v, y0=y0):
            k = ((y0 + 360 * v * f / END) % 360) / 360
            return 100 * clamp(min(k, 1 - k) * 14)
        g = snow.group(pivot=(256, 220), d=B(at, 3), o=B(seen, 3))
        g.fill(ell(256, 220, r), "#ffffff")
    gl = t.layer("glass", root)
    gl.fill(ball, rad(c, R, (0.62, "#bfe6ff", 0), (0.9, "#bfe6ff", 0.22), (1, "#e9f8ff", 0.5)))
    gl.stroke(ball, lin((120, 60), (390, 380), "#f2fbff", "#8fd0f5", "#4a90cf", "#cdeeff"), 8)
    gl.stroke(arc(*c, R - 24, R - 24, 192, 244, 5), "#ffffff", 15, o=85)
    gl.stroke(arc(*c, R - 24, R - 24, 254, 264, 3), "#ffffff", 15, o=85)
    gl.stroke(arc(*c, R - 20, R - 20, 12, 50, 4), "#ffffff", 7, o=50)
    for a, b in ((10, 48), (112, 156)):
        shine(gl, ball, ball.bbox(), a, b, 0.4)
    base = t.layer("base", root)
    red = enamel("#d8263a")
    foot_ = join(arc(256, 372, 124, 24, 180, 0, 6), spline((380, 372, 0), (396, 420), (412, 452, 0), closed=False), arc(256, 452, 156, 26, 0, 180, 8), spline((100, 452, 0), (116, 420), (132, 372, 0), closed=False))
    base.stroke(foot_, red.dark, 16)
    base.fill(foot_, lin((100, 380), (412, 400), "#a80f24", "#f0485a", "#ff8f94", "#e0303f", "#b01226", "#7f0819"))
    for y, r0, r1 in ((372, 126, 128), (446, 155, 158)):
        h = join(arc(256, y, r0 + 3, 25, 0, 180, 8), arc(256, y + 17, r1 + 3, 25, 180, 0, 8))
        base.stroke(h, GOLD.dark, 12)
        base.fill(h, lin((96, y), (416, y), *round_bands(GOLD)))
        base.stroke(arc(256, y + 5, r0, 24.5, 14, 166, 8), GOLD.hi, 3.4, o=90)
    plate = rrect(196, 412, 120, 42, 12)
    base.stroke(plate, GOLD.dark, 14)
    body(base, plate, GOLD, w=5, edge=4)
    base.fill(text("01.01", FONT, 30, 255, 434, -1), GOLD.dark)
    spark(t, 148, 120, 30, 40, parent=root)
    spark(t, 372, 408, 84, 34, parent=root)
    spark(t, 352, 110, 128, 40, parent=root)


@trophy("hidden", fit=(0.96, (256, 490)))
def covered(t):
    """A trophy under a cloth: something stirs there."""
    ground(t, y=484, r=160)
    stir = (lambda f: ring(f, 40, 1, 22, 0.05) + ring(f, 104, -0.8, 22, 0.05) * clamp((END - f) / 20))
    base = t.layer("base")
    plinth(base, 256, 436, 250, 34, enamel("#3a3350"), r=12)
    plinth(base, 256, 424, 214, 16, GOLD, r=5)
    vio = enamel("#7a3fe0")
    root = t.null("cloth", pivot=(256, 430), r=B(lambda f: 4 * stir(f), 2), s=B(lambda f: (100 - 4 * stir(f)**2 + 0.8 * math.sin(TAU * 2 * f / END), 100 + 5 * stir(f)**2 - 0.8 * math.sin(TAU * 2 * f / END)), 3))
    hem = [(112, 436), (148, 452), (184, 440), (220, 458), (256, 446), (292, 458), (328, 440), (364, 452), (400, 436)]

    def drape(f):
        # Move the sides and hem in one contour. Joining them after the sway
        # merged their corner vertices only on some frames.
        h = [(x + 5 * math.sin(TAU * (2 * f / END) + i * 1.1),
              y + 5 * math.sin(TAU * (2 * f / END) + i * 1.7)) for i, (x, y) in enumerate(hem)]
        s = stir(f)
        fabric = spline((256, 56), (318, 62), (352, 106), (400, 152), (404, 214), (372, 292),
                        (382, 366), (*h[-1], 0), *reversed(h[1:-1]), (*h[0], 0),
                        (130, 366), (140, 292), (108, 214), (112, 152), (160, 106), (194, 62))
        return fabric.map(lambda x, y: (x + 10 * s * clamp(1 - y / 420), y))
    m = Morph(drape, 3)
    l = t.layer("drape", root)
    l.stroke(m, vio.dark, 16)
    l.fill(m, lin((110, 60), (400, 440), "#b184ff", "#8f55f0", "#7a3fe0", "#5a24b8", "#431694"))
    folds = t.layer("folds", root)
    folds.clip(m)
    folds.fill(m, rad((267, 248), 183, (0, "#321073", 0.81), (0.63, "#3e158a", 0.67), (1, "#4e34bb", 0)))
    for i, (x, y, r) in enumerate(((196, 146, 19), (315, 120, 26), (150, 302, 15), (335, 330, 20),
                                  (190, 379, 17), (275, 390, 11), (362, 215, 15), (250, 90, 14))):
        stitch = folds.group(pivot=(x, y), r=B(wave(9, 2, i/8), 5), o=B(wave(22, 2, i/8, 70), 5))
        stitch.fill(spark_path(r, 0.31).move(x, y), "#ffde81" if i % 2 else "#cfbbff")
    for i, (x0, x1, x2, o) in enumerate(((166, 148, 148, 60), (212, 196, 184, 50), (250, 232, 220, 36), (286, 300, 292, 50), (330, 342, 328, 60), (366, 384, 364, 60))):
        def fold(f, x0=x0, x1=x1, x2=x2, i=i):
            return spline((x0, 120 + 30 * abs(i - 2.5)), (x1, 290), (x2 + 5 * math.sin(TAU * 2 * f / END + i), 462), closed=False)
        folds.stroke(Morph(fold, 6), "#3a1088", 15, o=o)
        folds.stroke(Morph(lambda f, g=fold: g(f).move(-13, 0), 6), "#d3b8ff", 7, o=o * 0.8)
    folds.fill(ell(196, 108, 64, 34, -34), rad((196, 108), 64, (0, "#ffffff", 0.55), (1, "#ffffff", 0)))
    folds.stroke(Morph(lambda f: spline(*[(x + 5 * math.sin(TAU * (2 * f / END) + i * 1.1), y - 6 + 5 * math.sin(TAU * (2 * f / END) + i * 1.7)) for i, (x, y) in enumerate(hem)], closed=False), 3), GOLD.dark, 26)
    folds.stroke(Morph(lambda f: spline(*[(x + 5 * math.sin(TAU * (2 * f / END) + i * 1.1), y - 6 + 5 * math.sin(TAU * (2 * f / END) + i * 1.7)) for i, (x, y) in enumerate(hem)], closed=False), 3), lin((110, 430), (400, 450), *GOLD.fill), 13)
    e = t.layer("edge", root)
    e.stroke(m, lin((110, 60), (400, 440), "#4a1aa0", "#36107a", "#280a5e"), 8)
    q = t.layer("question", root, pivot=(256, 250), s=B(lambda f: (94 + 3 * math.sin(TAU * 2 * f / END),) * 2, 6))
    # A faceted clasp catches the light as something stirs beneath the cloth.
    seal = poly((256, 129), (357, 196), (357, 304), (256, 371), (155, 304), (155, 196), r=26)
    q.stroke(seal.move(0, 7), "#280f64", 19)
    body(q, seal, GOLD, w=6, edge=4)
    face = seal.inset(14)
    q.fill(face, rad((287, 315), 185, "#6e43ec", "#4826c2", "#231973"))
    q.stroke(face, "#6835b8", 5)
    q.fill(poly((177, 205), (254, 153), (336, 205), (296, 201), (213, 244), (177, 249), r=10), "#ac91ff", o=42)
    g = text("?", FONT, 154, 256, 252)
    q.stroke([p.move(4, 7) for p in g], "#2a0a66", 20, o=60)
    q.stroke(g, GOLD.dark, 18)
    q.fill(g, lin((200, 170), (320, 330), *GOLD.fill))
    q.stroke(g, lin((200, 170), (320, 330), (0, GOLD.hi, 1), (0.5, GOLD.hi, 0.6), (1, GOLD.hi, 0.1)), 3.4)
    for i, (x, y, t0) in enumerate(((120, 120, 44), (398, 110, 50), (96, 300, 108), (420, 292, 114), (256, 30, 48), (150, 60, 112))):
        spark(t, x, y, t0, 26 + i % 3 * 6, 44, 90, (0, -8), "#ffe9a8")
    for a, b in ((8, 36), (134, 172)):
        shine(e, m, m.bbox(), a, b, 0.35)
