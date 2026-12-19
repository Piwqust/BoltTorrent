"""Feats for the secret awards: a winged shoe, a cuckoo clock, three sevens, a pair of scales, a cake."""
from art import trophy
from art.beasts import blinks, drop, eye, part, sway  # noqa: F401
from art.intake import cube
from parts import *  # noqa: F403


@trophy("sprint", fit=(0.88, (356, 420)))
def winged_shoe(t):
    """Here and gone within a minute."""
    ground(t, y=462, r=180, o=36)
    for i, (y, w, t0) in enumerate(((150, 96, 0), (230, 130, 24), (310, 104, 52), (398, 150, 78), (190, 84, 104), (350, 120, 126))):
        g = t.layer("wind", pivot=(0, 0), ip=t0, op=min(END, t0 + 46), d=K((t0, (130, 0), "soft"), (t0 + 46, (-44, 0))), o=K((t0, 0, "out"), (t0 + 12, 90, "in"), (t0 + 46, 0)))
        g.stroke(poly((20, y), (20 + w, y), closed=False), lin((20, 0), (20 + w, 0), (0, "#cfe6ff", 0), (0.5, "#cfe6ff", 0.8), (1, "#ffffff", 1)), 8)
    beat = (lambda f: math.sin(TAU * 4 * f / END))
    lift = (lambda f: 9 * math.sin(TAU * 4 * f / END - 0.9))
    root = t.null("shoe", pivot=(270, 400), d=B(lambda f: (4 * math.sin(TAU * 2 * f / END), lift(f) - 6), 3), r=B(lambda f: -9 + 3 * math.sin(TAU * 2 * f / END + 0.6), 3))

    def wing(name, shade, dx, ph):
        w = t.null(name, root, pivot=(176 + dx, 282), r=B(lambda f: 4 + 20 * math.sin(TAU * 4 * f / END + ph), 2))
        rows = ((7, 226, 44, -106, -18), (5, 156, 40, -98, -14), (4, 98, 36, -90, -8))
        for r, (n, l_, wd, a0, a1) in enumerate(rows):
            for j in range(n):
                k = j / (n - 1)
                a = lerp(a0, a1, k)
                ln = l_ * (0.5 + 0.5 * k ** 0.8)      # the upper ones are the long ones
                fe = t.layer("feather", w, pivot=(176 + dx, 282), r=B(lambda f, k=k, r=r: (6 + 5 * (1 - k)) * math.sin(TAU * 4 * f / END + ph - 0.5 - 0.2 * r), 3))
                p = Path([(0, 0, -wd * 0.2, -ln * 0.1, wd * 0.2, -ln * 0.1), (wd * 0.48, -ln * 0.6, wd * 0.5, -ln * 0.3, wd * 0.48, -ln * 0.84), (0, -ln, wd * 0.24, -ln, -wd * 0.24, -ln),
                          (-wd * 0.46, -ln * 0.56, -wd * 0.46, -ln * 0.8, -wd * 0.46, -ln * 0.3)]).rot(a, (0, 0)).move(176 + dx, 282)
                e = p.pts[2][:2]
                cols = [mix(c, GOLD.dark, shade) for c in (("#e8a22e", "#ffd45e", "#fff3a8"), ("#f3b63c", "#ffe68c", "#fffbd0"), ("#ffd45e", "#fff3b0", "#ffffff"))[r]]
                fe.stroke(p, GOLD.dark, 12)
                fe.fill(p, lin((176 + dx, 282), e, *cols))
                fe.stroke(poly((lerp(176 + dx, e[0], 0.4), lerp(282, e[1], 0.4)), (lerp(176 + dx, e[0], 0.88), lerp(282, e[1], 0.88)), closed=False), "#ffffff", 3, o=60 * (1 - shade))
    wing("far wing", 0.35, 26, -0.5)
    red = enamel("#ea3440")
    sole = Mat(["#39445c", "#66748f", "#39445c"], ["#ffffff", "#eef3f9", "#c3cedd"], "#ffffff", "#7a88a3")
    l = t.layer("shoe", root)
    up = spline((122, 268, 0), (150, 252), (196, 250), (236, 244), (262, 232, 0), (290, 258), (332, 296), (392, 318), (446, 340), (470, 380), (466, 412, 0), (120, 412, 0), (108, 340), k=0.5)
    part(l, up, red, w=7, edge=8)
    toe = t.layer("toe", root)
    toe.clip(up)
    cap = spline((400, 430, 0), (386, 372), (412, 330), (480, 330, 0), (490, 430, 0))
    toe.fill(cap, lin((390, 330), (470, 420), *sole.fill))
    toe.stroke(cap, red.dark, 6)
    heel = spline((90, 250, 0), (150, 250, 0), (164, 330), (150, 420, 0), (90, 420, 0))
    toe.fill(heel, lin((100, 260), (164, 410), "#ff8a86", "#c4142a", "#8d0718"))
    toe.stroke(spline((150, 250), (164, 330), (150, 420), closed=False), red.dark, 6)
    toe.stroke(up, lin((110, 250), (470, 412), *red.line), 7)
    l2 = t.layer("laces", root)
    tongue = spline((224, 250, 0), (246, 206), (282, 200), (292, 240), (286, 262, 0))
    part(l2, tongue, red, w=6, edge=5)
    collar_ = ell(194, 254, 62, 15, -4)
    l2.stroke(collar_, red.dark, 13)
    l2.fill(collar_, lin((136, 244), (254, 262), "#5a0812", "#8d0718", "#b81526"))
    for i in range(4):
        x, y = 270 + i * 30, 262 + i * 19
        p = poly((x - 20, y + 26), (x + 24, y - 8), closed=False)
        l2.stroke(p, sole.dark, 18)
        l2.stroke(p, lin((x - 20, y), (x + 20, y), "#ffffff", "#dfe7f1"), 9)
    bolt = poly((250, 312), (206, 366), (240, 366), (222, 404), (292, 344), (254, 344), (274, 312), r=3)
    # Two curved leather insets run up into the toe cap.
    for i in range(2):
        stripe = spline((260+i*39, 397), (304+i*34, 385), (349+i*30, 353), closed=False)
        l2.stroke(stripe, "#a52049", 15)
        l2.stroke(stripe, "#ffd4a1" if i else "#fff4db", 8)
    l2.stroke(bolt, GOLD.dark, 13)
    l2.fill(bolt, lin((210, 312), (290, 404), *GOLD.fill[1:6]))
    s_ = t.layer("sole", root)
    base = spline((106, 404, 0), (250, 410), (400, 406), (476, 396, 0), (484, 420), (462, 446, 0), (300, 452), (116, 448, 0), (98, 428), k=0.4)
    part(s_, base, sole, w=6, edge=5, ang=86)
    s_.stroke(spline((114, 434), (290, 440), (468, 430), closed=False), red.fill[1], 8)
    for x in range(140, 460, 32):
        s_.stroke(poly((x, 441), (x - 3, 450), closed=False), sole.dark, 5, o=70)
    for a, b in ((14, 48), (108, 144)):
        shine(l2, up, up.bbox(), a, b, 0.55)
    wing("near wing", 0.0, 0, 0.0)
    for i in range(7):
        t0 = (i * 25) % 136
        mote(t, [(116 - 20 * k - 6 * i % 18, 420 + 14 * math.sin(i) - 34 * k) for k in (0, 0.5, 1.4)], t0, t0 + 40, 6 + i % 3 * 2, ("#ffffff", "#ffe08a", "#cfe6ff")[i % 3])
    spark(t, 402, 344, 6, 40, parent=root)
    spark(t, 250, 330, 70, 36, parent=root)
    spark(t, 110, 168, 126, 40)


@trophy("midnight", fit=(0.95, (256, 250)))
def cuckoo(t):
    """Twelve: the door flies open."""
    wood, roof, leafy = enamel("#a8632e"), enamel("#7a3f1e"), enamel("#4cae44")
    out = keyed((0, 1), (30, 1, "in"), (40, 0, "hold"), (64, 0, "pop"), (76, 1), (96, 1, "in"), (104, 0, "hold"), (120, 0, "pop"), (134, 1), (END, 1))
    swing = (lambda f: 17 * math.sin(TAU * 3 * f / END))
    hang = t.null("house", pivot=(256, 20), r=B(lambda f: 0.9 * math.sin(TAU * 3 * f / END + 2.6), 4))
    # What hangs below: the pendulum and two cones on their chains.
    for s, ph in ((-1, 0.0), (1, 0.5)):
        g = t.layer("weight", hang, d=B(lambda f, ph=ph: (0, 13 * math.sin(TAU * (f / END + ph))), 4))
        x = 256 + s * 88
        for y in range(318, 400, 13):
            g.stroke(ell(x, y, 4, 7), GOLD.dark, 7)
            g.stroke(ell(x, y, 4, 7), GOLD.fill[1], 2.6)
        cone = spline((x, 396, 0), (x + 21, 410), (x + 19, 446), (x, 476, 0), (x - 19, 446), (x - 21, 410))
        part(g, cone, wood, w=5, edge=4)
        for r in range(3):
            g.stroke(Path([(x - 18 + r * 3, 414 + r * 17) * 3, (x, 428 + r * 17, x - 8, 428 + r * 17, x + 8, 428 + r * 17), (x + 18 - r * 3, 414 + r * 17) * 3], False), wood.dark, 5, o=80)
    p_ = t.layer("pendulum", hang, pivot=(256, 300), r=B(swing, 3))
    p_.stroke(poly((256, 300), (256, 440), closed=False), GOLD.dark, 18)
    p_.stroke(poly((256, 300), (256, 440), closed=False), lin((250, 0), (262, 0), *GOLD.fill[:6]), 7)
    part(p_, leaf(256, 474, 0, 64, 44), GOLD, w=6, edge=5)
    part(p_, ell(256, 448, 25), GOLD, w=6, edge=4)
    h = t.layer("walls", hang)
    wall = poly((126, 154), (386, 154), (398, 326, 12), (114, 326, 12), r=6)
    part(h, wall, wood, w=7, edge=7)
    for x in (160, 196, 316, 352):
        h.stroke(poly((x, 166), (x + (x - 256) * 0.05, 316), closed=False), wood.dark, 4.5, o=55)
    gable = poly((256, 44), (404, 170), (108, 170), r=5)
    h.stroke(gable, wood.dark, 15)
    h.fill(gable, lin((130, 60), (380, 170), *wood.fill))
    hole = join(arc(256, 128, 37, 37, 180, 360, 5), poly((293, 166), (219, 166), closed=False))
    h.stroke(hole, roof.dark, 13)
    h.fill(hole, lin((220, 90), (290, 170), "#1c0c05", "#3a1c0c", "#6a3818"))
    for side in (-1, 1):
        x = 256 + side*98
        h.stroke(spline((x, 284), (x-side*9, 252), (x, 216), closed=False), "#65402a", 6)
        for j in range(3):
            h.fill(leaf(x-side*4, 276-18*j, 44*(-1)**j, 24, 12), "#a7c753")
        h.fill(star(x, 206, 21, 11, 6, round_out=4), "#fff4cd")
        h.fill(ell(x, 206, 9), "#ff493c")
    # The dial.
    face = t.layer("dial", hang)
    c = (256, 246)
    part(face, ell(*c, 70), GOLD, w=6, edge=4)
    face.fill(ell(*c, 56), lin((210, 200), (300, 300), "#fffdf4", "#fbeccb", "#e6c893"))
    face.stroke(ell(*c, 56), GOLD.dark, 4)
    for i in range(12):
        a = TAU * i / 12
        big = i % 3 == 0
        face.stroke(poly((c[0] + (40 if big else 45) * math.sin(a), c[1] - (40 if big else 45) * math.cos(a)), (c[0] + 49 * math.sin(a), c[1] - 49 * math.cos(a)), closed=False), "#5a2c10", 7 if big else 4)
    for turns, l_, w in ((1 / 12, 28, 9), (1, 42, 6.5)):
        # A minute to midnight and a minute after it: the hands tremble on the twelve.
        g = face.group(pivot=c, r=B(lambda f, turns=turns: (2.4 if turns == 1 else 0.8) * math.sin(TAU * 3 * f / END) * turns ** 0.2, 4))
        g.stroke(poly(c, (c[0], c[1] - l_), closed=False), "#2a1208", w)
        g.fill(poly((c[0] - w, c[1] - l_ + 6), (c[0], c[1] - l_ - 10), (c[0] + w, c[1] - l_ + 6), r=1), "#2a1208")
    face.fill(ell(*c, 8), "#2a1208")
    face.fill(ell(c[0] - 2, c[1] - 2, 3), GOLD.hi)
    # The doors and the one who lives behind them.
    for s in (-1, 1):
        d_ = t.layer("door", hang, pivot=(256 + s * 37, 128), s=B(lambda f: (100 * lerp(1, -0.72, clamp(out(f), -0.1, 1.1)), 100), 2))
        half = join(arc(256, 128, 37, 37, 270, 360, 3), poly((293, 166), (256, 166), closed=False))
        half = half if s > 0 else half.mirror(256)
        part(d_, half, roof, w=5, edge=4, skirt=12)
    bird = t.null("cuckoo", hang, pivot=(256, 150), d=B(lambda f: (0, 3 * clamp(out(f), 0, 1.2) - 2), 2), s=B(lambda f: (96 * clamp(0.3 + 0.7 * out(f), 0.01, 1.12),) * 2, 2),
                  o=B(lambda f: 100 * clamp(out(f) * 5), 2), r=B(lambda f: 8 * math.sin(TAU * 6 * f / END) * clamp(out(f)), 3))
    b = t.layer("bird", bird)
    b.stroke(poly((256, 170), (256, 120), closed=False), GOLD.dark, 14)
    blue = enamel("#3f8cf0")
    bd = spline((256, 92), (292, 106), (300, 140), (284, 170), (256, 180), (228, 170), (212, 140), (220, 106))
    part(b, bd, blue, w=6, edge=6)
    b.fill(spline((256, 132), (280, 142), (274, 168), (256, 174), (238, 168), (232, 142)), "#fff3d6")
    for s in (-1, 1):
        eye(b, 256 + s * 17, 122, 8.5, blinks(148))
        w_ = b.group(pivot=(256 + s * 38, 134), r=B(lambda f, s=s: s * (-16 - 16 * math.sin(TAU * 12 * f / END)) * clamp(out(f)), 2))
        part(w_, spline((256 + s * 34, 126), (256 + s * 62, 138), (256 + s * 66, 160, 0), (256 + s * 42, 160)), blue, w=5, edge=4, skirt=12)
    say = B(lambda f: (100, 100 + 46 * smooth((math.sin(TAU * 6 * f / END) - 0.3) * 2) * clamp(out(f))), 2)
    bk = b.group(pivot=(256, 134), s=say)
    part(bk, poly((244, 133), (268, 133), (256, 152), r=2), enamel("#ffa21f"), w=4, edge=0.1, hi=0, lo=0, skirt=11)
    tf = b.group(pivot=(256, 96), r=B(lambda f: 10 * math.sin(TAU * 6 * f / END + 1), 3))
    for a in (-24, 0, 24):
        part(tf, leaf(256, 98, a, 24, 9), blue, w=3, edge=0.1, hi=0, lo=0, skirt=10)
    # The roof over all of it, with leaves.
    rf = t.layer("roof", hang)
    ridge = poly((256, 22), (426, 164), (404, 190), (256, 68), (108, 190), (86, 164), r=7)
    part(rf, ridge, roof, w=7, edge=6)
    for s in (-1, 1):
        for k in (0.3, 0.55, 0.8):
            x, y = 256 + s * 160 * k, 48 + 132 * k
            rf.stroke(poly((x - s * 8, y - 16), (x - s * 18, y + 14), closed=False), roof.dark, 5, o=70)
        for a, x, y in ((s * 64, 256 + s * 24, 48), (s * 108, 256 + s * 22, 62)):
            q = leaf(x, y, a, 60, 36)
            part(rf, q, leafy, w=5, edge=4, skirt=13)
            m0, m1 = q.pts[0][:2], q.pts[1][:2]
            rf.stroke(poly((lerp(m0[0], m1[0], 0.15), lerp(m0[1], m1[1], 0.15)), (lerp(m0[0], m1[0], 0.8), lerp(m0[1], m1[1], 0.8)), closed=False), leafy.dark, 4, o=70)
    part(rf, ell(256, 46, 17), enamel("#e8313d"), w=5, edge=4, skirt=13)
    sill = rrect(96, 316, 320, 26, 9)
    part(rf, sill, roof, w=6, edge=5, ang=80)
    for i, (x, t0) in enumerate(((330, 72), (182, 80), (344, 126), (168, 132))):
        s = 1 if x > 256 else -1

        def note(g):
            p = [ell(-5, 10, 8, 6, -20), poly((1, 9), (1, -14), (12, -10), (12, -4), (4, -7), (4, 9), r=1)]
            g.stroke(p, "#5a2c08", 9)
            g.fill(p, "#ffe08a")
        mote(t, [(x, 104), (x + s * 30, 80), (x + s * 42, 48), (x + s * 66, 26)], t0, t0 + 46, parent=hang, shape=note)
    spark(t, 202, 214, 10, 38, parent=hang)
    spark(t, 372, 316, 88, 36, parent=hang)
    spark(t, 140, 170, 140, 34, parent=hang)


@trophy("jackpot", fit=(0.95, (256, 486)))
def slot_machine(t):
    """The handle goes down, three sevens come up."""
    ground(t, y=484, r=170)
    red = enamel("#d8263a")
    pull = (lambda f: smooth((f - 10) / 12) * (1 - smooth((f - 30) / 22)))
    stops = (84, 104, 124)            # when each reel stops
    win = (lambda f: smooth((f - 124) / 6) * (1 - smooth((f - 170) / 10)))
    jolt = (lambda f: sum(ring(f, s, 0.64, 21, 0.12) for s in stops) + ring(f, 24, 1, 24, 0.1))
    root = t.null("machine", pivot=(240, 476), s=B(lambda f: (100 + 1.6 * jolt(f), 100 - 1.8 * jolt(f)), 2))
    # The handle turns toward us on the right.
    arm = t.layer("handle", root)

    def knob(f):
        k = pull(f)
        return 442 + 10 * math.sin(math.pi * k), lerp(150, 344, k)
    arm.stroke(poly((396, 268), (440, 268), closed=False), SILVER.dark, 47)
    arm.stroke(poly((396, 268), (440, 268), closed=False), lin((0, 250), (0, 286), *SILVER.fill), 31)
    rod = Morph(lambda f: poly((442, 268), knob(f), closed=False), 2)
    arm.stroke(rod, SILVER.dark, 27)
    arm.stroke(rod, lin((434, 0), (450, 0), *SILVER.fill[:6]), 13)
    kb = arm.group(d=B(knob, 2))
    part(kb, ell(0, 0, 29), red, w=6, edge=5)
    kb.fill(ell(-9, -11, 9, 6, -30), "#ffffff", o=90)
    b = t.layer("case", root)
    case = join(Path([(78, 470) * 3], False), spline((78, 200), (84, 130), (128, 84), (238, 70), (348, 84), (392, 130), (398, 200), closed=False), Path([(398, 470) * 3], False))
    part(b, case, red, w=8, edge=8)
    trim = join(Path([(98, 300) * 3], False), spline((98, 206), (104, 146), (140, 106), (238, 94), (336, 106), (372, 146), (378, 206), closed=False), Path([(378, 300) * 3], False), closed=False)
    b.stroke(trim, GOLD.dark, 22)
    b.stroke(trim, lin((98, 100), (378, 300), *GOLD.fill), 11)
    # The sign on top and its lamps.
    sign = rrect(146, 42, 184, 62, 24)
    part(b, sign, GOLD, w=7, edge=6)
    b.fill(text("JACKPOT", FONT, 31, 237, 73, -1, 0.92), "#7a1020")
    lamps = t.layer("lamps", root)
    pts = trim.flat(9)
    for i in range(13):
        x, y = pts[round((i + 0.5) * (len(pts) - 1) / 13)]
        on_ = B(lambda f, i=i: mix("#b8860e", "#fffbd0", clamp(0.5 + 0.5 * math.sin(TAU * (6 * f / END + i * 0.5)) * (1 + 2 * win(f)))), 3)
        lamps.fill(ell(x, y, 9), GOLD.dark)
        lamps.fill(ell(x, y, 6), on_)
    for j in (-1, 0, 1):
        x = 238 + j*58
        gem = lamps.group(pivot=(x, 133), s=B(lambda f, j=j: (88+14*math.sin(TAU*4*f/END+j*2)+15*win(f),)*2, 4))
        p = star(x, 133, 22, 12, round_out=3)
        gem.stroke(p, "#9e203e", 8)
        gem.fill(p, lin((x, 112), (x, 151), "#ffffd6", "#ffbf05", "#ff8728"))
    glass = rrect(108, 168, 260, 132, 18)
    b.stroke(glass, GOLD.dark, 27)
    b.stroke(glass, lin((108, 168), (368, 300), *GOLD.fill), 15)
    b.fill(glass, "#1d1426")
    STEP = 118.0
    cell_ = lambda x: rrect(x, 172, 78, 124, 8)  # noqa: E731

    def seven(g, x, y):
        p = text("7", FONT, 108, x + 38, y, 0)
        g.stroke([q.move(3, 4) for q in p], "#3a0610", 13, o=60)
        g.stroke(p, "#7a0f1c", 13)
        g.fill(p, lin((x, y - 40), (x + 70, y + 40), "#ff8a86", "#f0303c", "#b0142a"))

    def cherry(g, x, y):
        g.stroke(spline((x + 24, y + 14), (x + 34, y - 18), (x + 54, y - 34), closed=False), "#2f7d2a", 6)
        g.stroke(spline((x + 52, y + 18), (x + 54, y - 10), (x + 54, y - 34), closed=False), "#2f7d2a", 6)
        for a, b_ in ((24, 22), (53, 26)):
            part(g, ell(x + a, y + b_, 15), red, w=4, edge=3, skirt=10)

    def coin(g, x, y):
        part(g, ell(x + 39, y, 31), GOLD, w=5, edge=4, skirt=11)
        g.fill(star(x + 39, y, 18, 8, 5, round_out=2), GOLD.dark)

    def gem(g, x, y):
        cube(g, x + 39, y + 3, 28, enamel("#2f8cff"), w=7)
    for i, stop in enumerate(stops):
        x = 116 + i * 83
        # A continuous strip. Interpolating a modulo-wrapped position can send a
        # whole reel backwards between samples on a fractional-frame player.
        turns = (1, 2, 2)[i]
        go = keyed((0, 0), (22, 0, "soft"), (stop - 5, 1.012), (stop + 7, 1), (END, 1))
        r_ = t.layer("reel", root)
        r_.clip(cell_(x))
        r_.fill(cell_(x), lin((0, 172), (0, 296), "#9aa7bd", "#ffffff", "#ffffff", "#9aa7bd"))
        strip = r_.group(d=B(lambda f, go=go, turns=turns: (0, go(f) * turns * STEP * 4), 1))
        for j, draw in enumerate((seven, cherry, gem, coin) * turns + (seven,)):
            draw(strip, x, 234 - STEP * j)
        r_.fill(cell_(x), lin((0, 172), (0, 296), (0, "#1d1426", 0.6), (0.24, "#1d1426", 0), (0.76, "#1d1426", 0), (1, "#1d1426", 0.6)))
        edge = t.layer("reel edge", root)
        edge.stroke(cell_(x), "#1d1426", 7)
    over = t.layer("over", root)
    over.stroke(poly((104, 234), (372, 234), closed=False), "#ffd23f", 5, o=B(lambda f: 100 * win(f), 3))
    over.fill(poly((118, 172), (190, 172), (140, 296), (112, 296)), "#ffffff", o=16)
    tray = t.layer("tray", root)
    slot = rrect(128, 356, 220, 62, 18)
    part(tray, slot, GOLD, w=6, edge=5)
    tray.fill(rrect(144, 370, 188, 36, 12), lin((0, 370), (0, 406), "#1d0a0e", "#4a1420"))
    part(tray, rrect(152, 320, 72, 18, 9), SILVER, w=5, edge=3, ang=80)
    part(tray, ell(300, 329, 15, 11), enamel("#ffb52e"), w=5, edge=3)
    feet = rrect(62, 446, 352, 34, 12)
    part(tray, feet, GOLD, w=7, edge=6, ang=80)
    # It pays.
    for i in range(12):
        t0 = 126 + i * 2
        s = (-1) ** i
        far = 40 + 17 * (i % 6)
        pts = [(238 + s * far * k * 1.15, 392 - 250 * k * (1 - k) * (0.7 + 0.12 * (i % 4)) + 66 * k) for k in [j / 5 for j in range(6)]]
        l = t.layer("pay", root, pivot=(0, 0), ip=t0, op=t0 + 30, d=K(*[(t0 + 6 * j, p, "lin") for j, p in enumerate(pts)]),
                    s=B(lambda f, i=i: (100 * max(abs(math.cos(f * 0.3 + i)), 0.2) * min(1.0, (f - 125 - i * 2) / 5 + 0.1), 100 * min(1.0, (f - 125 - i * 2) / 5 + 0.1)), 2, t0, t0 + 30))
        c = ell(0, 0, 15)
        l.stroke(c, GOLD.dark, 8)
        l.fill(c, lin((-12, -12), (12, 12), *GOLD.fill[:6]))
        l.tr["o"] = K((t0, 0), (t0 + 5, 100), (t0 + 22, 100), (t0 + 30, 0))
    heap = t.layer("coins", root)
    for i, (x, y) in enumerate(((186, 398), (222, 402), (258, 400), (292, 398), (206, 388), (244, 386), (276, 388))):
        q = ell(x, y, 19, 9)
        heap.stroke(q, GOLD.dark, 9)
        heap.fill(q, lin((x - 18, y - 8), (x + 18, y + 8), *GOLD.fill[:6]))
    for a, e in ((40, 76), (140, 172)):
        shine(over, case, case.bbox(), a, e, 0.35)
    spark(t, 148, 196, 4, 42, parent=root)
    for x, y, t0 in ((156, 220, 128), (240, 206, 132), (322, 222, 134)):
        spark(t, x, y, t0, 44, 44, parent=root)
    spark(t, 330, 66, 62, 36, parent=root)


@trophy("balance", fit=(0.87, (256, 490)))
def scales(t):
    """One pan dips, the other answers, and they meet."""
    ground(t, y=486, r=130)
    tip = (lambda f: 15 * math.exp(-0.022 * max(f - 22, 0)) * math.sin(TAU * max(f - 14, 0) / 44) * smooth((f - 12) / 10) * clamp((END - f) / 26))
    c, L = (256, 118), 158
    st = t.layer("stand")
    plinth(st, 256, 448, 190, 26, enamel("#3a2c4a"), r=8)
    plinth(st, 256, 432, 150, 18, GOLD, r=6)
    col = lathe(256, [(16, 128, 0), (13, 190), (19, 250), (13, 300), (17, 372), (34, 416), (46, 430, 0)], 0.16)
    st.stroke(col, GOLD.dark, 15)
    st.fill(col, lin((210, 0), (302, 0), *round_bands(GOLD)))
    st.fill(col, lin((256, 120), (256, 430), (0, GOLD.hi, 0.2), (0.4, GOLD.lo, 0), (1, GOLD.lo, 0.5)))
    for y, r in ((236, 24), (264, 24), (388, 30)):
        q = rrect(256 - r, y - 7, 2 * r, 14, 7)
        st.stroke(q, GOLD.dark, 11)
        st.fill(q, lin((256 - r, 0), (256 + r, 0), *round_bands(GOLD)))

    # Two tendrils grow from the stem and curl back towards the pan chains.
    for side in (-1, 1):
        curl = svg("M251 227 C200 205 171 239 186 267 C204 292 228 253 205 253")[0]
        if side > 0:
            curl = curl.mirror()
        st.stroke(curl, GOLD.dark, 21)
        st.stroke(curl, lin((0, 210), (0, 279), *GOLD.fill), 11)
    def end(s, f):
        a = math.radians(tip(f))
        return c[0] + s * L * math.cos(a) - 0 * s, c[1] + s * L * math.sin(a) + 14 * math.cos(a)
    green, blue = enamel("#34c77b"), enamel("#2f8cff")
    for s, m in ((-1, green), (1, blue)):
        pan = t.null("pan", pivot=(0, 0), d=B(lambda f, s=s: end(s, f), 2), r=B(lambda f, s=s: -0.35 * (tip(f) - tip(max(f - 5, 0))) * 3 + 1.2 * math.sin(TAU * f / END + s), 3))
        back = t.layer("chains back", pan)
        for x in (-74, 74, 0):
            p = poly((0, 4), (x, 196 if x else 206), closed=False)
            back.stroke(p, GOLD.dark, 11)
            back.stroke(p, lin((0, 0), (x or 10, 200), "#fff3a0", "#e3a03a", "#f9d672"), 4.5)
        back.stroke(ell(0, -2, 10), GOLD.dark, 13)
        back.stroke(ell(0, -2, 10), GOLD.fill[1], 6)
        load = t.layer("load", pan)
        dish = ell(0, 200, 86, 18)
        load.stroke(dish, GOLD.dark, 15)
        load.fill(dish, lin((-86, 190), (86, 212), "#8a4606", "#c27618", "#e3a03a"))
        for x, y, k in ((-30, 168, 30), (32, 168, 30), (0, 126, 30)):
            cube(load, x, y, k, m, w=7)
        # What is on it: given on one side, taken on the other.
        arrow_ = poly((-13, 17), (-13, -3), (-26, -3), (0, -30), (26, -3), (13, -3), (13, 17), r=3)
        arrow_ = arrow_ if s < 0 else arrow_.map(lambda x, y: (x, -y - 12)).reverse()
        tag = load.group(d=(0, 152))
        tag.stroke(arrow_, m.dark, 14)
        tag.fill(arrow_, "#ffffff")
        bowl = join(arc(0, 200, 86, 18, 0, 180, 6), spline((-86, 200, 0), (-58, 232), (0, 244), (58, 232), (86, 200, 0), closed=False))
        load.stroke(bowl, GOLD.dark, 15)
        load.fill(bowl, lin((-86, 200), (86, 214), *round_bands(GOLD)))
        load.stroke(arc(0, 200, 80, 15, 14, 166, 6), GOLD.hi, 4, o=95)
        spark(t, 46 * s, 214, 30 if s < 0 else 100, 34, parent=pan)
    beam = t.layer("beam", pivot=c, r=B(tip, 2))
    for s in (-1, 1):
        bm = spline((256, 98, 0), (256 + s * 70, 92), (256 + s * 126, 112), (256 + s * 158, 124, 0), (256 + s * 150, 138, 0), (256 + s * 112, 134), (256 + s * 66, 122), (256, 136, 0))
        part(beam, bm, GOLD, w=6, edge=5, ang=80)
        part(beam, ell(256 + s * 158, 128, 13), GOLD, w=5, edge=3)
    hub = t.layer("hub")
    part(hub, ell(256, 116, 33), GOLD, w=6, edge=5)
    part(hub, ell(256, 116, 17), enamel("#e0222f"), w=4, edge=3, skirt=10)
    hub.fill(ell(250, 109, 5), "#ffffff", o=95)
    crest = spline((256, 26, 0), (272, 52), (268, 80, 0), (244, 80, 0), (240, 52))
    part(hub, crest, GOLD, w=5, edge=4)
    ptr = t.layer("pointer", pivot=c, r=B(lambda f: -tip(f) * 1.0, 2))
    ptr.stroke(poly((256, 146), (256, 196), closed=False), "#7a0f1c", 14)
    ptr.stroke(poly((256, 146), (256, 196), closed=False), "#ff5a5f", 5)
    for a, e in ((24, 60), (118, 156)):
        shine(st, col, (200, 120, 312, 430), a, e, 0.8)
    spark(t, 246, 100, 4, 42)
    spark(t, 256, 60, 132, 46)


@trophy("anniversary", fit=(0.95, (256, 488)))
def cake(t):
    """It is glad you came on this day."""
    ground(t, y=482, r=180)
    d, s = hop(22, 16, 34, 6)
    pink, cream_, choco = enamel("#ff7fae"), Mat(["#a8744a", "#c99867", "#a8744a"], ["#fffdf6", "#ffeed2", "#f0cfa0"], "#ffffff", "#d9a96a"), enamel("#8a4a2c")
    plate = t.layer("plate")
    plinth(plate, 256, 452, 400, 16, SILVER, k=0.14, r=-10)
    root = t.null("cake", pivot=(256, 452), d=d, s=s)

    def tier(y0, y1, r, mat, k, drip_mat, phase):
        """A round of cake with icing that runs down its side."""
        l = t.layer("tier", root)
        ry = r * k
        side = join(arc(256, y0, r, ry, 180, 0, 6), arc(256, y1, r, ry, 0, 180, 6))
        l.stroke(side, mat.dark, 16)
        l.fill(side, lin((256 - r, 0), (256 + r, 0), mix(mat.fill[0], mat.lo, 0.35), mat.fill[0], mat.hi, mat.fill[0], mat.fill[1], mat.fill[2], mix(mat.fill[2], mat.lo, 0.4)))
        l.stroke(arc(256, (y0 + y1) / 2 + 8, r, ry, 4, 176, 8), choco.dark, 15, o=70)
        l.stroke(arc(256, (y0 + y1) / 2 + 8, r, ry, 4, 176, 8), choco.fill[0], 8)
        n = 9
        pts = []
        for i in range(n * 2 + 1):
            a = math.pi * i / (n * 2)
            low = (34 + 13 * math.sin(i * 2.1 + phase)) if i % 2 else 10
            pts.append((256 + r * 1.01 * math.cos(a), y0 + ry * math.sin(a) + low * (0.55 + 0.45 * math.sin(a))))
        ice = join(arc(256, y0, r * 1.01, ry, 180, 360, 6), spline(*pts, closed=False, k=0.62))
        l.stroke(ice, drip_mat.dark, 13)
        l.fill(ice, lin((256 - r, y0 - ry), (256 + r, y0 + 40), *drip_mat.fill))
        l.fill(ell(256, y0, r * 0.93, ry * 0.86), lin((256 - r, y0 - ry), (256 + r, y0 + ry), drip_mat.hi, drip_mat.fill[0], drip_mat.fill[1]), o=70)
        l.stroke(arc(256, y0, r * 0.94, ry * 0.9, 150, 250, 4), "#ffffff", 5, o=85)
        l.stroke(side, mat.dark, 5, o=60)
        return l
    tier(336, 430, 166, cream_, 0.17, pink, 0.4)
    dots = t.layer("dots", root)
    for i in range(8):
        a = math.radians(18 + 144 * i / 7)
        x, y = 256 + 166 * math.cos(a), 430 + 166 * 0.17 * math.sin(a) - 4
        q = ell(x, y, 13, 12)
        dots.stroke(q, pink.dark, 11)
        dots.fill(q, rad((x - 4, y - 4), 18, (0, "#ffffff"), (0.4, "#ffc1da"), (1, "#f2689c")))
    top = tier(236, 322, 106, cream_, 0.18, pink, 1.7)
    sprinkles = t.layer("sprinkles", root)
    for i in range(18):
        a = i * 2.4
        big = i % 3 != 0
        r, y0 = (150, 336) if big else (84, 236)
        x, y = 256 + r * math.cos(a) * 0.95, y0 + r * 0.16 * math.sin(a)
        if big and abs(x - 256) < 112 and y < 352:
            y = 356 + (i % 3) * 5
            x = 256 + (x - 256) * 1.2
        q = poly((-5, -2), (5, 2), closed=False).rot(i * 50, (0, 0)).move(x, y)
        sprinkles.stroke(q, ("#2f8cff", "#ffd23f", "#34c77b", "#ffffff")[i % 4], 6)
    # Cherries on the lower tier recoil with a delay as the cake lands.
    for s in (-1, 1):
        x = 256 + s*137
        berry = t.layer("cherry", root, pivot=(x, 344), r=B(lambda f, s=s: s*ring(f, 45, 28, 36, 0.055), 3))
        berry.stroke(spline((x, 316), (x + 5*s, 292), (x + 18*s, 276), closed=False), "#4e8527", 6)
        body(berry, leaf(x + s*7, 292, s*79, 40, 18), enamel("#6dbf32"), w=4, edge=2)
        part(berry, ell(x, 322, 22, 21), enamel("#ec1949"), w=5, edge=4, skirt=12)
        berry.fill(ell(x-7, 314, 7, 4, -26), "#fff0cf")
    # Three candles, each with its own flame.
    for i, (x, h, c0, c1) in enumerate(((196, 74, "#49b4ff", "#1f6fd8"), (316, 74, "#7ddb5a", "#2f9e3f"), (256, 92, "#ffd23f", "#f0971c"))):
        l = t.layer("candle", root)
        y1 = 236 if x == 256 else 232
        p = rrect(x - 11, y1 - h, 22, h, 6)
        l.stroke(p, tone(c1, -0.2), 14)
        l.fill(p, lin((x - 11, 0), (x + 11, 0), c0, "#ffffff", c0, c1))
        for j in range(4):
            y = y1 - h + 8 + j * 19
            if y < y1 - 8:
                l.stroke(poly((x - 10, y + 9), (x + 10, y), closed=False), "#ffffff", 5, o=90)
        l.stroke(poly((x, y1 - h), (x, y1 - h - 10), closed=False), "#3a1d10", 6)
        fl = t.layer("flame", root, pivot=(x, y1 - h - 6))
        flame(fl, x, y1 - h - 5, 32, 58, seed=0.2 + i * 0.31, line=6, cycles=4)
    for i in range(22):
        # Confetti, let off as it lands.
        a = math.radians(-165 + 150 * ((i * 7) % 22) / 21)
        far = 150 + 22 * (i % 5)
        t0 = 46 + i % 8
        pts = [(256 + far * 1.25 * math.cos(a) * k, 250 + far * 1.5 * math.sin(a) * k * (1.25 - 0.55 * k) + 150 * k * k) for k in (0, 0.2, 0.4, 0.6, 0.8, 1)]

        def bit(g, i=i):
            c_ = ("#ff4d63", "#49b4ff", "#ffd23f", "#7ddb5a", "#b184ff", "#ffffff")[i % 6]
            q = g.group(r=B(lambda f, i=i: i * 67 + (1, -1)[i % 2] * 3.4 * f, 6), s=B(lambda f, i=i: (100, 30 + 70 * abs(math.sin(f * 0.17 + i))), 4))
            q.fill(rrect(-12, -8, 24, 16, 3), c_)
        mote(t, pts, t0, t0 + 96 + i % 4 * 8, shape=bit)
    for a, e in ((6, 40), (134, 172)):
        shine(top, join(arc(256, 236, 106, 19, 180, 0, 6), arc(256, 322, 106, 19, 0, 180, 6)), (150, 220, 362, 340), a, e, 0.5)
    spark(t, 190, 290, 4, 40, parent=root)
    spark(t, 356, 372, 96, 38, parent=root)
    spark(t, 122, 356, 132, 40, parent=root)
