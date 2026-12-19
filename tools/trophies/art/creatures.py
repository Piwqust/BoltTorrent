"""More beasts of the secret awards: a pelican, a snail, a faithful dog, a wolf under the moon."""
from art import trophy
from art.beasts import blinks, eye, part, sway
from art.intake import cube
from parts import *  # noqa: F403


@trophy("big_catch", fit=(0.96, (230, 490)))
def pelican(t):
    """Ten in one day: the pouch is full, and another one is on its way."""
    ground(t, y=484, r=120, o=40)
    white = Mat(["#4a5a80", "#7486b0", "#4a5a80"], ["#ffffff", "#eef3fb", "#b9c8e2"], "#ffffff", "#7488b4")
    beak = enamel("#ffa21f")
    wood = enamel("#9a6238")
    land = 104                        # a fish lands in the pouch
    gulp = (lambda f: ring(f, land, 1, 34, 0.05) * clamp((END - f) / 24))
    post = t.layer("post")
    for x, y0 in ((168, 446), (262, 450)):
        p = rrect(x - 26, y0 - 30, 52, 74, 8)
        part(post, p, wood, w=6, edge=5, ang=10)
        part(post, ell(x, y0 - 30, 30, 10), wood, w=5, edge=0.1, hi=0, lo=0)
        for j in range(2):
            wrap = arc(x, y0-3+j*12, 28, 8, 0, 180)
            post.stroke(wrap, "#693211", 15)
            post.stroke(wrap, "#ecbd67", 8)
    root = t.null("bird", pivot=(206, 412), r=B(lambda f: 1.6 * math.sin(TAU * f / END) + 3.4 * gulp(f), 3), s=B(lambda f: (100 + 1.2 * sway(1, 2)(f), 100 - 1.2 * sway(1, 2)(f)), 5))
    lg = t.layer("legs", root)
    for x in (178, 238):
        lg.stroke(poly((x, 352), (x + 2, 412), closed=False), beak.dark, 25)
        lg.stroke(poly((x, 352), (x + 2, 412), closed=False), beak.fill[1], 11)
        part(lg, spline((x - 26, 418, 0), (x + 2, 402), (x + 34, 412), (x + 40, 420, 0)), beak, w=5, edge=3)
    b = t.layer("body", root)
    tail = spline((96, 300), (40, 292, 0), (58, 320), (36, 336, 0), (66, 350), (112, 352))
    part(b, tail, white, w=6, edge=5)
    bd = spline((96, 286), (150, 238), (214, 224), (262, 214), (262, 246), (290, 292), (270, 350), (206, 380), (130, 368), (88, 330))
    part(b, bd, white, w=7, edge=8)
    nk = t.null("neck", root, pivot=(246, 270), r=B(lambda f: 2.4 * math.sin(TAU * 2 * f / END + 0.4) - 5 * gulp(f) - 5 * smooth((f - 70) / 16) * (1 - smooth((f - land) / 8)), 3))
    n = t.layer("neck", nk)
    neck = spline((234, 300), (286, 268), (252, 214), (208, 172), (206, 118), (240, 84), (284, 92), (296, 130), (270, 158), (290, 204), (312, 262), (276, 318))
    part(n, neck, white, w=7, edge=7)
    n.stroke(spline((240, 300), (284, 296), (300, 262), closed=False), white.fill[1], 16)
    # The pouch, with what is in it.
    pouch_l = t.layer("pouch", nk)
    hang = (lambda f: 16 * gulp(f) + 5 * math.sin(TAU * 2 * f / END))

    def pouch(f):
        h = hang(f)
        return spline((268, 138, 0), (268, 190 + h * 0.3), (300, 246 + h), (356, 256 + h), (410, 214 + h * 0.6), (466, 152, 0), closed=True)
    m = Morph(pouch, 3)
    pouch_l.stroke(m, beak.dark, 16)
    pouch_l.fill(m, lin((290, 140), (350, 262), "#ffce6a", "#ff9d2e", "#e2671c"))
    inside = t.layer("catch", nk)
    inside.clip(m)
    for i, (x, y, r_, c_) in enumerate(((310, 206, -14, "#2f8cff"), (352, 222, 12, "#ff4d63"), (394, 196, 24, "#34c77b"), (336, 176, 8, "#9a6bff"), (378, 166, -10, "#ffd23f"))):
        g = inside.group(pivot=(x, y), r=r_, d=B(lambda f, i=i: (0, hang(f) * 0.9 + 1.5 * math.sin(TAU * 2 * f / END + i)), 3))
        cube(g, x, y, 24, enamel(c_))
    over = t.layer("pouch skin", nk)
    over.fill(m, lin((290, 140), (350, 262), "#ffc65a", "#ff9d2e", "#e2671c"), o=42)
    over.stroke(m.inset(8), lin((270, 150), (430, 250), (0, "#fff2c8", 0.9), (0.6, "#fff2c8", 0.1), (1, "#fff2c8", 0)), 5)
    over.stroke(m, beak.dark, 7)
    up = t.layer("beak", nk, pivot=(276, 132), r=B(lambda f: -4 * abs(gulp(f)) - 24 * smooth((f - 74) / 12) * (1 - smooth((f - land) / 5)), 3))
    bk = spline((262, 108, 0), (330, 116), (420, 132), (482, 140), (490, 154), (474, 172), (462, 154), (380, 152), (266, 152, 0))
    part(up, bk, beak, w=6, edge=5, ang=80)
    up.stroke(spline((284, 124), (360, 134), (440, 144), closed=False), "#fff0b8", 5, o=75)
    up.fill(ell(320, 128, 7, 3), beak.dark)
    h = t.layer("head", nk)
    h.fill(ell(258, 118, 26, 24), lin((240, 96), (276, 140), "#ffe6a8", "#ffc24a"))
    eye(h, 254, 114, 14, blinks(34, 152), look=B(lambda f: (2 * smooth((f - 60) / 10) * (1 - smooth((f - 112) / 10)), -2 * smooth((f - 60) / 10) * (1 - smooth((f - 112) / 10))), 4))
    tuft = t.layer("crest", nk, pivot=(222, 92), r=B(lambda f: 7 * math.sin(TAU * 2 * f / END) - 14 * gulp(f), 3))
    for a, l_ in ((-62, 44), (-38, 52), (-84, 34)):
        part(tuft, leaf(226, 96, a, l_, 13), white, w=4, edge=3, skirt=12)
    wg = t.layer("wing", root, pivot=(220, 268), r=B(lambda f: 2 * math.sin(TAU * 2 * f / END) + 16 * abs(gulp(f)), 3))
    wing = spline((232, 258), (238, 300), (204, 340), (140, 352), (64, 330, 0), (100, 318), (58, 300, 0), (104, 290), (70, 268, 0), (140, 262))
    part(wg, wing, white, w=6, edge=6)
    for y in (286, 310):
        wg.stroke(spline((128, y + 4), (166, y + 10), (200, y - 2), closed=False), "#7486b0", 5, o=70)
    # The sailor's scarf trails a beat behind the swallow.
    scarf = t.layer("scarf", nk, pivot=(208, 227), r=B(lambda f: 5*sway(1, 2)(f)-11*gulp(f), 3))
    silk = enamel("#f33250")
    part(scarf, spline((224, 214), (169, 202), (116, 188, 0), (140, 216), (110, 233, 0), (164, 236), (209, 226)), silk, w=5)
    part(scarf, spline((210, 216), (280, 207), (278, 228), (215, 240)), silk, w=5)
    part(scarf, ell(210, 222, 18), silk, w=4, edge=3)
    # One more comes flying, out of the water far below.
    n_ = 10
    path = [(lerp(486, 360, k), 360 - 210 * (4 * k * (1 - k)) - 190 * k) for k in [i / n_ for i in range(n_ + 1)]]
    fly = t.layer("fish", pivot=(0, 0), ip=54, op=land, d=K(*[(54 + round((land - 54) * i / n_), p, "lin") for i, p in enumerate(path)]), r=K((54, -60, "lin"), (land, -260)),
                  s=K((54, (0, 0), "out"), (64, (100, 100), "hold"), (land - 6, (100, 100), "in"), (land, (0, 0))))
    cube(fly, 0, 0, 25, enamel("#35c9e0"))
    for i in range(7):
        q = math.radians(-160 + 140 * i / 6)
        mote(t, [(356 + 88 * k * math.cos(q), 146 + 88 * k * math.sin(q) + 40 * k * k) for k in (0, 0.5, 1)], land, land + 26 + i % 3 * 4, 5 + i % 2 * 2, ("#ffffff", "#8fe0ff")[i % 2])
    spark(t, 150, 258, 6, 40, parent=root)
    spark(t, 416, 136, 128, 40, parent=nk)
    spark(t, 110, 330, 78, 32, parent=root)


@trophy("patience")
def snail(t):
    ground(t, y=474, r=200, o=40)
    skin = enamel("#f2b25e")
    shell = enamel("#9a5bd8")
    push = (lambda f: math.sin(TAU * 2 * f / END))
    trail = t.layer("trail")
    trail.stroke(spline((34, 466), (130, 470), (240, 467), closed=False), lin((34, 0), (240, 0), (0, "#bfe9ff", 0), (0.5, "#bfe9ff", 0.7), (1, "#ffffff", 0.9)), 9)
    # The flag it has been going to for a month.
    fl = t.layer("flag", pivot=(452, 470), s=(100, 124))
    fl.stroke(poly((452, 180), (452, 470), closed=False), SILVER.dark, 20)
    fl.stroke(poly((452, 180), (452, 470), closed=False), lin((446, 0), (458, 0), *SILVER.fill[:6]), 8)
    part(fl, ell(452, 176, 10), GOLD, w=4, edge=0.1, hi=0, lo=0)

    def cell(u0, u1, v0, v1):
        def at(f):
            def q(u, v):
                return (446 - 112 * u, 196 + 84 * v + 9 * u * math.sin(TAU * (2 * f / END + u * 0.9)) + 6 * u * v * math.sin(TAU * (2 * f / END) + 1))
            us = [lerp(u0, u1, i / 3) for i in range(4)]
            return join(spline(*[q(u, v0) for u in us], closed=False), spline(*[q(u, v1) for u in reversed(us)], closed=False))
        return Morph(at, 5)
    cloth = cell(0, 1, 0, 1)
    fl.stroke(cloth, "#1d2236", 15)
    fl.fill(cloth, "#ffffff")
    for i in range(4):
        for j in range(3):
            if (i + j) % 2 == 0:
                fl.fill(cell(i / 4, (i + 1) / 4, j / 3, (j + 1) / 3), "#262c45")
    fl.fill(cloth, lin((446, 200), (334, 280), (0, "#ffffff", 0.3), (0.5, "#1d2236", 0), (1, "#1d2236", 0.35)))
    root = t.null("snail", pivot=(220, 464), d=B(lambda f: (5 * push(f), 0), 4))
    b = t.layer("body", root)
    stretch = (lambda f: 8 * push(f))

    def foot(f):
        s = stretch(f)
        w = [5 * math.sin(TAU * (3 * f / END) + i * 1.4) for i in range(5)]
        return spline((58 - s, 464, 0), (110 - s * 0.6, 440), (170, 424), (250, 420), (286, 384), (296 + s * 0.4, 318), (330 + s * 0.6, 282), (372 + s * 0.8, 296), (384 + s, 340), (366 + s, 396), (372 + s, 440), (388 + s, 466, 0),
                      (320, 468 - max(w[0], 0)), (260, 468 - max(w[1], 0)), (200, 468 - max(w[2], 0)), (130, 468 - max(w[3], 0)))
    m = Morph(foot, 4)
    hd = (lambda f: (stretch(f) * 0.8, 0))
    st = t.layer("stalks", root)
    for i, (x0, y0, x1, y1) in enumerate(((330, 300, 318, 210), (360, 300, 384, 212))):
        def stalk(f, i=i, x0=x0, y0=y0, x1=x1, y1=y1):
            s, w = stretch(f), 10 * math.sin(TAU * (2 * f / END + i * 0.35))
            return spline((x0 + s * 0.7, y0), (x0 * 0.4 + x1 * 0.6 + s * 0.9 + w * 0.3, y0 * 0.45 + y1 * 0.55), (x1 + s + w, y1), closed=False)
        q = Morph(stalk, 4)
        st.stroke(q, skin.dark, 27)
        st.stroke(q, lin((310, 300), (380, 210), *skin.fill), 13)
        g = st.group(d=B(lambda f, q=q: q.at(f).pts[-1][:2], 4))
        part(g, ell(0, 0, 23), Mat(["#8a5a2a", "#8a5a2a", "#8a5a2a"], ["#ffffff", "#ffffff", "#e9eef8"], "#ffffff", "#a9b6d0"), w=3, edge=0.1, hi=0, lo=0, skirt=10)
        e = g.group(s=blinks(58, 140))
        e.fill(ell(4, 2, 12, 14), "#1d1426")
        e.fill(ell(0, -4, 4.6), "#ffffff")
    b.stroke(m, skin.dark, 16)
    b.fill(m, lin((120, 290), (340, 470), *skin.fill))
    b.stroke(m.inset(8), lin((300, 280), (340, 460), (0, skin.hi, 1), (0.7, skin.hi, 0)), 6)
    b.stroke(m, skin.dark, 7)
    f_ = t.layer("smile", root, d=B(hd, 4))
    f_.stroke(spline((346, 352), (364, 362), (380, 350), closed=False), skin.dark, 7)
    f_.fill(ell(330, 344, 14, 9), "#ff8f6a", o=70)
    f_.fill(ell(340, 310, 12, 8, -20), "#ffffff", o=55)
    sh = t.layer("shell", root, pivot=(180, 430), r=B(lambda f: 2.6 * math.sin(TAU * 2 * f / END - 0.7), 4))
    c = (178, 300)
    disc = spline((178, 168), (268, 194), (310, 286), (286, 384), (204, 430), (110, 412), (54, 334), (62, 238), (112, 184))
    part(sh, disc, shell, w=7, edge=9)

    def coil(r0, r1, turns, a0):
        n = 26
        return spline(*[(c[0] + lerp(r0, r1, i / n) * math.cos(a0 + TAU * turns * i / n) * 1.02, c[1] + lerp(r0, r1, i / n) * math.sin(a0 + TAU * turns * i / n)) for i in range(n + 1)], closed=False)
    # Iridescent chambers and a travelling glint that follows the spiral.
    track = coil(104, 14, 2.1, 0.75)
    sh.stroke(track, lin((68, 214), (226, 383), "#95ebff", "#ca77ff", "#5729bf"), 39)
    sh.stroke(track, shell.dark, 17)
    sh.stroke(coil(104, 14, 2.1, 0.75), lin((70, 190), (290, 410), "#ffd66b", "#ffb52e", "#e07a1c"), 8)
    sh.stroke(track, "#fffbd9", 7, trim=(K((15, 0), (135, 100)), K((5, 0), (123, 100))))
    jewel(sh, *c, 16, "#6bddfa")
    for i in range(9):
        a = 0.2 + i * 0.72
        r = 112 - i * 1.5
        sh.fill(ell(c[0] + r * math.cos(a), c[1] + r * math.sin(a) * 0.98, 7), "#e6c9ff", o=75)
    sh.fill(ell(130, 222, 46, 24, -34), rad((130, 222), 46, (0, "#ffffff", 0.75), (1, "#ffffff", 0)))
    for a, e in ((16, 58), (112, 156)):
        shine(sh, disc, disc.bbox(), a, e, 0.5)
    spark(t, 110, 226, 4, 42, parent=root)
    spark(t, 256, 260, 72, 36, parent=root)
    spark(t, 420, 190, 126, 38)


@trophy("faithful", fit=(0.95, (256, 492)))
def dog(t):
    """A year on the same spot, and glad to see you every day."""
    ground(t, y=486, r=170)
    rug = enamel("#3b6fd8")
    r_ = t.layer("rug")
    part(r_, ell(256, 462, 178, 26), rug, w=6, edge=0.1, hi=0, lo=0)
    r_.stroke(ell(256, 460, 152, 18), "#bcd4ff", 5, o=80)
    fur = enamel("#e58a35")
    cream = Mat(["#8a4a1c", "#b3702f", "#8a4a1c"], ["#fffaf0", "#ffeccd", "#eec795"], "#ffffff", "#c98f52")
    pant = (lambda f: math.sin(TAU * 10 * f / END))
    root = t.null("dog", pivot=(256, 456), s=B(lambda f: (100 - 0.9 * pant(f), 100 + 0.9 * pant(f)), 2))
    tl = t.layer("tail", root, pivot=(344, 404), r=B(lambda f: 19 * math.sin(TAU * 7 * f / END), 2))
    tail = spline((322, 412), (372, 396), (404, 350), (396, 296), (360, 284), (342, 312), (358, 336), (350, 366), (318, 386))
    part(tl, tail, fur, w=6, edge=7)
    tl.fill(spline((396, 320), (392, 296), (362, 290), (348, 312), (366, 318)), cream.fill[1], o=90)
    b = t.layer("body", root)
    bd = spline((256, 226), (318, 254), (344, 330), (356, 410), (330, 452), (182, 452), (156, 410), (168, 330), (194, 254))
    part(b, bd, fur, w=7, edge=8)
    for s in (-1, 1):
        part(b, spline((256 + s * 62, 358), (256 + s * 104, 380), (256 + s * 108, 436), (256 + s * 84, 456), (256 + s * 44, 452), (256 + s * 44, 396)), fur, w=6, edge=6)
    chest = spline((256, 240), (304, 270), (306, 336), (284, 396), (256, 412), (228, 396), (206, 336), (208, 270))
    b.fill(chest, lin((256, 240), (256, 410), *cream.fill))
    for y in (322, 350):
        b.stroke(spline((234, y), (244, y + 14), (256, y + 4), (268, y + 14), (278, y), closed=False), "#d9a366", 5, o=70)
    for s in (-1, 1):
        x = 256 + s * 34
        part(b, rrect(x - 25, 332, 50, 124, 25), fur, w=6, edge=5)
        part(b, spline((x - 30, 452), (x - 28, 428), (x, 420), (x + 28, 428), (x + 30, 452), (x, 460)), cream, w=6, edge=4)
        for dx in (-9, 9):
            b.stroke(poly((x + dx, 440), (x + dx, 454), closed=False), cream.dark, 5)
    tilt = keyed((0, 0), (34, 0), (54, 15), (104, 15), (124, -6), (146, 0), (END, 0))
    hd = t.null("head", root, pivot=(256, 246), r=B(tilt, 3), d=B(lambda f: (0, -1.6 * pant(f)), 2))
    ears = t.layer("ears", hd)
    for s in (-1, 1):
        g = ears.group(pivot=(256 + s * 74, 110), r=B(lambda f, s=s: s * 9 * ring(f, 52 if s < 0 else 122, 1, 14, 0.09) * clamp((END - f) / 12), 2))
        e = Path([(256 + s * 104, 138) * 3, (256 + s * 104, 34, 256 + s * 116, 78, 256 + s * 82, 40), (256 + s * 28, 88) * 3])
        part(g, e, fur, w=6, edge=6)
        g.fill(Path([(256 + s * 90, 116) * 3, (256 + s * 92, 58, 256 + s * 98, 82, 256 + s * 76, 64), (256 + s * 50, 92) * 3]), "#ffd9c0")
    h = t.layer("head", hd)
    face = spline((256, 70), (324, 84), (366, 138), (364, 198), (320, 246), (256, 262), (192, 246), (148, 198), (146, 138), (188, 84))
    part(h, face, fur, w=7, edge=8)
    mask = t.layer("mask", hd)
    mask.clip(face.inset(4))
    mask.fill(spline((256, 168), (296, 154), (340, 176), (376, 190), (360, 250), (256, 276), (152, 250), (136, 190), (172, 176), (216, 154)), lin((256, 150), (256, 260), *cream.fill))
    for s in (-1, 1):
        mask.fill(ell(256 + s * 44, 112, 17, 11, s * -14), cream.fill[0])
    f2 = t.layer("face", hd)
    look = B(lambda f: (tilt(f) * 0.22, 0), 4)
    for s in (-1, 1):
        eye(f2, 256 + s * 48, 152, 20, blinks(22, 116), look)
        f2.fill(ell(256 + s * 88, 200, 18, 11), "#ff9d78", o=70)
    tongue = t.layer("tongue", hd, pivot=(256, 222), s=B(lambda f: (100, 92 + 12 * pant(f)), 2))
    tg = spline((234, 214, 0), (278, 214, 0), (280, 246), (256, 268), (232, 246))
    part(tongue, tg, enamel("#ff6f8f"), w=5, edge=4, skirt=13)
    tongue.stroke(poly((256, 222), (256, 248), closed=False), "#b0345a", 4, o=75)
    mz = t.layer("muzzle", hd)
    mz.stroke(Path([(212, 206, 212, 206, 216, 222), (256, 210, 244, 226, 268, 226), (300, 206, 296, 222, 300, 206)], False), cream.dark, 8)
    nose = spline((256, 172), (284, 178), (278, 196), (256, 206), (234, 196), (228, 178))
    mz.fill(nose, "#2a1512")
    mz.fill(ell(247, 182, 9, 4.6), "#ffffff", o=75)
    mz.stroke(poly((256, 204), (256, 214), closed=False), cream.dark, 7)
    col = t.layer("collar", root)
    band = join(arc(256, 250, 84, 24, 162, 18, 6), arc(256, 270, 84, 24, 18, 162, 6))
    part(col, band, enamel("#e0222f"), w=5, edge=3, ang=20)
    tag = t.layer("tag", root, pivot=(256, 288), r=B(lambda f: 11 * math.sin(TAU * 5 * f / END), 2))
    heart = Path([(256, 350, 240, 336, 272, 336), (290, 306, 290, 322, 290, 290), (256, 304, 262, 288, 250, 288), (222, 306, 222, 290, 222, 322)])
    part(tag, heart, GOLD, w=5, edge=4)
    tag.fill(heart.scale(0.65, c=(256, 319)), lin((242, 306), (254, 332), "#ff799a", "#e41636"))
    tag.fill(ell(245, 308, 6, 4, -26), "#ffffff", o=82)
    tag.stroke(ell(256, 290, 7), GOLD.dark, 8)
    tag.stroke(ell(256, 290, 7), GOLD.fill[1], 3)
    for i, (x, t0) in enumerate(((392, 10), (120, 66), (410, 112))):
        def love(g):
            p = Path([(0, 14, -8, 6, 8, 6), (17, -8, 17, 0, 17, -16), (0, -9, 3, -17, -3, -17), (-17, -8, -17, -16, -17, 0)])
            g.stroke(p, "#8a1230", 10)
            g.fill(p, lin((-14, -14), (14, 12), "#ff9ab0", "#ff4d6d", "#d81f4a"))
        mote(t, [(x, 210), (x + 10, 170), (x - 8, 130), (x + 6, 88)], t0, t0 + 62, shape=love)
    spark(t, 196, 106, 8, 38, parent=hd)
    spark(t, 290, 322, 84, 34, parent=root)
    spark(t, 330, 220, 130, 36, parent=hd)


@trophy("full_moon", fit=(0.96, (256, 490)))
def wolf(t):
    t.poster = 92                     # at the top of its howl
    c, R = (256, 220), 194
    halo = t.layer("halo", pivot=c, s=B(lambda f: (100 + sway(3, 2)(f),) * 2, 6))
    glow(halo, c, 254, "#ffe9a8", 0.6)
    mo = t.layer("moon")
    moon = ell(*c, R)
    stone = Mat(["#8a7430", "#b39a4c", "#8a7430"], ["#fffbe4", "#ffefb0", "#e8c76a"], "#ffffff", "#b08a34")
    mo.stroke(moon, stone.dark, 16)
    mo.fill(moon, rad((200, 160), 300, (0, "#fffef2"), (0.45, "#ffefb4"), (0.85, "#eccb72"), (1, "#d3a94a")))
    for x, y, r in ((150, 150, 30), (330, 120, 22), (120, 250, 18), (352, 210, 34), (220, 90, 15), (290, 300, 24), (180, 320, 20), (400, 284, 14)):
        mo.fill(ell(x, y, r, r * 0.94), "#d9b860", o=55)
        mo.stroke(arc(x, y, r, r * 0.94, 20, 170, 4), "#fffbe0", 4, o=80)
    mo.stroke(moon, lin((120, 80), (400, 380), *stone.line), 7)
    mo.stroke(arc(*c, R - 12, R - 12, 186, 268, 5), "#ffffff", 8, o=85)
    for i, (y, w, dx, ph) in enumerate(((152, 108, 16, 0.0), (300, 170, -30, 0.4))):
        g = t.layer("cloud", pivot=(256, y), d=B(lambda f, dx=dx, ph=ph: (dx * math.sin(TAU * (f / END + ph)) + (120 if dx > 0 else -130), 0), 5))
        p = spline((256-w*0.58, y+5, 0), (256-w*0.31, y-7), (250, y-26), (271, y-15),
                   (256+w*0.3, y-12), (256+w*0.57, y+5, 0), (266, y+13))
        g.fill(p, lin((246, y-28), (258, y+12), "#f1ecff", "#b0c1ec", "#758ac9"))
        g.stroke(poly((256 - w * 0.36, y - 3), (256 + w * 0.2, y - 3), closed=False), "#a9b9ee", 4, o=70)
    rock = Mat(["#141a30", "#2c365a", "#141a30"], ["#6a78a8", "#414d78", "#262f52"], "#b4c4f4", "#10152a")
    cl = t.layer("rock")
    crag = spline((64, 488, 0), (78, 440, 0), (124, 424, 0), (150, 396, 0), (214, 388), (308, 384), (366, 392, 0), (392, 424, 0), (440, 442, 0), (452, 488, 0), k=0.3)
    part(cl, crag, rock, w=7, edge=7, ang=70)
    for q in (poly((150, 398), (176, 430), (160, 466), closed=False), poly((300, 388), (286, 424), (312, 452), closed=False), poly((392, 426), (372, 448), closed=False)):
        cl.stroke(q, rock.dark, 6, o=80)
    # It sits, lifts its muzzle and howls; the chest fills first.
    howl = (lambda f: smooth((f - 22) / 22) * (1 - smooth((f - 122) / 26)))
    call = (lambda f: smooth((f - 44) / 8) * (1 - smooth((f - 116) / 8)))
    shiver = (lambda f: call(f) * math.sin(TAU * f / 6))
    fur = Mat(["#121728", "#2a3350", "#121728"], ["#8b9ac8", "#55628e", "#323c62"], "#dbe5ff", "#151b32")
    root = t.null("wolf", pivot=(250, 396), s=B(lambda f: (100 + 1.5 * howl(f), 100 + 1.5 * howl(f)), 4))
    tl = t.layer("tail", root, pivot=(180, 378), r=B(lambda f: 5 * math.sin(TAU * 2 * f / END), 4))
    part(tl, spline((208, 356), (160, 340), (112, 356), (84, 398, 0), (136, 404), (200, 396)), fur, w=6, edge=6)
    b = t.layer("body", root)
    bd = spline((246, 206), (296, 214), (318, 262), (310, 330), (316, 394, 0), (182, 396, 0), (164, 352), (180, 296), (214, 250))
    part(b, bd, fur, w=7, edge=8)
    haunch = spline((206, 310), (244, 326), (250, 370), (262, 396, 0), (178, 396, 0), (166, 350))
    part(b, haunch, fur, w=6, edge=6)
    b.fill(spline((251, 233), (277, 218), (294, 244), (288, 277), (278, 302, 0),
                  (265, 285), (263, 307, 0), (252, 283), (234, 291, 0)),
           lin((253, 232), (271, 290), "#c3d6fd", "#788dc9"))
    leg = spline((276, 296), (312, 290), (314, 350), (330, 396, 0), (272, 396, 0), (278, 350))
    part(b, leg, fur, w=6, edge=5)
    b.fill(spline((300, 222), (322, 262), (314, 316, 0), (300, 296), (290, 306, 0), (282, 262), (276, 230)), "#c9d6fb", o=85)
    hd = t.null("head", root, pivot=(268, 218), r=B(lambda f: 6 - 46 * howl(f) + 1.4 * shiver(f) + 1.5 * math.sin(TAU * 2 * f / END) * (1 - howl(f)), 2))
    h = t.layer("head", hd)
    far_ear = spline((262, 150, 0), (270, 88, 0), (300, 138, 0), k=0.2)
    part(h, far_ear, fur, w=5, edge=4)
    jaw = h.group(pivot=(312, 196), r=B(lambda f: 15 * call(f) + 1.5 * shiver(f), 2))
    part(jaw, spline((290, 202), (340, 196), (378, 198), (372, 212), (330, 224), (292, 226)), fur, w=5, edge=4)
    skull = spline((226, 196), (238, 152), (282, 134), (322, 148), (352, 170), (394, 176), (400, 190), (380, 202), (326, 208), (296, 236), (250, 252), (218, 236))
    part(h, skull, fur, w=7, edge=7)
    h.fill(spline((330, 182), (392, 182), (378, 198), (326, 204), (290, 232), (262, 240), (292, 206)), "#c9d6fb", o=85)
    part(h, spline((232, 162, 0), (226, 92, 0), (272, 138, 0), k=0.2), fur, w=6, edge=5)
    h.fill(poly((240, 146), (236, 112), (258, 136), r=3), "#c98ab0", o=80)
    h.fill(ell(396, 178, 11, 9), "#0d1120")
    h.fill(ell(392, 174, 3.6), "#ffffff", o=85)
    e = h.group(pivot=(322, 172), s=B(lambda f: (100, 100 - 88 * smooth((f - 30) / 12) * (1 - smooth((f - 126) / 12))), 3))
    e.fill(ell(322, 172, 12, 11), "#0d1120")
    e.fill(ell(322, 171, 8.4), "#ffd23f")
    e.fill(ell(324, 171, 4, 6), "#0d1120")
    for s, y in ((0, 230), (1, 252)):
        h.stroke(spline((214 + s * 12, y), (232 + s * 8, y + 14), (246 + s * 8, y + 8), closed=False), fur.dark, 6, o=75)
    # The howl goes up in rings.
    for i, t0 in enumerate((50, 68, 86, 104)):
        l = t.layer("howl", pivot=(352, 92), ip=t0, op=t0 + 42, d=K((t0, (0, 20), "out"), (t0 + 42, (30, -20))), s=K((t0, (24, 24), "out"), (t0 + 42, (112, 112))), o=K((t0, 0, "out"), (t0 + 8, 95, "in"), (t0 + 42, 0)))
        l.stroke(arc(352, 92, 58, 58, -98, 8, 4), "#5b6fb8", 15, o=85)
        l.stroke(arc(352, 92, 58, 58, -98, 8, 4), "#ffffff", 8)
    spark(t, 122, 120, 8, 40)
    spark(t, 168, 226, 80, 32)
    spark(t, 400, 330, 134, 36)
