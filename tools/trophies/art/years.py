"""Two years, three years, ten torrents saved, a hundred nights."""
from art import trophy
from art.beasts import drop, part, sea, sway
from art.nature import tuft
from parts import *  # noqa: F403


def lantern(t, parent, x, y, k=1.0, ph=0.0, length=26):
    """A small lamp that swings on its string and glows."""
    l = t.layer("lantern", parent, pivot=(x, y), r=B(lambda f: 9 * math.sin(TAU * (2 * f / END + ph)), 5), s=(100 * k, 100 * k))
    l.stroke(poly((x, y), (x, y + length), closed=False), "#3a1d10", 5)
    glow(l, (x, y + length + 20), 54, "#ffd66b", 0.8, opacity=B(lambda f: 78 + 22 * math.sin(TAU * (3 * f / END + ph)), 5))
    b = rrect(x - 13, y + length + 4, 26, 32, 9)
    l.stroke(b, GOLD.dark, 12)
    l.fill(b, rad((x - 3, y + length + 16), 24, (0, "#ffffff"), (0.4, "#fff0a0"), (1, "#ffb52e")))
    for yy in (y + length + 2, y + length + 38):
        l.stroke(poly((x - 9, yy), (x + 9, yy), closed=False), GOLD.dark, 10)
        l.stroke(poly((x - 9, yy), (x + 9, yy), closed=False), GOLD.fill[1], 3.6)
    return l


@trophy("veteran_2", fit=(0.97, (256, 490)))
def tree_house(t):
    """In its second year the oak has a tenant."""
    ground(t, y=486, r=176)
    grass, bark, plank, roof = enamel("#58b947"), enamel("#8a5a34"), enamel("#d2924e"), enamel("#d8453a")
    hill = t.layer("hill")
    h = spline((44, 476, 0), (92, 432), (176, 406), (256, 398), (336, 406), (420, 432), (468, 476, 0), (256, 492))
    part(hill, h, grass, w=7, edge=7, ang=80, skirt=16)
    for x, y in ((104, 456), (190, 438), (400, 456), (342, 440)):
        hill.stroke(svg(f"M{x - 9} {y} L{x - 4} {y - 14} L{x} {y} L{x + 6} {y - 17} L{x + 10} {y}"), grass.dark, 5, o=70)
    tree = t.null("tree", pivot=(256, 430), r=B(sway(1.1), 6))
    tuft(t, tree, "leaves back l", 122, 176, 78, "#379338", 0.5)
    tuft(t, tree, "leaves back r", 392, 178, 78, "#379338", 1.6)
    tuft(t, tree, "leaves back m", 256, 94, 84, "#41a43d", 2.8)
    tr = t.layer("trunk", tree)
    trunk = spline((178, 436, 0), (212, 408), (216, 350), (196, 300), (126, 238, 0), (148, 218, 0), (222, 262), (256, 268), (290, 262), (364, 218, 0), (388, 238, 0),
                   (316, 302), (298, 350), (302, 408), (336, 436, 0), (290, 424), (256, 440), (222, 424))
    part(tr, trunk, bark, w=7, edge=6, ang=15, skirt=16)
    # The ladder up to the door.
    ld = t.layer("ladder", tree)
    rails = [poly((x, 296), (x - 10, 446), closed=False) for x in (238, 282)]
    ld.stroke(rails, plank.dark, 17)
    for i in range(6):
        y = 312 + i * 24
        rung = poly((238 - (y - 296) * 0.067, y), (282 - (y - 296) * 0.067, y), closed=False)
        ld.stroke(rung, plank.dark, 16)
        ld.stroke(rung, plank.fill[0], 6.5)
    for x, p in zip((238, 282), rails):
        ld.stroke(p, lin((x - 12, 0), (x + 4, 0), *plank.fill), 7)
    hs = t.layer("house", tree)
    part(hs, poly((158, 152), (354, 152), (346, 288), (166, 288), r=6), plank, w=7, edge=6)
    for y in (178, 204, 230, 256):
        hs.stroke(poly((166, y), (348, y), closed=False), plank.dark, 4.5, o=60)
    glow(hs, (206, 208), 70, "#ffe26b", 0.5)
    pane = rrect(184, 186, 44, 44, 8)
    hs.stroke(pane, plank.dark, 15)
    hs.fill(pane, B(lambda f: mix("#ffd24a", "#fff3b0", 0.5 + 0.5 * math.sin(TAU * 3 * f / END)), 6))
    # Somebody walks past the window.
    who = t.layer("who", tree)
    who.clip(pane.inset(3))
    g = who.group(d=K((0, (-50, 0), "hold"), (40, (-50, 0), "io"), (72, (0, 0), "hold"), (112, (0, 0), "io"), (144, (52, 0), "hold"), (END, (52, 0))))
    g.fill([ell(206, 208, 11), ell(206, 238, 19, 20)], "#8a4a1c")
    hs = t.layer("frame", tree)
    hs.stroke(poly((206, 188), (206, 228), closed=False), plank.dark, 6)
    hs.stroke(poly((186, 208), (226, 208), closed=False), plank.dark, 6)
    door = join(arc(286, 228, 27, 27, 180, 360, 5), poly((313, 288), (259, 288), closed=False))
    hs.stroke(door, plank.dark, 14)
    hs.fill(door, lin((260, 200), (312, 288), "#a8562c", "#7d3a1a", "#5a2610"))
    hs.stroke(poly((286, 206), (286, 284), closed=False), plank.dark, 4, o=70)
    hs.fill(ell(303, 250, 4.6), GOLD.fill[1])
    gable = poly((256, 84), (364, 152), (148, 152), r=4)
    hs.stroke(gable, plank.dark, 13)
    hs.fill(gable, lin((160, 90), (350, 152), *plank.fill))
    hs.stroke(ell(256, 128, 13), plank.dark, 8)
    hs.fill(ell(256, 128, 11), "#fff0a0")
    part(hs, poly((256, 70), (388, 148), (376, 172), (256, 104), (136, 172), (124, 148), r=6), roof, w=7, edge=6)
    part(hs, rrect(134, 284, 244, 24, 8), bark, w=6, edge=5, ang=80)
    for x in (150, 200, 312, 362):
        hs.stroke(poly((x, 254), (x, 288), closed=False), plank.dark, 14)
        hs.stroke(poly((x, 254), (x, 288), closed=False), plank.fill[0], 5)
    for x0, x1 in ((148, 204), (310, 364)):
        hs.stroke(poly((x0, 254), (x1, 254), closed=False), plank.dark, 15)
        hs.stroke(poly((x0, 254), (x1, 254), closed=False), plank.fill[0], 6)
    # A short string of pennants over the front porch.
    hs.stroke(spline((164, 160), (250, 180), (348, 160), closed=False), "#70341d", 5)
    for i in range(-2, 3):
        x, y = 256 + i*30, 180-i*i*2.7
        flag = hs.group(pivot=(x, y), r=B(wave(9, 3, 0.125*i, -6*i), 4))
        flag.fill(poly((x-13, y), (x+13, y), (x, y+24), r=2), ("#ffda2e", "#ec2341", "#29d3ed")[i%3])
    # A swing under the bough.
    sg = t.layer("swing", tree, pivot=(390, 250), r=B(lambda f: 15 * math.sin(TAU * 2 * f / END), 3))
    for x in (374, 408):
        sg.stroke(poly((x, 246), (x, 366), closed=False), "#6a4218", 10)
        sg.stroke(poly((x, 246), (x, 366), closed=False), "#f0d09a", 3.6)
    part(sg, rrect(360, 360, 62, 17, 6), plank, w=5, edge=3, ang=80, skirt=13)
    lantern(t, tree, 132, 244, 0.95, 0.2)
    tuft(t, tree, "leaves l", 112, 124, 70, "#57b93f", 3.7, 1.2)
    tuft(t, tree, "leaves r", 402, 130, 70, "#4fb13c", 4.9, 1.2)
    tuft(t, tree, "leaves r2", 432, 220, 48, "#6cca48", 2.2, 1.1, 8)
    tuft(t, tree, "leaves l2", 78, 214, 46, "#6cca48", 5.4, 1.1, 8)
    tuft(t, tree, "leaves m", 256, 54, 50, "#6cca48", 6.1, 1.2, 8)
    for i, (x, y, t0) in enumerate(((96, 250, 8), (430, 250, 64), (330, 60, 106))):
        pts = [(x + 24 * math.sin(k * 5 + i) + 14 * k, y + 190 * k) for k in (0, 0.2, 0.4, 0.6, 0.8, 1)]
        q = t.layer("leaf", pivot=(0, 0), ip=t0, op=t0 + 72, d=K(*[(t0 + round(72 * j / 5), p, "lin") for j, p in enumerate(pts)]),
                    r=B(lambda f, i=i: 60 * math.sin(f * 0.1 + i), 5, t0, t0 + 72), s=K((t0, (0, 0), "out"), (t0 + 12, (100, 100), "hold"), (t0 + 58, (100, 100), "in"), (t0 + 72, (0, 0))))
        p = leaf(0, 12, 0, 26, 15)
        q.stroke(p, "#1c5a1c", 8)
        q.fill(p, ("#8be04e", "#ffc24a", "#6cca48")[i])
    spark(t, 180, 142, 6, 38, parent=tree)
    spark(t, 340, 110, 72, 40, parent=tree)
    spark(t, 120, 100, 130, 34, parent=tree)


@trophy("veteran_3", fit=(0.95, (256, 250)))
def golden_tree(t):
    """In its third year it does not need the ground any more."""
    back = t.layer("halo", pivot=(256, 190), s=B(lambda f: (100 + sway(5, 2)(f),) * 2, 6))
    glow(back, (256, 190), 250, "#ffc93a", 0.45)
    isle = t.null("isle", pivot=(256, 300), d=B(lambda f: (0, 10 * math.sin(TAU * f / END)), 5), r=B(lambda f: 1.2 * math.sin(TAU * f / END + 1.2), 6))
    rock, grass, bark = enamel("#7d7396"), enamel("#58b947"), enamel("#9a5f30")
    for x, y, r, ph in ((96, 424, 15, 0.1), (424, 424, 18, 0.5), (150, 470, 10, 0.75)):
        # Crumbs of the rock that hang beside it.
        g = t.layer("crumb", pivot=(x, y), d=B(lambda f, ph=ph: (0, 13 * math.sin(TAU * (f / END + ph))), 5), r=B(lambda f, ph=ph: 12 * math.sin(TAU * (f / END + ph + 0.2)), 6))
        part(g, poly((x - r, y - r * 0.5), (x - r * 0.2, y - r), (x + r, y - r * 0.4), (x + r * 0.5, y + r * 0.8), (x - r * 0.5, y + r * 0.7), r=3), rock, w=4, edge=3, skirt=12)
    rk = t.layer("rock", isle)
    cone = poly((78, 356), (434, 356), (404, 398, 10), (352, 412, 8), (330, 452, 10), (284, 462, 8), (256, 500, 8), (232, 462, 8), (186, 446, 10), (160, 406, 8), (106, 396, 10))
    part(rk, cone, rock, w=7, edge=7)
    for q, o in ((poly((150, 372), (196, 372), (184, 430)), 27), (poly((300, 372), (356, 372), (322, 438)), 21), (poly((226, 380), (270, 380), (252, 470)), 18)):
        rk.fill(q, "#ffffff", o=o)
    for q in (poly((204, 372), (192, 410), (206, 438), closed=False), poly((292, 376), (300, 420), (282, 452), closed=False)):
        rk.stroke(q, rock.dark, 6, o=70)
    gr = t.layer("grass", isle)
    top = spline((62, 350, 0), (100, 322), (180, 308), (256, 304), (332, 308), (412, 322), (450, 350, 0), (420, 372), (392, 358), (360, 378), (322, 362), (284, 382), (246, 364),
                 (206, 380), (168, 362), (130, 376), (96, 362))
    part(gr, top, grass, w=7, edge=7, ang=80, skirt=16)
    # A pool at the lip of the waterfall.
    gr.fill(ell(341, 343, 49, 11), "#2ec7ff")
    gr.stroke(arc(341, 343, 36, 7, 180, 328), "#b2ffff", 5)
    # A spring that runs over the edge.
    w = t.layer("water", isle)
    fall = spline((352, 336), (388, 334), (408, 352), (412, 404), (414, 470, 0), (370, 470, 0), (372, 404), (368, 356))
    down = ((0, 336), (0, 468))
    w.stroke(fall, lin(*down, (0, "#1c6fc4", 1), (0.55, "#1c6fc4", 1), (0.9, "#1c6fc4", 0.0), (1, "#1c6fc4", 0.0)), 13)
    w.fill(fall, lin(*down, (0, "#e9fbff", 1), (0.35, "#6cc6ff", 1), (0.6, "#8fdcff", 0.9), (0.92, "#d8f6ff", 0.0), (1, "#d8f6ff", 0.0)))
    for dx in (-9, 3, 14):
        w.stroke(spline((372 + dx * 0.6, 346), (388 + dx, 372), (391 + dx, 430), closed=False), lin(*down, (0, "#ffffff", 0.9), (0.5, "#ffffff", 0.7), (0.8, "#ffffff", 0.0), (1, "#ffffff", 0.0)), 4)
    for i in range(6):
        # Where it ends in the air it is only spray.
        t0 = (i * 29) % 138
        mote(t, [(386 + 5 * (i % 4), 420), (378 + 9 * (i % 4), 446), (372 + 13 * (i % 4), 466)], t0, t0 + 38, 5 + i % 3, ("#e9fbff", "#8fdcff")[i % 2], parent=isle)
    for i in range(4):
        t0 = i * 45
        g = t.layer("stream", isle, pivot=(0, 0), ip=t0, op=min(END, t0 + 45), d=K((t0, (378 + 6 * (i % 3), 350), "in"), (t0 + 45, (384 + 5 * (i % 3), 436))),
                    o=K((t0, 0, "out"), (t0 + 10, 95, "in"), (t0 + 45, 0)))
        g.stroke(poly((0, 0), (1, 22), closed=False), "#ffffff", 5)
    tree = t.null("tree", isle, pivot=(256, 340), r=B(sway(1.3, 1, 0.1), 6))
    tuft(t, tree, "gold back l", 130, 176, 74, "#e08a1c", 0.5)
    tuft(t, tree, "gold back r", 384, 178, 76, "#d97f14", 1.6)
    tuft(t, tree, "gold back m", 256, 84, 78, "#e8981f", 2.8)
    tr = t.layer("trunk", tree)
    trunk = spline((166, 356, 0), (206, 330), (214, 280), (190, 222), (150, 186, 0), (172, 172, 0), (224, 206), (250, 216), (262, 168, 0), (284, 168, 0), (288, 216), (322, 198),
                   (350, 172, 0), (370, 188, 0), (318, 246), (302, 286), (308, 330), (350, 356, 0), (300, 346), (256, 364), (212, 346))
    part(tr, trunk, bark, w=7, edge=6, ang=15, skirt=16)
    three = text("3", FONT, 58, 257, 290, 0)
    tr.stroke(three, bark.dark, 13)
    tr.fill(three, lin((240, 270), (276, 312), *GOLD.fill[1:6]))
    tuft(t, tree, "gold l", 160, 122, 78, "#ffb52e", 3.7, 1.2)
    tuft(t, tree, "gold r", 356, 124, 80, "#f9a825", 4.9, 1.2)
    tuft(t, tree, "gold m", 256, 148, 74, "#ffcf45", 6.1, 1.3)
    for x, y, k, ph in ((118, 206, 0.9, 0.0), (206, 196, 0.8, 0.35), (312, 200, 0.85, 0.6), (404, 208, 0.9, 0.85)):
        lantern(t, tree, x, y, k, ph, 20)
    for i in range(10):
        t0 = (i * 37) % 112
        x = 110 + (i * 83) % 292
        pts = [(x + 22 * math.sin(k * 5 + i), 170 + (i * 29) % 60 + 170 * k) for k in (0, 0.25, 0.5, 0.75, 1)]

        def gold_leaf(g, i=i):
            q = g.group(r=B(lambda f, i=i: 70 * math.sin(f * 0.09 + i), 6))
            p = leaf(0, 11, 0, 24, 14)
            q.stroke(p, "#8a4405", 8)
            q.fill(p, ("#ffd84f", "#ff9d2e", "#fff0a0")[i % 3])
        mote(t, pts, t0, t0 + 66, parent=isle, shape=gold_leaf)
    spark(t, 170, 92, 4, 44, parent=tree, tint="#fff0a0")
    spark(t, 340, 96, 60, 40, parent=tree, tint="#fff0a0")
    spark(t, 256, 150, 112, 46, parent=tree, tint="#fff0a0")
    spark(t, 100, 336, 138, 34, parent=isle)


@trophy("rescuer_10", fit=(0.88, (252, 256)))
def helicopter(t):
    """The life-ring had to learn to fly."""
    red, steel = enamel("#ee3340"), SILVER
    white = Mat(red.line, ["#ffffff", "#f2f5fb", "#cfd8e8"], "#ffffff", "#8592b3")
    for x, y, w_, t0 in ((40, 120, 90, 10), (400, 330, 80, 60), (60, 300, 70, 110)):
        g = t.layer("wind", pivot=(0, 0), ip=t0, op=t0 + 50, d=K((t0, (60, 0), "soft"), (t0 + 50, (-60, 0))), o=K((t0, 0, "out"), (t0 + 14, 75, "in"), (t0 + 50, 0)))
        g.stroke(poly((x, y), (x + w_, y), closed=False), "#cfe0f5", 7)
    fly = t.null("fly", pivot=(256, 200), d=B(lambda f: (8 * math.sin(TAU * f / END), 9 * math.sin(TAU * 2 * f / END + 0.8)), 4), r=B(lambda f: -4 + 3.2 * math.sin(TAU * f / END + 0.9), 5))
    # The rope, and the ring on it, a little behind in every swing.
    rp = t.null("rope", fly, pivot=(236, 268), r=B(lambda f: 9 * math.sin(TAU * f / END - 0.6), 4))
    r_ = t.layer("rope", rp)
    r_.stroke(poly((236, 262), (236, 372), closed=False), "#5a3a18", 14)
    r_.stroke(poly((236, 262), (236, 372), closed=False), "#f3d9a4", 5.5)
    c = (236, 424)
    ring_ = [ell(*c, 58), ell(*c, 28).reverse()]
    r_.stroke(ring_, "#7a0f1c", 15)
    r_.fill(ring_, lin((190, 380), (280, 470), "#ffffff", "#f2f5fb", "#cfd8e8"))
    for i in range(4):
        a0, a1 = 45 + 90 * i - 24, 45 + 90 * i + 24
        r_.fill(join(arc(*c, 58, 58, a0, a1, 3), arc(*c, 28, 28, a1, a0, 3)), lin((190, 380), (280, 470), *red.fill))
    r_.fill(ring_, rad(c, 58, (0.48, "#3a0a18", 0.5), (0.62, "#3a0a18", 0.05), (0.76, "#ffffff", 0.3), (0.88, "#3a0a18", 0.0), (1, "#3a0a18", 0.45)))
    r_.stroke(arc(*c, 47, 47, 190, 286, 5), "#ffffff", 6, o=85)
    r_.stroke(ring_, "#7a0f1c", 6)
    part(r_, ell(236, 366, 12), GOLD, w=4, edge=0.1, hi=0, lo=0, skirt=12)
    tl = t.layer("boom", fly)
    part(tl, poly((436, 152), (452, 84, 10), (486, 78, 10), (478, 156), r=4), red, w=6, edge=5)
    part(tl, spline((296, 168, 0), (380, 160), (462, 138, 0), (470, 160, 0), (388, 204), (300, 246, 0), k=0.4), red, w=7, edge=6)
    tl.fill(text("10", FONT, 26, 388, 180, -1), "#ffffff")
    rot2 = t.layer("tail rotor", fly, pivot=(464, 112), r=K((0, 0, "lin"), (END, 360 * 9)))
    rot2.fill(ell(464, 112, 36), "#dfe8f7", o=26)
    for a in (0, 90):
        p = rrect(430, 106, 68, 12, 6).rot(a, (464, 112))
        rot2.stroke(p, steel.dark, 8)
        rot2.fill(p, "#e6edf5")
    part(tl, ell(464, 112, 9), GOLD, w=4, edge=0.1, hi=0, lo=0, skirt=10)
    sk = t.layer("skids", fly)
    for x0, x1 in ((176, 160), (272, 284)):
        sk.stroke(poly((x0, 262), (x1, 300), closed=False), steel.dark, 19)
        sk.stroke(poly((x0, 262), (x1, 300), closed=False), steel.fill[1], 7)
    skid = spline((86, 284), (106, 302), (150, 304), (324, 304), closed=False)
    sk.stroke(skid, steel.dark, 25)
    sk.stroke(skid, lin((0, 294), (0, 312), *steel.fill[:6]), 11)
    b = t.layer("body", fly)
    hull = spline((206, 124), (282, 132), (326, 170), (326, 222), (280, 266), (200, 276), (124, 264), (84, 222), (98, 166), (144, 132))
    part(b, hull, red, w=8, edge=9)
    low = t.layer("belly", fly)
    low.clip(hull.inset(4))
    low.fill(poly((60, 226), (350, 214), (350, 300), (60, 300)), lin((0, 214), (0, 280), *white.fill))
    low.stroke(poly((60, 226), (350, 214), closed=False), GOLD.fill[1], 8)
    b2 = t.layer("windows", fly)
    win = spline((92, 206), (106, 164), (150, 140), (196, 136), (200, 210), (150, 222), (100, 222))
    side = rrect(220, 146, 56, 58, 14)
    for q in (win, side):
        b2.stroke(q, red.dark, 14)
        b2.fill(q, lin((q.bbox()[0], 140), (q.bbox()[2], 220), "#d8f6ff", "#6cc6ff", "#1f6fd8"))
    b2.stroke(spline((116, 198), (126, 168), (156, 152), closed=False), "#ffffff", 9, o=85)
    b2.stroke(poly((234, 190), (258, 158), closed=False), "#ffffff", 7, o=75)
    cross = poly((272, 220), (284, 220), (284, 232), (296, 232), (296, 244), (284, 244), (284, 256), (272, 256), (272, 244), (260, 244), (260, 232), (272, 232), r=2)
    b2.fill(cross, "#e0222f")
    b2.stroke(hull, lin((90, 130), (326, 270), *red.line), 8)
    lamp = t.layer("lamp", fly)
    beam = lamp.group(pivot=(206, 280), r=B(wave(19, 1, 0.08, 26), 4))
    beam.fill(poly((196, 279), (216, 279), (283, 456), (129, 456)),
              lin((206, 280), (206, 455), (0, "#fff8b5", 0.76), (1, "#ffe586", 0)))
    glow(lamp, (206, 284), 40, "#ffd23f", 0.9, opacity=B(lambda f: 100 * smooth(math.sin(TAU * 5 * f / END) * 2), 3))
    part(lamp, ell(206, 280, 11, 9), enamel("#ffb52e"), w=4, edge=0.1, hi=0, lo=0, skirt=11)
    mast = t.layer("mast", fly)
    part(mast, poly((180, 108), (238, 108), (256, 136), (162, 136), r=8), steel, w=6, edge=4)
    mast.stroke(poly((209, 66), (209, 108), closed=False), steel.dark, 26)
    mast.stroke(poly((209, 66), (209, 108), closed=False), lin((200, 0), (218, 0), *steel.fill[:6]), 12)
    # Project four tapered blades in the tilted rotor plane. Rotating a group
    # inside that plane preserves their width even when looking down a blade.
    bl = t.layer("rotor", fly)
    plane = bl.group(pivot=(209, 66), s=(100, 13))
    plane.fill(ell(209, 66, 204), "#d2edff", o=20)
    plane.stroke(ell(209, 66, 204), "#e4faff", 4, o=46)
    hub = plane.group(pivot=(209, 66), r=K((0, 0, "lin"), (END, 360 * 7)))
    for i in range(4):
        blade = hub.group(pivot=(209, 66), r=i*90)
        blade.fill(join(arc(209, 66, 192, 192, -49, -3), arc(209, 66, 50, 50, -3, -49)),
                   "#cae7ff", o=35)
        blade.fill(poly((207, 52), (399, 40), (407, 88), (207, 77), r=7), "#eaf6ff")
        blade.fill(poly((362, 42), (389, 41), (394, 87), (366, 85)), "#ff9536")
    part(bl, ell(209, 64, 18, 13), GOLD, w=5, edge=3, skirt=13)
    for a, e in ((20, 60), (116, 154)):
        shine(b2, hull, hull.bbox(), a, e, 0.45)
    spark(t, 134, 160, 6, 42, parent=fly)
    spark(t, 300, 156, 76, 36, parent=fly)
    spark(t, 204, 388, 128, 40, parent=rp)


@trophy("night_100", fit=(0.97, (256, 490)))
def lighthouse(t):
    """A hundred nights the light did not go out."""
    sky = t.layer("sky")
    glow(sky, (256, 230), 250, "#6f8cff", 0.35)
    sky.fill(ell(256, 236, 206), rad((256, 130), 320, (0, "#4a5fb8"), (0.55, "#2a3a80"), (1, "#1a2454")))
    sky.stroke(ell(256, 236, 202), "#8aa0e0", 5, o=50)
    for i, (x, y, r) in enumerate(((110, 180, 5), (160, 96, 6), (376, 110, 5), (420, 220, 5), (330, 64, 4), (92, 268, 4), (412, 300, 4))):
        g = sky.group(pivot=(x, y), s=B(lambda f, i=i: (70 + 50 * math.sin(TAU * (2 * f / END + i * 0.3)),) * 2, 6))
        g.fill(spark_path(r * 3).move(x, y), "#e9f0ff")
    aurora(t, 236, 199, "#39ffe3")
    lamp = (256, 118)
    turn = (lambda f: TAU * (f / END + 0.06))

    def beam(name, j, front):
        """One of two beams: long to the side, short and wide when it looks at us. The layer
        shortens it, so its light always fades out at its very end."""
        def a(f):
            return turn(f) + math.pi * j

        def shape(f, k=1.0):
            x, z = math.cos(a(f)), math.sin(a(f))
            far, half = 232, (30 + 30 * abs(x) + 26 * max(z, 0)) * k
            y = lamp[1] + 26 * max(z, 0)
            return poly((lamp[0], lamp[1] - 9 * k), (lamp[0] + far, y - half), (lamp[0] + far, y + half), (lamp[0], lamp[1] + 9 * k))
        def short(f):
            x = math.cos(a(f))
            return 100 * math.copysign(max(abs(x), 0.03), x), 100

        l = t.layer(name, pivot=lamp, s=B(short, 2), o=B(lambda f: 100 if (math.sin(a(f)) > 0) == front else 0, 1))
        o = B(lambda f: 62 + 30 * max(math.sin(a(f)), 0), 4)
        l.fill(Morph(shape, 2), rad(lamp, 232, (0, "#fff6c0", 0.95), (0.35, "#ffe26b", 0.62), (0.7, "#ffd23f", 0.26), (0.98, "#ffd23f", 0.0), (1, "#ffd23f", 0.0)), o=o)
        l.fill(Morph(lambda f: shape(f, 0.5), 2), rad(lamp, 232, (0, "#ffffff", 0.95), (0.45, "#fff3b0", 0.5), (0.95, "#fff3b0", 0.0), (1, "#fff3b0", 0.0)), o=o)
    beam("beam back", 0, False)
    beam("beam back", 1, False)
    sea(t, "sea back", 408, 8, 3, 0.6, enamel("#2554b0"), deep=40, x0=52, x1=460, foam=False)
    rock = enamel("#6f6a88")
    rk = t.layer("rock")
    part(rk, spline((136, 474, 0), (150, 426, 0), (186, 400, 0), (220, 388, 0), (292, 388, 0), (330, 404, 0), (364, 432, 0), (380, 474, 0), k=0.3), rock, w=7, edge=6)
    for q in (poly((190, 404), (204, 434), (190, 460), closed=False), poly((316, 402), (304, 430), (322, 456), closed=False)):
        rk.stroke(q, rock.dark, 6, o=70)
    red = enamel("#e8313d")
    tw = t.layer("tower")
    tower = poly((214, 172), (298, 172), (320, 396, 10), (192, 396, 10))
    tw.stroke(tower, red.dark, 16)
    tw.fill(tower, lin((196, 0), (316, 0), "#cfc0b8", "#ffffff", "#ffffff", "#f0e4da", "#cdb8ac", "#a8938a"))
    bands = t.layer("bands")
    bands.clip(tower)
    for y in (204, 284, 364):
        bands.fill(join(arc(256, y, 80, 12, 180, 0, 6), arc(256, y + 40, 80, 12, 0, 180, 6)), lin((196, 0), (316, 0), "#b81526", "#ff6a68", "#f0323e", "#e0222f", "#a30d1e", "#7a0f1c"))
    bands.fill(tower, lin((0, 172), (0, 396), (0, "#1d1426", 0.35), (0.14, "#1d1426", 0.0), (0.8, "#1d1426", 0.0), (1, "#1d1426", 0.3)))
    e = t.layer("tower edge")
    e.stroke(tower, red.dark, 7)
    for x, y in ((262, 262), (250, 344)):
        q = join(arc(x, y, 10, 11, 180, 360, 4), poly((x + 10, y + 18), (x - 10, y + 18), closed=False))
        e.stroke(q, red.dark, 9)
        e.fill(q, B(lambda f, y=y: mix("#ffc93a", "#fff6c0", 0.5 + 0.5 * math.sin(TAU * 2 * f / END + y)), 6))
    g = t.layer("gallery")
    part(g, poly((196, 160), (316, 160), (304, 182), (208, 182), r=5), GOLD, w=6, edge=5, ang=80)
    for x in (204, 230, 256, 282, 308):
        g.stroke(poly((x, 138), (x, 162), closed=False), GOLD.dark, 10)
        g.stroke(poly((x, 138), (x, 162), closed=False), GOLD.fill[1], 3.6)
    room = rrect(224, 88, 64, 72, 6)
    g.stroke(room, GOLD.dark, 14)
    g.fill(room, rad(lamp, 54, (0, "#ffffff"), (0.4, "#fff3a0"), (1, "#ffb52e")))
    for x in (240, 272):
        g.stroke(poly((x, 90), (x, 158), closed=False), GOLD.dark, 5)
    g.stroke(poly((200, 138), (312, 138), closed=False), GOLD.dark, 15)
    g.stroke(poly((200, 138), (312, 138), closed=False), lin((200, 0), (312, 0), *GOLD.fill), 6.5)
    part(g, spline((212, 92, 0), (222, 58), (256, 42), (290, 58), (300, 92, 0)), red, w=6, edge=5)
    g.stroke(poly((256, 42), (256, 18), closed=False), GOLD.dark, 13)
    part(g, ell(256, 16, 9), GOLD, w=4, edge=0.1, hi=0, lo=0, skirt=11)
    flash = (lambda f: abs(math.sin(turn(f))) ** 5)
    fl = t.layer("flash", pivot=lamp, s=B(lambda f: (62 + 64 * flash(f),) * 2, 3), o=B(lambda f: 60 + 40 * flash(f), 4))
    glow(fl, lamp, 104, "#fff0a0", 1.0)
    fl.fill(ell(*lamp, 17), "#ffffff")
    beam("beam front", 0, True)
    beam("beam front", 1, True)
    sea(t, "sea", 430, 11, 2, 0.0, enamel("#2f7fe0"), deep=44, x0=36, x1=476)
    for x, t0, h in ((150, 18, 50), (362, 40, 56), (138, 108, 46), (376, 128, 52)):
        s = -1 if x < 256 else 1
        mote(t, [(x + s * 24 * k, 428 - h * 4 * k * (1 - k) + 8 * k) for k in (0, 0.25, 0.5, 0.75, 1)], t0, t0 + 36, shape=lambda g: drop(g, 0.8))
    spark(t, 232, 226, 8, 36)
    spark(t, 290, 320, 80, 34)
