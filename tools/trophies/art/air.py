"""Air and network: found by a peer, a day, a week and a month on air, 25 and 100 peers at once."""
from art import trophy
from parts import *  # noqa: F403


def waves(t, parent, x, y, colour, sides=(0,), r0=34, step=26, n=3, w=9, beat=60, t0=0, spread_=38, reps=3):
    """Arcs of a signal, lit one after another from the source outwards."""
    for rep in range(reps):
        for i in range(n):
            a = t0 + rep * beat + i * 9
            if a >= END - 6:
                continue
            b = min(a + 36, END)
            l = t.layer("wave", parent, pivot=(x, y), ip=a, op=b,
                        o=K((a, 0, "out"), (a + 8, 100, "soft"), (b, 0)), s=K((a, (88, 88), "out"), (b, (104, 104))))
            for s in sides:
                p = arc(x, y, r0 + i * step, r0 + i * step, s - spread_, s + spread_, 4)
                l.stroke(p, tone(colour, -0.28), w + 7)
                l.stroke(p, colour, w)


@trophy("first_incoming")
def found(t):
    ground(t, y=470, r=176, o=40)
    land = 96
    # A folded map, seen from above at a slant.
    m = t.layer("map", pivot=(256, 440), s=B(lambda f: (100 + ring(f, land, 2.2, 26, 0.07), 100 - ring(f, land, 5, 26, 0.07)), 3))
    xs, ys0, ys1 = (58, 190, 322, 454), (372, 344, 372, 344), (462, 434, 462, 434)
    up = [(x + 34 - i * 22, y - 26) for i, (x, y) in enumerate(zip(xs, ys0))]
    down = list(zip(xs, ys1))
    whole = poly(*[(*p, 5) for p in up], *[(*p, 5) for p in reversed(down)])
    m.stroke(whole.move(0, 10), "#123a2a", 17)
    m.fill(whole.move(0, 10), "#c9b27c")
    m.stroke(whole, "#123a2a", 15)
    cols = (("#8be08f", "#5fc57a"), ("#57b870", "#3b9a5f"), ("#8be08f", "#5fc57a"))
    for i in range(3):
        q = poly(up[i], up[i + 1], down[i + 1], down[i])
        m.fill(q, lin(up[i], down[i + 1], *cols[i]))
    river = spline((92, 350), (138, 392), (196, 378), (248, 416), (318, 424), (352, 456), closed=False)
    inside = t.layer("ink", m.parent, pivot=(256, 440), s=m.tr["s"])
    inside.clip(whole)
    inside.stroke(river, "#2a7ad6", 24)
    inside.stroke(river, "#6cc3ff", 14)
    for p, c in ((poly((332, 336), (440, 316), (452, 366), (352, 390), r=12), "#f7e8b0"), (poly((96, 420), (166, 408), (176, 452), (90, 470), r=10), "#f7e8b0")):
        inside.fill(p, c, o=85)
    for i in (1, 2):
        inside.stroke(poly(up[i], down[i], closed=False), "#ffffff" if i == 2 else "#123a2a", 4, o=55)
    inside.stroke(whole.inset(6), "#f3ffe9", 4, o=80)
    road = spline((440, 352), (398, 386), (348, 366), (306, 398), (258, 398), closed=False)
    inside.stroke(road, "#ffffff", 13, trim=(0, K((0, 100, "soft"), (20, 0, "soft"), (84, 100, "hold"), (END, 100))))
    inside.stroke(road, "#e8313d", 7, trim=(0, K((0, 100, "soft"), (20, 0, "soft"), (84, 100, "hold"), (END, 100))))
    for i in range(3):
        for a in (land, 0):
            s = a + i * 11
            r = t.layer("ripple", pivot=(256, 400), ip=s, op=min(END, s + 52), s=K((s, (20, 20), "out"), (s + 50, (128, 128))),
                        o=K((s, 100, "soft"), (s + 50, 0)))
            r.stroke(ell(256, 400, 92, 34), "#ffffff", 8)
    y = keyed((0, 0), (18, 8, "out"), (58, -30, "in"), (land, 0, "out"), (land + 18, -14, "in"), (land + 34, 0), (END, 0))
    # Stretch leads the landing. The pin settles over several frames instead of
    # snapping from the longest stretch straight into the squash.
    sy = K((0, (100, 100)), (18, (103, 96)), (35, (98, 102)), (58, (100, 100)),
           (88, (97, 104)), (101, (106, 92)), (115, (98, 103)), (136, (101, 99)), (162, (100, 100)))
    sh = t.layer("pin shadow", pivot=(256, 402), s=B(lambda f: (100 + y(f) * 0.9,) * 2, 4), o=B(lambda f: 70 + y(f), 4))
    sh.fill(ell(256, 402, 46, 17), "#0c2c1e", o=60)
    red = enamel("#f2323f")
    pin = t.layer("pin", pivot=(256, 402), d=B(lambda f: (0, y(f)), 2), s=sy.map(lambda v: (v[0] * 0.94, v[1] * 0.94)), r=B(lambda f: 2 * math.sin(TAU * f / END), 6))
    drop = Path([(256, 402, 244, 378, 268, 378), (388, 168, 388, 262, 388, 94), (256, 36, 330, 36, 182, 36), (124, 168, 124, 94, 124, 262)])
    for k in (1, 0.5):
        pin.stroke(drop.move(8 * k, 5 * k), red.dark, 15)
    pin.fill(drop.move(8, 5), "#8c0f20")
    body(pin, drop, red, w=7, edge=8)
    pin.fill(drop, rad((204, 108), 210, (0, "#ffffff", 0.35), (0.5, "#ffffff", 0), (1, "#5a0010", 0.45)))
    c = (256, 168)
    pin.fill(ell(*c, 78), red.dark)
    pin.fill(ell(*c, 70), lin((206, 118), (306, 218), "#ffffff", "#eef3fb", "#c3cfe2"))
    pin.stroke(arc(*c, 83, 83, 25, 155), "#ffb378", 7)
    for side in (-1, 1):
        pin.fill(ell(256 + side * 44, 187, 12, 8), "#ff829c")
    # The one who found you looks about, and blinks.
    look = keyed((0, 0), (30, -15), (62, 13), (88, 0), (END, 0))
    blink = B(lambda f: 100 * (1 - smooth((f - 100) / 4) * (1 - smooth((f - 107) / 6)) * 0.94), 2)
    for side in (-1, 1):
        e = pin.group(pivot=(256 + side * 26, 164), d=B(lambda f: (look(f), 0), 3), s=blink.map(lambda v: (100, v)))
        e.fill(ell(256 + side * 26, 164, 12.5, 19), "#2b1230")
        e.fill(ell(252 + side * 26, 156, 4.6, 6), "#ffffff")
    pin.stroke(arc(256, 186, 17, 15, 30, 150, 3), "#2b1230", 7)
    pin.stroke(arc(256, 168, 110, 110, 196, 248, 4), "#ffffff", 11, o=85)
    for a, b in ((8, 40), (126, 164)):
        shine(pin, drop, drop.bbox(), a, b, 0.55)
    spark(t, 172, 92, 112, 42)
    spark(t, 352, 232, 136, 34)
    spark(t, 340, 84, 24, 32)


@trophy("air_day", fit=(0.9, (190, 506)))
def radio(t):
    t.poster = 22
    ground(t, y=468, r=168)
    beat = (lambda f: abs(math.sin(TAU * 3 * f / END)) ** 1.5)
    root = t.null("root", pivot=(256, 462), s=B(lambda f: (100 + 2.4 * beat(f), 100 - 3.2 * beat(f)), 3), r=B(wave(1.6, 3, 0.1), 4))
    ant = t.layer("antenna", root, pivot=(356, 190), r=B(lambda f: 22 + 5 * math.sin(TAU * 3 * f / END), 4))
    rod = poly((356, 190), (356, 44), closed=False)
    ant.stroke(rod, SILVER.dark, 19)
    ant.stroke(rod, lin((350, 0), (363, 0), *SILVER.fill[:5]), 8)
    ant.fill(ell(356, 42, 15), SILVER.dark)
    ant.fill(ell(356, 42, 10), rad((352, 38), 14, (0, "#ffffff"), (0.5, "#ff6a5e"), (1, "#b3101f")))
    waves(t, ant, 356, 42, "#ffd08a", (-150, -20), r0=36, step=24, n=3)
    wood, l = enamel("#b5602c"), t.layer("radio", root)
    case = rrect(64, 184, 384, 260, 54)
    for k in (1, 0.5):
        l.stroke(case.move(0, 12 * k), wood.dark, 15)
    l.fill(case.move(0, 12), mix(wood.lo, wood.dark, 0.4))
    handle = join(arc(256, 190, 108, 62, 180, 360, 6), closed=False)
    l.stroke(handle, BRONZE.dark, 31)
    l.stroke(handle, lin((140, 130), (372, 190), *BRONZE.fill), 16)
    l.stroke(handle.move(-2, -4), BRONZE.hi, 3.4, o=85)
    l.stroke(case, wood.dark, 15)
    body(l, case, wood, w=6, edge=7)
    face = rrect(90, 208, 332, 212, 34)
    l.stroke(face, BRONZE.dark, 13)
    l.fill(face, lin((90, 208), (422, 420), "#d1fff1", "#51d4c8", "#1c8892", "#146576"))
    l.stroke(face.inset(7), lin((90, 208), (330, 420), (0, BRONZE.hi, 1), (1, BRONZE.hi, 0)), 4)
    c = (180, 314)
    l.fill(ell(*c, 80), BRONZE.dark)
    l.fill(ell(*c, 73), lin((120, 250), (240, 380), "#5b2c14", "#3a1809", "#2a1006"))
    cone = t.layer("speaker", root, pivot=c, s=B(lambda f: (96 + 7 * beat(f),) * 2, 3))
    for r, col in ((60, "#7a3c1a"), (44, "#935026"), (28, "#b56a36")):
        cone.fill(ell(*c, r), rad((c[0] - 8, c[1] - 12), r * 1.3, tone(col, 0.1), col, tone(col, -0.14)))
        cone.stroke(ell(*c, r), "#2a1006", 4)
    cone.fill(ell(*c, 14), rad((176, 308), 16, (0, "#fff0df"), (0.5, "#dd9c67"), (1, "#7a3c1a")))
    g = t.layer("front", root)
    for i in range(-3, 4):
        h = math.sqrt(73 ** 2 - (i * 21) ** 2) - 4
        g.stroke(poly((180 + i * 21, 314 - h), (180 + i * 21, 314 + h), closed=False), "#2a1006", 9, o=80)
        g.stroke(poly((178 + i * 21, 314 - h), (178 + i * 21, 314 + h), closed=False), "#eab183", 3.4, o=85)
    g.stroke(ell(*c, 76), lin((139, 232), (214, 396), *BRONZE.fill), 8)
    for i in range(6):
        x = 299 + 17 * i
        g.fill(rrect(x, 398, 11, 6, 3), "#0b465f")
        g.fill(rrect(x, 398, 11, 6, 3), "#ffe782", o=B(lambda f, i=i: 100 * smooth(beat(f) * 2 - i * 0.24), 3))
    win = rrect(284, 232, 118, 66, 13)
    g.stroke(win, BRONZE.dark, 13)
    g.fill(win, lin((284, 232), (402, 298), "#fff7d8", "#ffdf94", "#ffbe55"))
    for i in range(9):
        g.stroke(poly((295 + i * 12, 244), (295 + i * 12, 262 if i % 4 == 0 else 254), closed=False), "#7a3c1a", 3.4)
    needle = keyed((0, 0), (30, 34), (62, -30), (96, 22), (130, -10), (160, 0), (END, 0))
    n = t.layer("needle", root, pivot=(343, 265), d=B(lambda f: (needle(f), 0), 3))
    n.stroke(poly((343, 244), (343, 288), closed=False), "#d2202f", 6)
    k = t.layer("knobs", root)
    k.stroke(poly((297, 241), (340, 241), closed=False), "#ffffff", 5, o=80)
    for x, sgn in ((314, 1), (374, -1)):
        q = (x, 358)
        k.fill(ell(q[0], q[1] + 4, 31), BRONZE.dark)
        knob = t.layer("knob", root, pivot=q, r=B(lambda f, sgn=sgn: sgn * 2.4 * needle(f), 3))
        knob.fill(ell(*q, 24), lin((x - 20, 338), (x + 20, 380), "#fff6ea", "#e6c9ae", "#b98a66"))
        knob.stroke(ell(*q, 24), BRONZE.dark, 5)
        knob.stroke(poly((x, 338), (x, 352), closed=False), "#7a2c10", 6)
    for a, b in ((30, 70), (118, 158)):
        s = t.layer("sheen", root)
        shine(s, case, case.bbox(), a, b, 0.5)
    for x, t0, c_ in ((96, 12, "#ffd08a"), (60, 70, "#ffffff"), (116, 122, "#ffd08a")):
        # Notes rise from the speaker.
        pts = [(x + 14 * math.sin(i * 1.7), 190 - i * 34) for i in range(5)]

        def note(l, c_=c_):
            l.stroke(svg("M-4 14 L-4 -18 L18 -24 L18 8"), "#5c260c", 14)
            for e in (ell(-10, 14, 9, 7, -20), ell(12, 8, 9, 7, -20)):
                l.stroke(e, "#5c260c", 8)
            l.stroke(svg("M-4 14 L-4 -18 L18 -24 L18 8"), c_, 6)
            for e in (ell(-10, 14, 9, 7, -20), ell(12, 8, 9, 7, -20)):
                l.fill(e, c_)
        mote(t, pts, t0, t0 + 54, shape=note, parent=root)
    spark(t, 112, 214, 4, 38, parent=root)
    spark(t, 412, 400, 96, 34, parent=root)


@trophy("air_week")
def mic(t):
    t.poster = 24
    ground(t, y=486, r=110)
    sway = B(lambda f: 3.4 * math.sin(TAU * f / END) + 1.4 * math.sin(TAU * 3 * f / END), 4)
    stand = t.layer("stand")
    plinth(stand, 256, 446, 150, 20, SILVER, r=10)
    stem = poly((256, 360), (256, 446), closed=False)
    stand.stroke(stem, SILVER.dark, 33)
    stand.stroke(stem, lin((246, 0), (268, 0), *SILVER.fill[:6]), 18)
    root = t.null("root", pivot=(256, 384), r=sway)
    waves(t, root, 256, 190, "#8fd2ff", (0, 180), r0=146, step=30, n=3, w=11, spread_=26)
    yoke = t.layer("yoke", root)
    y = join(arc(256, 262, 128, 118, 0, 180, 6), closed=False)
    yoke.stroke(y, SILVER.dark, 31)
    yoke.stroke(y, lin((128, 250), (384, 380), *SILVER.fill), 16)
    yoke.stroke(y.move(-2, -4), SILVER.hi, 4, o=80)
    body(yoke, rrect(230, 366, 52, 34, 10), SILVER, w=8)
    l = t.layer("mic", root)
    head = spline((256, 30), (340, 62), (366, 150), (352, 262), (312, 328), (256, 342), (200, 328), (160, 262), (146, 150), (172, 62))
    l.stroke(head.move(6, 8), SILVER.dark, 16)
    l.stroke(head, SILVER.dark, 16)
    l.fill(head, lin((146, 60), (366, 90), *round_bands(SILVER)))
    grill = t.layer("grill", root)
    grill.clip(head)
    for i in range(9):
        x = 256 + 104 * math.sin(math.radians(-72 + 18 * i))
        bend = (x - 256) * 0.22
        top = spline((x - bend, 24), (x + bend * 0.2, 90), (x + bend * 0.35, 160), closed=False)
        low = spline((x + bend * 0.3, 216), (x, 280), (x - bend * 1.2, 346), closed=False)
        for p in (top, low):
            grill.stroke(p, "#172456", 15)
            grill.stroke(p, "#31eaff", 6, o=B(lambda f, i=i: 86 * smooth(math.sin(TAU * (5*f/END - i/9))), 3))
            grill.stroke(p.move(-5, 0), "#ffffff", 3.4, o=70)
    band = poly((120, 158), (392, 158), (392, 220), (120, 220))
    grill.fill(band, SILVER.dark)
    grill.fill(poly((120, 166), (392, 166), (392, 212), (120, 212)), lin((146, 160), (366, 190), *round_bands(SILVER)))
    grill.stroke(poly((120, 170), (392, 170), closed=False), "#ffffff", 4, o=90)
    spine = poly((236, 20), (276, 20), (276, 360), (236, 360))
    grill.fill(spine, SILVER.dark)
    grill.fill(poly((243, 20), (269, 20), (269, 360), (243, 360)), lin((243, 0), (269, 0), "#c3cedd", "#ffffff", "#aebacd", "#76849f"))
    grill.fill(head, lin((256, 30), (256, 342), (0, "#ffffff", 0.3), (0.35, "#ffffff", 0), (0.6, "#1d2740", 0), (1, "#1d2740", 0.55)))
    top = t.layer("sign", root)
    top.stroke(head, lin((150, 40), (360, 330), *SILVER.line), 8)
    top.stroke(arc(256, 160, 96, 116, 196, 246, 4), "#ffffff", 8, o=85)
    for a, b in ((20, 60), (112, 152)):
        shine(top, head, head.bbox(), a, b, 0.6)
    # The sign «on air» breathes.
    plate = rrect(188, 160, 136, 58, 15)
    # The recessed meters pulse separately under the glass on the two sides.
    for side in (-1, 1):
        x = 256 + side*85
        top.fill(rrect(x-9, 165, 18, 49, 5), "#16284b")
        for i in range(5):
            shade = "#69ffe7" if i < 3 else "#ffe27c"
            top.fill(rrect(x-5, 202-i*8, 10, 5, 1.5), shade,
                     o=B(lambda f, i=i, side=side: 30 + 70*smooth(2.5-i*0.6 + math.sin(TAU*f/30+side)), 3))
    glow(top, (256, 189), 118, "#ff3b3b", 0.75, opacity=B(lambda f: 55 + 45 * math.sin(TAU * 3 * f / END), 5))
    top.stroke(plate, "#4a0712", 15)
    top.fill(plate, lin((188, 160), (324, 218), "#ff6a5e", "#f0263a", "#b80f25"))
    top.stroke(plate.inset(6), lin((188, 160), (300, 218), (0, "#ffe0da", 0.95), (1, "#ffe0da", 0)), 4)
    top.fill(text("ON AIR", FONT, 32, 255, 190, 0), B(lambda f: mix("#ffd9d2", "#ffffff", 0.5 + 0.5 * math.sin(TAU * 3 * f / END)), 5))
    spark(t, 196, 80, 2, 42, parent=root)
    spark(t, 338, 288, 70, 36, parent=root)
    spark(t, 330, 96, 128, 40, parent=root)


@trophy("air_month", fit=(0.95, (256, 256)))
def satellite(t):
    t.poster = 20
    tilt = t.null("root", pivot=(256, 256), r=B(lambda f: -24 + 5 * math.sin(TAU * f / END), 5), d=B(lambda f: (5 * math.sin(TAU * f / END + 1), -9 * math.sin(TAU * f / END)), 5))
    # The month it has been up for: a moon behind it.
    moon = t.layer("moon", pivot=(372, 120), d=B(lambda f: (0, 5 * math.sin(TAU * f / END + 2)), 6))
    glow(moon, (372, 120), 130, "#cfe0ff", 0.35)
    moon.fill(ell(372, 120, 66), "#39446a")
    moon.fill(ell(372, 120, 58), rad((350, 96), 96, (0, "#ffffff"), (0.45, "#dfe6f6"), (1, "#8d9cc4")))
    for x, y, r in ((352, 104, 12), (392, 92, 8), (396, 138, 14), (360, 146, 7)):
        moon.fill(ell(x, y, r), "#9aa8cc", o=80)
        moon.stroke(arc(x, y, r - 1, r - 1, 20, 160, 3), "#ffffff", 3, o=80)
    sway = (lambda f: 16 * math.sin(TAU * f / END + 0.5))
    blue = enamel("#2456d8")
    pan = t.layer("panels", tilt, pivot=(256, 270))
    for side in (-1, 1):
        p = pan.group(pivot=(256, 270), s=B(lambda f, side=side: (100, 100 * math.cos(math.radians(18 + side * sway(f)))), 5))
        x0, x1 = (256 + side * 92, 256 + side * 236)
        p.stroke(poly((256, 270), (x1, 270), closed=False), GOLD.dark, 21)
        p.stroke(poly((256, 270), (x1, 270), closed=False), lin((0, 264), (0, 277), *GOLD.fill[:4]), 9)
        q = rrect(min(x0, x1), 206, 144, 128, 9)
        p.stroke(q, GOLD.dark, 19)
        p.stroke(q, lin((min(x0, x1), 206), (max(x0, x1), 334), *GOLD.fill), 8)
        p.fill(q, lin((min(x0, x1), 200), (max(x0, x1), 340), "#6be6ff", "#2660f1", "#3736c5", "#62bfff", "#19257d"))
        for i in range(1, 4):
            x = min(x0, x1) + 36 * i
            p.stroke(poly((x, 208), (x, 332), closed=False), "#0c1f66", 5)
        for y in (249, 291):
            p.stroke(poly((min(x0, x1) + 2, y), (max(x0, x1) - 2, y), closed=False), "#0c1f66", 5)
        p.stroke(poly((min(x0, x1) + 6, 211), (max(x0, x1) - 6, 211), closed=False), "#cfe6ff", 4, o=85)
        for a, b in ((20, 64), (104, 150)):
            shine(p, q, q.bbox(), a + (6 if side > 0 else 0), b + (6 if side > 0 else 0), 0.75)
    l = t.layer("body", tilt)
    box = poly((204, 206), (308, 206), (320, 226), (320, 320), (308, 340), (204, 340), (192, 320), (192, 226), r=8)
    l.stroke(box, GOLD.dark, 16)
    body(l, box, GOLD, w=6, edge=6)
    for p in (svg("M196 250 L228 232 L262 252 L316 226")[0], svg("M196 300 L240 286 L276 312 L316 292")[0], svg("M228 232 L240 286 L222 338")[0], svg("M262 252 L276 312 L264 338")[0]):
        l.stroke(p, GOLD.lo, 3.4, o=55)
        l.stroke(p.move(1.5, 3), GOLD.hi, 2.6, o=70)
    for x, c in ((226, "#ff4d4d"), (256, "#5dff9b"), (286, "#58c4ff")):
        l.fill(ell(x, 322, 8), GOLD.dark)
        i = (x - 226) // 30
        l.fill(ell(x, 322, 5), B(lambda f, c=c, i=i: mix(mix(c, "#301000", 0.55), c, 0.5 + 0.5 * math.sin(TAU * (3 * f / END - i / 3))), 5))
    jewel(l, 256, 270, 24, "#1ecdf5")
    dish = t.layer("dish", tilt, pivot=(256, 206), r=B(lambda f: 10 * math.sin(TAU * f / END + 2.2), 5))
    waves(t, dish, 256, 84, "#ffe08a", (-90,), r0=26, step=22, n=3, w=9, spread_=44)
    neck = poly((246, 170), (266, 170), (272, 210), (240, 210), r=3)
    body(dish, neck, SILVER, w=8)
    cup = join(arc(256, 118, 92, 26, 180, 0, 6).reverse().reverse(), spline((348, 118, 0), (316, 164), (256, 184), (196, 164), (164, 118, 0), closed=False))
    dish.stroke(cup, SILVER.dark, 16)
    dish.fill(cup, lin((164, 110), (348, 150), *round_bands(SILVER)))
    rim = ell(256, 118, 92, 26)
    dish.fill(rim, lin((170, 100), (340, 140), "#8b99b2", "#d5deea", "#ffffff", "#c3cedd"))
    dish.stroke(rim, SILVER.dark, 6)
    dish.stroke(arc(256, 118, 86, 22, 20, 160, 5), "#ffffff", 4, o=90)
    for x in (206, 306):
        dish.stroke(poly((x, 120), (256, 88), closed=False), SILVER.dark, 6)
    dish.fill(ell(256, 84, 14), GOLD.dark)
    dish.fill(ell(256, 84, 9), rad((252, 80), 12, (0, "#ffffff"), (0.5, "#ffd45a"), (1, "#c9771a")))
    for i, (x, y, r, t0) in enumerate(((60, 96, 20, 0), (446, 330, 18, 44), (120, 430, 22, 86), (404, 440, 16, 120), (40, 260, 14, 130))):
        spark(t, x, y, t0, r, 50, 90, (0, 0), "#fff4cf")
    spark(t, 214, 222, 24, 40, parent=tilt)
    spark(t, 392, 220, 78, 40, parent=tilt)
    spark(t, 134, 322, 118, 38, parent=tilt)


def pawn(t, parent, x, y, k, mat, t0, h=44, name="pawn", crown=None, blink=90, period=1, face=True):
    """A person of the board: hops once, with weight, and looks at you."""
    air = 34

    def hopy(f):
        out = 0.0
        for n in range(period):
            s = t0 + n * END // period
            if s <= f <= s + air:
                q = (f - s) / air
                out = -h * 4 * q * (1 - q)
        return out

    def sc(f):
        v = 0.0
        for n in range(period):
            s = t0 + n * END // period
            v += 9 * smooth((f - s + 12) / 10) * (1 - smooth((f - s + 2) / 5)) if f < s + 4 else 0
            v += -7 * (1 - abs(2 * (f - s) / air - 1)) if s < f < s + air else 0
            v += ring(f, s + air, 11, 24, 0.08)
        v *= clamp((END - f) / 8) if f > END - 8 else 1
        return 100 * k * (1 + v / 100), 100 * k * (1 - v / 100)
    sh = t.layer("shade", parent, pivot=(x, y), s=B(lambda f: (100 + hopy(f) * 0.8,) * 2, 4))
    sh.fill(ell(x, y, 66 * k, 15 * k), "#000000", o=30)
    l = t.layer(name, parent, pivot=(x, y), d=B(lambda f: (0, hopy(f)), 2), s=B(sc, 2))
    b = spline((x - 26, y - 128), (x + 26, y - 128), (x + 34, y - 92), (x + 62, y - 26), (x + 62, y - 4), (x + 30, y + 10),
               (x - 30, y + 10), (x - 62, y - 4), (x - 62, y - 26), (x - 34, y - 92))
    head = ell(x, y - 168, 52)
    for p in (b, head):
        l.stroke(p, mat.dark, 15 / max(k, 0.7))
    body(l, b, mat, w=6, edge=6, ang=50)
    base = arc(x, y - 20, 60, 15, 14, 166, 4)
    l.stroke(base, mat.dark, 5, o=60)
    l.stroke(base.move(0, 5), mat.hi, 3.4, o=70)
    col = ell(x, y - 124, 38, 11)
    l.stroke(col, mat.dark, 12)
    l.fill(col, lin((x - 38, y - 130), (x + 38, y - 116), mat.hi, mat.fill[0], mat.fill[-1]))
    body(l, head, mat, w=6, edge=6)
    l.fill(head, rad((x - 18, y - 190), 82, (0, "#ffffff", 0.55), (0.4, "#ffffff", 0), (1, mat.dark, 0.4)))
    # Different expressions across the crowd. The leader wears the team colours.
    if k > 1:
        ribbon = poly((x-26, y-116), (x, y-104), (x+26, y-116), (x+31, y-82),
                      (x, y-94), (x-31, y-82), r=6)
        body(l, ribbon, enamel("#df154d" if crown else "#2d62ca"), w=5, edge=3)
        jewel(l, x, y-99, 8, "#ec3d50" if crown else "#1acde8")
    if face:
        eye = B(lambda f: (100, 100 * (1 - 0.92 * smooth((f - blink) / 3) * (1 - smooth((f - blink - 6) / 5)))), 2)
        for s in (-1, 1):
            l.fill(ell(x + s * 32, y - 149, 8, 5), "#ff91ac", o=82)
            g = l.group(pivot=(x + s * 18 + 4, y - 166), s=eye)
            g.fill(ell(x + s * 18 + 4, y - 166, 7.5, 12), "#1d1426")
            g.fill(ell(x + s * 18 + 2, y - 171, 2.8, 4), "#ffffff")
        if x > 300 or k > 1:
            l.fill(ell(x + 3, y - 146, 10, 9), "#39112d")
            l.fill(ell(x + 3, y - 142, 7, 4), "#ff7b99")
        else:
            l.stroke(arc(x + 4, y - 154, 10, 9, 25, 155, 3), "#1d1426", 4.6)
    if crown:
        crown(l, x, y - 214)
    return l


@trophy("crowd_25")
def company(t):
    ground(t, y=470, r=190)
    pawn(t, None, 130, 428, 0.98, enamel("#2f8cff"), 46, blink=20)
    pawn(t, None, 382, 428, 0.98, enamel("#34c77b"), 76, blink=130)
    pawn(t, None, 256, 462, 1.38, BRONZE, 14, 46, blink=96)
    for i, (x, y, t0) in enumerate(((130, 190, 58), (382, 190, 88), (256, 96, 26))):
        spark(t, x + 34, y + 10, t0, 34, 44)
    spark(t, 210, 196, 136, 40)


@trophy("crowd_100", fit=(0.96, (256, 490)))
def crowd(t):
    ground(t, y=474, r=220)
    cols = ("#ff5a6b", "#ffb52e", "#9a6bff", "#2fc2d6", "#ff7d3c", "#34c77b", "#2f8cff", "#ff6ab0")
    rows = (((70, 300, 0.62), (168, 284, 0.62), (344, 284, 0.62), (442, 300, 0.62)), ((96, 392, 0.8), (416, 392, 0.8)), ((158, 462, 0.94), (354, 462, 0.94)))
    i = 0

    def crown(l, x, y):
        c = poly((x - 42, y + 14), (x - 52, y - 34), (x - 24, y - 12), (x, y - 48), (x + 24, y - 12), (x + 52, y - 34), (x + 42, y + 14), r=4)
        l.stroke(c, GOLD.dark, 13)
        body(l, c, GOLD, w=5, edge=4)
        for dx, dy, col in ((-52, -36, "#ff4d63"), (0, -50, "#4fb6ff"), (52, -36, "#ff4d63")):
            l.fill(ell(x + dx, y + dy, 10), GOLD.dark)
            l.fill(ell(x + dx, y + dy, 6.4), rad((x + dx - 2, y + dy - 2), 8, (0, "#ffffff"), (0.5, col), (1, tone(col, -0.2))))
    def add(row):
        nonlocal i
        for x, y, k in row:
            # The hop runs through the crowd from the left to the right, like a wave in a stadium.
            pawn(t, None, x, y, k, enamel(cols[i]), 12 + round((x - 60) / 400 * 66), 46 * k + 8, blink=(i * 37) % 150 + 6)
            i += 1
    add(rows[0])
    add(rows[1])
    pawn(t, None, 256, 430, 1.34, SILVER, 100, 40, crown=crown, blink=40)
    add(rows[2])
    spark(t, 212, 172, 0, 44)
    spark(t, 300, 92, 118, 44)
    spark(t, 444, 196, 84, 32)
    spark(t, 88, 206, 34, 32)
