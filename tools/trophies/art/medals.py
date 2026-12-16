"""Copies given: 10, 100, 1000. A coin, a wreathed medal, an order; each spins once on its ribbon."""
from art import trophy
from parts import *  # noqa: F403


def ribbon(t, root, mat, stripe, y_of, half=58, w=58, top=2):
    """Two bands meeting at the medal's eye; `y_of(frame)` is how far the medal hangs."""
    cx = 256

    def band(side):
        def at(f):
            y = 148 + y_of(f)
            x0 = cx + side * (half + w * 0.52)
            sag = side * (y_of(f) * 0.28)
            a, b = (x0 - w / 2, top), (x0 + w / 2, top)
            c, d = (cx + side * 6 + w / 2 * 0.9, y), (cx + side * 6 - w / 2 * 0.9, y)
            return Path([(*a, *a, a[0] + sag, lerp(a[1], d[1], 0.5)), (*d, d[0] + sag * 0.6, lerp(a[1], d[1], 0.62), *d),
                         (*c, *c, c[0] + sag * 0.6, lerp(b[1], c[1], 0.62)), (*b, b[0] + sag, lerp(b[1], c[1], 0.5), *b)])
        return at
    for side in (1, -1):
        f = band(side)
        m = Morph(f, 3)
        l = t.layer("ribbon", root)
        l.fill(m, lin((256, 0), (256, 150), *(mat.fill if side < 0 else [mix(c, mat.dark, 0.38) for c in mat.fill])))

        def stripe_at(k0, k1, f=f):
            """Between two lines down the band, which bend as its edges do."""
            def at(q):
                # The left edge runs down (0 -> 1), the right one up (2 -> 3).
                a, b, c, d = f(q).pts

                def edge(k):
                    return [tuple(lerp(u[i], v[i], k) for i in (0, 1)) for u, v in
                            ((a[:2], d[:2]), (a[4:], d[2:4]), (b[2:4], c[4:]), (b[:2], c[:2]))]
                (t0, h0, h1, e0), (t1, g0, g1, e1) = edge(k0), edge(k1)
                return Path([(*t0, *t0, *h0), (*e0, *h1, *e0), (*e1, *e1, *g1), (*t1, *g0, *t1)])
            return Morph(at, 3)
        for k0, k1, c in stripe:
            l.fill(stripe_at(k0, k1), c if side < 0 else mix(c, mat.dark, 0.4))
        if side < 0:
            l.stroke(stripe_at(0.12, 0.88), lin((190, 0), (256, 150), (0, mat.hi, 0.8), (0.7, mat.hi, 0)), 4)
        l.fill(m, lin((256, 96), (256, 152), (0, mat.dark, 0), (1, mat.dark, 0.65)))
        l.stroke(m, mat.dark, 8)


def spin(start=26, end=112):
    return keyed((0, 0), (14, -13, "in"), (start + 10, 30, "lin"), (end - 26, 322, "out"), (end + 18, 366, "io"),
                 (end + 42, 357, "io"), (END, 360))


def bob(deep=30):
    return keyed((0, 0, "io"), (14, 9, "out"), (48, -deep, "io"), (96, 12, "io"), (126, -5, "io"), (152, 0), (END, 0))


def medal(t, mat, path, text_paths, rib, stripe, depth=30, ring_r=None, under=None, cy=318, R=142, cross=None):
    c = (256, cy)
    y, yaw = bob(), spin()
    root = t.null("root", pivot=(256, 0),
                  r=B(lambda f: 2.2 * math.sin(TAU * f / END) + ring(f, 110, 2.6, 34, 0.04) * clamp((END - f) / 30), 4))
    ribbon(t, root, rib, stripe, y)
    hang = t.null("hang", root, pivot=c, d=B(lambda f: (0, y(f)), 3),
                  r=B(lambda f: 4 * math.sin(TAU * (f / 90)) * smooth(f / 20) * smooth((END - f) / 40), 3))
    eye = t.layer("eye", hang)
    e = turned(eye, (256, cy - R - 12), 0, lambda f: 0.62 * math.degrees(math.asin(math.sin(math.radians(yaw(f))))))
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
    if cross:
        cross(f, c)
    relief(f, text_paths, mat)
    for a, b in ((36, 64), (70, 98), (128, 166)):
        shine(f, path, path.bbox(), a, b, 0.7 if a < 100 else 0.8)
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
        laurel(l.group(), c, 140, SILVER, n=9, l=56, wd=27)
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
