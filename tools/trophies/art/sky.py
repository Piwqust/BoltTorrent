"""Uploaded in all: 100 GB, 1 TB, 10 TB. Higher each time: a balloon, a rocket, a planet of gold."""
from art import trophy
from parts import *  # noqa: F403


def cloud(t, x, y, k, dx, colour="#dfe9f7", parent=None, o=100, phase=0.0):
    """A small cloud that drifts there and back."""
    l = t.layer("cloud", parent, pivot=(x, y), d=B(lambda f: (dx * math.sin(TAU * (f / END + phase)), 3 * math.sin(TAU * (2 * f / END + phase))), 6),
                s=(100 * k, 100 * k), o=o)
    p = spline((x - 62, y + 18, 0), (x - 70, y - 2), (x - 46, y - 18), (x - 28, y - 40), (x + 6, y - 44), (x + 28, y - 22),
               (x + 56, y - 22), (x + 70, y + 2), (x + 60, y + 18, 0))
    l.stroke(p, tone(colour, -0.32, 2.4), 8 / k)
    l.fill(p, lin((x, y - 44), (x, y + 18), "#ffffff", colour, tone(colour, -0.1, 1.6)))
    l.stroke(spline((x - 34, y - 12), (x - 18, y - 30), (x + 4, y - 33), closed=False), "#ffffff", 5, o=95)
    return l


@trophy("up_100g")
def balloon(t):
    top, neck = 34, 334
    prof = [(0, top), (74, 52), (124, 96), (146, 160), (130, 226), (86, 286), (38, neck)]
    float_ = t.null("float", pivot=(256, 250), d=B(lambda f: (6 * math.sin(TAU * f / END), -11 * math.sin(TAU * f / END + 0.6) + 6), 6),
                    r=B(wave(2.6, 1, 0.2), 6))
    cloud(t, 92, 214, 0.72, 14, phase=0.1)
    basket = t.layer("basket", float_, pivot=(256, neck), r=B(wave(3.4, 1, 0.42), 6))
    wicker = enamel("#a9672f")
    for x0, x1 in ((222, 226), (290, 286), (244, 246), (268, 266)):
        basket.stroke(poly((x0, neck), (x1, 400), closed=False), "#5b2a0c", 7)
        basket.stroke(poly((x0, neck), (x1, 400), closed=False), "#e2a76c", 2.6)
    flame(basket, 256, 384, 30, 46, seed=0.2, line=5, halo=False)
    box = poly((212, 396), (300, 396), (292, 462), (220, 462), r=12)
    body(basket, box, wicker, w=8)
    for y in (418, 440):
        basket.stroke(poly((219, y), (293, y), closed=False), wicker.dark, 4, o=65)
    for x in (236, 256, 276):
        basket.stroke(poly((x, 408), (x * 0.9 + 25.6, 454), closed=False), wicker.dark, 4, o=65)
    body(basket, rrect(204, 390, 104, 18, 9), BRONZE, w=8, edge=3)

    env = t.layer("envelope", float_, pivot=(256, 190), s=B(lambda f: (100 + wave(1.3, 2)(f), 100 - wave(1.3, 2)(f)), 6))
    ys = [p[1] for p in prof]

    def meridian(a):
        s = math.sin(math.radians(a))
        return [(256 + r * s, y + (16 * math.cos(math.radians(a)) if i == len(ys) - 1 else 0)) for i, (r, y) in enumerate(prof)]
    full = spline(*meridian(90)[1:], *reversed(meridian(-90)[1:]), (256, top))
    env.stroke(full, "#5a1f0a", 16)
    env.fill(full, "#eb6939")
    n, colours = 12, ("#fc4635", "#fff3c9")
    for i in range(n):
        def gore(f, i=i):
            mid = (360 * (i + 0.5) / n + 60 * f / END + 180) % 360 - 180
            a0, a1 = clamp(mid - 15, -90, 90), clamp(mid + 15, -90, 90)
            # Keep both ends at the neck even when the gore is seen edge-on.
            # join() normally welds coincident ends, which shifted the next vertex
            # by a full panel when the second meridian came back into view.
            left = spline(*meridian(a0), closed=False).pts
            right = spline(*meridian(a1), closed=False).reverse().pts
            pole = (*left[0][:2], *right[-1][2:4], *left[0][4:])
            return Path([pole, *left[1:], *right[:-1]])

        def seen(f, i=i):
            mid = (360 * (i + 0.5) / n + 60 * f / END + 180) % 360 - 180
            return 100 if abs(mid) < 105 else 0
        m, c = Morph(gore, 6), colours[i % 2]
        env.fill(m, lin((110, 120), (402, 240), tone(c, 0.05), c, tone(c, -0.13, 1.1, -8)), o=B(seen, 6))
        env.stroke(m, "#8a3a12", 3, o=B(lambda f, s=seen: s(f) * 0.55, 6))
    # A scalloped apron and gold fastenings around the equator.
    apron = spline((114, 186, 0), (180, 214), (256, 221), (332, 214), (398, 186, 0),
                   (384, 218), (340, 244), (315, 238, 0), (256, 265), (197, 238, 0),
                   (172, 244), (128, 218))
    body(env, apron, enamel("#108ab2"), w=7, edge=4)
    env.stroke(spline((118, 191), (180, 218), (256, 226), (332, 218), (394, 191), closed=False), "#ffd465", 7)
    for x, y in ((197, 231), (315, 231), (256, 250)):
        jewel(env, x, y, 10, "#ff6539")
    env.fill(full, lin((120, 60), (400, 300), (0, "#ffffff", 0.45), (0.35, "#ffffff", 0), (0.55, "#7a2408", 0), (1, "#5a1406", 0.6)))
    env.fill(ell(196, 112, 30, 46, 28), rad((196, 112), 46, (0, "#ffffff", 0.95), (0.5, "#ffffff", 0.5), (1, "#ffffff", 0)))
    env.stroke(full, lin((110, 40), (400, 330), "#8f3812", "#6a240b", "#4c1606"), 8)
    skirt = join(arc(256, neck, 38, 14, 180, 0, 4), arc(256, neck + 22, 30, 11, 0, 180, 4))
    body(env, skirt, BRONZE, ang=0, w=8, edge=3)
    cloud(t, 420, 372, 0.9, -18, phase=0.35)
    spark(t, 168, 84, 14, 38, parent=float_)
    spark(t, 352, 250, 96, 30, parent=float_)


def rocket_flame(g, x, y, w, h, step=4):
    def at(f, k=1.0, seed=0.0):
        p = flame_path(0, 0, w * k, h * k, f, seed, 0, 1.0, 5)
        long = 1 + 0.12 * math.sin(TAU * (9 * f / END + seed)) * 1.0
        return p.map(lambda a, b: (x + a, y - b * long))
    m = Morph(lambda f: at(f), step)
    glow(g, (x, y + h * 0.35), h * 0.9, "#ff8a1e", 0.5)
    g.stroke(m, "#b3240a", 15)
    g.fill(m, lin((x, y), (x, y + h), "#ffd23f", "#ff8a1e", "#ff4a16"))
    g.fill(Morph(lambda f: at(f, 0.62, 0.2), step), lin((x, y), (x, y + h * 0.6), "#fff6c4", "#ffd23f"))
    g.fill(Morph(lambda f: at(f, 0.32, 0.5), step), "#ffffff")


@trophy("up_1t")
def rocket(t):
    tilt = 32
    back = t.layer("sky", pivot=(256, 256), r=tilt)
    for i, (x, l, t0, w) in enumerate(((120, 74, 0, 7), (398, 92, 22, 7), (70, 50, 46, 5), (446, 60, 70, 5), (152, 56, 92, 6), (366, 64, 112, 6), (100, 82, 128, 6))):
        # Streaks of the air it leaves behind.
        dur = 44
        # A line runs along a chord, fading before either end of it touches the edge.
        half = math.sqrt(246 ** 2 - (x - 256) ** 2)
        s = t.layer("streak", back, pivot=(0, 0), ip=t0, op=t0 + dur,
                    d=K((t0, (x, 256 - half), "lin"), (t0 + dur, (x, 256 + half - l))),
                    o=K((t0, 0), (t0 + 9, 100), (t0 + 33, 100), (t0 + dur, 0)))
        s.stroke(poly((0, 0), (0, l), closed=False), lin((0, 0), (0, l), (0, "#bfe0ff", 0), (0.3, "#bfe0ff", 0.9), (1, "#ffffff", 0.9)), w)
    y = keyed((0, 0), (22, 20, "soft"), (54, -34, "soft"), (86, 8), (120, -12), (150, 3), (END, 0))
    ship = t.null("ship", back, pivot=(256, 256),
                  d=B(lambda f: (1.6 * math.sin(TAU * 11 * f / END) * smooth(f / 10) * smooth((END - f) / 10), y(f)), 3),
                  r=B(lambda f: 2.4 * math.sin(TAU * 2 * f / END), 5),
                  s=B(lambda f: (100 - (y(f) - y(max(f - 4, 0))) * -0.55, 100 + (y(f) - y(max(f - 4, 0))) * -0.55), 4))
    f = t.layer("fire", ship, pivot=(256, 392))
    rocket_flame(f, 256, 384, 74, 128)
    red = enamel("#e8313d")
    l = t.layer("rocket", ship)
    fin = spline((190, 300, 0), (136, 350), (112, 432, 0), (164, 408), (206, 398, 0))
    for p in (fin, fin.mirror()):
        l.stroke(p, red.dark, 15)
        body(l, p, red, w=6, edge=5)
    noz = poly((216, 378), (296, 378), (306, 406), (206, 406), r=7)
    body(l, noz, enamel("#59657f"), ang=0, w=8, edge=4)
    hull = spline((256, 26, 0), (318, 110), (340, 220), (322, 320), (300, 384, 0), (212, 384, 0), (190, 320), (172, 220), (194, 110))
    l.stroke(hull, SILVER.dark, 15)
    l.fill(hull, lin((170, 200), (342, 222), "#8392ad", "#dfe7f1", "#ffffff", "#e9eff6", "#b6c3d6", "#8b9ab4", "#66748f", "#8897b1"))
    nose = t.layer("nose", ship)
    nose.clip(hull)
    cap = poly((120, 0), (392, 0), (392, 128), (120, 128))
    nose.fill(cap, lin((190, 60), (322, 74), "#b81526", "#ff5a5f", "#ff8f8c", "#f0323e", "#b3101f", "#8d0718"))
    nose.stroke(arc(256, 118, 90, 22, 0, 180, 4), SILVER.dark, 7)
    nose.stroke(arc(256, 126, 90, 22, 0, 180, 4), "#ffffff", 4, o=70)
    belly = svg("M160 186 Q182 325 360 282 L348 357 L160 357 Z")[0]
    nose.fill(belly, lin((180, 261), (342, 329), "#104fae", "#65daff", "#095acd", "#292482"))
    for yy in (304, 330):
        nose.stroke(arc(256, yy, 92, 18, 0, 180, 4), red.dark, 13)
        nose.stroke(arc(256, yy, 92, 18, 0, 180, 4), lin((180, 0), (332, 0), "#ff7a78", "#e8313d", "#9c0d1d"), 7)
    nose.stroke(hull.inset(8), lin((170, 80), (300, 300), (0, "#ffffff", 1), (0.5, "#ffffff", 0.25), (1, "#ffffff", 0)), 6)
    for a, b in ((30, 66), (120, 156)):
        shine(nose, hull, hull.bbox(), a, b, 0.7)
    win = t.layer("window", ship)
    win.stroke(hull, lin((172, 60), (340, 360), *SILVER.line), 8)
    c = (256, 206)
    # A recessed port, with a second parallax layer behind the glass.
    win = win.group(pivot=c, s=(128, 128))
    win.fill(ell(*c, 47), SILVER.dark)
    win.fill(ell(*c, 41), lin((222, 172), (292, 244), *GOLD.fill[:7]))
    win.fill(ell(*c, 32), GOLD.dark)
    win.fill(ell(*c, 28), rad((248, 194), 46, (0, "#8fe6ff"), (0.4, "#2f8cf0"), (1, "#102a8c")))
    for i, (x, sy) in enumerate(((250, 212), (263, 207), (269, 196))):
        star_ = win.group(pivot=(x, sy), d=B(lambda f: (6 * math.sin(TAU*f/END), 0), 5),
                          s=B(lambda f, i=i: (77 + 22 * math.cos(TAU * f / 45 + i * 2),) * 2, 4))
        star_.fill(spark_path(8 - i * 2).move(x, sy), "#d2ffff")
    win.stroke(arc(256, 206, 19, 19, 190, 262, 3), "#ffffff", 6, o=95)
    win.fill(ell(268, 220, 5), "#ffffff", o=70)
    win = t.layer("keel", ship)
    for x in (216, 296):
        win.fill(ell(x, 282, 6), SILVER.dark)
        win.fill(ell(x - 1, 280, 3), "#ffffff")
    mid = spline((256, 312, 0), (268, 350), (264, 426, 0), (248, 426, 0), (244, 350))
    win.stroke(mid, red.dark, 15)
    body(win, mid, red, w=6, edge=4)
    spark(t, 222, 92, 8, 40, parent=ship)
    spark(t, 306, 268, 76, 34, parent=ship)
    spark(t, 214, 240, 130, 38, parent=ship)


@trophy("up_10t")
def planet(t):
    c, R = (256, 258), 142
    tilt = -17
    far = t.layer("halo", pivot=c, s=B(lambda f: (wave(5, 2, 0, 100)(f),) * 2, 6))
    glow(far, c, 246, "#ffb52e", 0.42)
    root = t.null("planet", pivot=c, d=B(lambda f: (0, -8 * math.sin(TAU * f / END)), 6), s=(86, 86),
                  r=B(lambda f: tilt + 3.5 * math.sin(TAU * f / END + 1), 6))
    rx, ry = 244, 72

    def ring_half(g, a0, a1):
        for w, col in ((66, GOLD.dark), (52, None), (30, "#8a4405"), (25, None)):
            paint = col or (lin((20, 200), (492, 320), "#fff2a0", "#f0ae3c", "#ffe68c", "#fff9cf", "#f3b845", "#d98b22", "#ffe17a")
                            if w == 52 else lin((20, 200), (492, 320), "#ffd45e", "#c9771a", "#f5bd4a", "#ffe894", "#d88a22", "#b5640f", "#f0b040"))
            # The ring is a wide flat band: two edges, not a fat line.
            k = w / 66
            o = 1 + 0.14 * k
            i = 1 - 0.14 * k
            band = join(arc(*c, rx * o, ry * o, a0, a1, 8), arc(*c, rx * i, ry * i, a1, a0, 8))
            g.fill(band, paint)
        g.stroke(arc(*c, rx * 1.095, ry * 1.095, a0 + 8, a1 - 8, 8), "#fffbd8", 3, o=80)

    def rocks(layer_name, front):
        # Eight stones advance two places. Opposite phases must match at the seam.
        for i in range(8):
            def ang(f, i=i):
                return math.radians((45 * i + 90 * f / END) % 360)
            k = 1.17 if i % 2 else 0.89
            l = t.layer(layer_name, root, pivot=(0, 0),
                        d=B(lambda f, ang=ang: (c[0] + rx * 1.02 * math.cos(ang(f)), c[1] + ry * 1.02 * math.sin(ang(f))), 4),
                        s=B(lambda f, ang=ang, k=k: (100 * k * (1 + 0.25 * math.sin(ang(f))),) * 2, 6),
                        o=B(lambda f, ang=ang: 100 if (math.sin(ang(f)) > 0) == front else 0, 2))
            col = ("#ff245c", "#54dcff")[i % 2]
            g = poly((-11, -4), (-4, -12), (6, -11), (12, -2), (5, 11), (-7, 9))
            l.stroke(g, GOLD.dark, 9)
            l.fill(g, lin((-10, -10), (10, 10), tone(col, 0.18, 0.6), col, tone(col, -0.2)))
            l.fill(poly((-11, -4), (-4, -12), (0, -2)), "#ffffff", o=70)
    back = t.layer("ring back", root)
    ring_half(back, 179, 361)
    rocks("rock back", False)
    ball = t.layer("ball", root)
    b = ell(*c, R)
    ball.stroke(b, GOLD.dark, 16)
    ball.fill(b, rad((206, 200), 224, (0, "#fff6b8"), (0.28, "#ffd660"), (0.55, "#eda534"), (0.8, "#bf6a12"), (1, "#8a4106")))
    skin = t.layer("bands", root)
    skin.clip(b)
    for y, h, col, o in ((176, 13, "#fff3b0", 55), (206, 20, "#b8620e", 42), (238, 10, "#fff0a8", 50), (300, 26, "#a8540a", 42), (334, 12, "#ffe58a", 34), (362, 16, "#8a4106", 45)):
        def belt(f, y=y, h=h):
            s = [(120 + 34 * j, y + 14 * math.sin(math.pi * j / 8) + 4.5 * math.sin(TAU * (j / 4 - 2 * f / END) + y)) for j in range(9)]
            return join(spline(*s, closed=False), spline(*[(a, q + h * (1 + 0.25 * math.sin(a * 0.05 + y))) for a, q in reversed(s)], closed=False))
        skin.fill(Morph(belt, 9), col, o=o)
    # A storm that crosses the face once.
    for a0, y, r, col in ((0, 318, 27, "#d8401c"), (170, 196, 16, "#fff6c8")):
        def lon(f, a0=a0):
            return math.radians((a0 + 360 * f / END + 150) % 360 - 180)
        rr = math.sqrt(R * R - (y - c[1]) ** 2)
        s = skin.group(pivot=(c[0], y), d=B(lambda f, lon=lon, rr=rr: (rr * math.sin(lon(f)), 0), 3),
                       s=B(lambda f, lon=lon: (max(100 * math.cos(lon(f)), 0), 100), 3),
                       o=B(lambda f, lon=lon: 100 if math.cos(lon(f)) > 0 else 0, 3))
        s.fill(ell(c[0], y, r * 1.6, r), mix(col, "#7a3404", 0.45), o=80)
        s.fill(ell(c[0], y, r * 1.2, r * 0.68), col, o=90)
        s.stroke(arc(c[0], y, r * 0.75, r * 0.36, 150, 330, 4), "#ffffff", 3.4, o=80)
    skin.fill(b, rad((206, 196), 236, (0, "#ffffff", 0.35), (0.3, "#ffffff", 0), (0.6, "#5a2402", 0), (1, "#4a1a00", 0.75)))
    skin.stroke(arc(*c, rx * 0.98, ry * 0.98, 20, 160, 8).move(0, 30), "#5a2602", 20, o=38)
    skin.stroke(arc(*c, R - 7, R - 7, -16, 95), "#ffad38", 10, o=80)
    skin.stroke(arc(*c, R - 9, R - 9, 178, 276, 5), "#fffce0", 7, o=85)
    ball2 = t.layer("edge", root)
    ball2.stroke(b, lin((150, 150), (360, 380), *GOLD.line), 8)
    front = t.layer("ring front", root)
    ring_half(front, -0.5, 180.5)
    rocks("rock front", True)
    spark(t, 196, 168, 4, 48, parent=root)
    spark(t, 92, 288, 60, 40, parent=root)
    spark(t, 410, 300, 104, 46, parent=root)
    spark(t, 318, 360, 134, 34, parent=root)
