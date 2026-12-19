"""The four medals. A folded silk ribbon carries the weight of the moving disc."""
from art import trophy
from parts import *  # noqa: F403


def ribbon(t, root, mat, stripe, y_of, clasp, cy):
    # Front and reverse are separate pieces of one folded ribbon. Leave a margin
    # above the fold at all times, even on the white background of a locked card.
    band = t.layer("silk", root)
    bridge = rrect(131, 32, 250, 50, 17)
    band.stroke(bridge, mat.dark, 15)
    band.fill(bridge, lin((139, 36), (378, 36), mat.lo, mat.fill[0], mat.fill[1], mat.lo))
    band.stroke(arc(256, 49, 98, 9, 18, 162), mat.hi, 5, o=53)
    for side in (1, -1):
        # Interpolate the two seams to keep the embroidery on the moving silk.
        def line(f, u, side=side):
            end = cy + y_of(f)
            x = 256 + side * lerp(53, 119, u)
            toe = 256 + side * lerp(-30, 34, u)
            return [(x, 32), (x + side*19, 62),
                    (toe + side*43, end - 28), (toe, end)]

        def panel(lo, hi, line=line):
            def at(f):
                a, b = line(f, lo), line(f, hi)
                return spline(a[0], b[0], b[1], b[2], (*b[3], 0), (*a[3], 0), a[2], a[1], k=0.27)
            return Morph(at, 6)
        p = panel(0, 1)
        start = (256 + side*114, 28)
        band.stroke(p, mat.dark, 15)
        band.fill(p, lin(start, (256, cy), mat.fill[0], mat.fill[1], mat.lo, mat.fill[1], mat.dark))
        for left, right, shade in stripe:
            band.fill(panel(left, right), shade)
        band.fill(p, lin((256, 22), (256, 150), (0, mat.hi, 0.15), (0.23, mat.hi, 0.36),
                         (0.24, mat.hi, 0.03), (0.68, mat.dark, 0.06), (1, mat.dark, 0.56)))
        band.stroke(p, mat.dark, 6)
    clasp_ = t.layer("clasp", root, pivot=(256, cy), d=B(lambda f: (0, y_of(f)), 3))
    body(clasp_, rrect(210, cy - 15, 92, 26, 10), clasp, ang=12, w=6, edge=4)


def swing(sign, amplitude):
    # The medal swings towards the light, then back on a shorter arc. Its value
    # remains visible on both swings, and the rim always has a front and a back.
    return keyed((0, 0), (16, -sign * 11), (50, sign * amplitude), (93, -sign * amplitude * 0.66),
                 (127, sign * 11), (154, -sign * 3), (END, 0))


def bob(deep=30):
    return keyed((0, 0, "io"), (16, 5, "soft"), (51, -deep, "io"), (96, 12, "io"), (126, -5, "io"), (152, 0), (END, 0))


def medal(t, mat, path, text_paths, rib, stripe, depth=38, ring_r=None, under=None, cy=318, R=142, cross=None):
    c = (256, cy)
    rank = (BRONZE, SILVER, GOLD, PLAT).index(mat)
    bounce, yaw = bob(19 + rank * 2), swing((-1)**rank, 39 + rank * 2)
    root = t.null("root", pivot=(256, 0),
                  r=B(lambda f: 2.2 * math.sin(TAU * f / END) + ring(f, 110, 2.6, 34, 0.04) * clamp((END - f) / 30), 4))
    ribbon(t, root, rib, stripe, bounce, mat, cy - R - 33)
    hang = t.null("hang", root, pivot=c, d=B(lambda f: (0, bounce(f)), 3),
                  r=B(lambda f: 4 * math.sin(TAU * (f / 90)) * smooth(f / 20) * smooth((END - f) / 40), 3))
    eye = t.layer("eye", hang)
    e = turned(eye, (256, cy - R - 12), 0, lambda f: 0.62 * yaw(f))
    hook = rrect(256 - 35, cy - R - 34, 70, 50, 14)
    e.stroke(hook, mat.dark, 23)
    e.stroke(hook, lin((221, cy - R - 34), (291, cy - R + 16), *mat.fill), 9)
    e.stroke(hook.move(-1, -1.5), mat.hi, 2.4, o=80)
    l = t.layer("medal", hang)
    if under:
        under(l, yaw)
    f = slab(l, c, path, depth, yaw, mat)
    body(f, path, mat, w=5, edge=6)
    if ring_r:
        inner = ell(*c, ring_r)
        deep = [mix(x, mat.lo, 0.46) for x in mat.fill]
        f.fill(inner, lin(*diag(inner.bbox(), 238), *deep))
        f.fill(inner, rad((256, cy), ring_r, (0, mat.lo, 0), (0.7, mat.lo, 0.06), (1, mat.lo, 0.5)))
        f.stroke(inner, lin(*diag(inner.bbox(), 58), mat.line[0], mat.line[1], mat.line[2]), 7)
        f.stroke(ell(*c, ring_r + 6), lin(*diag(inner.bbox(), 238), (0, mat.hi, 0.95), (0.5, mat.hi, 0.1)), 4)
        # A sunburst of enamel under the lettering moves behind the number.
        tint = {BRONZE: "#ce4c20", SILVER: "#5254da", GOLD: "#d51b4e", PLAT: "#234ccc"}[mat]
        rr = ring_r - 7
        f.fill(ell(*c, rr), rad((256, cy + 40), rr * 1.46, tone(tint, 0.18), tint, tone(tint, -0.22, 1, 18)))
        rays = [poly(c, (256 - rr * 0.095, cy - rr + 1), (256 + rr * 0.095, cy - rr + 1)).rot(i * 22.5, c)
                for i in range(16)]
        f.group(pivot=c, r=K((0, 0, "lin"), (END, 45))).fill(rays, rad(c, rr, (0.18, mat.hi, 0), (0.81, mat.hi, 0.29), (1, mat.hi, 0.08)))
        f.stroke(arc(*c, rr - 1, rr - 1, 38, 142), mat.hi, 3.5, o=76)
        if mat is not PLAT:
            y = cy - (75 if mat is BRONZE else 60)
            if mat is BRONZE:
                studs = [poly((256, y - 14), (268, y), (256, y + 14), (244, y))]
            else:
                studs = [star(256 + j * 31, y + abs(j) * 9, 17 - 6 * abs(j), 8 - 3 * abs(j), round_out=2)
                         for j in (-1, 0, 1)]
            f.fill(studs, lin((256, y - 13), (256, y + 18), mat.hi, mat.fill[1], mat.fill[0]))
            for side in (-1, 1):
                f.stroke(arc(*c, rr - 17, rr - 17, 90 + side * 13, 90 + side * 44), mat.hi, 4, o=75)
            jewel(f, 256, cy + rr - 17, 7, tint, mat)
    if cross:
        cross(f, c)
    if ring_r and cross:
        # A raised centre under glass on the two gem-set medals.
        dome = join(arc(*c, rr - 1, rr - 1, 202, 338),
                    spline((256 + rr*0.9, cy - rr*0.38), (256, cy - rr*0.17),
                           (256 - rr*0.9, cy - rr*0.38), closed=False))
        f.fill(dome, lin((256, cy - rr), (256, cy), (0, "#ffffff", 0.06), (1, "#ffffff", 0.35)))
    letters = f.group(d=B(lambda q: (6 * math.sin(math.radians(yaw(q))), 0), 3))
    # 'f' already contains the foreshortening of the front face.
    relief(letters, text_paths, mat)
    for a, b in ((10, 59), (89, 143)):
        shine(f, path, path.bbox(), a, b, 0.58)
    return hang


@trophy("copies_10")
def copies_10(t):
    c = (256, 318)
    hang = medal(t, BRONZE, ell(*c, 142), text("10", FONT, 136, 254, 318, -6), enamel("#2f7fd6"),
                 [(0.36, 0.64, "#ffd9a8")], ring_r=108)
    spark(t, 158, 214, 4, 40, parent=hang)
    spark(t, 352, 400, 128, 34, parent=hang)


@trophy("copies_100")
def copies_100(t):
    c = (256, 322)

    def wreath(l, yaw):
        branches = l.group(pivot=c, s=B(lambda f: (100 * max(0.06, abs(math.cos(math.radians(yaw(f))))), 100), 3))
        laurel(branches, c, 140, SILVER, n=9, l=56, wd=27)
    hang = medal(t, SILVER, ell(*c, 124), text("100", FONT, 92, 254, 322, -5), enamel("#7a52e8"),
                 [(0.16, 0.30, "#e9e2ff"), (0.70, 0.84, "#e9e2ff")], ring_r=96, under=wreath, cy=322, R=128)
    spark(t, 120, 300, 10, 34, parent=hang)
    spark(t, 340, 232, 132, 44, parent=hang)
    spark(t, 384, 380, 60, 28, parent=hang)


@trophy("copies_1000", fit=(0.95, (256, 0)))
def copies_1000(t):
    c = (256, 322)
    points = star(*c, 162, 128, 12, round_out=12, round_in=10)

    def rays(l, yaw):
        r = star(*c, 186, 124, 12, rot=-75, round_out=5)
        f = slab(l, c, r, 12, yaw, GOLD, n=3)
        f.fill(r, rad(c, 186, (0.62, "#d97f14"), (0.8, "#ffcf52"), (1, "#fff3a8")))
        for i in range(12):
            a = math.radians(-75 + 30 * i)
            f.stroke(poly((c[0] + 130 * math.cos(a), c[1] + 130 * math.sin(a)),
                          (c[0] + 170 * math.cos(a), c[1] + 170 * math.sin(a)), closed=False), "#fffbd8", 3, o=80)

    def gems(f, c):
        for i in range(12):
            a = TAU * (i + 0.5) / 12
            x, y = c[0] + 120 * math.cos(a), c[1] + 120 * math.sin(a)
            col = "#ff3b4e" if i % 2 else "#f4fbff"
            f.fill(ell(x, y, 9.5), GOLD.dark)
            f.fill(ell(x, y, 6.6), rad((x - 2, y - 2), 9, (0, "#ffffff"), (0.45, col), (1, mix(col, "#701020", 0.35))))
    hang = medal(t, GOLD, points, text("1000", FONT, 70, 254, 322, -4), enamel("#e0222f"),
                 [(0.38, 0.45, "#ffdf7a"), (0.55, 0.62, "#ffdf7a")], ring_r=102, under=rays, cy=322, R=142, cross=gems)
    spark(t, 148, 218, 2, 46, parent=hang)
    spark(t, 372, 252, 58, 34, parent=hang)
    spark(t, 340, 428, 126, 46, parent=hang)
    spark(t, 166, 408, 92, 30, parent=hang)
