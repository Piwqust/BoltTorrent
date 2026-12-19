"""Night: one night shift (a mug that keeps you up), thirty nights (an owl)."""
from art import trophy
from parts import *  # noqa: F403


def crescent(cx, cy, R, bite=0.62, rot=0.0):
    """A moon's crescent, open to the right."""
    a = 52
    x, y = cx + R * math.cos(math.radians(a)), R * math.sin(math.radians(a))
    r2 = R * 0.80
    d = math.sqrt(max(r2 * r2 - y * y, 0))
    c2 = x + d * 0.35
    b = math.degrees(math.atan2(y, x - c2))
    r2 = math.hypot(x - c2, y)
    p = join(arc(cx, cy, R, R, a, 360 - a, 8), arc(c2, cy, r2, r2, 360 - b, b, 6))
    return p.rot(rot, (cx, cy)) if rot else p


@trophy("night_shift")
def mug(t):
    ground(t, y=482, r=160)
    moon = t.layer("moon", pivot=(196, 190), r=B(lambda f: -16 + 4 * math.sin(TAU * f / END), 6), d=B(lambda f: (0, -5 * math.sin(TAU * f / END)), 6))
    glow(moon, (190, 180), 176, "#ffd66b", 0.42)
    m = crescent(204, 176, 138)
    gold = Mat(["#9a6410", "#c98f28", "#9a6410"], ["#fff4b8", "#ffdf74", "#f3b63c"], "#fffce6", "#c4811a")
    moon.stroke(m, gold.dark, 16)
    body(moon, m, gold, w=7, edge=7)
    for x, y, r in ((98, 176, 13), (122, 122, 8), (124, 232, 9)):
        moon.fill(ell(x, y, r), "#e0a338", o=70)
        moon.stroke(arc(x, y, r - 2, r - 2, 20, 160, 3), "#fffbe0", 3, o=85)
    for i, (x, y, s, t0) in enumerate(((330, 62, 22, 0), (430, 130, 17, 2), (390, 34, 13, 4), (446, 218, 12, 1))):
        g = t.layer("star", pivot=(x, y), s=B(lambda f, t0=t0: (86 + 20 * math.sin(TAU * (2 * f / END + t0 / 5)),) * 2, 6), r=B(lambda f, t0=t0: 10 * math.sin(TAU * (f / END + t0 / 5)), 6))
        p = star(x, y, s, s * 0.45, 5, round_out=3, round_in=1)
        g.stroke(p, "#9a6410", 11)
        g.fill(p, lin((x - s, y - s), (x + s, y + s), "#fffbe0", "#ffdf74", "#f3b63c"))
    root = t.null("mug", pivot=(256, 470), s=B(lambda f: (100 + 1.2 * math.sin(TAU * 2 * f / END), 100 - 1.2 * math.sin(TAU * 2 * f / END)), 6))
    # Steam that rises, curls and thins out.
    for i, (x, h, ph, w) in enumerate(((206, 124, 0.0, 17), (262, 168, 0.4, 20), (316, 128, 0.75, 16))):
        def curl(f, x=x, h=h, ph=ph):
            return spline(*[(x + (6 + 20 * k) * math.sin(TAU * (1.05 * k - 2 * f / END + ph)), 272 - h * k) for k in (0, 0.2, 0.4, 0.6, 0.8, 1)], closed=False)
        s = t.layer("steam", root)
        mo = Morph(curl, 5)
        s.stroke(mo, lin((x, 272), (x, 272 - h), (0, "#b9c7e6", 0.55), (0.5, "#b9c7e6", 0.4), (1, "#b9c7e6", 0)), w + 9)
        s.stroke(mo, lin((x, 272), (x, 272 - h), (0, "#ffffff", 0.9), (0.55, "#ffffff", 0.75), (1, "#ffffff", 0)), w)
    l = t.layer("cup", root)
    sau = ell(256, 452, 168, 27)
    l.stroke(sau.move(0, 8), BRONZE.dark, 16)
    l.stroke(sau, BRONZE.dark, 16)
    l.fill(sau.move(0, 8), BRONZE.lo)
    l.fill(sau, lin((90, 430), (420, 474), *BRONZE.fill))
    l.stroke(arc(256, 452, 158, 21, 12, 168, 6), BRONZE.hi, 4, o=90)
    l.fill(ell(256, 448, 108, 15), BRONZE.lo, o=55)
    hand = spline((366, 306), (424, 296), (446, 344), (414, 396), (356, 404), closed=False)
    l.stroke(hand, BRONZE.dark, 41)
    l.stroke(hand, lin((360, 296), (446, 404), *BRONZE.fill), 24)
    l.stroke(hand.move(-2, -5), BRONZE.hi, 4.5, o=85)
    cup_ = join(arc(256, 276, 126, 28, 180, 0, 6), spline((382, 276, 0), (376, 366), (334, 436), (296, 450, 0), closed=False), arc(256, 450, 40, 8, 0, 180, 4),
                spline((216, 450, 0), (178, 436), (136, 366), (130, 276, 0), closed=False))
    l.stroke(cup_, BRONZE.dark, 16)
    l.fill(cup_, lin((130, 276), (382, 300), *round_bands(BRONZE)))
    l.fill(cup_, lin((256, 280), (256, 454), (0, BRONZE.hi, 0.2), (0.4, BRONZE.lo, 0), (1, BRONZE.dark, 0.6)))
    rim = ell(256, 276, 126, 28)
    l.stroke(rim, BRONZE.dark, 15)
    l.fill(rim, lin((130, 260), (382, 296), *BRONZE.fill[::-1]))
    cof = ell(256, 279, 111, 21)
    l.fill(cof, lin((150, 262), (360, 298), "#2a1006", "#5b2c12", "#8a4a20"))
    l.stroke(cof, BRONZE.dark, 4)
    l.stroke(arc(256, 280, 88, 14, 200, 300, 4), "#c98350", 5, o=80)
    l.stroke(arc(256, 276, 119, 25, 14, 166, 6), BRONZE.hi, 4.4, o=95)
    # Midnight blue glaze inside the copper rims. A constellation surrounds the moon.
    glaze = join(arc(256, 295, 119, 26, 180, 0), spline((375, 295), (356, 376), (326, 416),
                 (256, 433), (186, 416), (156, 376), (137, 295), closed=False))
    l.fill(glaze, lin((136, 310), (366, 366), "#262a7f", "#536ecb", "#34328e", "#21195f", "#4840a6"))
    for i, (x, y) in enumerate(((178, 344), (199, 384), (309, 388), (335, 330), (322, 365))):
        l.fill(spark_path(9 + i%2*4).move(x, y), "#fff1c1", o=B(wave(28, 2, i/5, 72), 5))
    em = crescent(250, 372, 42, rot=-24)
    l.stroke(em.move(2, 4), BRONZE.lo, 12, o=50)
    l.stroke(em, BRONZE.dark, 12)
    l.fill(em, lin((210, 330), (290, 414), "#fffbe0", "#ffdf74", "#f3b63c"))
    st = star(286, 356, 15, 7, 5, round_out=2)
    l.stroke(st, BRONZE.dark, 9)
    l.fill(st, "#fff0a8")
    for a, b in ((22, 62), (116, 158)):
        shine(l, cup_, cup_.bbox(), a, b, 0.7)
    spark(t, 168, 312, 8, 42, parent=root)
    spark(t, 352, 420, 90, 36, parent=root)
    spark(t, 120, 92, 130, 36)


@trophy("night_owl", fit=(0.97, (256, 490)))
def owl(t):
    ground(t, y=484, r=120, o=24)
    moon = t.layer("moon", pivot=(256, 190))
    glow(moon, (256, 200), 240, "#b9ccff", 0.4)
    moon.fill(ell(256, 200, 196), rad((220, 150), 290, (0, "#4a5fa8"), (0.6, "#2f3f7d"), (1, "#222e60")), o=85)
    moon.stroke(ell(256, 200, 192), "#8aa0e0", 5, o=50)
    for i, (x, y, r) in enumerate(((104, 130, 5), (410, 110, 6), (140, 290, 4), (398, 270, 4), (330, 40, 5), (184, 46, 4))):
        g = moon.group(pivot=(x, y), s=B(lambda f, i=i: (70 + 50 * math.sin(TAU * (2 * f / END + i * 0.3)),) * 2, 6))
        g.fill(spark_path(r * 3).move(x, y), "#e9f0ff")
    wood = enamel("#8a5a34")
    aurora(t, 200, 190, "#8faeff")
    br = t.layer("branch")
    b = spline((48, 440), (150, 428), (256, 436), (372, 426), (468, 438), (470, 458), (372, 452), (256, 464), (150, 456), (50, 464))
    tw = spline((390, 432), (424, 396), (440, 388), (444, 402), (420, 436))
    for p in (tw, b):
        br.stroke(p, wood.dark, 16)
        body(br, p, wood, ang=84, w=6, edge=5)
    for x, y, a in ((446, 376, 38), (84, 424, -30)):
        q = leaf(x, y + 10, a, 44, 26)
        br.stroke(q, LEAFY.dark, 13)
        body(br, q, LEAFY, w=5, edge=3)
    breath = (lambda f: math.sin(TAU * 2 * f / END))
    ruff = (lambda f: smooth((f - 100) / 8) * (1 - smooth((f - 136) / 14)))
    root = t.null("owl", pivot=(256, 436), s=B(lambda f: (100 + 1.4 * breath(f) + 4 * ruff(f), 100 - 1.2 * breath(f) - 2 * ruff(f)), 4))
    sil = SILVER
    tail = t.layer("tail", root)
    for dx in (-22, 0, 22):
        p = poly((256 + dx - 15, 424), (256 + dx + 15, 424), (256 + dx * 1.2 + 14, 488, 13), (256 + dx * 1.2 - 14, 488, 13), r=3)
        tail.stroke(p, sil.dark, 13)
        body(tail, p, sil, w=5, edge=4)
    bd = t.layer("body", root)
    shape = spline((256, 120), (342, 152), (376, 262), (362, 372), (304, 432), (208, 432), (150, 372), (136, 262), (170, 152))
    bd.stroke(shape, sil.dark, 16)
    bd.fill(shape, lin((136, 160), (376, 200), *round_bands(sil)))
    bd.fill(shape, lin((256, 200), (256, 440), (0, "#1d2740", 0), (1, "#1d2740", 0.5)))
    bd.stroke(shape, sil.dark, 8)
    belly = t.layer("belly", root)
    bel = spline((256, 244), (318, 262), (330, 336), (300, 408), (256, 424), (212, 408), (182, 336), (194, 262))
    belly.clip(bel)
    belly.fill(bel, lin((256, 240), (256, 424), "#f7faff", "#dfe7f2", "#aab7cc"))
    for r in range(5):
        for c_ in range(-3, 4):
            x = 256 + c_ * 34 + (17 if r % 2 else 0)
            y = 282 + r * 30
            p = Path([(x - 17, y - 8) * 3, (x, y + 19, x - 16, y + 14, x + 16, y + 14), (x + 17, y - 8) * 3], False)
            belly.stroke(p, "#7685a3", 5.5)
            belly.stroke(p.move(0, -5), "#ffffff", 3, o=85)
    bel2 = t.layer("belly edge", root)
    bel2.stroke(bel, "#5c6a86", 5, o=70)
    for s in (-1, 1):
        w = t.layer("wing", root, pivot=(256 + s * 106, 236), r=B(lambda f, s=s: s * (-3 * breath(f) - 34 * ruff(f) * (0.75 + 0.25 * math.sin(TAU * f / 12))), 2))
        base = [(256 + s * 92, 214), (256 + s * 132, 240), (256 + s * 146, 312), (256 + s * 122, 392), (256 + s * 96, 420, 0), (256 + s * 92, 350), (256 + s * 80, 280)]
        p = spline(*base)
        w.stroke(p, sil.dark, 16)
        body(w, p, sil, w=6, edge=6, ang=40)
        for k in range(3):
            q = spline((256 + s * 86, 296 + k * 36), (256 + s * 110, 314 + k * 34), (256 + s * (136 - k * 8), 300 + k * 34), closed=False)
            w.stroke(q, sil.dark, 6, o=75)
            w.stroke(q.move(0, -5), "#ffffff", 3, o=70)
    for s in (-1, 1):
        for k in (-1, 0, 1):
            f_ = t.layer("claw", root) if k == -1 else f_
            q = ell(256 + s * 40 + k * 15, 438, 9.5, 14)
            f_.stroke(q, GOLD.dark, 12)
            body(f_, q, GOLD, w=4, edge=0.1, hi=0, lo=0)
    # The head turns on one side to hear better.
    tilt = keyed((0, 0), (18, 0), (42, -21), (84, -21), (104, 8), (124, 0), (END, 0))
    head = t.null("head", root, pivot=(256, 190), r=B(lambda f: tilt(f), 3), d=B(lambda f: (tilt(f) * 0.5, abs(tilt(f)) * 0.2 - 6 * ruff(f)), 3))
    h = t.layer("head", head)
    hs = spline((132, 64, 0), (190, 92), (256, 100), (322, 92), (380, 64, 0), (376, 132), (374, 196), (330, 254), (256, 270), (182, 254), (138, 196), (136, 132))
    h.stroke(hs, sil.dark, 16)
    h.fill(hs, lin((136, 80), (376, 120), *round_bands(sil)))
    h.stroke(hs.inset(7), lin((136, 70), (330, 250), (0, "#ffffff", 1), (0.6, "#ffffff", 0)), 5)
    for s in (-1, 1):
        ear = spline((256 + s * 112, 82, 0), (256 + s * 76, 98), (256 + s * 58, 108), (256 + s * 94, 118))
        h.fill(ear, "#5c6a86", o=80)
    h.stroke(hs, sil.dark, 8)
    disc = spline((256, 140), (300, 116), (350, 140), (360, 194), (316, 240), (256, 232), (196, 240), (152, 194), (162, 140), (212, 116))
    h.stroke(disc, "#5c6a86", 7)
    h.fill(disc, lin((160, 110), (350, 240), "#ffffff", "#eef3f9", "#c6d1e0"))
    blink = (lambda f: 1 - smooth((f - 60) / 4) * (1 - smooth((f - 66) / 5)) - smooth((f - 150) / 4) * (1 - smooth((f - 156) / 5)))
    for s in (-1, 1):
        x, y = 256 + s * 53, 178
        wide = (lambda f: 1 + 0.10 * ruff(f))
        e = t.layer("eye", head, pivot=(x, y), s=B(lambda f: (100 * wide(f), 100 * wide(f) * max(blink(f), 0.05)), 2))
        e.fill(ell(x, y, 47), "#27314a")
        e.fill(ell(x, y, 40), rad((x - 8, y - 12), 56, (0, "#fff8b0"), (0.45, "#ffd02e"), (1, "#f08a0c")))
        e.stroke(ell(x, y, 33), "#d8700a", 3, o=55)
        e = e.group(d=K((0, (0, 0)), (21, (-6, 2)), (40, (-6, 2)), (54, (5, -4)), (107, (5, -4)), (132, (0, 0))))
        e.fill(ell(x + s * -3, y, 22), "#14121f")
        e.fill(ell(x - 13, y - 14, 10.5), "#ffffff")
        e.fill(ell(x + 9, y + 12, 5), "#ffffff", o=85)
    bk = t.layer("beak", head)
    p = Path([(256, 182, 244, 184, 268, 184), (274, 206, 276, 194, 270, 220), (256, 240, 260, 234, 252, 234), (238, 206, 242, 220, 236, 194)])
    bk.stroke(p, GOLD.dark, 14)
    body(bk, p, GOLD, w=5, edge=4)
    for a, b in ((14, 48), (124, 162)):
        shine(h, hs, hs.bbox(), a, b, 0.6)
    spark(t, 172, 104, 4, 42, parent=head)
    spark(t, 352, 330, 74, 38, parent=root)
    spark(t, 338, 108, 132, 38, parent=head)


LEAFY = enamel("#4cae44")
