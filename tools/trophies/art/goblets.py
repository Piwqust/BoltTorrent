"""The four high ratio cups. Each comes in one move with what its number earns (five stars, a heap of gold,
a diamond among crystals, wings and a flame), then stands and turns a little, all of a piece. Under the pointer the first
swallows its stars, the second has a coin run round its brim, the third shuts like a flower, and the last one flies."""
from space import *  # noqa: F403
from art import trophy
from art.air import blinks

ICE = Mat(["#1c4f9c", "#3f86d8", "#1c4f9c"], ["#e9fbff", "#8fdcff", "#3f9cf0"], "#ffffff", "#1f5fb8",
          ramp=["#1b56b8", "#2f8cec", "#4fb0ff", "#8fdcff", "#d8f7ff", "#ffffff"])
LEAN = 15       # the handles are not quite square to the sign: one is always nearer to the eye


def beats(yaw, busy, every=5, *more):
    """The frames of a play: close together up to `busy` (and `more` of them), then those of the calm swing again."""
    return Glide([*range(0, busy, every), *more, busy, *[f for f in swing() if f > busy + 4]], yaw, busy)


def plate_of(label, y, a, b):
    if label in ("X5", "X50"):
        return poly((CX - a, y), (CX - a * 0.72, y - b), (CX + a * 0.72, y - b), (CX + a, y), (CX + a * 0.72, y + b), (CX - a * 0.72, y + b), r=15)
    return poly((CX - a, y - b), (CX, y - b + 5), (CX + a, y - b), (CX + a - 13, y + b - 12), (CX, y + b + 19), (CX - a + 13, y + b - 12), r=14)


class Goblet:
    """A cup in two acts: the solid `s` (`Turned`) everything hangs on, and its layers from the back to the front.
    Draw it in that order: stand, back, bowl, sign, rim, front.
    `play`: what the whole of it does under the pointer, functions of the frame for `pose` (d, r, lean, squash, k); `anew`:
    the same for its second play."""

    def __init__(self, t, mat, base, accent, prof, stem, spin=-270, turn=15, play=None, anew=None):
        self.t, self.mat, self.accent, self.prof, self.stem = t, mat, accent, prof, stem
        play = play if t.plays else anew if t.again else {}
        # It is thrown up spinning, seen from above, lands and comes round to the front.
        yaw = add(come(t, (0, spin, "go"), (68, 7), (92, 0), (END, 0)), t.live(sway(turn)))
        pitch = come(t, (0, 34), (14, 34), (48, 8), (64, 12.5), (80, PITCH), (END, PITCH))
        up = come(t, (0, 16, "out"), (22, -12, "in"), (42, 0), (END, 0))
        size = come(t, (0, 0.0, "out"), (22, 0.88), (42, 1), (END, 1))
        land = come(t, (0, 0), (34, -0.04), (42, -0.05, "out"), (47, 0.085), (59, -0.03), (72, 0.012), (86, 0), (END, 0))
        self.step = swing() if t.plays or t.again else grid(t, yaw)
        self.s = Turned(yaw, pitch, step=self.step)
        if t.enters:
            shadow_of(t, 484, 128, height=lambda f: up(f) - 150 * (1 - size(f)))
        else:
            shadow_of(t, 484, 128, height=(lambda f: play["d"](f)[1]) if "d" in play else None)
        self.root = pose(t, "body", None, (CX, 476), **{"d": lambda f: (0, up(f)), "k": size, "squash": land, **play})
        self._stand(base)

    def layer(self, name, **kw):
        return self.t.layer(name, self.root, pivot=(CX, 476), **kw)

    def disc(self, g, r, y, h, out=4, mat=None):
        """A flat metal ring round the axis: its side and its top."""
        m = mat or self.mat
        self.s.metal(g, [(r, y, 0), (r + out, y + h, 0)], m, up=0, down=0.25, strips=False)
        g.paint(self.s.ring(r, y), lin((CX - r, y - 9), (CX + r, y + 9), *m.fill[::-1]), (lin((CX - r, y), (CX + r, y), *m.line), 100, 5))
        if r > 40:
            g.stroke(self.s.half(r - 4, y, True, 20, 160), m.hi, 2.6, o=80)

    def _stand(self, base):
        g, s, m = self.layer("stand"), self.s, enamel(base)
        r, y = self.stem[-1][0] + 24, self.stem[-1][1]

        def plaque(i, h, lay):
            # The front face carries a plate, the two beside it a stud.
            if i == 1:
                p = rrect(-30, -10, 60, 20, 5)
                h.paint(lay(p), (self.mat.dark, 100, 9), lin((CX - 32, y + 34), (CX + 32, y + 58), *self.mat.fill[:6]), (self.mat.hi, 80, 2))
        solid3(g, prism(8, r, r + 8, -22, 22), s.view(y + 45), m, step=self.step, on=plaque, gain=1.1, level=0.2, edge_o=60, edge=2.6, gloss_=0.3)
        self.disc(g, self.stem[-1][0] + 9, y, 14)
        st = s.metal(g, self.stem, self.mat, up=0, down=0.1)
        b = st.bbox()
        g.fill(st, lin((0, b[1]), (0, b[3]), (0, self.mat.lo, 0.75), (0.4, self.mat.lo, 0), (1, self.mat.lo, 0.1)))
        for yy, rr in ((325, 29), (353, 26)):
            self.disc(g, rr, yy, 8, 2)
        # Three stones round the knot: as one goes, the next comes.
        for az in (-120, 0, 120):
            j = s.spot(g, 30, 339 + 6, az)
            jewel(j, CX, 339 + 6, 12, self.accent, self.mat, 1.1)

    def back(self, handles=None, w=17, flap=None):
        """What stands behind the bowl; the near handle waits for `front`."""
        self.near = Group()
        self.rear = self.layer("back")
        if handles:
            self.s.handles(self.rear, self.near, handles, self.mat, w, 90 + LEAN, flap)
        return self.rear

    def bowl(self, extra=None, glints=()):
        g = self.g = self.layer("bowl")
        self.sh = self.s.metal(g, self.prof, self.mat, deep=True)
        if extra:
            extra(g, self.sh)
        self.s.meridians(g, self.prof, 10, 218, self.prof[-1][1] - 8, self.mat.dark, 58, 4.2)
        for a, b in glints:
            shine(g, self.sh, self.sh.bbox(), a, b, 0.55)
        return g

    def sign(self, label, size, y, a, b):
        """The enamel sign, bent to the bowl."""
        g = self.g.group(o=self.s.facing(0, 30))
        r, m, c = radius(self.prof), self.mat, self.accent
        g.paint(self.s.wrap(plate_of(label, y, a, b), r),
                (mix(m.dark, "#000000", 0.2), 45, 20), (lin((CX - a, y - b), (CX + a, y + b), m.hi, m.fill[1], m.lo, m.hi), 100, 11),
                lin((CX, y - b), (CX, y + b), (0, tone(c, -0.10)), (0.46, c), (0.47, tone(c, -0.09)), (1, tone(c, -0.25, 1, 14))))
        ls = text(label, FONT, size, CX, y, -4)
        box_ = (CX - a * 0.75, y - b * 0.6, CX + a * 0.75, y + b * 0.6)
        g.paint(self.s.wrap(ls, r), (mix(m.dark, "#000000", 0.16), 100, 11), lin(*diag(box_, 62), *[mix(q, m.hi, 0.42) for q in m.fill]),
                (lin(*diag(box_, 62), (0, m.hi, 1), (0.45, m.hi, 0.7), (1, m.hi, 0.1)), 100, 2.4))

    def rim(self, inside):
        self.s.bowl(self.g, self.prof[0][1], self.prof[0][0], self.mat, inside)

    def front(self, lip_=False):
        """The near lip over what stands in the cup, and the near handle over all of it."""
        g = self.layer("front")
        if lip_:
            self.s.lip(g, self.prof[0][1], self.prof[0][0], self.mat)
        g.items += self.near.items
        return g


def stone_star(g, mat, colour, R=19, flash=None):
    """An enamel star in a metal edge, about (CX, 0)."""
    p, m = star(CX, 0, R, R * 0.5, 5, round_out=3), enamel(colour)
    g.paint(p, (mat.dark, 100, 13), (lin((CX - R, -R), (CX + R, R), mat.hi, mat.fill[1], mat.lo, mat.hi), 100, 7), lin((CX - R, -R), (CX + R, R), *m.fill))
    if flash:
        g.fill(p, "#ffffff", o=flash)


def well(y, r):
    """The mask of what stands in a cup: all that is above the near side of its lip."""
    return join(arc(CX, y, r, r * sin(PITCH), 0, 180, 6), Path([(-60, -120) * 3, (572, -120) * 3], False))


@trophy("ratio_5", fit=(1.03, (256, 498)), acts=True, plays=True)
def ratio_5(t):
    """Fivefold: a silver cup comes down spinning, and five stars light up on its brow, one after another. Touched, it swallows
    them one by one, holds its breath, and a hiccup throws all five back to their places."""
    off, gulp, hic = [5 + 7 * i for i in range(5)], [28 + 7 * i for i in range(5)], 78       # they leave, are swallowed, come back
    home = [hic + 29 + 3 * abs(i - 2) for i in range(5)]
    breath = act(t, (0, 0), (57, 0), (70, 0.075), (hic - 1, 0.13, "out"), (hic + 4, 0.0), (hic + 13, 0.085), (hic + 26, -0.02), (hic + 38, 0.006), (hic + 48, 0), (END, 0))
    c = Goblet(t, SILVER, "#2c56b0", "#3553ed", [(120, 92, 0), (116, 178), (96, 252), (24, 308, 0)],
               [(20, 296, 0), (30, 318), (17, 340), (60, 388, 0)],
               play=dict(squash=lambda f: breath(f) + sum(ring(f, g, 0.05, 17, 0.13) for g in gulp),
                         r=lambda f: 1.1 * during(f, 60, hic, 6) * math.sin(f * 0.7) + sum(ring(f, g, 1.5 * (i - 2), 22, 0.1) for i, g in enumerate(home))))
    c.back([(112, 118), (150, 78), (186, 112), (160, 178), (150, 222), (104, 238)], 15)
    g = c.bowl(glints=((104, 160),) if t.enters else ((20, 84),))
    c.sign("X5", 74, 212, 76, 46)
    r = radius(c.prof)
    for i in range(5):
        az, born = 23 * (i - 2), 70 + 9 * i
        size = come(t, (0, 0), (born, 0, "out"), (born + 8, 1.3), (born + 18, 0.94), (born + 26, 1), (END, 1))
        flash = K((0, 0), (born, 0, "out"), (born + 5, 90), (born + 26, 0), (END, 0)) if t.enters else \
            K((0, 0), (home[i] - 1, 0, "out"), (home[i] + 3, 95), (home[i] + 24, 0), (END, 0)) if t.plays else \
            K((0, 0), (36 + 12 * i, 0, "soft"), (52 + 12 * i, 70, "soft"), (76 + 12 * i, 0), (END, 0))
        h = c.s.spot(g, r(136), 140, az)
        if t.plays:
            # Its place stays empty while it is away.
            h.paint(star(CX, 140, 16, 8, 5, round_out=3), (SILVER.dark, 100, 9), "#26345c")
            h = h.group(o=K((0, 100, "hold"), (off[i], 0, "hold"), (home[i], 100, "hold"), (END, 100)))
            size = keyed((0, 1), (home[i], 1.5, "out"), (home[i] + 7, 0.86), (home[i] + 17, 1), (END, 1)) if home[i] else size
            size = (lambda f, z=size, a=home[i]: z(f) if f >= a else 1.0)
        h = h.group(pivot=(CX, 0), d=(0, 140), s=B(lambda f, z=size: (100 * z(f),) * 2, 2))
        stone_star(h, SILVER, "#2f7bff", 18, flash)
        if t.enters:
            x, y, _ = c.s.at(born + 4, r(136), 140 - r(136) * sin(PITCH), az)
            spark(t, x, y, born, 30, parent=c.root, dur=26, drift=(0, 0))
    c.rim("#4b5a78")
    if t.plays:
        def flight(i):
            """Over the lip and in, and out again over it: where the star is, its size, its turn."""
            a, g_, b = off[i], gulp[i], home[i]
            brow = (lambda f: c.s.at(f, r(136), 140 - r(136) * sin(PITCH), 23 * (i - 2))[:2])
            x0, y0 = brow(a)
            top = (CX + 91 * (i - 2) * (1 - 0.04 * abs(i - 2)), (50, 60, 98)[abs(i - 2)])
            back = keyed((hic, 0, "out"), (hic + 14, 0.5, "in"), (b, 1))

            def at(f):
                if f <= g_:
                    q = (f - a) / (g_ - a)
                    return lerp(x0, CX + 14 * (i - 2), smooth(q)), y0 + (156 - y0) * q - 92 * 4 * q * (1 - q)
                q, (x1, y1) = back(f), brow(b)
                if q < 0.5:
                    return lerp(CX + 10 * (i - 2), top[0], 2 * q), lerp(152, top[1], 2 * q)
                return lerp(top[0], x1, smooth(2 * q - 1) * 0.5 + (2 * q - 1) * 0.5), lerp(top[1], y1, 2 * q - 1)
            size = keyed((a, 1, "out"), (a + 10, 1.75), (g_, 1.15), (hic, 1.1, "out"), (hic + 12, 1.95), (b, 1.6))
            turn = keyed((a, 0, "lin"), (g_, 216, "hold"), (hic, 0, "lin"), (b, 72 * (4 if i > 1 else -4)))
            return at, size, turn
        inside, over = c.layer("stars in", ip=0), []
        inside.mask = well(92, 114)
        for i in range(5):
            at, size, turn = flight(i)
            clear = hic + (8, 7, 4)[abs(i - 2)]
            for t0, t1, on in ((off[i], off[i] + 11, False), (off[i] + 11, gulp[i], True), (hic, clear, True), (clear, home[i], False)):
                kw = dict(pivot=(CX, 0), d=B(lambda f, at=at: (at(f)[0] - CX, at(f)[1]), 2, t0, t1), s=B(lambda f, z=size: (100 * z(f),) * 2, 3, t0, t1), r=B(turn, 3, t0, t1))
                if on:
                    stone_star(inside.group(**kw, o=K((0, 0, "hold"), (t0, 100, "hold"), (t1, 0, "hold"), (END, 0))), SILVER, "#2f7bff", 18)
                else:
                    over.append((kw, t0, t1))
    front = c.front(t.plays)
    if t.plays:
        for kw, t0, t1 in over:
            stone_star(t.layer("star", c.root, ip=t0, op=t1, **kw), SILVER, "#2f7bff", 18)
        spark(t, 150, 104, 124, 34, parent=front, dur=40)
    elif not t.enters:
        spark(t, 150, 104, 66, 34, parent=front, dur=40)
        spark(t, 338, 262, 118, 30, parent=front, dur=40)


def rolling_coin(g, at, axis, roll, r, step, show=100):
    """A gold piece that stands or lies any way: at(f) its middle, axis(f) the way its face looks as it is seen
    (x, y, z to the eye), roll(f) how far it has rolled. A star on its face shows that it does."""
    h = g.group(o=show)

    def rim(k, q=1.0, star_=False):
        def now(f):
            (x, y), n = at(f), axis(f)
            n = n if n[2] >= 0 else [-v for v in n]
            l = math.hypot(n[0], n[1])
            u = (-n[1] / l, n[0] / l, 0.0) if l > 1e-3 else (1.0, 0.0, 0.0)
            v = (n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0])
            R, a = r(f) * q, math.radians(roll(f))

            def to(p, s):
                p, s = p * math.cos(a) - s * math.sin(a), p * math.sin(a) + s * math.cos(a)
                return x + n[0] * 7 * k + R * (p * u[0] + s * v[0]), y + n[1] * 7 * k + R * (p * u[1] + s * v[1])
            return (star(0, 0, 0.62, 0.30, 5, round_out=0.05) if star_ else ell(0, 0, 1)).map(to)
        return Morph(now, step)
    top, low = rim(0.6), rim(-0.6)
    h.stroke([low, top], GOLD.dark, 13)
    h.fill([low, rim(0.1)], GOLD.side[1])
    box_ = B(lambda f: tuple(a - r(f) for a in at(f)), step), B(lambda f: tuple(a + r(f) for a in at(f)), step)
    h.paint(top, lin(*box_, "#fffbd1", "#ffe45c", "#ffc21f", "#f29a10"), ("#fffde0", 100, 3.4))
    h.paint(rim(0.6, star_=True), ("#8e1230", 100, 5), "#f82450")


@trophy("ratio_10", fit=(1.0, (256, 498)), acts=True, plays=2)
def ratio_10(t):
    """Tenfold: the gold cup lands, the coins well up in it to the brim, and it stays full. Touched, one of the coins climbs onto
    the brim and rolls all the way round it; the cup tips after its weight, till the coin topples back into the heap.
    Or its gold is popcorn: the cup begins to shake, one coin pops, then another, then they all go off at once, and the last one,
    which nobody waited for, comes down when it is quiet again."""
    # When each goes off, how long it is in the air, how high, from where and to where.
    pops = ((20, 36, 74, -18, -44), (36, 38, 104, 30, 58), (46, 40, 132, -52, -20), (51, 36, 90, 8, -72), (55, 42, 144, 44, 26), (60, 38, 110, -24, 40), (64, 38, 126, 62, 84), (70, 36, 84, 6, -46), (75, 56, 136, -10, 8))
    first, last = pops[0][0], pops[-1][0] + pops[-1][1]
    up_, on_, off_, back_ = 7, 21, 100, 114                  # it gets up, stands on the brim, topples, lies again
    lies, brim = (92, 9 + 360 / 11, 4), 124                 # which of the coins it is
    way = keyed((on_, lies[1] + 26, "go"), (off_, lies[1] - 366), (back_, lies[1] - 360))
    tips = (lambda f: during(f, on_ - 4, off_ + 12, 16))
    c = Goblet(t, GOLD, "#a01a3c", "#f82450", [(130, 98, 0), (124, 190), (98, 262), (24, 312, 0)],
               [(20, 300, 0), (33, 322), (18, 344), (64, 388, 0)], spin=270,
               play=dict(r=lambda f: 7 * sin(way(f - 3)) * tips(f), d=lambda f: (-14 * sin(way(f - 3)) * tips(f), 0.0),
                         squash=lambda f: 0.022 * cos(way(f - 3)) * tips(f) + ring(f, back_, 0.05, 20, 0.09) - 0.02 * during(f, 0, on_, 9)),
               anew=dict(k=anew(t, (0, 1), (first, 0.90), (44, 0.80), (last - 17, 0.80), (last + 3, 0.965), (last + 19, 1), (END, 1)),
                         r=lambda f: (0.5 + 1.3 * smooth((f - 14) / 34)) * during(f, 2, 100, 14) * math.sin(0.78 * f) + ring(f, last, -2.6, 26, 0.075) * (1 - smooth((f - 152) / 22)),
                         squash=lambda f: 0.03 * during(f, 4, first, 6) + sum(ring(f, b, 0.032, 15, 0.13) for b, *_ in pops) + ring(f, last, 0.05, 20, 0.09) * (1 - smooth((f - 152) / 22))))
    s, r = c.s, radius(c.prof)
    c.back([(122, 128), (158, 74), (198, 100), (182, 160), (150, 190), (162, 226), (108, 246)], 16)

    def belt(g, sh):
        # Two gold wires with rubies between them, all the way round.
        for y in (132, 160):
            g.stroke(s.half(r(y) + 1, y - r(y) * sin(PITCH), True, 0, 180), GOLD.dark, 7)
            g.stroke(s.half(r(y) + 1, y - r(y) * sin(PITCH) - 1, True, 6, 174), GOLD.hi, 2.6)
        for i in range(12):
            q = s.spot(g, r(146), 146, 30 * i)
            col = ("#ff3550", "#2fbf7a")[i % 2]
            q.fill(ell(CX, 146, 12), GOLD.dark)
            q.fill(ell(CX, 146, 8.5), rad((CX - 3, 143), 13, (0, "#ffffff"), (0.35, tone(col, 0.1)), (1, tone(col, -0.2))))
    g = c.bowl(belt, glints=() if t.enters else ((24, 90),))
    c.sign("X10", 62, 216, 82, 43)
    c.rim("#8a4606")

    def runs(g, near):
        """The coin on its way: out of the heap, round the brim, and down again."""
        def rest(f):
            d, az, h = lies
            return s.at(f, d, 98 - h, az)[:2]

        def stands(f):
            """On the brim, leaning in a little: the point it touches, and the ways its axis and its height go."""
            a, q = way(f), 13
            n = s.seen(f, (sin(a) * cos(q), -sin(q), cos(a) * cos(q)))
            u = s.seen(f, (-sin(a) * sin(q), -cos(q), -cos(a) * sin(q)))
            return s.at(f, brim, 98, a)[:2], n, u
        size = (lambda f: lerp(25, 37 + 9 * cos(way(f)), smooth((f - up_) / 12) * (1 - smooth((f - off_ + 4) / 18))))
        flat = s.seen(0, (0.36 * sin(lies[1]), -0.93, 0.36 * cos(lies[1])))

        def held(f):
            """How much it stands: 0 in the heap, 1 on the brim."""
            return smooth((f - up_) / (on_ - up_)) if f < on_ else 1 - clamp((f - off_) / (back_ - off_)) ** 2

        def at(f):
            k, (p, n, u), z = held(f), stands(f), rest(f)
            hop = 34 * 4 * k * (1 - k) if f < on_ else 12 * 4 * k * (1 - k)
            return tuple(lerp(z[i], p[i] + size(f) * u[i], k) - (hop if i else 0) for i in (0, 1))

        def axis(f):
            k, n = held(f), stands(f)[1]
            n = n if f > on_ or n[2] > 0 else [-v for v in n]
            m = [lerp(a, b, k) for a, b in zip(flat, n)]
            l = math.hypot(*m)
            return [v / l for v in m]
        show = B(lambda f: 100 if up_ <= f < back_ and ((cos(way(f) + s.yaw(f)) > 0 or f < on_ or f > off_) == near) else 0, 1)
        rolling_coin(g, at, axis, lambda f: 3.1 * way(f), size, [*range(up_, 40, 2), *range(40, back_, 3), back_], show)
    if t.plays:
        runs(c.layer("coin far"), False)
    # The gold is a heap inside the cup; it rises from below the rim.
    rise = come(t, (0, 92), (50, 92), (78, -7), (92, 3), (104, 0), (END, 0))
    if t.plays:
        rise = (lambda f: -ring(f, back_, 9, 18, 0.11) - 4 * during(f, 1, up_ + 6, 6))
    if t.again:
        # The heap bubbles.
        rise = (lambda f: -5 * during(f, 8, 100, 12) - 3.4 * during(f, 12, 104, 12) * math.sin(0.62 * f) - ring(f, last, 9, 18, 0.11) * (1 - smooth((f - 152) / 22)))
    heap = c.layer("heap")
    heap.mask = join(arc(CX, 99, 118, 118 * sin(PITCH), 0, 180, 6), Path([(120, -20) * 3, (392, -20) * 3], False))
    up = heap.group(pivot=(CX, 98), d=B(lambda f: (0, rise(f)), 3), o=K((0, 0, "hold"), (48, 100, "hold"), (END, 100)) if t.enters else 100)
    under = Path([(CX - 116, 98) * 3, (CX, 62, CX - 64, 62, CX + 64, 62), (CX + 116, 98) * 3, (CX, 128, CX + 90, 124, CX - 90, 124)])
    up.fill(under, lin((CX, 62), (CX, 124), GOLD.dark, "#7a3a04"))
    rnd = random.Random(4)
    lying = [(92, 360 * i / 11 + 9, 4) for i in range(11)] + [(56, 360 * i / 7, 21) for i in range(7)] + [(20, 120 * i + 40, 34) for i in range(3)]
    lying.sort(key=lambda p: p[0] * cos(p[1]) + p[2] * 2.2)
    for d, az, h in lying:
        lean, turn = rnd.uniform(18, 40), az + rnd.uniform(-40, 40)
        n = (sin(lean) * sin(turn), -cos(lean), sin(lean) * cos(turn))
        g = up.group(o=K((0, 100, "hold"), (up_, 0, "hold"), (back_, 100, "hold"), (END, 100))) if t.plays and (d, az, h) == lies else up
        disc(g, lambda f, d=d, az=az, h=h: s.at(f, d, 98 - h, az)[:2], n, 25, s.seen, GOLD, thick=7, step=None if t.enters else swing() if t.plays else 15, w=8)
    for d, az, h, col, k, wild in ((62, 24, 34, "#ff2f55", 17, 20), (58, -58, 32, "#22c1a0", 14, 50)):
        solid3(up, gem(k), lambda f, d=d, az=az, h=h, wild=wild: View(s.yaw(f) + wild, s.pitch(f) + 14, 12, c=s.at(f, d, 98 - h, az)[:2]), enamel(col), w=9, edge=2, step=c.step, gain=1.5)
    front = c.front(True)
    if t.enters:
        # Three of them are in a hurry: up out of the cup and back.
        for i, (x, h, b) in enumerate(((-46, 44, 62), (38, 54, 66), (4, 36, 74))):
            e = b + 34
            l = t.layer("coin", c.root, pivot=(0, 0), ip=b, op=e, d=B(lambda f, x=x, h=h, b=b: (CX + x * (0.7 + 0.5 * (f - b) / 34), 92 - h * 4 * ((f - b) / 34) * (1 - (f - b) / 34)), 3, b, e),
                        s=B(lambda f, i=i: (100, 100 * max(abs(math.cos(f * 0.19 + i)), 0.16)), 2, b, e))
            coins(21)(l, 0)
        t.layers.remove(front)
        t.layers.append(front)
        spark(t, CX - 40, 60, 92, 34, parent=c.root, dur=40)
    elif t.again:
        for i, (b, dur, h, x0, x1) in enumerate(pops):
            e = b + dur
            l = t.layer("popped", c.root, pivot=(0, 0), ip=b, op=e, d=B(lambda f, b=b, dur=dur, h=h, x0=x0, x1=x1: (CX + lerp(x0, x1, (f - b) / dur), 84 - h * 4 * ((f - b) / dur) * (1 - (f - b) / dur)), 2, b, e),
                        s=B(lambda f, i=i, b=b: (100 + 14 * math.sin(math.pi * (f - b) / dur), (100 + 14 * math.sin(math.pi * (f - b) / dur)) * max(abs(math.cos((f - b) * (0.21 + 0.02 * (i % 3)))), 0.17)), 2, b, e), r=B(lambda f, i=i, b=b: (-1) ** i * (6 + 1.2 * (f - b)), 4, b, e))
            coins(30 if i < len(pops) - 1 else 36)(l, 0)
            if i in (1, 4):
                l.fill(star(0, 0, 14, 6.4, 5, round_out=1.5), "#f82450")
        t.layers.remove(front)
        t.layers.append(front)
        spark(t, CX + 8, 74, last - 2, 60, parent=c.root, dur=30, tint="#ffe27a")
        spark(t, 146, 122, last + 8, 32, parent=c.root, dur=36)
    elif t.plays:
        runs(front, True)
        spark(t, 330, 78, back_ + 1, 38, parent=c.root, dur=36)
    else:
        spark(t, CX + 26, 62, 20, 34, parent=front, dur=40)
        spark(t, 146, 122, 92, 32, parent=front, dur=40)
        spark(t, 330, 268, 134, 30, parent=front, dur=40)


@trophy("ratio_50", fit=(0.89, (256, 498)), acts=True, plays=2)
def ratio_50(t):
    """Fiftyfold: crystals grow up behind the cup and a diamond rises out of it; it hangs there and turns. Touch-me-not: under
    the pointer the diamond ducks into the cup and the crystals clap shut over it; it peeps out, and all of it springs open. Or a ray of white light falls into the diamond, and
    comes out on the other side as a rainbow, which sweeps over the crystals and flies off."""
    peep, open_ = 56, 86
    shut = act(t, (0, 0), (7, -0.10, "in"), (21, 1.06, "out"), (28, 0.97), (35, 1), (peep, 1), (peep + 12, 0.86), (open_ - 9, 0.88), (open_, 1.0, "out"), (open_ + 9, -0.24), (open_ + 22, 0.08), (open_ + 36, -0.02), (open_ + 48, 0), (END, 0))
    hits, ends = 24, 104             # the ray reaches the diamond; it is gone
    c = Goblet(t, PLAT, "#3a30a0", "#7245fa", [(128, 98, 0), (123, 188), (98, 260), (24, 310, 0)],
               [(20, 298, 0), (32, 320), (18, 342), (62, 388, 0)], spin=-270,
               play=dict(squash=act(t, (0, 0), (8, -0.02, "in"), (21, 0, "out"), (26, 0.07), (38, 0.03), (open_ - 10, 0.03), (open_ - 1, 0.085, "out"), (open_ + 7, -0.03), (open_ + 17, 0.03), (open_ + 30, -0.01), (open_ + 42, 0), (END, 0)),
                         r=lambda f: 0.9 * during(f, 26, peep, 8) * math.sin(f * 0.68)),
               anew=dict(squash=anew(t, (0, 0), (hits - 2, 0.012, "out"), (hits + 4, 0.045), (hits + 14, -0.02), (hits + 26, 0), (ends, 0), (ends + 8, 0.02), (ends + 22, 0), (END, 0)),
                         r=anew(t, (0, 0), (hits - 2, -0.6, "out"), (hits + 5, 2.4), (hits + 18, 0.6), (ends, 1.1), (ends + 10, -1.2), (ends + 24, 0.3), (ends + 36, 0), (END, 0))))
    s, r = c.s, radius(c.prof)
    rear = c.back()
    ice = [Mat([d], [a, b], "#ffffff", d, None, ramp) for d, a, b, ramp in (
        ("#3a3ab4", "#8ff0ff", "#4e6cf0", ["#3436a8", "#4a62e8", "#3fa6ff", "#7be4ff", "#d2fbff", "#ffffff"]),
        ("#5a2fb0", "#d9b8ff", "#7c4cf0", ["#4a2aa6", "#6a48e0", "#9a78ff", "#c4a8ff", "#ecdcff", "#ffffff"]))]
    # (azimuth, how far it leans out, length, radius, colour), the farthest first.
    grown = [(180, 0, 205, 25, 0), (152, 20, 236, 27, 1), (208, 20, 236, 27, 0), (128, 40, 226, 28, 0), (232, 40, 226, 28, 1),
             (110, 66, 172, 25, 1), (250, 66, 172, 25, 0)]
    for i, (az, lean, long, wide, m) in enumerate(grown):
        side = sin(az)
        root = (66 * side, 262 - 26 * (i // 5 == 0), 66 * cos(az) * 0.6)
        out = abs(side) and (1 if side > 0 else -1)
        faces = crystal((sin(lean) * out, -cos(lean), -0.16), long, wide, n=5)
        b = 54 + 5 * [0, 2, 1, 4, 3, 6, 5][i]
        grow = come(t, (0, 0.0), (b, 0.0, "out"), (b + 15, 1.07), (b + 27, 0.985), (b + 38, 1), (END, 1))
        at = s.xyz(0 if not t.enters else 92, *root)
        if t.plays:
            # They clap together one after another, the outermost last, and stand a little higher then.
            folds = (lambda f, i=i: shut(max(0, f - 1.2 * (i // 2))))
            h = rear.group(pivot=at, r=B(lambda f, k=folds, lean=lean, out=out: -out * (lean + 11) * k(f), 2), d=B(lambda f, k=folds, lean=lean: (0, -(24 + 0.7 * lean) * k(f)), 2))
            solid3(h, faces, lambda f, root=root: View(s.yaw(f), s.pitch(f), c=s.xyz(f, *root)), ice[m], w=13, edge=2.6, step=c.step, edge_o=85, gain=1.25, level=0.36)
            continue
        solid3(rear.group(pivot=at, s=B(lambda f, z=grow: (100 * z(f),) * 2, 3)), faces, lambda f, root=root: View(s.yaw(f), s.pitch(f), c=s.xyz(f, *root)),
               ice[m], w=13, edge=2.6, step=late(c.step, 54, 68, 7), edge_o=85, gain=1.25, level=0.36)

    def belt(g, sh):
        for i in range(12):
            q = s.spot(g, r(136), 136, 30 * i)
            p = poly((CX, 120), (CX + 12, 136), (CX, 152), (CX - 12, 136), r=2)
            q.paint(p, (PLAT.dark, 100, 9), lin((CX - 10, 124), (CX + 10, 150), "#ffffff", ("#8fe0ff", "#c9b4ff")[i % 2], ("#2f8cf0", "#7a52e8")[i % 2]))
    c.bowl(belt, glints=() if t.enters else ((20, 90),))
    c.sign("X50", 62, 212, 80, 43)
    c.rim("#26348f")
    high = come(t, (0, 150), (58, 150), (90, -12), (108, 4), (124, 0), (END, 0))
    size = come(t, (0, 0.5), (58, 0.62), (88, 1), (END, 1))
    float_ = add(high, t.live(lambda f: 4 * math.sin(TAU * f / END)))
    if t.plays:
        float_ = add(float_, act(t, (0, 0), (6, -9, "in"), (20, 150), (peep - 6, 150), (peep + 7, 56), (open_ - 10, 62, "io"), (open_ - 1, 118, "out"), (open_ + 11, -8), (open_ + 27, 9), (open_ + 41, 0), (END, 0)))
    # It turns by an eighth in a loop, and comes to that pace from a fast spin.
    way = add(come(t, (0, -230), (58, -230, "out"), (140, 0), (END, 0)), lambda f: 45 * (f - (END if t.enters else 0)) / END + 10)
    if t.again:
        float_ = add(float_, anew(t, (0, 0), (hits - 3, -9, "out"), (hits + 5, 3), (hits + 18, -6), (ends, -6), (ends + 12, 5), (ends + 28, 0), (END, 0)))
        size = anew(t, (0, 1), (hits - 2, 0.98, "out"), (hits + 5, 1.16), (hits + 16, 1.06), (ends, 1.06), (ends + 14, 0.98), (ends + 28, 1), (END, 1))
        way = add(way, keyed((0, 0), (8, -6), (hits, 20, "lin"), (ends, 150, "out"), (150, 180), (END, 180)))
    if t.plays:
        # Down there it looks to one side and to the other; then it leaps out spinning.
        way = add(way, act(t, (0, 0), (peep, 0), (peep + 9, -30), (open_ - 11, 30), (open_ - 1, 0, "go"), (open_ + 48, 360), (END, 360)))
    g = c.layer("diamond", o=K((0, 0, "hold"), (56, 100, "hold"), (END, 100)) if t.enters else 100)
    if t.enters or t.plays:
        g.mask = join(arc(CX, 99, 116, 116 * sin(PITCH), 0, 180, 6), Path([(60, -120) * 3, (452, -120) * 3], False))
    if t.again:
        ray(t, c, float_, hits, ends)
        t.layers.remove(g)
        t.layers.append(g)
        blaze = K((0, 0), (hits - 1, 0, "out"), (hits + 4, 100), (ends - 4, 70), (ends + 14, 0), (END, 0))
        glow(g.group(pivot=(CX, 26), d=B(lambda f: (0, float_(f)), 4), o=blaze), (CX, 26), 92, "#ffffff", 0.9)
    glow(g.group(pivot=(CX, 26), d=B(lambda f: (0, float_(f)), 4)), (CX, 26), 112, "#8fdcff", 0.5)
    solid3(g, cut_stone(), lambda f: View(way(f), 20, c=(CX, 26 + float_(f)), k=58 * size(f)), ICE, w=14, edge=2.2,
           step=[56, *range(58, 93, 5), 104, *range(116, END, 13), END] if t.enters else
           [*range(0, 21, 4), peep, *range(peep + 4, open_, 5), *range(open_, open_ + 50, 3), *range(open_ + 58, END, 9)] if t.plays else 5 if t.again else 9, gain=1.5, level=0.42, edge_o=80)
    front = c.front(True)
    if t.enters:
        spark(t, CX - 34, 0, 96, 40, parent=front, tint="#8fdcff")
    elif t.plays:
        def splinter(g, i):
            m = ice[i % 2]
            g.paint(poly((0, -15), (8, 2), (0, 13), (-8, 2)), (m.dark, 100, 8), lin((-7, -12), (7, 12), "#ffffff", m.fill[0], m.fill[1]))
        burst(t, c.root, (CX, 70), 6, open_ + 1, splinter, power=165, up=0.8, spread_=200, dur=40, fall=0.6, seed=3, stagger=0.3)
        t.layers.remove(front)
        t.layers.append(front)
        spark(t, CX - 34, 4, open_ + 11, 50, parent=front, tint="#8fdcff", dur=42)
    elif t.again:
        spark(t, CX - 14, 22, hits - 2, 92, parent=front, tint="#ffffff", dur=26, drift=(0, 0))
        spark(t, CX - 34, 0, ends + 26, 38, parent=front, tint="#8fdcff", dur=40)
    else:
        spark(t, CX - 34, 0, 30, 36, parent=front, tint="#8fdcff")
        spark(t, 150, 128, 84, 32, parent=front, dur=40)
        spark(t, 336, 262, 128, 32, parent=front, dur=40)


def ray(t, c, float_, hits, ends):
    """White light into the diamond from the upper left, and out of it on the right in six colours."""
    a, o = 10, (CX, 26)
    head, tail = keyed((0, 0), (a, 0, "in"), (hits, 1), (END, 1)), keyed((0, 0), (ends - 8, 0, "in"), (ends, 1), (END, 1))
    p0 = (-14, -24)

    def beam(w):
        def now(f):
            u, v = tail(f), max(head(f), tail(f) + 0.01)
            q = (o[0], o[1] + float_(f))
            x0, y0, x1, y1 = lerp(p0[0], q[0], u), lerp(p0[1], q[1], u), lerp(p0[0], q[0], v), lerp(p0[1], q[1], v)
            return poly((x0, y0 - w * 0.36), (x1, y1 - w * 0.5), (x1, y1 + w * 0.5), (x0, y0 + w * 0.36))
        return Morph(now, 2, a, ends)
    l = c.layer("ray", ip=a, op=ends)
    l.fill(beam(40), lin(p0, o, (0, "#8fdcff", 0), (0.35, "#8fdcff", 0.34), (1, "#c4ecff", 0.5)))
    l.fill(beam(20), lin(p0, o, (0, "#ffffff", 0), (0.3, "#ffffff", 0.95), (1, "#ffffff", 1)))
    # The fan: it opens band by band, sweeps down over the crystals and up again, and flies off from the diamond.
    turn = keyed((0, 6), (hits, 6), (hits + 24, 14), (62, 30), (86, 8), (ends, 16), (END, 16))
    wide = keyed((0, 1.0), (hits, 1.0, "out"), (hits + 10, 9.2), (hits + 22, 7.6), (86, 8.4), (ends + 14, 9), (END, 9))
    l = c.layer("rainbow", ip=hits, op=ends + 16)
    fan = l.group(pivot=o, d=B(lambda f: (0, float_(f)), 4, hits, ends + 16), r=B(turn, 3, hits, ends + 16))
    n, long = 6, 296
    for i, colour in enumerate(("#ff3b4e", "#ff962e", "#ffe03a", "#3fd873", "#35a6ff", "#8f5bff")):
        near = keyed((0, 22), (ends - 4 + i, 22, "in"), (ends + 12, long - 12), (END, long - 12))
        far = keyed((0, 24), (hits + i, 24, "out"), (hits + 15 + i, long), (END, long))

        def band(f, i=i, near=near, far=far):
            r0, r1, w = near(f), max(far(f), near(f) + 2), wide(f)
            b0, b1 = w * (i - n / 2) - 0.25, w * (i + 1 - n / 2) + 0.25
            mid = (b0 + b1) / 2
            e = r1 * (1 - 0.05 * abs(i - 2.5))
            return Path([(o[0] + q * cos(b), o[1] + q * sin(b)) * 3 for q, b in ((r0, b0), (e, b0), (e * 1.012, mid), (e, b1), (r0, b1))])
        fan.fill(Morph(band, 2, hits, ends + 16), rad(o, long, (0, "#ffffff", 1), (0.16, mix(colour, "#ffffff", 0.35), 1), (0.4, colour, 0.96), (0.68, colour, 0.84), (0.93, colour, 0)))


def spirit(t, c, fire, roar, ducks, peeps, boo, ends):
    """Who lives in the fire: a pair of eyes over the brim, and then a whole face in the flame."""
    look = anew(t, (0, 0), (peeps + 7, 0), (peeps + 12, -8), (peeps + 18, -8), (peeps + 23, 8), (peeps + 28, 8), (boo - 1, 0), (END, 0))
    # On the lookout they are over the brim, in the flame they are where its breast is.
    high = anew(t, (0, 40), (peeps, 40, "out"), (peeps + 7, -8), (boo - 7, -5), (boo - 2, 16, "out"), (boo + 8, -70), (boo + 19, -57), (ends - 6, -59), (ends + 8, 34), (END, 40))
    size = anew(t, (0, 1), (boo - 2, 1, "out"), (boo + 8, 1.42), (boo + 19, 1.28), (END, 1))
    l = c.layer("who", ip=peeps, op=ends + 6)
    l.mask = well(98, 122)
    at = B(lambda f: (0, high(f)), 2, peeps, ends + 6)
    # A little of the fire is round the eyes while they wait.
    low = l.group(pivot=(CX, 98), d=at, o=K((peeps, 100, "hold"), (boo + 1, 0, "hold"), (END, 0)))
    m = Morph(lambda f: flame_path(CX, 150, 128, 100, f, 0.3, 0, 0.8, 4), 4, peeps, boo + 1)
    low.paint(m, (BLUE_FIRE[0], 100, 15), lin((CX, 50), (CX, 120), *BLUE_FIRE[1][::-1]))
    who = l.group(pivot=(CX, 98), d=at, s=B(lambda f: (100 * size(f),) * 2, 2, peeps, ends + 6))
    shut, wink = blinks(peeps + 15, boo - 9), (lambda f: during(f, 82, 96, 4))
    glad = (lambda f: boo + 14 < f < 76)
    for q in (-1, 1):
        x = CX + q * 22
        e = who.group(pivot=(x, 92), s=B(lambda f, q=q: (100, 100 * (1 - 0.94 * max(shut(f), wink(f) if q > 0 else 0))), 1, peeps, ends + 6), o=B(lambda f: 0 if glad(f) else 100, 1, peeps, ends + 6))
        e.stroke(ell(x, 92, 15, 18), "#152a86", 6)
        e.fill(ell(x, 92, 15, 18), "#ffffff")
        p = e.group(d=B(lambda f: (look(f), 0), 2, peeps, ends + 6))
        p.fill(ell(x, 94, 8.4, 11), "#101a4e")
        p.fill(ell(x - 3, 89, 3.4, 4), "#ffffff")
        g = who.group(o=B(lambda f: 100 if glad(f) else 0, 1, peeps, ends + 6))
        g.stroke(arc(x, 99, 14, 15, 198, 342, 4), "#152a86", 8)
    gape = anew(t, (0, 0), (boo, 0, "out"), (boo + 7, 1.15), (boo + 14, 0.75), (boo + 20, 1.05), (boo + 27, 0.7), (76, 0.9), (84, 0.30), (ends - 6, 0.25), (END, 0))
    mouth = who.group(o=B(lambda f: 100 if f >= boo else 0, 1, peeps, ends + 6))
    lips = Morph(lambda f: Path([(CX - 19, 114, CX - 15, 114 + 33 * gape(f), CX - 9, 118), (CX + 19, 114, CX + 9, 118, CX + 15, 114 + 33 * gape(f))]), 2, peeps, ends + 6)
    mouth.paint(lips, "#101a4e", ("#152a86", 100, 6))
    mouth.fill(Morph(lambda f: ell(CX, 116 + 17 * gape(f), 9 * min(gape(f), 1), 5.5 * min(gape(f), 1)), 2, peeps, ends + 6), "#ff8fb4")
    for q in (-1, 1):
        mouth.fill(ell(CX + q * 39, 112, 8, 5), "#ff9fd0", o=75)


@trophy("ratio_100", fit=(0.86, (256, 498)), acts=True, plays=2)
def ratio_100(t):
    """A hundredfold: the cup lands with its wings folded, opens them, and the fire in it lights up. Touched, it beats those wings,
    three times and each time harder, and lifts off the floor, the fire pressed flat; then it sails down and lands heavily.
    Or somebody lives in the fire: it ducks into the cup, two eyes look over the brim, left, right, and boo, up it shoots with
    a face, laughs, winks at us, and is a fire again."""
    ducks, peeps, boo, ends = 14, 24, 56, 112
    down = (15, 37, 59)         # the wings strike down
    high = act(t, (0, 0), (15, 0, "out"), (28, -16), (37, -11, "out"), (50, -32), (59, -26, "out"), (74, -51), (84, -49, "in"), (108, 0), (END, 0))
    c = Goblet(t, PLAT, "#2a3aa8", "#0f99ff", [(136, 92, 0), (130, 188), (102, 264), (24, 314, 0)],
               [(20, 302, 0), (34, 324), (19, 346), (70, 388, 0)], spin=270,
               play=dict(d=lambda f: (0.0, high(f)), r=act(t, (0, 0), (15, 0), (30, -2.6), (52, 3.0), (75, -2.2), (94, 1.6), (108, 0), (END, 0)),
                         squash=act(t, (0, 0), (14, 0.07, "out"), (19, -0.05), (32, 0.01), (41, -0.045), (54, 0.01), (63, -0.05), (78, 0), (104, -0.04), (108, -0.03, "out"), (113, 0.095), (125, -0.03), (137, 0.01), (148, 0), (END, 0))),
               anew=dict(squash=anew(t, (0, 0), (ducks, 0.05), (ducks + 10, 0), (boo - 8, 0.03), (boo - 1, 0.10, "out"), (boo + 6, -0.01), (boo + 16, 0.025), (boo + 28, 0), (ends, 0), (ends + 8, 0.03), (ends + 20, 0), (END, 0)),
                         r=lambda f: 1.1 * during(f, peeps + 2, boo - 2, 6) * math.sin(f * 0.62) + 1.4 * during(f, boo + 8, ends, 8) * math.sin(f * 0.36)))
    s, r = c.s, radius(c.prof)
    roar = come(t, (0, 0.0), (74, 0.0, "out"), (90, 1.14), (106, 0.92), (124, 1), (END, 1))
    # Air from above presses the fire down as the cup shoots up; on the way down it stands up tall.
    pressed = act(t, (0, 0), (15, -0.05, "out"), (22, 0.34), (36, 0.02, "out"), (44, 0.42), (58, 0.04, "out"), (66, 0.5), (86, 0.2), (100, 0.14), (111, 0.30), (124, -0.08), (138, 0), (END, 0))
    if t.again:
        roar = anew(t, (0, 1), (5, 1.10, "in"), (ducks, 0.10), (boo - 8, 0.08), (boo - 1, 0.05, "out"), (boo + 8, 1.21), (boo + 19, 1.13), (ends - 6, 1.17), (ends + 10, 0.90), (ends + 24, 1.03), (ends + 38, 1), (END, 1))
    rear = c.back()
    glow(rear.group(pivot=(CX, 66), s=B(lambda f: (100 * roar(f) * (1 + high(f) / 170),) * 2, 4)), (CX, 66), 165, "#4fa8ff", 0.5)
    # A ring of nine stars goes round it, one place on in a loop.
    reach = come(t, (0, 0.3), (66, 0.3, "out"), (92, 1.05), (108, 1), (END, 1))
    whirl = add(come(t, (0, -200), (66, -200, "out"), (140, 0), (END, 0)), lambda f: 40 * (f - (END if t.enters else 0)) / END)
    if t.again:
        reach = anew(t, (0, 1), (boo - 6, 0.97, "out"), (boo + 7, 1.09), (boo + 24, 1), (END, 1))
    if t.plays:
        # The wind of the wings sends the stars round faster and lower.
        reach = act(t, (0, 1), (15, 1, "out"), (28, 1.05), (60, 1.02, "out"), (74, 1.08), (112, 1), (END, 1))
        whirl = add(whirl, keyed((0, 0), (12, 0), (66, 105), (126, 160), (END, 160)))

    def beats_(n):
        return [66, *range(68, 100, n), *range(100, END, 2 * n), END] if t.enters else n

    def ring_of_stars(front):
        for i in range(9):
            def ang(f, i=i):
                return 40 * i + whirl(f) + 20
            near = B(lambda f, ang=ang: 100 if (cos(ang(f)) > 0) == front and (reach(f) > 0.4) else 0, 1)
            if not any(near.fn(f) for f in range(END + 1)):
                continue
            l = t.layer("star", c.root, pivot=(0, 0), d=B(lambda f, ang=ang: (CX + 222 * reach(f) * sin(ang(f)), 268 - 0.55 * high(f) + 46 * reach(f) * cos(ang(f))), beats_(4 if t.plays else 5)),
                        s=B(lambda f, ang=ang: ((80 + 22 * cos(ang(f))) * clamp(reach(f) * 1.4 - 0.42),) * 2, beats_(6)), o=near, r=K((0, 0), (END, 72)))
            p = star(0, 0, 24, 11, 5, round_out=3, round_in=1)
            l.paint(p, (GOLD.dark, 100, 12), lin((-20, -20), (20, 20), *GOLD.fill[1:6]))
    ring_of_stars(False)
    # The wings stand on hinges at the sides of the bowl; `fold` is how far they are swept back.
    fold = add(come(t, (0, 86), (58, 86, "go"), (80, 2), (94, 30), (110, 22), (END, 22)), t.live(sway(7, 2)))
    spring = come(t, (0, 0.0), (54, 0.0, "out"), (66, 1), (END, 1))
    wings = c.layer("wings", o=100)
    # `raised`: how far they are thrown up, degrees. Struck down they reach towards us, so they look shorter.
    raised = act(t, (0, 0), (14, 15, "in"), (22, -40), (35, 10, "in"), (43, -44), (57, 0, "in"), (65, -48), (80, -20), (90, -27), (104, -14, "out"), (114, 14), (127, -7), (140, 2), (152, 0), (END, 0))
    half_shut = act(t, (0, 1), (14, 0.90), (22, 0.92), (35, 0.86), (43, 0.9), (57, 0.80), (66, 0.9), (104, 0.86), (114, 0.92), (127, 0.97), (140, 1), (END, 1))
    if t.again:
        # It pricks its wings up like ears, and throws them up with the fright it gives us.
        raised = anew(t, (0, 0), (ducks, -8), (peeps + 6, 6), (boo - 8, 9), (boo - 1, 15, "out"), (boo + 8, -20), (boo + 18, -6), (boo + 28, -16), (boo + 38, -6), (boo + 48, -12), (ends, -4), (ends + 16, 2), (ends + 30, 0), (END, 0))
        half_shut = anew(t, (0, 1), (boo - 2, 0.96, "out"), (boo + 8, 0.92), (ends, 0.94), (ends + 24, 1), (END, 1))
    shorter = (lambda f: min(half_shut(f), 149 / (232 * cos(49 + min(raised(f), 0)))))

    def wing(side):
        def on(path):
            def now(f):
                a = fold(f)
                return path.map(lambda u, v: s.xyz(f, side * (112 + u * cos(a)), 214 - v, -u * sin(a)))
            return Morph(now, late(c.step, 54, 100, 7))
        g = wings.group(pivot=(CX + side * 100, 214), s=B(lambda f: (100 * spring(f),) * 2, 3))
        if t.plays or t.again:
            g = g.group(pivot=(CX + side * 104, 218), s=B(lambda f: (100 * shorter(f), 100 * lerp(1, shorter(f), 0.5)), 2)).group(pivot=(CX + side * 104, 218), r=B(lambda f: -side * raised(f), 2))
        for i in range(5):
            tip = [(118, 58), (142, 98), (156, 140), (158, 182), (146, 222)][i]
            low, high = (8, -14 + 6 * i), (2, 18 + 8 * i)
            f_ = Path([(*low, *low, tip[0] * 0.6, tip[1] * 0.32 - 12), (*tip, tip[0] * 1.06, tip[1] * 0.72, tip[0] * 0.8, tip[1] * 0.92), (*high, tip[0] * 0.36, tip[1] * 0.62 + 12, *high)])
            p = on(f_)
            x0, y0, x1, y1 = p.bbox()
            a, b = ((x0, y0), (x1, y1)) if side < 0 else ((x1, y0), (x0, y1))
            g.paint(p, (GOLD.dark, 100, 13), lin(a, b, *GOLD.fill), (GOLD.hi, 60, 2.4))
            g.stroke(on(Path([(*high, *high, tip[0] * 0.3, tip[1] * 0.42 + 10), (tip[0] * 0.86, tip[1] * 0.84, tip[0] * 0.62, tip[1] * 0.66, *tip)], False)), GOLD.line[1], 3, o=80)
        for i, (u, v, k) in enumerate(((44, 48, 23), (30, 76, 21), (22, 20, 21))):
            p = on(ell(u, v, k * 1.25, k * 0.8, 40))
            g.paint(p, (GOLD.dark, 100, 11), lin(*[(p.bbox()[j], p.bbox()[j + 1]) for j in (0, 2)], *GOLD.fill[3:]), (GOLD.hi, 70, 2.4))
    for side in (-1, 1):
        wing(side)

    def dress(g, sh):
        for y, w in ((143, 13), (284, 12)):
            q = s.half(r(y) + 1, y - r(y) * sin(PITCH), True)
            g.stroke(q, GOLD.dark, w + 9, cap=1)
            g.stroke(q, lin((CX - r(y), 0), (CX + r(y), 0), *round_bands(GOLD)), w, cap=1)
        for i in range(12):
            q = s.spot(g, r(143) + 1, 143, 30 * i)
            col = ("#ff3550", "#34c77b")[i % 2]
            q.fill(ell(CX, 143, 12.5), GOLD.dark)
            q.fill(ell(CX, 143, 9), rad((CX - 3, 140), 13, (0, "#ffffff"), (0.35, tone(col, 0.1)), (1, tone(col, -0.2))))
    c.bowl(dress, glints=() if t.enters else ((24, 96),))
    c.sign("X100", 52, 215, 88, 41)
    c.rim("#141d66")
    fire = c.layer("fire")
    fire.tr.update(pivot=(CX, 104), s=B(lambda f: (100 * (0.4 + 0.6 * roar(f)) * (1 + 0.3 * pressed(f)) if roar(f) > 0.02 else 0, 100 * roar(f) * (1 - pressed(f))), 3))
    for x, w, h, lean, seed in ((-46, 64, 78, -10, 0.5), (46, 64, 82, 10, 0.8), (0, 100, 124, 0, 0.15)):
        flame(fire, CX + x, 98, w, h, BLUE_FIRE, seed=seed, lean=lean, cycles=2, halo=False, step=[74, *range(80, END, 7), END] if t.enters else 7)
    if t.again:
        spirit(t, c, fire, roar, ducks, peeps, boo, ends)
    front = c.front(True)
    ring_of_stars(True)
    if t.enters:
        for i, x in enumerate((-58, 52, -20)):
            mote(t, [(CX + x * 0.5, 70), (CX + x, 30), (CX + x * 1.25, 0)], 80 + 5 * i, 112 + 5 * i, 6, ("#8be4ff", "#ffffff")[i % 2], parent=c.root)
    elif t.plays:
        for q in (-1, 1):
            dust(t, None, CX + q * 84, 488, 109, 0.8, side=q, dur=28)
        spark(t, 340, 268, 128, 34, parent=front, dur=40)
    elif t.again:
        for i, x in enumerate((-74, 70, -34, 44)):
            mote(t, [(CX + x * 0.6, 40), (CX + x, 0), (CX + x * 1.35, -30)], boo + 2 + 2 * i, boo + 34 + 2 * i, 7, ("#8be4ff", "#ffffff")[i % 2], parent=c.root)
        spark(t, 340, 268, 138, 34, parent=front, dur=38)
    else:
        for i in range(3):
            mote(t, [(CX - 40 + 41 * i, 34), (CX - 34 + 38 * i, 6), (CX - 44 + 41 * i, -22)], 20 + 48 * i, 62 + 48 * i, 5, ("#8be4ff", "#ffffff", "#4fa8ff")[i], parent=front)
        spark(t, 146, 128, 60, 32, parent=front, dur=40)
        spark(t, 340, 268, 126, 32, parent=front, dur=40)
