"""The beasts of the secret awards: a whale, an ant, a squirrel in its wheel, a black cat, a frog."""
from art import trophy
from art.intake import cube
from parts import *  # noqa: F403


def part(g, path, mat, w=6, edge=5, skirt=15, **kw):
    """A solid part with its dark skirt."""
    g.stroke(path, mat.dark, skirt)
    body(g, path, mat, w=w, edge=edge, **kw)
    return path


def blinks(*at):
    """The scale of an eye that shuts for a moment at these frames."""
    def shut(f):
        return max(smooth((f - a) / 3) * (1 - smooth((f - a - 5) / 4)) for a in at)
    return B(lambda f: (100, 100 - 93 * shut(f)), 2)


def eye(g, x, y, r, blink=(100, 100), look=(0, 0), iris=None, ring_="#1d1426", slit=1.0):
    """A bright eye: dark with two glints, or with a coloured iris and a pupil `slit` wide."""
    e = g.group(pivot=(x, y), s=blink)
    e.fill(ell(x, y, r * 1.18, r * 1.22), ring_)
    if iris:
        e.fill(ell(x, y, r, r * 1.04), rad((x - r * 0.2, y - r * 0.3), r * 1.5, (0, tone(iris, 0.16, 0.7)), (0.5, iris), (1, tone(iris, -0.16))))
    if not iris:
        e.fill(ell(x, y, r, r*1.03), rad((x, y + r*0.67), r*1.5, "#715386", "#271735", "#130d28"))
        e.stroke(arc(x, y, r*0.86, r*0.83, 64, 130), "#ffd4eb", r*0.095, o=70)
    q = e.group(pivot=(x, y), d=look)
    if iris:
        q.fill(ell(x, y, r * 0.52 * slit, r * 0.72), "#14101c")
    q.fill(ell(x - r * 0.32, y - r * 0.36, r * 0.34), "#ffffff")
    q.fill(ell(x + r * 0.34, y + r * 0.38, r * 0.17), "#ffffff", o=80)
    return e


def sway(amp, n=1, ph=0.0):
    return lambda f: amp * math.sin(TAU * (n * f / END + ph))


def sea(t, name, y, amp, n, ph, mat, deep=70, x0=46, x1=466, parent=None, foam=True):
    """A band of water whose crest runs; it closes the loop."""
    l = t.layer(name, parent)

    def crest(f, dx=0, dy=0):
        return spline(*[(lerp(x0 + dx, x1 - dx, i / 10), y + dy + amp * math.sin(TAU * (n * i / 10 - 2 * f / END) + ph) * math.sin(math.pi * i / 10) ** 0.4)
                        for i in range(11)], closed=False)

    def at(f):
        mid = (x0 + x1) / 2
        return join(crest(f), Path([(x1, y, x1, y, x1 - 6, y + deep), (mid, y + deep + 22, mid + 104, y + deep + 22, mid - 104, y + deep + 22),
                                    (x0, y, x0 + 6, y + deep, x0, y)], False))
    m = Morph(at, 5)
    l.stroke(m, mat.dark, 15)
    l.fill(m, lin((256, y - amp), (256, y + deep + 16), *mat.fill))
    if foam:
        l.stroke(Morph(lambda f: crest(f, 14, 11), 5), "#ffffff", 7, o=85)
    return l


def drop(g, k=1.0, mat=None):
    mat = mat or enamel("#2f9be8")
    p = Path([(0, -13, 0, -13, 0, -13), (8, 4, 8, -3, 8, 10), (0, 12, 5, 12, -5, 12), (-8, 4, -8, 10, -8, -3)]).scale(k, None, (0, 0))
    g.stroke(p, mat.dark, 9)
    g.fill(p, lin((-8, -12), (8, 12), "#e9faff", "#7fd0ff", "#2f9be8"))


@trophy("whale", fit=(0.82, (176, 480)))
def whale(t):
    blue, pale = enamel("#2f78e0"), enamel("#d7ecff")
    sea(t, "sea back", 392, 12, 2, 0.7, enamel("#1c6fc4"), deep=44, x0=30, x1=482, foam=False)
    # It rises, hangs for a moment and settles back; the tail follows later.
    rise = keyed((0, 0), (20, 10, "soft"), (58, -35, "soft"), (104, -8), (140, 8), (END, 0))
    beat = (lambda f: 17 * math.sin(TAU * (2 * f / END) - 0.5))
    root = t.null("whale", pivot=(256, 330), d=B(lambda f: (0, rise(f)), 3), r=B(lambda f: 0.80 * (rise(max(0, f - 5)) - rise(f)) + 2 * math.sin(TAU * f / END), 4))
    b = t.layer("body", root)

    def hull(f):
        s = beat(f)
        return spline((50, 300), (66, 222), (136, 166), (232, 156), (320, 186), (384, 212), (428 + s * 0.4, 186 - s * 0.6, 0), (454 + s * 0.4, 198 - s * 0.6, 0),
                      (430, 262), (386, 340), (300, 400), (176, 404), (82, 366))
    m = Morph(hull, 4)
    b.stroke(m, blue.dark, 17)
    b.fill(m, lin((120, 160), (330, 400), "#7cc0ff", "#3f8cf0", "#2a6cd6", "#1c4fae"))
    b.stroke(m.inset(8), lin((90, 150), (330, 330), (0, "#e6f6ff", 1), (0.5, "#e6f6ff", 0.2), (1, "#e6f6ff", 0)), 7)
    bl = t.layer("belly", root)
    bl.clip(m)
    # The moving caustic stays on the whale, even when the tail comes up.
    glint = bl.group(d=B(lambda f: (14*math.sin(TAU*f/END), 4*math.cos(TAU*2*f/END)), 6))
    glint.fill(spline((72, 254), (140, 180), (222, 175), (295, 208), (212, 203), (137, 219)),
               lin((95, 190), (272, 228), (0, "#b3ffff", 0.88), (1, "#68d3ff", 0.03)))
    for dx, dy, r in ((116, 244, 11), (140, 230, 6), (103, 273, 5)):
        glint.fill(ell(dx, dy, r, r*0.55, -34), "#defdff", o=82)
    belly = spline((40, 316, 0), (120, 330), (210, 322), (300, 330), (372, 372, 0), (300, 430), (160, 430), (40, 400))
    bl.fill(belly, lin((200, 316), (200, 410), "#ffffff", "#d7ecff", "#9cc4ee"))
    bl.stroke(belly, blue.dark, 6, o=55)
    for i in range(7):
        x = 92 + i * 36
        bl.stroke(spline((x, 332 - 4 * math.sin(i)), (x + 12, 366), (x + 32, 408), closed=False), "#5b8fc9", 5, o=70)
    for x, y, r in ((300, 226, 9), (330, 250, 6), (270, 204, 6), (362, 262, 5)):
        bl.fill(ell(x, y, r, r * 0.8), "#9ad4ff", o=80)
    b2 = t.layer("face", root)
    b2.stroke(m, lin((60, 160), (440, 400), *blue.line), 8)
    b2.stroke(spline((54, 316), (96, 330), (150, 324), (176, 300), closed=False), blue.dark, 8)
    eye(b2, 190, 280, 17, blinks(66, 150), look=B(lambda f: (2.4 * math.sin(TAU * f / END), -1.5), 6))
    b2.stroke(arc(190, 256, 20, 9, 200, 330, 3), blue.dark, 6)
    b2.fill(ell(150, 306, 15, 8), "#ff9fb8", o=65)
    tl = t.layer("flukes", root, pivot=(440, 196), r=B(lambda f: beat(f) * 1.1, 4), d=B(lambda f: (beat(f) * 0.4, -beat(f) * 0.6), 4))
    tail = Path([(441, 206, 424, 200, 458, 200), (500, 106, 496, 168, 500, 84), (442, 144, 462, 92, 428, 96), (366, 122, 384, 88, 372, 176)])
    part(tl, tail, blue, w=6, edge=6, skirt=17)
    tl.stroke(spline((441, 158), (438, 178), (441, 194), closed=False), blue.dark, 6, o=70)
    for q in (spline((384, 128), (404, 150), (424, 176), closed=False), spline((488, 118), (472, 146), (456, 176), closed=False)):
        tl.stroke(q, "#bfe2ff", 5, o=60)
    fin = t.layer("fin", root, pivot=(262, 330), r=B(lambda f: -8 + 15 * math.sin(TAU * 2 * f / END), 4))
    part(fin, spline((236, 322), (286, 320), (318, 366), (326, 420, 0), (268, 402), (236, 356)), blue, w=6, edge=5)
    # The fountain: two curling jets and what falls from them.
    jet = t.layer("fountain", root, pivot=(206, 160), s=B(lambda f: (100, 88 + 16 * math.sin(TAU * 3 * f / END)), 4))
    water_ = enamel("#49b4ff")
    for s in (-1, 1):
        p = Path([(206 - s * 7, 162, 206 - s * 7, 162, 206 - s * 6, 112), (206 + s * 40, 60, 206 + s * 8, 62, 206 + s * 72, 58), (206 + s * 84, 104, 206 + s * 86, 80, 206 + s * 84, 122),
                  (206 + s * 62, 100, 206 + s * 66, 120, 206 + s * 62, 86), (206 + s * 40, 88, 206 + s * 52, 82, 206 + s * 20, 92), (206 + s * 9, 162, 206 + s * 11, 120, 206 + s * 9, 162)])
        jet.stroke(p, water_.dark, 14)
        jet.fill(p, lin((206, 50), (206, 162), "#ffffff", "#bfeaff", "#5cc0ff"))
    for i in range(10):
        s = -1 if i % 2 else 1
        t0 = (i * 31) % 138
        far = 60 + 22 * (i % 4)
        mote(t, [(206 + s * far * k, 96 - 190 * k * (1 - k) + 120 * k * k) for k in (0, 0.2, 0.45, 0.7, 1)], t0, t0 + 40, parent=root, shape=lambda g, i=i: drop(g, 0.8 + 0.2 * (i % 3)))
    sea(t, "sea", 410, 14, 2, 0.0, enamel("#2f9be8"), deep=58, x0=14, x1=498)
    fo = t.layer("foam")
    for i, (x, y, r) in enumerate(((118, 438, 8), (200, 460, 6), (310, 444, 9), (402, 452, 6))):
        fo.group(pivot=(x, y), d=B(lambda f, i=i: (9 * math.sin(TAU * (f / END + i * 0.2)), 4 * math.sin(TAU * (2 * f / END + i * 0.3))), 6)).stroke(ell(x, y, r), "#e8f7ff", 4, o=85)
    spark(t, 112, 210, 8, 42, parent=root)
    spark(t, 338, 208, 84, 36, parent=root)
    spark(t, 474, 120, 130, 34)


@trophy("ant")
def ant(t):
    """It carries a block many times its size and does not think much of it."""
    ground(t, y=470, r=190, o=40)
    red = enamel("#e2562f")
    step_ = (lambda f: math.sin(TAU * 6 * f / END))
    bob_ = (lambda f: -5 * abs(step_(f)))
    root = t.null("ant", pivot=(256, 440), d=B(lambda f: (0, bob_(f)), 2))

    def legs(name, back):
        l = t.layer(name)
        for i, x in enumerate((210, 238, 266)):
            def at(f, i=i, x=x):
                a = TAU * (6 * f / END + (i * 0.5 + (0.5 if back else 0)))
                foot = x + (-72, 4, 78)[i] + (12 if back else 0) + 24 * math.cos(a)
                lift = max(0.0, -math.sin(a)) * 18
                return spline((x, 386 + bob_(f)), (x + (-46, 2, 50)[i] + 8 * math.cos(a), 392 - lift * 0.6, 0), (foot, 458 - lift), closed=False)
            m = Morph(at, 2)
            l.stroke(m, red.dark, 23)
            l.stroke(m, mix(red.fill[2], red.dark, 0.35) if back else red.fill[1], 10)
            if not back:
                l.stroke(m.move(-2, -2), red.hi, 3, o=60)
    legs("legs back", True)
    # The load: a whole block of data over its head.
    load = t.null("load", root, pivot=(250, 300), r=B(lambda f: 3.4 * math.sin(TAU * 3 * f / END), 3), d=B(lambda f: (0, -4 * abs(math.sin(TAU * 6 * f / END - 0.6))), 2))
    arms = t.layer("arms back", root)
    reach = spline((262, 356), (322, 322), (326, 262), closed=False)
    arms.stroke(reach, red.dark, 23)
    arms.stroke(reach, mix(red.fill[2], red.dark, 0.3), 10)
    bx = t.layer("block", load)
    glow(bx, (250, 170), 190, "#49b4ff", 0.42)
    cube(bx, 250, 178, 116, enamel("#2f8cff"), edge=5, w=9)
    # Translucent stacked packets on the top face, offset in depth.
    for i in range(3):
        cap = bx.group(d=B(lambda f, i=i: (0, -i*(8 + 4*math.sin(TAU*3*f/END))), 4))
        lid = poly((250, 85), (328, 128), (250, 170), (172, 128), r=6)
        cap.stroke(lid, "#2971dd", 6)
        cap.fill(lid, lin((191, 102), (278, 158), "#ecffff", "#59e8ff", "#4495ff"))
        cap.stroke(arc(250, 128, 26, 13, 0, 360, 6), "#ffffff", 6)
    up = poly((-30, 26), (-30, -8), (-56, -8), (0, -62), (56, -8), (30, -8), (30, 26), r=5)
    for side, shade in ((-1, 0.0), (1, 0.25)):
        # The arrow of what is given, lying on each side of the block.
        p = up.scale(0.74, None, (0, 0)).map(lambda x, y, side=side: (250 + side * 58 + x * 0.94, 224 + y * 0.96 - side * x * 0.5))
        bx.fill(p.move(2, 4), "#0d3a86", o=60)
        bx.fill(p, mix("#ffffff", "#2f8cff", shade))
    for a, b in ((20, 56), (116, 152)):
        shine(bx, poly((250, 62), (366, 127), (366, 222), (250, 300), (134, 222), (134, 127)), (134, 62, 366, 300), a, b, 0.5)
    l = t.layer("body", root)
    tail = ell(140, 372, 74, 54, -12)
    part(l, tail, red, w=6, edge=7)
    for a in (-0.42, 0.0, 0.42):
        l.stroke(spline((140 + a * 108, 372 - 47 * math.sqrt(1 - a * a) - a * 18), (152 + a * 112, 372 - a * 22), (140 + a * 108, 372 + 47 * math.sqrt(1 - a * a) - a * 18), closed=False), red.dark, 5, o=65)
    l.fill(ell(112, 342, 24, 11, -24), "#ffffff", o=60)
    part(l, ell(238, 374, 42, 32), red, w=6, edge=5)
    head = t.null("head", root, pivot=(300, 362), r=B(lambda f: 4 * math.sin(TAU * 3 * f / END + 0.8), 3))
    an = t.layer("antennae", head)
    for i, (x1, y1, x2, y2) in enumerate(((392, 270, 440, 262), (414, 288, 462, 296))):
        def feel(f, i=i, x1=x1, y1=y1, x2=x2, y2=y2):
            w = 9 * math.sin(TAU * (4 * f / END + i * 0.3))
            return spline((364, 326), (x1, y1 + w * 0.4), (x2, y2 + w), closed=False)
        m = Morph(feel, 3)
        an.stroke(m, red.dark, 18)
        an.stroke(m, red.fill[1], 7)
        tip = B(lambda f, m=m: (m.at(f).pts[-1][0], m.at(f).pts[-1][1]), 3)
        g = an.group(d=tip)
        g.fill(ell(0, 0, 13), red.dark)
        g.fill(ell(0, 0, 8), red.fill[0])
    h = t.layer("face", head)
    hd = spline((300, 338), (344, 304), (396, 318), (414, 364), (392, 404), (342, 412), (304, 388))
    part(h, hd, red, w=6, edge=7)
    eye(h, 366, 350, 21, blinks(52, 128), look=B(lambda f: (2 * math.sin(TAU * f / END), -3), 5))
    h.stroke(spline((372, 390), (388, 390), (400, 378), closed=False), red.dark, 6)
    h.fill(ell(338, 384, 13, 8), "#ffb09a", o=70)
    legs("legs", False)
    fr = t.layer("arms", root)
    arm = spline((226, 362), (170, 318), (176, 262), closed=False)
    fr.stroke(arm, red.dark, 23)
    fr.stroke(arm, red.fill[1], 10)
    fr.stroke(arm.move(-2, -1), red.hi, 3, o=60)
    for i, (x, t0) in enumerate(((112, 12), (96, 72), (128, 124))):
        mote(t, [(x, 458), (x - 24, 446), (x - 52, 440)], t0, t0 + 36, 9, "#b9a58c", o=60)
    spark(t, 250, 78, 4, 44, parent=root)
    spark(t, 344, 138, 70, 36, parent=root)
    spark(t, 160, 206, 128, 38, parent=root)


@trophy("all_day")
def squirrel(t):
    """Round and round, every hour of the day."""
    c, R = (256, 232), 186
    ground(t, y=488, r=150)
    st = t.layer("stand")
    for s in (-1, 1):
        leg = spline((256 + s * 70, 404), (256 + s * 92, 440), (256 + s * 118, 474), closed=False)
        st.stroke(leg, BRONZE.dark, 35)
        st.stroke(leg, lin((256 - 120, 240), (256 + 120, 474), *BRONZE.fill), 20)
        st.stroke(leg.move(-4, -2), BRONZE.hi, 4, o=70)
    foot = rrect(112, 462, 288, 26, 13)
    part(st, foot, BRONZE, w=6, edge=4, ang=20)
    wheel = t.layer("wheel", pivot=c, r=K((0, 0, "lin"), (END, -360)))
    wheel.fill(ell(*c, R - 12), rad(c, R, (0, "#4a3a6a", 0.35), (0.8, "#2a2144", 0.55), (1, "#1a142c", 0.75)))
    for i in range(12):
        # Twelve rungs, like the hours on a dial.
        a = TAU * i / 12
        p = poly((c[0] + 40 * math.cos(a), c[1] + 40 * math.sin(a)), (c[0] + (R - 10) * math.cos(a), c[1] + (R - 10) * math.sin(a)), closed=False)
        wheel.stroke(p, BRONZE.dark, 9, o=75)
        wheel.stroke(p, "#d58c57", 3.6, o=70)
        # A bright peg travels with every other spoke.
        if i % 2 == 0:
            jewel(wheel, c[0] + (R-37)*math.cos(a), c[1] + (R-37)*math.sin(a), 10, "#21c4ea", BRONZE)
    for i in range(24):
        a = TAU * (i + 0.5) / 24
        wheel.fill(ell(c[0] + R * math.cos(a), c[1] + R * math.sin(a), 5), "#ffe6c8")
    root = t.null("run", pivot=(256, 400), d=B(lambda f: (3 * math.sin(TAU * 3 * f / END), -9 * abs(math.sin(TAU * 8 * f / END)) + 2), 2),
                  r=B(lambda f: -4 + 3.5 * math.sin(TAU * 8 * f / END + 0.6), 2))
    fur, cream = enamel("#e2701f"), "#ffe9cc"

    def legs(name, pairs, back):
        l = t.layer(name, root)
        for j, (x, y, ph, reach) in enumerate(pairs):
            def at(f, x=x, y=y, ph=ph, reach=reach):
                a = TAU * (8 * f / END + ph)
                return spline((x, y), (x + reach * 0.45 * math.cos(a) - 8, y + 30), (x + reach * math.cos(a), y + 56 - 20 * max(0.0, math.sin(a))), closed=False)
            m = Morph(at, 1 if False else 2)
            l.stroke(m, fur.dark, 33)
            l.stroke(m, mix(fur.fill[2], fur.dark, 0.35) if back else fur.fill[1], 18)
    legs("legs back", ((222, 338, 0.15, 40), (306, 330, 0.62, 40)), True)
    tl = t.null("tail", root, pivot=(196, 334), r=B(lambda f: 7 * math.sin(TAU * 8 * f / END - 1.0) - 2, 2))
    g = t.layer("tail", tl)
    tail = spline((206, 350), (150, 344), (102, 290), (92, 214), (126, 150), (184, 136), (222, 170), (212, 214), (178, 218), (170, 244), (186, 288), (216, 318))
    part(g, tail, fur, w=7, edge=8)
    for p in (spline((176, 326), (134, 268), (134, 200), (168, 166), closed=False), spline((150, 318), (116, 262), (116, 206), closed=False)):
        g.stroke(p, "#ffc48a", 8, o=65)
    b = t.layer("body", root)
    bd = spline((190, 330), (214, 288), (268, 272), (322, 286), (340, 322), (312, 358), (252, 372), (206, 362))
    part(b, bd, fur, w=7, edge=7)
    b.fill(spline((232, 352), (274, 336), (322, 324), (326, 344), (290, 362), (250, 368)), cream, o=95)
    hd = t.null("head", root, pivot=(318, 284), r=B(lambda f: 3.5 * math.sin(TAU * 8 * f / END + 1.6), 2))
    h = t.layer("head", hd)
    for x, y, a in ((300, 214, -16), (340, 206, 8)):
        ear = Path([(x - 17, y + 24) * 3, (x, y - 34, x - 14, y - 14, x + 12, y - 14), (x + 17, y + 24) * 3]).rot(a, (x, y + 20))
        part(h, ear, fur, w=5, edge=4)
        h.stroke(poly((x, y - 30), (x + 1, y - 46), closed=False).rot(a, (x, y + 20)), fur.dark, 9)
    face = spline((280, 262), (294, 220), (338, 208), (376, 228), (394, 258), (412, 278), (392, 300), (346, 310), (300, 300))
    part(h, face, fur, w=7, edge=7)
    h.fill(spline((352, 276), (384, 262), (408, 278), (390, 296), (354, 302), (336, 290)), cream)
    h.fill(ell(408, 272, 11, 9), "#3a1408")
    h.fill(ell(405, 269, 3.4), "#ffffff", o=85)
    eye(h, 350, 250, 16, blinks(84))
    h.fill(ell(326, 282, 13, 8), "#ff9d78", o=75)
    h.stroke(spline((376, 290), (386, 293), (394, 288), closed=False), fur.dark, 5)
    legs("legs", ((240, 350, 0.0, 44), (318, 338, 0.5, 44)), False)
    # The near rim of the wheel, and drops of sweat.
    rim = t.layer("rim")
    for w, paint in ((34, BRONZE.dark), (20, lin((70, 50), (440, 420), *BRONZE.fill))):
        rim.stroke(ell(*c, R), paint, w)
    rim.stroke(ell(*c, R - 3), lin((70, 50), (330, 330), (0, BRONZE.hi, 1), (0.6, BRONZE.hi, 0.1), (1, BRONZE.hi, 0)), 4)
    marks = t.layer("marks", pivot=c, r=K((0, 0, "lin"), (END, -360)))
    for i in range(12):
        a = TAU * i / 12
        marks.stroke(poly((c[0] + (R - 7) * math.cos(a), c[1] + (R - 7) * math.sin(a)), (c[0] + (R + 7) * math.cos(a), c[1] + (R + 7) * math.sin(a)), closed=False), BRONZE.dark, 6, o=80)
    for i in range(5):
        t0 = 8 + i * 33
        mote(t, [(300 - 8 * i, 206), (262 - 10 * i, 176), (228 - 12 * i, 182), (204 - 12 * i, 214)], t0, t0 + 30, shape=lambda g: drop(g, 0.9))
    spark(t, 122, 108, 6, 42)
    spark(t, 410, 130, 72, 38)
    spark(t, 396, 342, 130, 40)


@trophy("friday_13")
def black_cat(t):
    ground(t, y=484, r=170)
    back = t.layer("halo", pivot=(256, 250), s=B(lambda f: (100 + sway(4, 2)(f),) * 2, 6))
    glow(back, (256, 236), 236, "#9a6bff", 0.5)
    # A lucky cat on an unlucky night. Two little bats beat their wings behind it.
    for side in (-1, 1):
        bat = t.layer("bat", pivot=(0, 0), d=B(lambda f, s=side: (256+s*(170+8*math.sin(TAU*f/END)),
                      118+30*s + 27*math.sin(TAU*2*f/END+s)), 4), r=side*20)
        for s in (-1, 1):
            wing = bat.group(r=B(wave(24*s, 6, 0.17*side), 3))
            path = svg("M0 0 Q15 -20 40 -16 Q31 -3 39 9 Q28 5 20 17 Q10 10 0 16 Z")[0]
            wing.fill(path.scale(s, 1, (0, 0)), "#9d72ed")
        bat.fill(ell(0, 6, 10, 14), "#613ca6")
        for s in (-1, 1):
            bat.fill(ell(s*4, 3, 2.4), "#ffd579")
    brick = enamel("#9f4b51")
    w = t.layer("wall")
    wall = rrect(76, 372, 360, 108, 12)
    w.stroke(wall, brick.dark, 16)
    w.fill(wall, "#7a3a22")
    for r in range(3):
        for k in range(-1, 5):
            x0, x1 = 84 + k * 78 + (39 if r % 2 else 0), 84 + k * 78 + 70 + (39 if r % 2 else 0)
            x0, x1 = max(x0, 84), min(x1, 428)
            if x1 - x0 > 12:
                y = 380 + r * 33
                q = rrect(x0, y, x1 - x0, 27, 6)
                c_ = tone("#c9663a", (-0.03, 0.02, 0.05, -0.05)[(r * 3 + k) % 4])
                w.fill(q, lin((x0, y), (x0 + 20, y + 30), tone(c_, 0.09), c_, tone(c_, -0.09)))
                w.stroke(poly((x0 + 8, y + 5), (x1 - 8, y + 5), closed=False), "#ffc9a0", 3, o=55)
    w.stroke(wall, brick.dark, 7)
    cap = rrect(62, 354, 388, 26, 10)
    part(w, cap, enamel("#8d8a9c"), w=6, edge=4, ang=80)
    fur = Mat(["#120d1c", "#2a2140", "#120d1c"], ["#6a5f8c", "#453c63", "#2c2545"], "#b9aee6", "#0f0a18")

    def tail(f):
        s = math.sin(TAU * 2 * f / END)
        s2 = math.sin(TAU * 2 * f / END - 0.9)
        return spline((330, 346), (392, 342), (412, 386), (398 + 16 * s, 436), (430 + 34 * s2, 466), closed=False)
    m = Morph(tail, 3)
    tail_l = t.layer("tail")
    tail_l.stroke(m, fur.dark, 41)
    tail_l.stroke(m, lin((330, 330), (440, 470), "#6a5f8c", "#453c63", "#2c2545"), 26)
    tail_l.stroke(m.move(-5, -4), "#b9aee6", 5, o=60)
    breath = sway(1, 2)
    root = t.null("cat", pivot=(256, 356), s=B(lambda f: (100 - 1.2 * breath(f), 100 + 1.4 * breath(f)), 5))
    b = t.layer("body", root)
    bd = spline((256, 176), (316, 206), (348, 280), (352, 338), (330, 358, 0), (182, 358, 0), (160, 338), (164, 280), (196, 206))
    part(b, bd, fur, w=7, edge=8)
    b.fill(spline((256, 214), (284, 240), (282, 300), (256, 330), (230, 300), (228, 240)), "#7d72a3", o=45)
    for s in (-1, 1):
        # The haunches, and two paws in front.
        part(b, spline((256 + s * 66, 284), (256 + s * 98, 308), (256 + s * 96, 348), (256 + s * 70, 358), (256 + s * 42, 352), (256 + s * 46, 312)), fur, w=6, edge=6)
    for s in (-1, 1):
        part(b, rrect(256 + s * 23 - 20, 262, 40, 100, 20), fur, w=6, edge=5)
        for dx in (-7, 7):
            b.stroke(poly((256 + s * 23 + dx, 346), (256 + s * 23 + dx, 356), closed=False), fur.dark, 4.5)
    tilt = keyed((0, 0), (30, 0), (52, -9), (96, -9), (118, 5), (140, 0), (END, 0))
    hd = t.null("head", root, pivot=(256, 214), r=B(tilt, 3))
    ears = t.layer("ears", hd)
    for s in (-1, 1):
        tw = B(lambda f, s=s: s * (10 * ring(f, 66 if s < 0 else 148, 1, 10, 0.12)) * clamp((END - f) / 10), 2)
        g = ears.group(pivot=(256 + s * 62, 110), r=tw)
        e = Path([(256 + s * 92, 128) * 3, (256 + s * 90, 34, 256 + s * 98, 70, 256 + s * 70, 44), (256 + s * 24, 88) * 3])
        part(g, e, fur, w=6, edge=6)
        g.fill(Path([(256 + s * 80, 108) * 3, (256 + s * 82, 56, 256 + s * 86, 76, 256 + s * 68, 64), (256 + s * 42, 92) * 3]), lin((256, 50), (256, 110), "#ff9fc4", "#b0567f"))
    h = t.layer("head", hd)
    face = spline((256, 76), (322, 88), (360, 136), (350, 192), (306, 228), (256, 236), (206, 228), (162, 192), (152, 136), (190, 88))
    part(h, face, fur, w=7, edge=8)
    h.fill(spark_path(16, 0.35).move(256, 96), "#ffce78")
    look = B(lambda f: (keyed((0, 0), (40, 0), (54, -6), (96, -6), (116, 6), (142, 6), (158, 0), (END, 0))(f), 0), 3)
    for s in (-1, 1):
        eye(h, 256 + s * 45, 148, 28, blinks(26, 104, 168), look, iris="#ffd02e", ring_="#0f0a18", slit=0.5)
        for k in (-1, 0, 1):
            h.stroke(spline((256 + s * 62, 196 + k * 4), (256 + s * 100, 194 + k * 12), (256 + s * 132, 196 + k * 22), closed=False), "#e9e2ff", 3.6, o=80)
    h.fill(spline((256, 178), (290, 186), (288, 210), (256, 220), (224, 210), (222, 186)), "#8b80b4", o=55)
    h.fill(Path([(246, 180, 246, 176, 250, 188), (256, 192, 252, 191, 260, 191), (266, 180, 262, 188, 266, 176)]), "#ff9fc4")
    for s in (-1, 1):
        h.stroke(spline((256, 193), (256 + s * 8, 206), (256 + s * 22, 204), closed=False), "#120d1c", 5.5)
    col = t.layer("collar", root)
    band = join(arc(256, 216, 74, 26, 160, 20, 6), arc(256, 232, 74, 26, 20, 160, 6))
    part(col, band, enamel("#e0222f"), w=5, edge=3, ang=20)
    tag = t.layer("tag", root, pivot=(256, 250), r=B(lambda f: 13 * math.sin(TAU * 2 * f / END + 0.5), 3))
    c = (256, 284)
    part(tag, ell(*c, 33), GOLD, w=6, edge=4)
    tag.fill(text("13", FONT, 36, 255, 284, -2), GOLD.dark)
    tag.stroke(ell(256, 250, 8), GOLD.dark, 8)
    tag.stroke(ell(256, 250, 8), GOLD.fill[1], 3)
    spark(t, 196, 100, 10, 36, parent=hd, tint="#c9b4ff")
    spark(t, 282, 268, 78, 36, parent=root)
    spark(t, 404, 130, 126, 36, tint="#c9b4ff")


@trophy("leap_day", fit=(0.94, (256, 490)))
def frog(t):
    """It waits four years and jumps."""
    ground(t, y=484, r=150)
    up, land = 44, 92
    d, s = None, None

    def y(f):
        if f <= up or f >= land:
            return 0.0
        k = (f - up) / (land - up)
        return -50 * 4 * k * (1 - k)
    press = (lambda f: ring(f, land, 1, 26, 0.07) * clamp((END - f) / 30) + 0.5 * smooth((f - 22) / 16) * (1 - smooth((f - up + 3) / 5)))
    cal = t.null("calendar", pivot=(256, 478), s=B(lambda f: (100 + 4 * press(f), 100 - 5 * press(f)), 2))
    red, paper = enamel("#e8313d"), Mat(["#5a6480", "#7f8aa8", "#5a6480"], ["#ffffff", "#f4f6fb", "#d3dae8"], "#ffffff", "#8592b3")
    c = t.layer("pages", cal)
    for k in (2, 1):
        q = rrect(120 + 6 * k, 290 + 8 * k, 272 - 12 * k, 186, 18)
        c.stroke(q, paper.dark, 14)
        c.fill(q, "#c3cbdc")
    page = rrect(114, 276, 284, 196, 20)
    part(c, page, paper, w=6, edge=5)
    head = join(Path([(114, 330) * 3], False), poly((114, 276, 20), (398, 276, 20), (398, 330), (114, 330)), closed=False)
    top = Path([(114, 332) * 3, (114, 296, 114, 296, 114, 285), (134, 276, 123, 276, 134, 276), (378, 276, 378, 276, 389, 276), (398, 296, 398, 285, 398, 296), (398, 332) * 3])
    c.stroke(top, red.dark, 13)
    c.fill(top, lin((114, 276), (398, 340), *red.fill))
    c.stroke(poly((128, 288), (380, 288), closed=False), "#ffb3b0", 5, o=80)
    for sgn in (-1, 1):
        x = 256 + sgn*113
        for i in range(3):
            c.fill(spark_path(12, 0.34).move(x, 372 + i*30), "#ec3f63" if i == 1 else "#fcb050")
    num_ = text("29", FONT, 124, 254, 402, -6)
    c.stroke(num_, "#7a0f1c", 14)
    c.fill(num_, lin((180, 350), (330, 456), "#ff6a68", "#ec2f3d", "#b0142a"))
    for x in (166, 256, 346):
        r_ = rrect(x - 8, 250, 16, 46, 8)
        c.stroke(r_, SILVER.dark, 13)
        c.fill(r_, lin((x - 8, 0), (x + 8, 0), *SILVER.fill[:6]))
    green = enamel("#54bf3c")
    crouch = (lambda f: smooth((f - 20) / 18) * (1 - smooth((f - up + 2) / 5)))
    air = (lambda f: smooth((f - up) / 8) * (1 - smooth((f - land + 8) / 8)))
    fr = t.null("frog", pivot=(256, 262), d=B(lambda f: (0, y(f) + 4 * press(f)), 2),
                s=B(lambda f: (100 + 9 * crouch(f) - 7 * air(f) + 9 * ring(f, land, 1, 26, 0.07) * clamp((END - f) / 30),
                               100 - 13 * crouch(f) + 10 * air(f) - 11 * ring(f, land, 1, 26, 0.07) * clamp((END - f) / 30)), 2))
    for s in (-1, 1):
        # The hind legs: folded at rest, long in the air.
        lg = t.layer("leg", fr)

        def foot_y(f):
            # Extend at take-off, then fold up. Never push the toes down
            # through the page as the body lifts off the calendar.
            return 254 + min(26 * air(f), max(0, -y(f)) * 0.62)

        def leg(f, s=s):
            a = air(f)
            return spline((256 + s * 70, 214), (256 + s * lerp(146, 118, a), lerp(196, 233, a)), (256 + s * lerp(112, 132, a), foot_y(f) - 5), closed=False)

        def toe(f, s=s):
            a = air(f)
            return (256 + s * lerp(124, 138, a), foot_y(f))
        m = Morph(leg, 2)
        lg.stroke(m, green.dark, 59)
        lg.stroke(m, lin((100, 180), (420, 280), *green.fill), 43)
        g = lg.group(d=B(toe, 2))
        for k in (-1, 0, 1):
            q = ell(s * 14 + k * 17, 2 + abs(k) * 2, 12, 9)
            g.stroke(q, green.dark, 11)
            g.fill(q, "#ffb52e")
    b = t.layer("body", fr)
    for s in (-1, 1):
        part(b, ell(256 + s * 56, 104, 43, 41), green, w=6, edge=6)
    bd = spline((256, 124), (336, 138), (364, 204), (330, 258), (256, 268), (182, 258), (148, 204), (176, 138))
    part(b, bd, green, w=7, edge=8)
    b.fill(spline((256, 176), (318, 190), (324, 236), (256, 260), (188, 236), (194, 190)), lin((256, 176), (256, 260), "#fbffd6", "#d9f5a0", "#a9dc6a"))
    for x, y_, r in ((176, 196, 9), (338, 194, 8), (190, 168, 5), (326, 166, 6)):
        b.fill(ell(x, y_, r, r * 0.8), "#2f8f2c", o=75)
    for s in (-1, 1):
        a_ = spline((256 + s * 52, 206), (256 + s * 62, 240), (256 + s * 54, 262), closed=False)
        b.stroke(a_, green.dark, 33)
        b.stroke(a_, green.fill[1], 19)
        for k in (-1, 0, 1):
            q = ell(256 + s * 54 + k * 13, 266, 9.5, 8)
            b.stroke(q, green.dark, 10)
            b.fill(q, "#ffb52e")
    h = t.layer("face", fr)
    look = B(lambda f: (keyed((0, 0), (14, 0), (26, 0), (60, 0), (110, 0), (124, 5), (146, 5), (160, 0), (END, 0))(f), -5 * crouch(f)), 3)
    for s in (-1, 1):
        x = 256 + s * 56
        h.fill(ell(x, 102, 31, 30), green.dark)
        e = h.group(pivot=(x, 102), s=blinks(10, 134))
        e.fill(ell(x, 102, 27, 26), rad((x - 6, 94), 38, (0, "#fffbe0"), (0.5, "#ffe26b"), (1, "#f0a01c")))
        q = e.group(pivot=(x, 102), d=look)
        q.fill(ell(x, 102, 18, 13), "#14101c")
        q.fill(ell(x - 8, 95, 6.5), "#ffffff")
        q.fill(ell(x + 8, 108, 3), "#ffffff", o=80)
    smile = h.group(pivot=(256, 187), s=B(lambda f: (100, 8 + 100*air(f)), 2))
    smile.fill(spline((208, 180, 0), (256, 188), (304, 180, 0), (276, 214), (236, 214)), "#592841")
    smile.fill(ell(256, 208, 21, 8), "#fd7a95")
    h.stroke(spline((176, 160), (214, 184), (256, 190), (298, 184), (336, 160), closed=False), green.dark, 8)
    for s in (-1, 1):
        h.fill(ell(256 + s * 10, 150, 3.6, 3), green.dark)
        h.fill(ell(256 + s * 84, 170, 16, 9), "#ff9d78", o=70)
    for i in range(10):
        s = -1 if i % 2 else 1
        q = 30 + 14 * (i % 5)
        mote(t, [(256 + s * (60 + q * k * 2.2), 270 - 70 * k + 60 * k * k) for k in (0, 0.3, 0.6, 1)], land - 1, land + 26 + i % 3 * 5, 5 + i % 3 * 2, ("#ffffff", "#ffe26b", "#c9f7a0")[i % 3])
    spark(t, 150, 120, 4, 40)
    spark(t, 372, 296, 108, 40, parent=cal)
    spark(t, 206, 350, 62, 34, parent=cal)
