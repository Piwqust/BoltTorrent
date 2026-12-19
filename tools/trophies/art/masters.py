"""Skills: a feed, a search indexer, a torrent of one's own, the schedule, categories and tags."""
from art import trophy
from parts import *  # noqa: F403


@trophy("feeds")
def mailbox(t):
    t.poster = 160
    ground(t, y=486, r=96)
    gulp = 84
    orange, wood = enamel("#ff8a1e"), enamel("#9a6236")
    post = t.layer("post")
    p = poly((232, 330), (288, 330), (288, 480), (232, 480), r=6)
    post.stroke(p, wood.dark, 15)
    body(post, p, wood, ang=12, w=6, edge=5)
    for x in (250, 268):
        post.stroke(spline((x, 350), (x + 3, 400), (x - 2, 470), closed=False), wood.dark, 4, o=60)
    root = t.null("box", pivot=(260, 338), s=B(lambda f: (100 + ring(f, gulp, 7, 28, 0.06), 100 - ring(f, gulp, 8, 28, 0.06)), 3),
                  r=B(lambda f: 1.6 * math.sin(TAU * f / END) + ring(f, gulp, 3.4, 34, 0.05) * clamp((END - f) / 24), 3))
    # A round-topped tin: the mouth on the left, the long side going off to the right.
    def arch(x, w, y0, y1, squeeze=1.0):
        k = w / 2
        return Path([(x - k, y1) * 3, (x - k, y0 + k, x - k, y0 + k, x - k, y0 + k * 0.45), (x, y0, x - k * 0.55, y0, x + k * 0.55, y0),
                     (x + k, y0 + k, x + k, y0 + k * 0.45, x + k, y0 + k), (x + k, y1) * 3])
    l = t.layer("tin", root)
    side_ = Path([(146, 150, 146, 150, 260, 150), (382, 150, 300, 150, 424, 150), (454, 222, 454, 182, 454, 222), (454, 338) * 3, (146, 338) * 3])
    l.stroke(side_, orange.dark, 16)
    l.fill(side_, lin((300, 150), (300, 338), "#ffd08a", "#ffa23c", "#ff8a1e", "#e8650c", "#b84606"))
    l.stroke(Path([(168, 170, 168, 170, 260, 170), (376, 170, 320, 170, 412, 170), (436, 214, 434, 186, 436, 214)], False), "#fff0d2", 8, o=85)
    l.stroke(poly((230, 324), (446, 324), closed=False), orange.dark, 5, o=45)
    # Air mail stripe on the rolled edge.
    l.fill(rrect(165, 181, 244, 22, 8), "#ffefd2")
    for i in range(8):
        x = 172 + 29*i
        l.fill(poly((x, 201), (x+10, 183), (x+25, 183), (x+15, 201)), "#e83246" if i%2 else "#2265c1")
    # The sign of a feed. Its waves light one after another.
    sx, sy = 284, 306
    for part, w in (("dot", 0), (34, 15), (64, 15)):
        i = {"dot": 0, 34: 1, 64: 2}[part]
        on_ = B(lambda f, i=i: mix("#ffe1b8", "#ffffff", smooth(math.sin(TAU * (3 * f / END - i * 0.14)) + 0.4)), 5)
        oo = B(lambda f, i=i: 62 + 38 * smooth(math.sin(TAU * (3 * f / END - i * 0.14)) + 0.5), 5)
        if part == "dot":
            l.fill(ell(sx, sy, 15), orange.dark)
            l.fill(ell(sx, sy, 10.5), on_, o=oo)
        else:
            a = arc(sx - 4, sy + 4, part, part, 270, 360, 4)
            l.stroke(a, orange.dark, w + 9)
            l.stroke(a, on_, w, o=oo)
    front = t.layer("mouth", root)
    rim = arch(146, 132, 150, 338)
    front.stroke(rim, orange.dark, 16)
    front.fill(rim, lin((80, 150), (212, 338), "#ffc67a", "#ff9a30", "#e26a10"))
    hole = arch(146, 100, 168, 326)
    front.fill(hole, lin((146, 168), (146, 326), "#3a1404", "#6a2a0a"))
    front.stroke(hole, orange.dark, 6)
    inside = t.layer("letters", root)
    inside.clip(arch(146, 94, 171, 323))

    def envelope(g, x, y, w, h, paper="#ffffff", seal="#ff5a5f"):
        b = rrect(x - w / 2, y - h / 2, w, h, 6)
        g.stroke(b, "#4c5f86", 13)
        g.fill(b, lin((x - w / 2, y - h / 2), (x + w / 2, y + h / 2), paper, tone(paper, -0.05), tone(paper, -0.14)))
        g.stroke(poly((x - w / 2 + 5, y + h / 2 - 5), (x - w * 0.1, y), closed=False), "#4c5f86", 3.6, o=45)
        g.stroke(poly((x + w / 2 - 5, y + h / 2 - 5), (x + w * 0.1, y), closed=False), "#4c5f86", 3.6, o=45)
        g.stroke(poly((x - w / 2 + 4, y - h / 2 + 4), (x, y + h * 0.12), (x + w / 2 - 4, y - h / 2 + 4), closed=False, r=4), "#4c5f86", 5)
        g.fill(ell(x, y + h * 0.08, h * 0.17), mix(seal, "#400010", 0.4))
        g.fill(ell(x, y + h * 0.07, h * 0.12), seal)
    for i, (x, y, r, c) in enumerate(((150, 286, -10, "#bfe3ff"), (138, 304, 8, "#ffffff"))):
        g = inside.group(pivot=(x, y), r=B(lambda f, r=r: r + ring(f, gulp, 9, 30, 0.06), 3), d=B(lambda f: (0, -10 * abs(ring(f, gulp, 1, 34, 0.06))), 3))
        envelope(g, x, y, 96, 62, c)
    door = t.layer("door", root, pivot=(146, 338), r=B(lambda f: ring(f, gulp, 5, 26, 0.06), 3))
    d = Path([(86, 334) * 3, (78, 388, 80, 360, 76, 416), (146, 418, 104, 420, 188, 420), (214, 388, 216, 416, 212, 360), (206, 334) * 3])
    door.stroke(d, orange.dark, 15)
    body(door, d, orange, w=6, edge=5, ang=80)
    door.fill(ell(146, 398, 8), orange.dark)
    # Letters that fly in, one a beat.
    for i, (t0, sx0, sy0, c) in enumerate(((gulp - 66, 89, 92, "#ffffff"), (gulp + 28, 97, 60, "#bfe3ff"))):
        dur = 66
        n = 8
        pts = [(lerp(sx0, 146, k), lerp(sy0, 303, k) - 34 * math.sin(math.pi * k) * (1 - 0.3 * i)) for k in [j / n for j in range(n + 1)]]
        g = t.layer("letter", root, pivot=(0, 0), ip=t0, op=min(END, t0 + dur), d=K(*[(t0 + round(dur * (j / n) ** 0.85), q, "lin") for j, q in enumerate(pts)]),
                    r=K((t0, -38, "soft"), (t0 + dur, 8)), s=K((t0, (0, 0), "out"), (t0 + 20, (100, 100), "hold"), (t0 + 44, (100, 100), "in"), (t0 + dur - 9, (66, 66), "soft"), (t0 + dur, (0, 0))))
        envelope(g, 0, 0, 104, 68, c)
        for dy in (-18, 4, 26):
            g.stroke(poly((-79 - abs(dy)*0.46, dy), (-66, dy), closed=False), "#cfe0f5", 6, o=70)
    # The flag goes up when the post has come.
    flag_r = keyed((0, 0), (25, 0, "soft"), (52, -84, "hold"), (gulp + 2, -84, "soft"), (gulp + 24, 10), (gulp + 36, -5), (gulp + 50, 0), (END, 0))
    fl = t.layer("flag", root, pivot=(398, 246), r=B(flag_r, 2))
    red = enamel("#f2323f")
    fl.stroke(poly((398, 246), (398, 118), closed=False), red.dark, 23)
    fl.stroke(poly((398, 246), (398, 118), closed=False), "#ff6a68", 9)
    q = poly((398, 78), (462, 78), (462, 128), (398, 128), r=6)
    fl.stroke(q, red.dark, 15)
    body(fl, q, red, w=5, edge=5)
    fl.fill(ell(398, 246, 16), red.dark)
    fl.fill(ell(396, 244, 9), "#ffd9d6")
    for a, b in ((8, 44), (120, 160)):
        shine(l, side_, side_.bbox(), a, b, 0.6)
    spark(t, 226, 176, 100, 40, parent=root)
    spark(t, 440, 92, gulp + 22, 38, parent=root)
    spark(t, 96, 190, 140, 32, parent=root)


@trophy("seeker", fit=(0.96, (256, 400)))
def lens(t):
    c, R = (226, 250), 132
    move = (lambda f: (16 * math.sin(TAU * f / END), 11 * math.sin(TAU * 2 * f / END)))
    root = t.null("root", pivot=(256, 256), d=B(move, 4), r=B(lambda f: 5 * math.sin(TAU * f / END + 0.8), 4), s=(96, 96))
    wood = enamel("#b5452c")
    h = t.layer("handle", root, pivot=c, r=-45)
    hx, hy = c[0], c[1] + R
    grip = poly((hx - 25, hy + 52), (hx + 25, hy + 52), (hx + 31, hy + 168, 24), (hx - 31, hy + 168, 24), r=8)
    neck_ = rrect(hx - 17, hy - 4, 34, 62, 5)
    for q, m in ((neck_, GOLD), (grip, wood)):
        h.stroke(q, m.dark, 16)
        body(h, q, m, ang=12, w=6, edge=6)
    for yy in (hy + 64, hy + 146):
        b = rrect(hx - 30, yy, 60, 13, 6)
        h.stroke(b, GOLD.dark, 12)
        body(h, b, GOLD, ang=10, w=4, edge=0.1, hi=0, lo=0)
    h.stroke(poly((hx - 13, hy + 90), (hx - 14, hy + 136), closed=False), "#ffd9c8", 7, o=80)
    g = t.layer("glass", root)
    e = ell(*c, R - 16)
    g.fill(e, rad((c[0] - 30, c[1] - 40), R * 1.5, (0, "#f4fdff"), (0.5, "#bfe9ff"), (1, "#5cb2ee")))
    # An eye behind the glass: it searches, then blinks.
    eye = t.layer("eye", root, pivot=c)
    eye.clip(e)
    lid = (lambda f: 1 - smooth((f - 96) / 5) * (1 - smooth((f - 104) / 8)) - 0.35 * smooth((f - 30) / 10) * (1 - smooth((f - 70) / 12)))
    look = keyed((0, (0.0)), (24, -27), (56, -27), (84, 26), (126, 26), (156, 0), (END, 0))
    lookv = keyed((0, 0.0), (24, 8), (56, 8), (84, -5), (126, -5), (156, 0), (END, 0))

    def almond(f, k=1.0):
        u = 66 * lid(f) * k
        return Path([(c[0] - 98, c[1] + 2, c[0] - 88, c[1] + 22 * k, c[0] - 74, c[1] - u * 0.85), (c[0] + 98, c[1] + 2, c[0] + 74, c[1] - u * 0.85, c[0] + 88, c[1] + 22 * k),
                     (c[0], c[1] + 58 * (0.35 + 0.65 * lid(f)), c[0] + 46, c[1] + 58 * (0.35 + 0.65 * lid(f)), c[0] - 46, c[1] + 58 * (0.35 + 0.65 * lid(f)))])
    m = Morph(almond, 3)
    eye.stroke(m, "#17304f", 18)
    eye.fill(m, lin((c[0], c[1] - 60), (c[0], c[1] + 60), "#cfdcec", "#ffffff", "#ffffff"))
    iris = t.layer("iris", root, pivot=c)
    iris.clip(m)
    ig = iris.group(pivot=c, d=B(lambda f: (look(f), lookv(f)), 3))
    ig.fill(ell(*c, 46), "#0f3b2a")
    ig.fill(ell(*c, 41), rad((c[0], c[1] + 12), 48, (0, "#c8ff9e"), (0.5, "#4fc45c"), (1, "#16703f")))
    for i in range(12):
        a = TAU * i / 12
        ig.stroke(poly((c[0] + 24 * math.cos(a), c[1] + 24 * math.sin(a)), (c[0] + 36 * math.cos(a), c[1] + 36 * math.sin(a)), closed=False), "#0f5a34", 3.6, o=55)
    ig.fill(ell(*c, 22), "#0a1a18")
    ig.fill(ell(c[0] - 14, c[1] - 16, 12), "#ffffff")
    ig.fill(ell(c[0] + 14, c[1] + 14, 5.5), "#ffffff", o=80)
    top = t.layer("rim", root)
    top.fill(ell(c[0], c[1], R - 16), rad(c, R - 16, (0.72, "#0e4a86", 0), (1, "#0e4a86", 0.6)))
    top.stroke(arc(*c, R - 34, R - 34, 196, 250, 5), "#ffffff", 13, o=90)
    top.stroke(arc(*c, R - 34, R - 34, 262, 272, 3), "#ffffff", 13, o=90)
    top.stroke(arc(*c, R - 32, R - 32, 24, 66, 4), "#ffffff", 7, o=55)
    for a, b in ((16, 56), (116, 158)):
        shine(top, e, e.bbox(), a, b, 0.5)
    r_ = ell(*c, R)
    top.stroke(r_, GOLD.dark, 42)
    top.stroke(r_, lin((c[0] - R, c[1] - R), (c[0] + R, c[1] + R), *GOLD.fill, "#b5640f"), 26)
    top.stroke(ell(*c, R + 8), lin((c[0] - R, c[1] - R), (c[0] + R, c[1] + R), (0, GOLD.hi, 1), (0.5, GOLD.hi, 0.1)), 4.5)
    top.stroke(ell(*c, R - 9), lin((c[0] + R, c[1] + R), (c[0] - R, c[1] - R), (0, GOLD.hi, 0.9), (0.5, GOLD.hi, 0)), 4)
    # A detective needs a hat.
    hat = t.layer("hat", root, pivot=(c[0] - 8, 128), r=B(lambda f: -13 + 3 * math.sin(TAU * f / END + 2) - ring(f, 96, 5, 34, 0.05) * clamp((END - f) / 24), 4),
                  d=B(lambda f: (0, -7 * abs(ring(f, 96, 1, 40, 0.05))), 4))
    felt = enamel("#8a6238")
    hc = c[0] - 4
    crown_ = spline((hc - 78, 128, 0), (hc - 74, 78), (hc - 52, 34), (hc - 22, 28), (hc, 42), (hc + 24, 28), (hc + 54, 36), (hc + 74, 80), (hc + 78, 128, 0))
    brim = spline((hc - 140, 124), (hc - 100, 112), (hc, 122), (hc + 100, 112), (hc + 140, 124), (hc + 96, 148), (hc, 158), (hc - 96, 148))
    for q in (crown_, brim):
        hat.stroke(q, felt.dark, 16)
    body(hat, crown_, felt, w=7, edge=6)
    bandp = spline((hc - 79, 98, 0), (hc, 110), (hc + 79, 98, 0), (hc + 80, 128, 0), (hc, 136), (hc - 80, 128, 0))
    hat.fill(bandp, lin((hc - 80, 100), (hc + 80, 130), "#5a1420", "#c22a3c", "#8a1a2a", "#5a1420"))
    hat.stroke(bandp, felt.dark, 5)
    plume = hat.group(pivot=(hc+38, 112), r=B(wave(5, 2), 5))
    p = leaf(hc+38, 112, 42, 113, 37)
    body(plume, p, enamel("#23c5bc"), w=7, edge=3)
    plume.stroke(poly((hc+38, 112), (hc+97, 47), closed=False), "#187788", 4)
    jewel(hat, hc+38, 109, 11, "#ee3450")
    body(hat, brim, felt, w=7, edge=6, ang=80)
    spark(t, 130, 178, 4, 44, parent=root)
    spark(t, 330, 320, 60, 40, parent=root)
    spark(t, 342, 160, 132, 38, parent=root)


@trophy("author", fit=(0.95, (256, 490)))
def author(t):
    paper = Mat(["#7a4f22", "#a5733a", "#7a4f22"], ["#fff6dc", "#fbe7ba", "#eccf94"], "#ffffff", "#c99a56")
    sheet_ = t.null("sheet", pivot=(256, 470), d=(4, 4), s=(88, 88), r=B(lambda f: -5 + 1.2 * math.sin(TAU * f / END), 6))
    ground(t, 236, 484, 160)
    l = t.layer("paper", sheet_)
    p = Path([(98, 96) * 3, (374, 96) * 3, (378, 220, 386, 180, 370, 262), (374, 438, 366, 380, 374, 438), (98, 438) * 3,
              (94, 300, 86, 360, 102, 250)])
    l.stroke(p, paper.dark, 16)
    l.fill(p, lin((98, 96), (374, 438), *paper.fill))
    l.stroke(p.inset(13), "#e0b777", 4, o=80)
    l.stroke(p.inset(23), "#b67a32", 2.5, o=67)
    for x in (119, 352):
        for y in (125, 408):
            l.fill(spark_path(16, 0.37).move(x, y), "#d19435")
    for y, up in ((86, True), (442, False)):
        roll = rrect(72, y - 21, 328, 42, 21)
        l.stroke(roll, paper.dark, 16)
        l.fill(roll, lin((0, y - 21), (0, y + 21), "#fff9e8", "#ffeec6", "#e6c282", "#b98544"))
        l.stroke(poly((96, y - 10), (330, y - 10), closed=False), "#ffffff", 5, o=90)
        for x in (78, 394):
            q = ell(x, y, 11, 21)
            l.stroke(q, paper.dark, 12)
            l.fill(q, lin((x - 10, y - 20), (x + 10, y + 20), "#f7dca6", "#c08d4a"))
            l.stroke(ell(x, y, 4, 9), paper.dark, 4)
    # A title, three lines, and the name. The pen writes them anew each time.
    lines = [poly((136, 158), (302, 158), closed=False), poly((136, 204), (336, 204), closed=False), poly((136, 242), (330, 242), closed=False),
             poly((136, 280), (268, 280), closed=False),
             spline((140, 366), (158, 322), (170, 344), (160, 376), (184, 346), (202, 338), (198, 366), (222, 344), (240, 340), (238, 366), (262, 350), (296, 356), closed=False)]
    times = [(22, 35), (45, 59), (70, 84), (95, 106), (116, 145)]
    ink = t.layer("ink", sheet_, o=K((0, 100, "soft"), (14, 0, "hold"), (22, 100, "hold"), (END, 100)))
    for i, (q, (a, b)) in enumerate(zip(lines, times)):
        w, col = ((15, "#3b5bd9"), (9, "#8c7657"), (9, "#8c7657"), (9, "#8c7657"), (8, "#1f2f8a"))[i]
        ink.stroke(q, col, w, trim=(0, K((0, 100, "hold"), (15, 0, "hold"), (a, 0, "lin"), (b, 100, "hold"), (END, 100))))
    seal = t.layer("seal", sheet_, pivot=(330, 388), s=K((0, (100, 100), "soft"), (12, (0, 0), "hold"), (144, (0, 0), "out"), (154, (122, 122), "io"), (164, (95, 95), "io"), (172, (100, 100))), r=-8)
    wax = enamel("#e0263a")
    blob = spline(*[(330 + (38 + 4 * math.sin(i * 2.3)) * math.cos(TAU * i / 11), 388 + (38 + 4 * math.sin(i * 2.3)) * math.sin(TAU * i / 11)) for i in range(11)])
    for s in (-1, 1):
        tail = poly((330, 388), (330+s*31, 388), (330+s*51, 458), (330+s*30, 447), (330+s*16, 461))
        seal.stroke(tail, wax.dark, 7)
        seal.fill(tail, lin((330, 390), (330, 460), "#700836", "#f82448"))
    seal.stroke(blob, wax.dark, 14)
    body(seal, blob, wax, w=5, edge=5)
    seal.stroke(ell(330, 388, 24), wax.dark, 5, o=70)
    up_ = poly((330, 370), (346, 388), (336, 388), (336, 404), (324, 404), (324, 388), (314, 388), r=2)
    seal.fill(up_, "#ffe1dc")

    # Parameterise the stroke by arc length exactly as the player does. Use the same
    # samples for ink and nib. The pen lifts as it travels between lines.
    flat = [q.flat(20) for q in lines]
    def tip(f):
        if f <= times[0][0]:
            a, b = flat[-1][-1], flat[0][0]
            k = smooth((f - 6) / (times[0][0] - 8))
            return lerp(a[0] + 26, b[0], k), lerp(a[1] - 18, b[1], k) - 46 * math.sin(math.pi * k)
        for i, (a, b) in enumerate(times):
            if a <= f <= b:
                q = flat[i]
                seg = [0.0]
                for u, v in zip(q, q[1:]):
                    seg.append(seg[-1] + math.dist(u, v))
                want = seg[-1] * (f - a) / (b - a)
                j = next((n for n in range(1, len(seg)) if seg[n] >= want), len(seg) - 1)
                k = (want - seg[j - 1]) / ((seg[j] - seg[j - 1]) or 1)
                return lerp(q[j - 1][0], q[j][0], k), lerp(q[j - 1][1], q[j][1], k)
            if i + 1 < len(times) and b < f < times[i + 1][0]:
                k = smooth((f - b) / (times[i + 1][0] - b))
                u, v = flat[i][-1], flat[i + 1][0]
                return lerp(u[0], v[0], k), lerp(u[1], v[1], k) - 18 * math.sin(math.pi * k)
        k = smooth((f - times[-1][1]) / 22)
        e = flat[-1][-1]
        return e[0] + 26 * k, e[1] - 18 * k

    sh = t.layer("pen shadow", sheet_, pivot=(0, 0), d=B(lambda f: (tip(f)[0] + 13, tip(f)[1] + 9), 1), r=33, o=26)
    sh.fill(poly((0, 0), (16, -46), (18, -250), (-18, -250), (-16, -46), r=6), "#4a2a08")
    pen = t.layer("pen", sheet_, pivot=(0, 0), d=B(tip, 1), r=B(lambda f: 33 + 2.4 * math.sin(TAU * 7 * f / END) * smooth((f-16)/8) * smooth((150-f)/8), 3))
    navy = enamel("#2b4fd0")
    nib = spline((0, 0, 0), (14, -30), (17, -60, 0), (-17, -60, 0), (-14, -30))
    grip_ = poly((-19, -58), (19, -58), (23, -104), (-23, -104), r=4)
    barrel = poly((-25, -102), (25, -102), (26, -262, 22), (-26, -262, 22), r=3)
    for q, m in ((nib, GOLD), (grip_, navy), (barrel, navy)):
        pen.stroke(q, m.dark, 15)
    body(pen, nib, GOLD, w=5, edge=4, ang=20)
    pen.stroke(poly((0, -4), (0, -36), closed=False), GOLD.dark, 3.4)
    pen.fill(ell(0, -38, 4.4), GOLD.dark)
    body(pen, grip_, navy, w=5, edge=5, ang=10)
    body(pen, barrel, navy, w=6, edge=6, ang=8)
    jewel(pen, 0, -235, 10, "#1cdeff")
    for y, h in ((-112, 13), (-212, 11)):
        b = rrect(-28, y, 56, h, 4)
        pen.stroke(b, GOLD.dark, 10)
        pen.fill(b, lin((-28, 0), (28, 0), *round_bands(GOLD)))
    clip_ = poly((15, -250), (26, -250), (26, -150), (17, -142), r=4)
    pen.stroke(clip_, GOLD.dark, 9)
    pen.fill(clip_, lin((15, 0), (28, 0), *GOLD.fill[:4]))
    pen.stroke(poly((-13, -126), (-13, -200), closed=False), "#cfe0ff", 7, o=85)
    for a, b in ((4, 30), (148, 176)):
        shine(pen, barrel, barrel.bbox(), a, b, 0.8)
    spark(t, 358, 366, 152, 38, parent=sheet_, dur=28)
    spark(t, 356, 170, 2, 40)
    spark(t, 118, 150, 60, 32)


@trophy("timetable", fit=(0.9, (256, 496)))
def alarm(t):
    c, R = (256, 284), 142
    buzz = (lambda f: smooth((f - 88) / 8) * (1 - smooth((f - 142) / 14)))
    ground(t, y=482, r=138)
    root = t.null("root", pivot=(256, 470), r=B(lambda f: buzz(f) * 2.75 * math.sin(TAU * f / 12), 1),
                  d=B(lambda f: (0, -12 * buzz(f) * math.sin(TAU * f / 24)**2), 1))
    red = enamel("#f0323e")
    legs = t.layer("legs", root)
    for s in (-1, 1):
        p = poly((256 + s * 78, 394), (256 + s * 116, 470), closed=False)
        legs.stroke(p, SILVER.dark, 37)
        legs.stroke(p, lin((150, 400), (362, 470), *SILVER.fill), 21)
        legs.fill(ell(256 + s * 117, 470, 21, 14), SILVER.dark)
        legs.fill(ell(256 + s * 116, 468, 14, 8), "#e6edf5")
    hammer = t.layer("hammer", root, pivot=(256, 140), r=B(lambda f: buzz(f) * 27 * math.sin(TAU * f / 9), 1))
    hammer.stroke(poly((256, 140), (256, 76), closed=False), SILVER.dark, 19)
    hammer.stroke(poly((256, 140), (256, 76), closed=False), "#d5deea", 7)
    knob = rrect(238, 50, 36, 32, 11)
    hammer.stroke(knob, SILVER.dark, 14)
    body(hammer, knob, SILVER, w=5, edge=3)
    for s in (-1, 1):
        bl = t.layer("bell", root, pivot=(256 + s * 96, 150), r=B(lambda f, s=s: s * 34 + buzz(f) * 5 * math.sin(TAU * f / 9 + s), 1))
        x = 256 + s * 96
        bl.stroke(poly((x, 120), (x, 168), closed=False), SILVER.dark, 21)
        b = Path([(x - 68, 130, x - 68, 130, x - 66, 80), (x, 64, x - 40, 64, x + 40, 64), (x + 68, 130, x + 66, 80, x + 68, 130), (x, 142, x + 40, 142, x - 40, 142)])
        bl.stroke(b, GOLD.dark, 16)
        body(bl, b, GOLD, w=6, edge=7)
        bl.stroke(arc(x, 126, 62, 12, 14, 166, 5), GOLD.hi, 4, o=85)
        tip_ = ell(x, 60, 12)
        bl.stroke(tip_, GOLD.dark, 13)
        body(bl, tip_, GOLD, w=4, edge=0.1, hi=0, lo=0)
        for i in range(3):
            w = t.layer("ring", root, pivot=(x + s * 34, 100), ip=90 + i * 16, op=90 + i * 16 + 26,
                        s=K((90 + i * 16, (70, 70), "out"), (116 + i * 16, (118, 118))), o=K((90 + i * 16, 100, "soft"), (116 + i * 16, 0)))
            mid = -42 if s > 0 else 222
            w.stroke(arc(x, 110, 106, 106, mid - 20, mid + 20, 3), "#ffd84f", 10)
            w.stroke(arc(x, 110, 130, 130, mid - 14, mid + 14, 3), "#ffd84f", 8)
    l = t.layer("case", root)
    b = ell(*c, R)
    for k in (1, 0.5):
        l.stroke(b.move(0, 9 * k), red.dark, 16)
    l.fill(b.move(0, 9), "#8c0f20")
    l.stroke(b, red.dark, 16)
    body(l, b, red, w=7, edge=8)
    for angle in range(0, 360, 30):
        a = math.radians(angle)
        jewel(l, c[0] + 126*math.cos(a), c[1] + 126*math.sin(a), 6, "#ffc62b")
    face = ell(*c, 108)
    l.stroke(face, red.dark, 18)
    l.stroke(face, lin((150, 180), (362, 390), *SILVER.fill), 8)
    l.fill(face, rad((236, 254), 150, (0, "#ffffff"), (0.65, "#f3f6fb"), (1, "#c9d5e6")))
    # The schedule itself: the quiet hours and the free ones.
    for a0, a1, col in ((-90, 30, "#34c77b"), (34, 146, "#ffb52e"), (150, 266, "#3b82f6")):
        l.stroke(arc(*c, 88, 88, a0 + 5, a1 - 5, 6), col, 13, o=90)
    for i in range(12):
        a = TAU * i / 12
        r0, r1 = (66, 74) if i % 3 else (60, 74)
        l.stroke(poly((c[0] + r0 * math.cos(a), c[1] + r0 * math.sin(a)), (c[0] + r1 * math.cos(a), c[1] + r1 * math.sin(a)), closed=False), "#34405c", 5 if i % 3 else 8)
    hours = t.layer("hour", root, pivot=c, r=B(lambda f: -52 + keyed((0, 0), (8, 0), (88, 360), (END, 360))(f), 3))
    hours.stroke(poly((c[0], c[1] + 10), (c[0], c[1] - 44), closed=False), "#27314a", 14)
    mins = t.layer("minute", root, pivot=c, r=B(lambda f: 52 + keyed((0, 0), (8, -14), (88, 1080), (END, 1080))(f), 2))
    mins.stroke(poly((c[0], c[1] + 14), (c[0], c[1] - 70), closed=False), "#27314a", 10)
    mins.stroke(poly((c[0], c[1] - 10), (c[0], c[1] - 66), closed=False), "#7484a6", 3)
    top = t.layer("glass", root)
    top.fill(ell(*c, 12), "#27314a")
    top.fill(ell(*c, 6.5), "#f0323e")
    top.stroke(arc(*c, 96, 96, 196, 246, 4), "#ffffff", 10, o=95)
    top.stroke(arc(*c, R - 13, R - 13, 190, 258, 5), "#ffd9d6", 8, o=85)
    for a, d_ in ((20, 60), (146, 174)):
        shine(top, face, face.bbox(), a, d_, 0.75)
    spark(t, 146, 204, 2, 42, parent=root)
    spark(t, 364, 116, 46, 40, parent=root)
    spark(t, 366, 372, 140, 38, parent=root)


@trophy("order", fit=(0.895, (256, 270)))
def tags(t):
    """Three labels on one ring: they scatter, then hang in order again."""
    hook = (256, 92)
    root = t.null("root", pivot=(256, 40), s=(88, 88), d=(0, 14))
    mess = keyed((0, 0), (16, -6, "in"), (40, 15), (62, -13), (84, 9), (106, -5), (128, 4), (150, 0), (END, 0))
    data = ((-31, "#ff4d5e", "heart", 0), (31, "#2f8cff", "star", 4), (0, "#ffb52e", "check", 8))
    for a0, col, sign, lag in data:
        mat = enamel(col)
        g = t.layer("tag", root, pivot=hook, r=B(lambda f, a0=a0, lag=lag: a0 + mess(max(0, f - lag)) * (1.0 if a0 > 0 else 1.25 if a0 < 0 else 0.8) * smooth((END - f) / 12), 2))
        x, y = hook
        p = poly((x - 34, y + 62, 10), (x + 34, y + 62, 10), (x + 72, y + 116, 14), (x + 72, y + 350, 22), (x - 72, y + 350, 22), (x - 72, y + 116, 14))
        for k in (1, 0.5):
            g.stroke(p.move(5 * k, 8 * k), mat.dark, 16)
        g.fill(p.move(5, 8), mix(mat.lo, mat.dark, 0.5))
        g.stroke(p, mat.dark, 16)
        body(g, p, mat, w=7, edge=7)
        # Recessed borders, with different cuts on the three tags.
        notch = {"heart": "#ad1247", "star": "#14379f", "check": "#b0450c"}[sign]
        for j in range(3):
            mark = spark_path(12 if j == 1 else 8, 0.48).move(x + 24*(j-1), y+305)
            g.fill(mark, notch)
        seam = p.inset(19)
        g.stroke(seam, mat.hi, 3.6, o=55)
        g.fill(ell(x, y + 104, 25), mat.dark)
        g.stroke(ell(x, y + 104, 20), lin((x - 20, y + 84), (x + 20, y + 124), *GOLD.fill[:6]), 8)
        g.fill(ell(x, y + 104, 14), "#1b1b22")
        cord = spline((x, y - 6), (x - 9, y + 44), (x, y + 104), closed=False)
        g.stroke(cord, "#6d4a24", 15)
        g.stroke(cord, "#f1dcae", 7)
        cy = y + 236
        if sign == "star":
            s = star(x, cy + 4, 50, 25, 5, round_out=9, round_in=4)
        elif sign == "heart":
            s = Path([(x, cy + 46, x - 12, cy + 34, x + 12, cy + 34), (x + 50, cy - 12, x + 50, cy + 12, x + 50, cy - 46), (x, cy - 22, x + 10, cy - 44, x - 10, cy - 44), (x - 50, cy - 12, x - 50, cy - 46, x - 50, cy + 12)])
        else:
            s = None
        if s:
            g.stroke(s.move(0, 6), notch, 14)
            g.stroke(s, mat.dark, 13)
            g.fill(s, lin((x - 50, cy - 50), (x + 50, cy + 50), "#ffffff", "#f6f8ff", mix(col, "#ffffff", 0.72)))
        else:
            ck = poly((x - 38, cy + 4), (x - 10, cy + 32), (x + 42, cy - 30), closed=False)
            tr = (0, K((0, 100, "hold"), (72, 100), (94, 0, "hold"), (104, 0, "soft"), (134, 100, "hold"), (END, 100)))
            g.stroke(ck, mat.dark, 33, o=35)
            g.stroke(ck, mat.dark, 33, trim=tr)
            g.stroke(ck, "#ffffff", 19, trim=tr)
        for a, b in ((10 + lag, 46 + lag), (126 + lag, 164 + lag)):
            shine(g, p, p.bbox(), a, b, 0.6)
    r_ = t.layer("ring", root, pivot=(256, 60), r=B(lambda f: mess(f) * 0.25 * smooth((END - f) / 12), 3))
    e = ell(256, 64, 38)
    r_.stroke(e, SILVER.dark, 27)
    r_.stroke(e, lin((218, 26), (294, 102), *SILVER.fill), 13)
    r_.stroke(arc(255, 62, 41, 41, 190, 290, 5), "#ffffff", 3.6, o=90)
    spark(t, 190, 250, 140, 42)
    spark(t, 330, 330, 14, 40)
    spark(t, 292, 54, 80, 34)
