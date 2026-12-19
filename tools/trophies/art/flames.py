"""Days in a row: 7, 30, 100, 365. One fire, carried higher: a candle, a torch, a bowl, a sun."""
from art import trophy
from parts import *  # noqa: F403


def embers(t, parent, cx, y, n, spread_, rise, colours=("#ffd23f", "#ff8a1e", "#fff3b8"), lean=0.0, r=6):
    for i in range(n):
        t0 = round(i * (END - 60) / max(n - 1, 1))
        x = cx + spread_ * math.sin(i * 2.4)
        pts = [(x + lean * k * 60 + 14 * math.sin(k * 5 + i), y - rise * k * (0.8 + 0.3 * math.sin(i * 1.3))) for k in (0, 0.25, 0.5, 0.75, 1)]
        mote(t, pts, t0, t0 + 56, r * (0.7 + 0.3 * (i % 3)), colours[i % len(colours)], parent)


@trophy("streak_7", fit=(0.95, (256, 490)))
def candle(t):
    ground(t, y=470, r=160)
    wax = Mat(["#8a5a34", "#b98655", "#8a5a34"], ["#fffaf0", "#fbe8cb", "#e8c193"], "#ffffff", "#c08a52")
    sq = B(lambda f: (100 + wave(1.2, 2)(f), 100 - wave(1.2, 2)(f)), 6)
    root = t.null("root", pivot=(256, 466), s=sq)
    h = t.layer("holder back", root)
    ringc = spline((346, 420), (398, 372), (452, 382), (458, 428), (412, 448), (366, 440), closed=False)
    h.stroke(ringc, BRONZE.dark, 35)
    h.stroke(ringc, lin((346, 370), (458, 448), *BRONZE.fill), 19)
    h.stroke(ringc.move(-2, -4), BRONZE.hi, 4, o=80)
    dish = join(arc(256, 408, 140, 34, 180, 0, 6).reverse().reverse(), spline((396, 408, 0), (372, 444), (330, 462, 0), closed=False),
                arc(256, 462, 74, 14, 0, 180, 6), spline((182, 462, 0), (140, 444), (116, 408, 0), closed=False))
    h.stroke(dish, BRONZE.dark, 16)
    h.fill(dish, lin((116, 400), (396, 430), *round_bands(BRONZE)))
    rim = ell(256, 408, 140, 34)
    h.fill(rim, lin((130, 380), (390, 440), *BRONZE.fill[::-1]))
    h.stroke(rim, BRONZE.dark, 6)
    h.fill(ell(256, 412, 116, 25), lin((140, 390), (372, 436), "#6b2f12", "#94501f", "#c98350"))
    h.stroke(arc(256, 408, 131, 29, 12, 168, 6), BRONZE.hi, 5, o=90)
    glow(h, (256, 400), 130, "#ffb347", 0.4)
    cup = join(arc(256, 384, 62, 15, 180, 0, 6).reverse().reverse(), arc(256, 412, 56, 14, 0, 180, 6))
    h.stroke(cup, BRONZE.dark, 15)
    h.fill(cup, lin((194, 380), (318, 400), *round_bands(BRONZE)))
    c = t.layer("candle", root)
    b = join(Path([(206, 196) * 3], False), spline((206, 196), (230, 178), (262, 190), (290, 172), (308, 192), closed=False),
             Path([(308, 384) * 3], False), arc(257, 384, 51, 12, 0, 180, 4))
    c.stroke(b, wax.dark, 15)
    c.fill(b, lin((206, 200), (308, 210), "#e9c79b", "#fff8ea", "#fffdf8", "#fbe4c2", "#e2b582"))
    c.fill(b, lin((256, 176), (256, 396), (0, "#ffc25a", 0.75), (0.35, "#ffc25a", 0), (0.7, "#a8622a", 0), (1, "#a8622a", 0.45)))
    melt = c.group(pivot=(238, 191), s=K((0, (100, 84)), (88, (100, 124)), (150, (100, 84))))
    p = spline((212, 195), (236, 183), (263, 193), (283, 181), (298, 187), (281, 219),
               (262, 210), (250, 235), (245, 286), (229, 282), (226, 225))
    melt.stroke(p, "#d18a42", 7)
    melt.fill(p, lin((240, 182), (241, 278), "#ffd572", "#fff0c7", "#ffe7a4"))
    melt.stroke(spline((239, 230), (236, 256), (237, 273), closed=False), "#ffffff", 6)
    # Seven points of light travel down a band of translucent wax.
    c.fill(rrect(265, 222, 34, 153, 14), lin((267, 222), (293, 222), "#cc6140", "#f89037", "#b45129"))
    for i in range(7):
        y = 236 + i * 21
        lit_ = B(lambda f, i=i: mix("#ffdaa0", "#fffbb0", smooth((f - 12 - i * 12) / 8) * (1 - smooth((f - 130) / 30))), 4)
        c.fill(spark_path(10, 0.46).move(282, y), lit_)
        glow(c, (282, y), 22, "#ff7b12", 0.95, opacity=K((10+i*12, 0), (21+i*12, 100), (53+i*12, 0)))
    for p in (spline((206, 200), (206, 262), (213, 276), (222, 262), (224, 214), closed=False),):
        c.stroke(p, wax.dark, 5, o=45)
    drip = spline((292, 186, 0), (312, 190), (322, 214), (320, 262), (311, 274), (302, 262), (300, 216))
    c.stroke(drip, wax.dark, 13)
    c.fill(drip, lin((296, 180), (322, 270), "#ffffff", "#fdebcf", "#e8c193"))
    c.stroke(poly((310, 206), (311, 246), closed=False), "#ffffff", 5, o=85)
    c.stroke(poly((219, 214), (219, 350), closed=False), "#ffffff", 8, o=70)
    c.stroke(b, lin((206, 180), (308, 390), *wax.line), 7)
    c.stroke(spline((256, 190), (258, 172), (254, 156), closed=False), "#3a1d10", 9)
    # A small ruby on the saucer and two clusters of star anise.
    for s in (-1, 1):
        for i in range(2):
            x, y = 256 + s*(86 - 29*i), 395 + i*23
            pod = star(x, y, 23-i*5, 11-i*3, 6, rot=-73+s*13, round_out=4)
            body(h, pod, enamel("#a94629"), w=5, edge=2)
            h.fill(ell(x, y, 7-i), "#ffb64f")
    jewel(c, 256, 455, 16, "#e53443", BRONZE)
    f = t.layer("flame", root)
    flame(f, 256, 168, 78, 142, seed=0.1)
    embers(t, root, 256, 70, 4, 22, 54)
    spark(t, 146, 396, 18, 34, parent=root)
    spark(t, 420, 388, 96, 36, parent=root)


@trophy("streak_30")
def torch(t):
    run = (lambda f: abs(math.sin(TAU * 2 * f / END)))
    root = t.null("root", pivot=(256, 400), r=B(lambda f: 20 + 4.5 * math.sin(TAU * 2 * f / END), 4),
                  d=B(lambda f: (-14 + 6 * math.sin(TAU * 2 * f / END), -12 * run(f) + 14), 3))
    for i, (x, y, w) in enumerate(((60, 250, 78), (30, 330, 104), (78, 404, 66), (44, 178, 60))):
        # Speed: the air it runs through.
        t0 = (i * 41) % 120
        s = t.layer("wind", pivot=(0, 0), ip=t0, op=t0 + 50, d=K((t0, (150, 0), "soft"), (t0 + 50, (-16, 0))), o=K((t0, 0, "out"), (t0 + 14, 90, "in"), (t0 + 50, 0)))
        s.stroke(poly((x, y), (x + w, y), closed=False), "#cfe0f5", 8)
    f = t.layer("flame", root)
    e = ell(256, 196, 78, 17)
    f.stroke(e, SILVER.dark, 16)
    f.fill(e, lin((178, 190), (334, 204), "#5a1c06", "#c4570f", "#ffb13a", "#8a3208"))
    flame(f, 292, 203, 86, 126, seed=0.5, lean=22, step=5, halo=False, cycles=3)
    flame(f, 237, 209, 135, 174, seed=0.3, lean=-48, step=4, cycles=4)
    embers(t, root, 226, 96, 6, 40, 84, lean=-0.9, r=7)
    l = t.layer("torch", root)
    body_ = lathe(256, [(30, 258, 0), (27, 330), (20, 420), (14, 468, 0)], 0.3, top=False)
    l.stroke(body_, SILVER.dark, 16)
    l.fill(body_, lin((226, 250), (286, 262), *round_bands(SILVER)))
    for i in range(6):
        y = 312 + i * 22
        w = 27 - i * 2.2
        l.stroke(spline((256 - w, y + 8), (256, y + 4), (256 + w, y - 10), closed=False), "#2f55c4", 12)
        l.stroke(spline((256 - w, y + 5), (256, y + 1), (256 + w, y - 13), closed=False), "#86b4ff", 3.4, o=90)
    l.stroke(body_, lin((226, 250), (286, 470), *SILVER.line), 8)
    knob = ell(256, 474, 21, 15)
    l.stroke(knob, SILVER.dark, 15)
    body(l, knob, SILVER, w=5, edge=3)
    bowl_ = join(arc(256, 196, 78, 17, 180, 0, 6), spline((334, 196, 0), (330, 222), (308, 250), (290, 268, 0), closed=False),
                 arc(256, 268, 34, 7, 0, 180, 4), spline((222, 268, 0), (204, 250), (182, 222), (178, 196, 0), closed=False))
    l.stroke(bowl_, SILVER.dark, 16)
    l.fill(bowl_, lin((178, 190), (334, 210), *round_bands(SILVER)))
    l.fill(bowl_, lin((256, 190), (256, 276), (0, "#ffb347", 0.35), (0.5, "#ffffff", 0), (1, "#27324c", 0.5)))
    mouth_ = arc(256, 196, 78, 17, 0, 180, 6)
    l.stroke(mouth_, SILVER.dark, 23)
    l.stroke(mouth_, lin((178, 196), (334, 200), *SILVER.fill), 10)
    l.stroke(mouth_.move(0, -2), "#ffffff", 3, o=90)
    for s in (-1, 1):
        for i in range(3):
            feather = leaf(256 + s*42, 244-i*10, s*(55+i*10), 98-18*i, 25)
            body(l, feather, SILVER, w=6, edge=4)
    jewel(l, 256, 239, 27, "#1764df", SILVER)
    star_ = star(256, 238, 21, 10, 5, round_out=2)
    l.stroke(star_, GOLD.dark, 9)
    l.fill(star_, lin((240, 222), (272, 254), *GOLD.fill[:6]))
    for a, b in ((16, 54), (106, 146)):
        shine(l, body_, body_.bbox(), a, b, 0.8)
    spark(t, 196, 216, 8, 36, parent=root)
    spark(t, 282, 372, 100, 34, parent=root)


@trophy("streak_100", fit=(0.95, (256, 490)))
def brazier(t):
    ground(t, y=484, r=150)
    halo = t.layer("halo", pivot=(256, 190), s=B(lambda f: (100 + 6 * math.sin(TAU * 3 * f / END),) * 2, 5))
    glow(halo, (256, 190), 206, "#ff9a2a", 0.55)
    back = t.layer("legs")
    for side in (-1, 1):
        leg = spline((256 + side * 96, 330), (256 + side * 118, 400), (256 + side * 94, 440), (256 + side * 116, 474), closed=False)
        back.stroke(leg, GOLD.dark, 35)
        back.stroke(leg, lin((140, 330), (372, 474), *GOLD.fill), 19)
        back.stroke(leg.move(-4, -2), GOLD.hi, 4, o=85)
        foot_ = ell(256 + side * 118, 474, 24, 14)
        back.stroke(foot_, GOLD.dark, 14)
        body(back, foot_, GOLD, w=5, edge=3)
    mid = poly((240, 340), (272, 340), (266, 470), (246, 470), r=5)
    back.stroke(mid, GOLD.dark, 14)
    body(back, mid, GOLD, ang=10, w=5, edge=4)
    cross = arc(256, 408, 92, 18, 8, 172, 5)
    back.stroke(cross, GOLD.dark, 23)
    back.stroke(cross, lin((164, 408), (348, 426), *GOLD.fill[:6]), 9)
    inn = t.layer("inside")
    e = ell(256, 250, 158, 38)
    inn.stroke(e, GOLD.dark, 16)
    inn.fill(e, lin((98, 220), (414, 290), "#7a2c06", "#c4570f", "#ffb13a", "#c4570f", "#6a2404"))
    for s in (-1, 1):
        grip = ell(256 + 162*s, 274, 33, 39)
        inn.stroke(grip, GOLD.dark, 25)
        inn.stroke(grip, lin((0, 237), (0, 306), *GOLD.fill), 12)
        jewel(inn, 256 + 188*s, 291, 12, "#ff203c")
    side_ = t.layer("side flames")
    flame(side_, 176, 262, 104, 138, seed=0.55, lean=-8, halo=False, cycles=3)
    flame(side_, 338, 262, 104, 146, seed=0.15, lean=8, halo=False, cycles=3)
    main = t.layer("flame", pivot=(256, 272), s=K((0, (100, 100)), (35, (109, 67)),
                   (54, (89, 101)), (81, (105, 93)), (117, (100, 100))))
    flame(main, 256, 272, 172, 236, seed=0.0, halo=False, cycles=3)
    embers(t, None, 256, 110, 8, 92, 100, r=8)
    l = t.layer("bowl")
    b = join(arc(256, 250, 158, 38, 180, 0, 6).reverse().reverse(), spline((414, 250, 0), (392, 306), (330, 350), (290, 362, 0), closed=False),
             arc(256, 362, 34, 8, 0, 180, 4), spline((222, 362, 0), (182, 350), (120, 306), (98, 250, 0), closed=False))
    l.stroke(b, GOLD.dark, 16)
    l.fill(b, lin((98, 250), (414, 280), *round_bands(GOLD)))
    l.fill(b, lin((256, 260), (256, 366), (0, "#fff3b8", 0.3), (0.4, "#a85204", 0), (1, "#7a3204", 0.65)))
    for i in range(-3, 4):
        x = 256 + i * 40
        yy = 300 + 34 * math.sqrt(max(0, 1 - (i / 4.2) ** 2)) - 14
        g = star(x, yy - 4, 14 - abs(i), 7, 4, round_out=2)
        l.stroke(g, GOLD.dark, 8)
        l.fill(g, "#ff4d3d" if i % 2 else "#fff6cf")
    rimb = join(arc(256, 250, 162, 40, 0, 180, 8), arc(256, 270, 158, 39, 180, 0, 8))
    l.stroke(rimb, GOLD.dark, 14)
    l.fill(rimb, lin((94, 250), (418, 300), *round_bands(GOLD)))
    l.stroke(arc(256, 254, 157, 39, 12, 168, 8), GOLD.hi, 4, o=95)
    for a, c in ((14, 58), (110, 154)):
        shine(l, b, b.bbox(), a, c, 0.75)
    plate = rrect(206, 328, 100, 40, 12)
    l.stroke(plate, GOLD.dark, 14)
    body(l, plate, GOLD, w=5, edge=3)
    l.fill(text("100", FONT, 30, 255, 349, 0), GOLD.dark)
    spark(t, 122, 264, 6, 42)
    spark(t, 386, 290, 70, 38)
    spark(t, 300, 338, 128, 34)


@trophy("streak_365")
def year(t):
    """The fire has become a sun; the earth goes round it once, which is a year."""
    c = (256, 218)
    ground(t, y=486, r=124)
    base = t.layer("stand")
    plinth(base, 256, 446, 168, 22, PLAT, r=12)
    st = lathe(256, [(13, 380, 0), (24, 398), (12, 418), (44, 446, 0)], 0.2)
    base.stroke(st, PLAT.dark, 16)
    base.fill(st, lin((212, 400), (300, 410), *round_bands(PLAT)))
    tilt = t.null("tilt", pivot=c, r=B(lambda f: -18 + 3 * math.sin(TAU * f / END), 6))
    rx, ry = 196, 60
    far = t.layer("orbit back", tilt)

    def hoop(g, a0, a1, rx, ry, mat, w=15, rot=0.0):
        p = arc(*c, rx, ry, a0, a1, 10)
        p = p.rot(rot, c) if rot else p
        g.stroke(p, mat.dark, w + 15)
        g.stroke(p, lin((60, 120), (452, 320), *mat.fill), w)
        g.stroke(p.move(-1, -w * 0.25), mat.hi, w * 0.24, o=85)
    hoop(far, 180, 360, rx, ry, PLAT)
    for i in range(12):
        a = math.radians(30 * i)
        if math.sin(a) < -0.01:
            x, y = c[0] + rx * math.cos(a), c[1] + ry * math.sin(a)
            far.fill(ell(x, y, 8.5), PLAT.dark)
            far.fill(ell(x, y, 5), "#8be4ff")
    frame_ = t.layer("meridian", pivot=c)
    ring_ = ell(*c, 160)
    frame_.stroke(ring_, PLAT.dark, 31)
    frame_.stroke(ring_, lin((100, 60), (412, 380), *PLAT.fill), 16)
    frame_.stroke(ell(c[0] - 1, c[1] - 2, 164), lin((100, 60), (380, 360), (0, "#ffffff", 1), (0.6, "#ffffff", 0.1)), 4)
    for i in range(24):
        a = TAU * i / 24
        r0, r1 = 153, 160 if i % 2 else 166
        frame_.stroke(poly((c[0] + r0 * math.cos(a), c[1] + r0 * math.sin(a)), (c[0] + r1 * math.cos(a), c[1] + r1 * math.sin(a)), closed=False), PLAT.dark, 3.4, o=70)
    cap = ell(256, 56, 15)
    frame_.stroke(cap, PLAT.dark, 14)
    body(frame_, cap, PLAT, w=5, edge=3)

    def ang(f):
        return math.radians(128 + 360 * f / END)

    def earth(name, front):
        g = t.layer(name, tilt, pivot=(0, 0), d=B(lambda f: (c[0] + rx * math.cos(ang(f)), c[1] + ry * math.sin(ang(f))), 3),
                    s=B(lambda f: (100 * (1 + 0.24 * math.sin(ang(f))),) * 2, 4), r=B(lambda f: 18 - 3 * math.sin(TAU * f / END), 6),
                    o=B(lambda f: 100 if (math.sin(ang(f)) >= 0) == front else 0, 1))
        e = ell(0, 0, 31)
        g.stroke(e, "#12307a", 15)
        g.fill(e, rad((-10, -12), 50, (0, "#c4f1ff"), (0.35, "#43b1ff"), (1, "#1546b8")))
        land = g.group()
        for p in (spline((-24, -8), (-12, -22), (2, -16), (-4, -4), (-12, 4)), spline((6, 2), (20, -4), (22, 10), (10, 20), (4, 12)), spline((-14, 14), (-4, 12), (-2, 22), (-10, 22))):
            land.fill(p, "#4fd07a")
        g.stroke(arc(0, 0, 24, 24, 190, 262, 3), "#ffffff", 5, o=90)
        return g
    earth("earth far", False)
    # Seven long tongues: a seventh of a turn looks the same again, so the loop closes.
    sun = t.layer("sun", pivot=c, r=B(lambda f: 360 / 7 * f / END, 6))
    glow(sun, c, 190, "#4fa8ff", 0.7)

    def corona(f, k=1.0, ph=0.0, n=14):
        """Tongues of fire round the sun, a long one and a short one in turn, leaning as it turns."""
        pts = []
        for i in range(n * 2):
            a = TAU * i / (n * 2)
            far = 118 if i % 4 == 0 else 100
            r = (far + 7 * math.sin(TAU * 3 * f / END + i * 2.1 + ph) if i % 2 == 0 else 76) * k
            a += 0.10 if i % 2 == 0 else 0
            pts.append((c[0] + r * math.cos(a), c[1] + r * math.sin(a), 5 if i % 2 == 0 else 9))
        return poly(*pts)
    m = Morph(corona, 5)
    sun.stroke(m, BLUE_FIRE[0], 16)
    sun.fill(m, rad(c, 112, (0.45, "#8be4ff"), (0.75, "#4f9dff"), (1, "#3f63ff")))
    sun.fill(Morph(lambda f: corona(f, 0.83, 1.4), 5), rad(c, 92, (0.5, "#ffffff"), (1, "#a6ecff")), o=70)
    heart = t.layer("heart", pivot=c, s=B(lambda f: (100 + 3 * math.sin(TAU * 2 * f / END),) * 2, 6))
    for i in range(7):
        a = i * TAU / 7
        jewel(sun, 256+92*math.cos(a+0.1), 218+92*math.sin(a+0.1), 8, "#61e5ff", PLAT)
    k = ell(*c, 60)
    heart.stroke(k, "#3f7bff", 8, o=70)
    heart.fill(k, rad((240, 198), 84, (0, "#ffffff"), (0.45, "#dcf8ff"), (1, "#7fcfff")))
    heart.fill(text("365", FONT, 48, 255, 219, -2), "#2034b5")
    near = t.layer("orbit front", tilt)
    hoop(near, 0, 180, rx, ry, PLAT)
    for i in range(12):
        a = math.radians(30 * i)
        if math.sin(a) >= -0.01:
            x, y = c[0] + rx * math.cos(a), c[1] + ry * math.sin(a)
            near.fill(ell(x, y, 9.5), PLAT.dark)
            near.fill(ell(x, y, 6), B(lambda f, i=i: mix("#5a6fc0", "#b8f6ff", max(0.0, math.cos(ang(f) - math.radians(30 * i))) ** 6), 5))
    earth("earth near", True)
    spark(t, 148, 106, 0, 44)
    spark(t, 382, 138, 52, 38)
    spark(t, 330, 366, 92, 36)
    spark(t, 196, 440, 132, 36)
