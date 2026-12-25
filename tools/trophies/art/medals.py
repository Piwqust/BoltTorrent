"""The four medals of the copies given: round plates with thickness on a folded silk ribbon. Ten comes down its
ribbon like a yo-yo, a hundred is a coin caught by its ribbon that grows a laurel, a thousand swings in and
opens its rays round the clock, ten thousand flies in on its own wings. Under the pointer the 1 of ten kicks its nought, the
hundred whirls in its wreath, the thousand is wound up like a clock, and the ten thousand hides its face behind its wings.

A plate that turns about the upright axis stays a flat picture that is only narrower, so a part that lies `z` in front
of the middle of the plate is a group with a scale and an offset (`Medal.at`): the drawing itself is written once."""
from copy import copy

from space import *  # noqa: F403
from art import trophy
from art.goblets import beats

HOOK = (256, 40)        # where the ribbon is held; the medal swings about it
TINT = {BRONZE: "#ce4c20", SILVER: "#5254da", GOLD: "#d51b4e", PLAT: "#234ccc"}


def held(p, deg):
    k, s = cos(deg), sin(deg)
    x, y = p[0] - HOOK[0], p[1] - HOOK[1]
    return HOOK[0] + x * k - y * s, HOOK[1] + x * s + y * k


class Medal:
    """Draw it in this order: `ribbon`, what stands behind the plate, `plate`, `enamel`, what lies on it, `sign`.

    roll    how far the whole thing swings aside, degrees      pull    how far the plate is under its place, px
    yaw     its turn about the upright axis                    tie     how far the ribbon swings, if not as far as the plate
    size    of the plate about the loop it hangs by, 1 as drawn
    shift   where it is besides that (dx, dy), while it is not on its ribbon yet; `tilt` how far it leans there"""

    def __init__(self, t, mat, cy, R, roll, yaw, pull=None, size=None, shift=None, tilt=None, tie=None, depth=34, busy=60, step=None):
        zero = (lambda f: 0.0)
        self.t, self.mat, self.c, self.R, self.half = t, mat, (256, cy), R, depth / 2
        self.roll, self.yaw, self.pull, self.size = roll, yaw, pull or zero, size or (lambda f: 1.0)
        shift, tilt = shift or (lambda f: (0.0, 0.0)), tilt or zero
        self.step = step or (Glide([*range(0, busy, 3), busy, busy + 8, busy + 18, busy + 30, busy + 46, busy + 64, 163], yaw, busy) if t.enters else swing())
        self.slow = [*range(0, busy + 30, 3), *range(busy + 34, END, 9), END] if t.enters else [*range(0, 129, 3), *range(135, END, 9), END] if t.plays else [*range(0, 150, 2), *range(153, END, 9), END] if t.again else 9

        self.tie = tie or roll
        loop = (256, cy - R - 22)

        def at(f):
            x, y = held((256, loop[1] + self.pull(f)), self.tie(f))
            return x - 256 + shift(f)[0], y - loop[1] + shift(f)[1]
        # The plate hangs on the ribbon: it swings a little further and a little later.
        self.hang = t.null("hang", None, pivot=loop, d=B(at, self.slow), r=B(lambda f: 1.3 * roll(max(0, f - 3) if t.enters else f - 3) + tilt(f), self.slow),
                           s=B(lambda f: (100 * self.size(f),) * 2, self.slow))

    # -- the plate in depth
    def seen(self, f, z=0.0):
        """How wide a flat part is seen, and how far aside, when it lies z before the middle. Both faces are alike,
        so the one toward the eye always reads the right way round."""
        a = cos(self.yaw(f))
        return max(abs(a), 0.02), z * sin(self.yaw(f)) * (1 if a >= 0 else -1)

    def at(self, g, z=0.0, least=0.02):
        """A group for what lies z in front of the middle of the plate."""
        return g.group(pivot=self.c, d=B(lambda f: (round(self.seen(f, z)[1], 1), 0), self.step), s=B(lambda f: (round(100 * max(self.seen(f)[0], least), 1), 100), self.step))

    def cut(self, path, z):
        """A path that lies there, with lines drawn on it that keep their width."""
        def now(f):
            k, d = self.seen(f, z)
            return path.map(lambda x, y: (256 + (x - 256) * k + d, y))
        return Morph(now, self.step)

    def light(self, k=1.0):
        """Where the light lies on the metal: it runs over the plate as that turns."""
        c, r = self.c, self.R

        def end(side):
            return B(lambda f: (c[0] + side * r * 0.62 + r * 1.1 * k * sin(2.4 * self.yaw(f)), c[1] + side * r * 0.5), self.step)
        return lin(end(-1), end(1), (0, "#ffffff", 0), (0.36, "#ffffff", 0), (0.44, "#ffffff", 0.5), (0.52, "#ffffff", 0.5), (0.6, "#ffffff", 0.08), (1, "#ffffff", 0))

    # -- its parts
    def ribbon(self, rib, stripe, end=None, bar=None):
        """The folded silk: a bar on top, and two bands that run down to the clasp. end(f): how far the clasp is
        under its place (as `pull`, if it is not said); bar(f): how wide the silk is spread, 0 to 1."""
        t, mat, roll, cy = self.t, self.mat, self.tie, self.c[1] - self.R - 33
        tied = end is None
        end = end or self.pull
        band = t.layer("silk", None, pivot=(256, 40), s=B(lambda f: (100 * bar(f), 100 * min(1, 0.5 + bar(f) / 2) if bar(f) > 0 else 0), 3) if bar else (100, 100))
        bridge = rrect(131, 32, 250, 50, 17)
        band.stroke(bridge, rib.dark, 15)
        band.fill(bridge, lin((139, 36), (378, 36), rib.lo, rib.fill[0], rib.fill[1], rib.lo))
        band.stroke(arc(256, 49, 98, 9, 18, 162), rib.hi, 5, o=53)

        def back(f, n):
            return roll(max(0, f - n) if t.enters else f - n)
        for side in (1, -1):
            def line(f, u, side=side):
                low = cy + end(f)
                x = 256 + side * lerp(53, 119, u)
                # The clasp turns after the plate, half as far, and the silk with it.
                q = clamp(self.yaw(f), -40, 40) * 0.5 if tied else 0.0
                toe = 256 + side * lerp(-30, 34, u) * cos(q)
                # Silk with nothing pulling at it bellies out to the sides.
                slack = side * max(0.0, -end(f)) * 0.42 if tied else 0.0
                near = clamp((low - 32) / 80)
                return [(x, 32), (x + side * 19 * near + slack * 0.5, lerp(34, 62, near)),
                        held((toe + side * 43 * near + slack, low - 28 * near), back(f, 4)), held((toe, low), roll(f))]

            def panel(lo, hi, line=line):
                def at(f):
                    a, b = line(f, lo), line(f, hi)
                    return spline(a[0], b[0], b[1], b[2], (*b[3], 0), (*a[3], 0), a[2], a[1], k=0.27)
                return Morph(at, self.slow)
            p = panel(0, 1)
            band.paint(p, (rib.dark, 100, 15), lin((256 + side * 114, 28), (256, cy), rib.fill[0], rib.fill[1], rib.lo, rib.fill[1], rib.dark))
            for left, right, shade in stripe:
                band.fill(panel(left, right), shade)
            band.paint(p, lin((256, 22), (256, 150), (0, rib.hi, 0.15), (0.23, rib.hi, 0.36), (0.24, rib.hi, 0.03), (0.68, rib.dark, 0.06), (1, rib.dark, 0.56)), (rib.dark, 100, 6))
        self.clasp = t.layer("clasp", None, pivot=(256, cy), d=B(lambda f: tuple(a - b for a, b in zip(held((256, cy + end(f)), roll(f)), (256, cy))), self.slow),
                             r=B(roll, self.slow), s=B(lambda f: (100 * (bar(f) if bar else 1) * (cos(clamp(self.yaw(f), -40, 40) * 0.5) if tied else 1), 100 * (bar(f) if bar else 1)), self.slow))
        body(self.clasp, rrect(210, cy - 15, 92, 26, 10), mat, ang=12, w=6, edge=4)

    def eye(self):
        """The loop on top of the plate, that the clasp goes through."""
        mat, y = self.mat, self.c[1] - self.R
        e = self.at(self.t.layer("eye", self.hang), 0, 0.3)
        hook = rrect(256 - 35, y - 34, 70, 50, 14)
        e.stroke(hook, mat.dark, 23)
        e.stroke(hook, lin((221, y - 34), (291, y + 16), *mat.fill), 9)
        e.stroke(hook.move(-1, -1.5), mat.hi, 2.4, o=80)

    def slab(self, g, path, half, mat, n=5, w=15, z=0.0):
        """A flat shape with thickness: its outline, its edge, and the group of its face."""
        x0, y0, x1, y1 = path.bbox()
        zs = [z + lerp(-half, half, i / (n - 1)) for i in range(n)]
        for q in (zs[0], zs[n // 2], zs[-1]):
            g.stroke(self.cut(path, q), mat.dark, w)
        # Seen from the side it is a bar.
        m = 0.97 * (y1 - y0) / 2
        g.fill(Morph(lambda f: rrect(256 - half * abs(sin(self.yaw(f))) + self.seen(f, z)[1], (y0 + y1) / 2 - m, 2 * half * abs(sin(self.yaw(f))) + 0.1, 2 * m, 0), self.step),
               lin((0, y0), (0, y1), *mat.side))
        for q in zs[:-1]:
            self.at(g, q).fill(path, lin(*diag((x0, y0, x1, y1), 80), *mat.side))
        return self.at(g, z + half)

    def plate(self, path, glints=()):
        mat, g = self.mat, self.t.layer("medal", self.hang)
        self.g = g
        f = self.face = self.slab(g, path, self.half, mat)
        body(f, path, mat, w=5, edge=6)
        f.fill(path, self.light())
        for a, b in glints:
            shine(f, path, path.bbox(), a, b, 0.55)
        return f

    def enamel(self, r, turn=45, studs=(), seal=True, pops=None):
        """The sunk field in the middle, with rays that go slowly round in it. `studs` are the small signs on it, `pops`
        the frames they jump out at."""
        mat, c, tint = self.mat, self.c, TINT[self.mat]
        f = self.face
        inner = ell(*c, r)
        f.fill(inner, lin(*diag(inner.bbox(), 238), *[mix(x, mat.lo, 0.5) for x in mat.fill]))
        f.stroke(inner, lin(*diag(inner.bbox(), 58), mat.line[0], mat.line[1], mat.line[2]), 7)
        f.stroke(ell(*c, r + 6), lin(*diag(inner.bbox(), 238), (0, mat.hi, 0.95), (0.5, mat.hi, 0.1)), 4)
        # It lies deeper than the rim: the wall of the rim shows now on this side, now on that.
        d, rr = self.at(self.g, self.half - 15), r - 8
        d.fill(ell(*c, rr), rad((c[0], c[1] + 40), rr * 1.46, tone(tint, 0.18), tint, tone(tint, -0.22, 1, 18)))
        rays = [poly(c, (c[0] - rr * 0.095, c[1] - rr + 1), (c[0] + rr * 0.095, c[1] - rr + 1)).rot(i * 22.5, c) for i in range(16)]
        d.group(pivot=c, r=K((0, 0, "lin"), (END, turn))).fill(rays, rad(c, rr, (0.18, mat.hi, 0), (0.81, mat.hi, 0.29), (1, mat.hi, 0.08)))
        d.fill(ell(*c, rr), rad(c, rr, (0, mat.lo, 0), (0.78, mat.lo, 0.0), (1, mix(mat.dark, "#000000", 0.4), 0.6)))
        d.stroke(arc(*c, rr - 1, rr - 1, 38, 142), mat.hi, 3.5, o=76)
        for side in (-1, 1) if seal else ():
            d.stroke(arc(*c, rr - 17, rr - 17, 90 + side * 13, 90 + side * 44), mat.hi, 4, o=75)
        u = self.at(self.g, self.half - 6)
        for i, p in enumerate(studs):
            x0, y0, x1, y1 = p.bbox()
            q = u
            if pops:
                q = u.group(pivot=((x0 + x1) / 2, (y0 + y1) / 2), s=K((0, (0, 0)), (pops[i], (0, 0), "out"), (pops[i] + 8, (170, 170)), (pops[i] + 18, (92, 92)), (pops[i] + 28, (100, 100)), (END, (100, 100))))
            q.stroke(p, mix(tint, "#000000", 0.45), 6, o=60)
            q.fill(p, lin((256, y0), (256, y1), mat.hi, mat.fill[1], mat.fill[0]))
        if seal:
            jewel(u, 256, c[1] + rr - 17, 7, tint, mat)
        return u

    def glass(self, r):
        """A domed glass over the field."""
        c = self.c
        dome = join(arc(*c, r - 1, r - 1, 202, 338), spline((256 + r * 0.9, c[1] - r * 0.38), (256, c[1] - r * 0.17), (256 - r * 0.9, c[1] - r * 0.38), closed=False))
        self.at(self.g, self.half).fill(dome, lin((256, c[1] - r), (256, c[1]), (0, "#ffffff", 0.06), (1, "#ffffff", 0.35)))

    def sign(self, paths, size=None):
        """The number stands proud of the field: it has sides, and it slides over what lies behind it."""
        mat, h = self.mat, self.half
        dark = mix(mat.dark, "#000000", 0.16)
        g = self.g if size is None else self.g.group(pivot=self.c, s=size)
        for z in (h - 9, h - 3):
            self.at(g, z).stroke(paths, dark, 13)
        self.at(g, h).fill(paths, lin(*diag(paths[0].bbox(), 80), *mat.side[:3]))
        top = self.at(g, h + 5)
        relief(top, paths, mat, lift=False)
        return top


    def digits(self, parts):
        """The number, each digit by itself: (its paths, how it moves) from the back to the front, where a move is what
        `Group.group` takes (pivot, d, r, s). `spin(f)` in it: how far the digit has turned about its own upright axis."""
        mat, h = self.mat, self.half
        dark, every = mix(mat.dark, "#000000", 0.16), [p for paths, _ in parts for p in paths]
        bs = [p.bbox() for p in every]
        whole = min(b[0] for b in bs), min(b[1] for b in bs), max(b[2] for b in bs), max(b[3] for b in bs)

        def layer_(z, move):
            move = dict(move)
            spin = move.pop("spin", None)
            g = self.at(self.g, z).group(**move)
            if not spin:
                return g

            def way(f):
                return 1 if cos(spin(f)) >= 0 else -1
            every_ = [*range(0, 100, 2), END]
            return g.group(pivot=move["pivot"], d=B(lambda f: ((z - h + 2) * 1.7 * sin(spin(f)) * way(f), 0), every_), s=B(lambda f: (100 * max(abs(cos(spin(f))), 0.03), 100), every_))
        for z in (h - 9, h - 3):
            for paths, move in parts:
                layer_(z, move).stroke(paths, dark, 13)
        for paths, move in parts:
            layer_(h, move).fill(paths, lin(*diag(every[0].bbox(), 80), *mat.side[:3]))
        for paths, move in parts:
            relief(layer_(h + 5, move), paths, mat, whole, lift=False)


def rolls(t, amp=2.4):
    """The calm swing of the whole medal."""
    return t.live(sway(amp))


@trophy("copies_10", fit=(1.04, (256, 14)), acts=True, plays=True)
def copies_10(t):
    """It comes down its ribbon like a yo-yo, spinning, bounces at the end of it, and ten pearls light up round its rim. Touched,
    the 1 swings back and kicks the 0: that flies out of the medal turning over like a coin, and drops back into its place."""
    down, kick, back = 38, 25, 80
    yaw = add(come(t, (0, 560, "io"), (down + 8, 22), (down + 26, -10), (down + 44, 4), (down + 60, 0), (END, 0)), t.live(sway(15)))
    pull = come(t, (0, -66), (12, -66, "in"), (down, 20, "out"), (down + 13, -20), (down + 27, 10), (down + 41, -4), (down + 54, 0), (END, 0))
    size = come(t, (0, 0.0), (6, 0.0, "out"), (15, 0.34), (down + 2, 1), (END, 1))
    roll = add(come(t, (0, 0), (down - 4, 0), (down + 14, 6.5), (down + 36, -4.5), (down + 58, 2.2), (down + 78, 0), (END, 0)), rolls(t))
    if t.plays:
        yaw = add(yaw, act(t, (0, 0), (6, 0), (kick - 6, 9, "in"), (kick, 6, "out"), (kick + 9, -22), (kick + 26, 11), (back, -3, "out"), (back + 9, 17), (back + 24, -9), (back + 40, 0), (END, 0)))
        roll = add(roll, act(t, (0, 0), (6, 0), (kick - 6, 4, "in"), (kick, 3, "out"), (kick + 12, -7.5), (kick + 32, 5), (back, -1.5, "out"), (back + 11, 4), (back + 29, -2), (back + 44, 0), (END, 0)))
        pull = act(t, (0, 0), (kick, 0, "out"), (kick + 7, 15), (kick + 20, -7), (kick + 34, 2), (back, 0, "out"), (back + 6, 21), (back + 18, -10), (back + 31, 4), (back + 44, 0), (END, 0))
    m = Medal(t, BRONZE, 318, 142, roll, yaw, pull, size, busy=down + 10, step=beats(yaw, 121, 4, 2) if t.plays else None)
    m.ribbon(enamel("#2f7fd6"), [(0.36, 0.64, "#ffd9a8")], bar=come(t, (0, 0.0, "out"), (12, 1.05), (20, 1), (END, 1)) if t.enters else None)
    m.eye()
    c = m.c
    m.plate(ell(*c, 142), glints=() if t.enters or t.plays else ((30, 100),))
    y = c[1] - 75
    m.enamel(108, studs=[poly((256, y - 14), (268, y), (256, y + 14), (244, y))])
    # Ten pearls, one for each.
    rim = m.at(m.g, m.half + 2)
    for i in range(10):
        a = 36 * i + 18
        x, y = c[0] + 125 * sin(a), c[1] - 125 * cos(a)
        on_ = down + 22 + 4 * i
        rim.fill(ell(x, y, 10), BRONZE.dark)
        if t.enters:
            rim.fill(ell(x, y, 6.8), "#a24a1e")
        p = rim.group(pivot=(x, y), s=K((0, (0, 0)), (on_, (0, 0), "out"), (on_ + 7, (150, 150)), (on_ + 18, (100, 100)), (END, (100, 100))) if t.enters else (100, 100))
        p.fill(ell(x, y, 6.8), rad((x - 2, y - 2.4), 9, "#ffffff", "#fff0d8", "#f2b98a"))
        if t.enters:
            glow(rim, (x, y), 26, "#ffd9a0", 1, opacity=K((0, 0), (on_, 0, "out"), (on_ + 7, 90), (on_ + 26, 0), (END, 0)))
        if t.plays:
            # As the 0 falls into its place, the pearls ring from the top down both sides.
            on_ = back + 3 * (4 - abs(4 - i) if i < 9 else 0)
            p.group(pivot=(x, y)).fill(ell(x, y, 8.6), "#ffffff", o=K((0, 0), (on_, 0, "out"), (on_ + 5, 100), (on_ + 24, 0), (END, 0)))
            glow(rim, (x, y), 30, "#ffd9a0", 1, opacity=K((0, 0), (on_, 0, "out"), (on_ + 6, 95), (on_ + 26, 0), (END, 0)))
    ten = text("10", FONT, 136, 254, 318, -6)
    if t.plays:
        one, nought = [p for p in ten if p.bbox()[2] < 262], [p for p in ten if p.bbox()[2] >= 262]
        (x0, y0, x1, y1), b1 = nought[0].bbox(), one[0].bbox()
        middle = ((x0 + x1) / 2, (y0 + y1) / 2)
        swings = act(t, (0, 0), (5, 0), (kick - 7, -21, "in"), (kick, 15, "out"), (kick + 9, 22), (kick + 24, -7), (kick + 38, 3), (kick + 50, 0), (END, 0))
        high = keyed((0, 0), (kick - 2, 0, "out"), (kick + 27, -152, "in"), (back, 0), (END, 0))
        aside = keyed((0, 0), (kick - 2, 0, "out"), (kick + 25, 34), (back, 0), (END, 0))
        near = keyed((0, 1), (kick - 2, 1, "out"), (kick + 25, 1.5), (kick + 36, 1.48, "in"), (back, 1.02, "out"), (back + 5, 0.86), (back + 15, 1.05), (back + 26, 1), (END, 1))
        spin = keyed((0, 0), (kick - 2, 0, "lin"), (back, 900), (END, 900))
        m.digits([(one, dict(pivot=((b1[0] + b1[2]) / 2, b1[3]), r=B(swings, 2))),
                  (nought, dict(pivot=middle, d=B(lambda f: (aside(f), high(f)), 2), s=B(lambda f: (100 * near(f),) * 2, 2), r=B(keyed((0, 0), (kick - 2, 0, "out"), (kick + 28, 16), (back, 0), (END, 0)), 3), spin=spin))])
    else:
        m.sign(ten)
    if t.enters:
        spark(t, 158, 214, 118, 40, parent=m.hang, dur=42)
    elif t.plays:
        spark(t, 158, 214, 124, 40, parent=m.hang, dur=42)
    else:
        spark(t, 158, 214, 60, 40, parent=m.hang, dur=44)
        spark(t, 356, 404, 126, 34, parent=m.hang, dur=42)


def runs(u, p=1.2):
    """From 0 to 1 like something that is set spinning: soon at speed, and a long while running down."""
    u = clamp(u)
    return 1 - (1 - u) ** (p + 1) * (1 + (p + 1) * u)


@trophy("copies_100", fit=(0.99, (256, 10)), acts=True, plays=2)
def copies_100(t):
    """A coin is tossed up out of the depth, its ribbon drops and catches it, and a laurel grows round it, leaf by
    leaf from the foot up; last the three stars. Touched, the coin whirls on the spot within its wreath, and the wind of it
    ruffles the leaves. Or it copies itself: two more coins come out from behind it on each side and stand there like a hand of
    cards, a wave runs through the five of them, and they clap together into one."""
    catch, grow = 40, 56
    c, R = (256, 322), 128
    yaw = add(come(t, (0, -760, "out"), (catch, -40, "soft"), (catch + 16, 17), (catch + 34, -8), (catch + 52, 3), (catch + 66, 0), (END, 0)), t.live(sway(15)))
    pull = come(t, (0, -84), (catch - 13, -84, "in"), (catch, -6, "lin"), (catch + 5, 21, "out"), (catch + 18, -17), (catch + 32, 8), (catch + 46, -3), (catch + 58, 0), (END, 0))
    # Where its loop flies until the clasp has it.
    fly = come(t, (0, 250, "out"), (22, -84, "in"), (catch, -6), (END, 0))
    aside = come(t, (0, -120, "lin"), (catch, 0), (END, 0))
    size = come(t, (0, 0.0, "out"), (5, 0.2, "lin"), (22, 0.62), (catch + 2, 1), (END, 1))
    roll = add(come(t, (0, 0), (catch, 0, "out"), (catch + 13, -7), (catch + 34, 4.6), (catch + 56, -2.2), (catch + 76, 0), (END, 0)), rolls(t, 2.2))
    if t.plays:
        roll = add(roll, act(t, (0, 0), (9, 1.6), (26, -4.5), (46, 3.6), (66, -3), (86, 2.2), (106, -1), (124, 0), (END, 0)))
        pull = act(t, (0, 0), (9, -6, "out"), (18, 9), (34, 4), (84, 3), (98, 12), (112, -4), (126, 0), (END, 0))
    deals, clap = (12, 22), 104
    waves = (lambda f, i: -30 * sum(math.sin(math.pi * clamp((f - a) / 22)) for a in (50 + 6 * (i + 2), 74 + 6 * (2 - i))))
    if t.again:
        pull = anew(t, (0, 0), (6, 5), (deals[0], 7, "out"), (deals[0] + 7, -4), (deals[1], 3, "out"), (deals[1] + 7, -4), (deals[1] + 18, 0), (END, 0))
        pull = add(pull, lambda f: waves(f, 0) + ring(f, clap, 9, 22, 0.075) * (1 - smooth((f - 150) / 24)))
        roll = add(roll, anew(t, (0, 0), (clap, 0, "out"), (clap + 9, 2.6), (clap + 26, -1.8), (clap + 44, 0), (END, 0)))
        size = anew(t, (0, 1), (6, 0.985), (36, 0.845), (clap - 10, 0.845, "in"), (clap, 0.97, "out"), (clap + 6, 1.02), (clap + 18, 0.99), (clap + 30, 1), (END, 1))
    wind = (lambda f: during(f, 9, 116, 26) if t.plays else 0.0)
    m = Medal(t, SILVER, c[1], R, roll, yaw, pull, size, shift=(lambda f: (aside(f), fly(f) - pull(f)) if t.enters and f < catch else (0.0, 0.0)),
              tilt=come(t, (0, -34, "lin"), (catch, 0), (END, 0)), busy=catch + 8)
    m.ribbon(enamel("#7a52e8"), [(0.16, 0.30, "#e9e2ff"), (0.70, 0.84, "#e9e2ff")],
             bar=come(t, (0, 0.0), (15, 0.0, "out"), (26, 1.05), (34, 1), (END, 1)) if t.enters else None)
    m.eye()

    wreath = m.at(t.layer("laurel", m.hang, ip=grow - 2 if t.enters else 0), -14)
    n = 9
    for side in (-1, 1):
        # The tip of a leaf lies over the foot of the next one, so they are drawn from the top down.
        for i in reversed(range(n + 1)):
            k = i / (n - 1)
            a = lerp(96, 222, min(k, 1)) + (4 if i == n else 0)
            s = lerp(1.0, 0.78, min(k, 1))
            foot = (c[0] + 140 * cos(a), c[1] + 140 * sin(a))
            pair = [leaf(*foot, a + 190, 45, 20)] if i == n else [leaf(*foot, a + 180 + q, 56 * s, 27 * s) for q in (-28, 34)]
            if side > 0:
                pair, foot = [p.mirror(c[0]).reverse() for p in pair], (2 * c[0] - foot[0], foot[1])
            at, stir = grow + 4 * i, (lambda f, i=i, side=side: side * 1.5 * math.sin(TAU * (2 * f / END - 0.07 * i)))
            if t.plays:
                stir = (lambda f, i=i, side=side, still=stir: still(f) + wind(f) * (side * (10 + 1.6 * i) + (5 + 1.4 * i) * math.sin(0.42 * f - 0.8 * i)))
            g = wreath.group(pivot=foot, s=K((0, (0, 0)), (at, (0, 0), "out"), (at + 9, (116, 116)), (at + 20, (96, 96)), (at + 30, (100, 100)), (END, (100, 100))) if t.enters else (100, 100),
                             r=K((0, side * 46), (at, side * 46, "out"), (at + 11, side * -7), (at + 24, 0), (END, stir(END))) if t.enters else B(stir, [*range(0, 126, 3), *range(135, END, 9), END] if t.plays else 9))
            g.stroke(pair, SILVER.dark, 12)
            for p in pair:
                g.paint(p, (SILVER.dark, 100, 4), lin(*diag(p.bbox(), 50), *SILVER.fill[:6]))
                g.stroke(p.inset(3.2), lin(*diag(p.bbox(), 50), (0, SILVER.hi, 0.9), (0.6, SILVER.hi, 0)), 2.4)
            # New leaves are bright; later the light climbs the branches once in a round.
            if t.enters:
                g.fill(pair, "#ffffff", o=K((0, 100), (at + 6, 100), (at + 22, 0), (END, 0)))
            else:
                on_ = 108 + 2 * i if t.plays else 20 + 5 * i
                g.fill(pair, "#ffffff", o=K((0, 0), (on_, 0), (on_ + 12, 62), (on_ + 30, 0), (END, 0)))

    if t.again:
        # The copies are flat: they are seen for a second, and never quite alone.
        many = t.layer("copies", m.hang, ip=deals[0], op=clap + 1)
        tint, number = TINT[SILVER], text("100", FONT, 92, 254, 322, -5)
        for i in (-2, 2, -1, 1):
            a = deals[abs(i) - 1]
            out = keyed((0, 0), (a, 0, "out"), (a + 12, 1.16), (a + 22, 0.94), (a + 32, 1), (clap - 9 + 2 * abs(i), 1.05, "in"), (clap, 0), (END, 0))
            card = many.group(pivot=(c[0], c[1] + 190), r=B(lambda f, i=i, out=out: 21.5 * i * out(f), 2, deals[0], clap + 1), d=B(lambda f, i=i: (0, (waves(f, i) - waves(f, 0)) / 0.845), 2, deals[0], clap + 1))
            card = card.group(pivot=c, s=(100 * (1 - 0.05 * abs(i)),) * 2)
            coin = ell(*c, R)
            card.paint(coin, (SILVER.dark, 100, 15), lin(*diag(coin.bbox(), 58), *SILVER.fill), (SILVER.hi, 80, 4))
            card.paint(ell(*c, 96), (SILVER.line[1], 100, 6), rad((c[0], c[1] + 40), 140, tone(tint, 0.18), tint, tone(tint, -0.22, 1, 18)))
            card.paint(number, (mix(SILVER.dark, "#000000", 0.16), 100, 13), lin((190, 290), (320, 352), *[mix(q, SILVER.hi, 0.42) for q in SILVER.fill]))
            # The one behind stands in the shade of the one before it.
            card.fill(coin, lin(*((c[0] - R, c[1]), (c[0] + R, c[1]))[::1 if i < 0 else -1], (0, "#20264a", 0), (0.45, "#20264a", 0.05), (1, "#20264a", 0.6)))
    if t.plays:
        # The plate has a turn of its own now, on the pin of its loop.
        m = copy(m)
        wound, home = keyed((0, 0), (10, -34), (END, -34)), keyed((102, 1098), (116, 1074), (128, 1082), (140, 1080), (END, 1080))
        m.yaw = add(yaw, lambda f: wound(f) + 1132 * runs((f - 10) / 92) if f < 102 else home(f))
        m.step = Glide([0, 3, 6, 8, *range(10, 100, 2), *range(100, 140, 5), 145, 155, 165], m.yaw, 100)
    m.plate(ell(*c, R))
    y = c[1] - 58
    m.enamel(96, studs=[star(c[0] + dx, y + abs(dx) * 0.26, r, r * 0.46, 5, round_out=1.5) for dx, r in ((-30, 8), (0, 14), (30, 8))],
             pops=[grow + 44, grow + 54, grow + 49] if t.enters else None)
    m.sign(text("100", FONT, 92, 254, 322, -5))
    if t.enters:
        spark(t, 166, 232, 126, 42, parent=m.hang, dur=44)
    elif t.plays:
        spark(t, 166, 232, 122, 46, parent=m.hang, dur=44)
    elif t.again:
        spark(t, 256, 322, clap - 2, 150, parent=m.hang, dur=24, drift=(0, 0), tint="#d9d2ff")
        spark(t, 166, 232, 132, 40, parent=m.hang, dur=40)
    else:
        spark(t, 166, 232, 104, 42, parent=m.hang, dur=44)


@trophy("copies_1000", fit=(0.95, (256, 0)), acts=True, plays=True)
def copies_1000(t):
    """It swings in on its ribbon out of the depth, a plain gold star; then its twelve rays shoot out round the clock,
    and each lights a gem. Touched, it is wound up like a clock: three clicks back, it trembles with the spring in it, and lets go:
    the rays whirr round and throw sparks."""
    c = (256, 322)
    clicks, go = (8, 20, 32), 52
    first, every = 54, 4                    # the first ray, and one more every so many frames
    last = first + 12 * every
    roll = add(come(t, (0, 52), (4, 52, "io"), (20, -36), (37, 15.5), (54, -9), (72, 4.5), (90, -2), (108, 0), (END, 0)), rolls(t, 2.2))
    yaw = add(come(t, (0, -70), (4, -70, "io"), (22, 42), (40, -30), (58, 20), (78, -12), (last, 8), (last + 20, -3), (last + 36, 0), (END, 0)), t.live(sway(15)))
    size = come(t, (0, 0.0), (7, 0.0, "out"), (13, 0.2, "io"), (42, 1.03), (54, 1), (last, 1, "out"), (last + 6, 1.05), (last + 20, 0.985), (last + 32, 1), (END, 1))
    pull = come(t, (0, -92), (6, -92, "io"), (38, 12), (52, -6), (66, 2), (80, 0), (END, 0))
    wheel = lambda f: 0.0
    if t.plays:
        # Each click takes the rays a third of the way to the next one's place; then all of it runs off.
        back_ = keyed((0, 0), *[q for i, a in enumerate(clicks) for q in ((a - 4, -10 * i, "in"), (a, -10 * i - 12.5), (a + 5, -10 * i - 10))], (go - 2, -34), (END, -34))
        wheel = (lambda f: back_(f) + 394 * runs((f - go + 2) / 96, 1.5))
        tight = (lambda f: during(f, clicks[-1] + 2, go + 2, 6))
        roll = add(roll, lambda f: sum(ring(f, a - 2, -3.4, 15, 0.16) for a in clicks) + 1.5 * tight(f) * math.sin(0.72 * f), act(t, (0, 0), (go, 0, "out"), (go + 12, 6.5), (go + 32, -4), (go + 52, 2), (go + 72, 0), (END, 0)))
        yaw = add(yaw, act(t, (0, 0), (6, 0), (clicks[-1], -14), (go - 1, -16, "out"), (go + 11, 20), (go + 32, -10), (go + 54, 4), (go + 74, 0), (END, 0)))
        pull = act(t, (0, 0), (6, 0), (clicks[-1], -5), (go - 1, -9, "out"), (go + 7, 9), (go + 20, -7), (go + 34, 3), (go + 48, 0), (END, 0))
        size = act(t, (0, 1), (6, 1), (clicks[-1], 0.985), (go - 1, 0.965, "out"), (go + 7, 1.04), (go + 22, 0.99), (go + 36, 1), (END, 1))
    # While the ribbon is still short it hardly leans: the star swings in the clasp.
    m = Medal(t, GOLD, c[1], 142, roll, yaw, pull, size, tie=lambda f: roll(f) * lerp(0.12, 1, smooth((pull(f) + 78) / 78)), busy=60,
              step=Glide([*range(0, 128, 4), *[f for f in swing() if f > 130]], yaw, 127) if t.plays else None)
    m.ribbon(enamel("#e0222f"), [(0.38, 0.45, "#ffdf7a"), (0.55, 0.62, "#ffdf7a")], bar=come(t, (0, 0.0, "out"), (11, 1.05), (19, 1), (END, 1)) if t.enters else None)
    m.eye()
    glory = come(t, (0, 0.0), (first, 0.1), (last - 4, 0.45, "out"), (last + 6, 1), (last + 40, 0.5), (END, 0.5))
    if t.plays:
        glory = act(t, (0, 0.5), (8, 0.5), (go - 4, 0.25, "out"), (go + 8, 1), (go + 60, 0.8), (150, 0.5), (END, 0.5))
    glow(t.layer("glory", m.hang, pivot=c, o=B(lambda f: 100 * glory(f), 3)), c, 236, "#ffb52e", 0.55)

    # The rays stand behind the star.
    fan = t.layer("rays", m.hang, ip=first - 2 if t.enters else 0)
    back, front = m.at(fan, -20), m.at(fan, -11)
    if t.plays:
        whirr = B(wheel, [*range(0, go + 96, 2), END])
        # They are drawn in a step with each click, and shoot out as it lets go.
        out = act(t, (0, 1), *[q for i, a in enumerate(clicks) for q in ((a - 4, 1 - 0.05 * i, "in"), (a + 1, 0.94 - 0.05 * i), (a + 6, 0.95 - 0.05 * i))], (go - 1, 0.82, "out"), (go + 9, 1.05), (go + 60, 1.03), (150, 1), (END, 1))
        size_ = B(lambda f: (100 * out(f),) * 2, 2)
        back, front = back.group(pivot=c, r=whirr, s=size_), front.group(pivot=c, r=whirr, s=size_)
    for i in range(12):
        a = -75 + 30 * i
        at = first + every * i
        tip, foot = (c[0] + 193 * cos(a), c[1] + 193 * sin(a)), 118
        lo, hi = ((c[0] + foot * cos(a + q), c[1] + foot * sin(a + q)) for q in (-16, 16))
        ray, half = poly((*lo, 0), (*tip, 6), (*hi, 0)), poly((c[0] + foot * cos(a), c[1] + foot * sin(a)), tip, hi)
        breath = (lambda f, i=i: 1.8 * math.sin(TAU * (2 * f / END - i / 6)))
        grows = dict(pivot=c, s=K((0, (55, 55)), (at, (55, 55), "out"), (at + 7, (107, 107)), (at + 17, (97, 97)), (at + 27, (100, 100)), (END, (100 + breath(END),) * 2)) if t.enters else B(lambda f, breath=breath: (100 + breath(f),) * 2, 9),
                     o=K((0, 0), (at, 0), (at + 1, 100), (END, 100)) if t.enters else 100)
        back.group(**grows).paint(ray, (GOLD.dark, 100, 15), GOLD.side[1])
        g = front.group(**grows)
        g.paint(ray, (GOLD.dark, 100, 13), rad(c, 188, (0.62, "#d97f14"), (0.8, "#ffcf52"), (1, "#fff3a8")))
        g.fill(half, "#c9650e", o=26)
        g.stroke(poly((c[0] + 134 * cos(a), c[1] + 134 * sin(a)), (c[0] + 172 * cos(a), c[1] + 172 * sin(a)), closed=False), "#fffbd8", 3, o=85, cap=1)
        if t.enters:
            g.fill(ray, "#ffffff", o=K((0, 100), (at + 4, 100), (at + 18, 0), (END, 0)))

    m.plate(star(*c, 162, 128, 12, round_out=12, round_in=10))
    y = c[1] - 60
    m.enamel(102, studs=[star(c[0] + dx, y + abs(dx) * 0.26, r, r * 0.46, 5, round_out=1.5) for dx, r in ((-30, 8), (0, 14), (30, 8))])
    rim = m.at(m.g, m.half + 2)
    for i in range(12):
        a = 30 * i - 60
        x, y = c[0] + 120 * cos(a), c[1] + 120 * sin(a)
        at = first + every * i + 5
        red = i % 2
        rim.fill(ell(x, y, 10.5), GOLD.dark)
        if t.enters:
            rim.fill(ell(x, y, 7), "#8e4a08")
        q = rim.group(pivot=(x, y), s=K((0, (0, 0)), (at, (0, 0), "out"), (at + 7, (150, 150)), (at + 17, (100, 100)), (END, (100, 100))) if t.enters else (100, 100))
        q.fill(ell(x, y, 7.2), rad((x - 2, y - 2.4), 10, "#ffffff", "#ff5a68" if red else "#f4fbff", "#a80f2a" if red else "#a9c4e6"))
        if t.plays:
            # The light runs round with the rays, once.
            on_ = next(f for f in range(go, END) if wheel(f) >= 30 * i - 20)
            q.fill(ell(x, y, 9), "#ffffff", o=K((0, 0), (on_, 0, "out"), (on_ + 5, 100), (on_ + 22, 0), (END, 0)))
            glow(q, (x, y), 30, "#fff0b0", 1, opacity=K((0, 0), (on_, 0, "out"), (on_ + 5, 90), (on_ + 24, 0), (END, 0)))
    m.sign(text("1000", FONT, 70, 254, 322, -4))
    if t.enters:
        spark(t, 148, 218, last + 16, 44, parent=m.hang, dur=44)
    elif t.plays:
        # What the rays throw off flies along the rim, not away from the middle.
        for i, (a, b0) in enumerate(((-150, go + 4), (-28, go + 9), (128, go + 15), (-80, go + 21), (-168, go + 28))):
            life = 30
            def off(f, a=a, b0=b0):
                q = (f - b0) / life
                k = 1 - (1 - q) ** 1.8
                x, y = 150 * cos(a) - 118 * k * sin(a) + 34 * k * cos(a), 150 * sin(a) + 118 * k * cos(a) + 34 * k * sin(a)
                return c[0] + x, c[1] + y + 34 * q * q
            l = t.layer("chip", m.hang, pivot=(0, 0), ip=b0, op=b0 + life, d=B(off, 3, b0, b0 + life), r=K((b0, 0, "lin"), (b0 + life, 200)),
                        s=K((b0, (40, 40), "out"), (b0 + 8, (100, 100)), (b0 + 18, (92, 92), "in"), (b0 + life, (0, 0))))
            stars(19, GOLD)(l, 2)
        spark(t, 148, 218, 128, 44, parent=m.hang, dur=44)
    else:
        spark(t, 148, 218, 36, 42, parent=m.hang, dur=44)
        spark(t, 372, 414, 118, 34, parent=m.hang, dur=42)


def feather(ln, broad):
    """One feather, from its quill at (0, 0) up."""
    return Path([(0, 0, -broad * 0.2, -ln * 0.1, broad * 0.2, -ln * 0.1), (broad * 0.48, -ln * 0.6, broad * 0.5, -ln * 0.3, broad * 0.48, -ln * 0.84), (0, -ln, broad * 0.24, -ln, -broad * 0.24, -ln),
                 (-broad * 0.46, -ln * 0.56, -broad * 0.46, -ln * 0.8, -broad * 0.46, -ln * 0.3)])


def wing(m, g, side, foot, flap, rows, every=9):
    """A wing of feathers that stands back from the plate: in a turn one opens to the eye and the other closes.
    flap(f): how far it is let down, degrees; the outer feathers come after."""
    t, back = m.t, 28

    def wide(f):
        return round(100 * max(cos(m.yaw(f) - side * back) / cos(back), 0.12), 1), 100
    w = g.group(pivot=foot, s=B(wide, m.step), d=B(lambda f: (round(m.seen(f, -22)[1] - (256 - foot[0]) * (m.seen(f)[0] - 1), 1), 0), m.step))
    for r, (n, long, broad, a0, a1) in enumerate(rows):
        for j in range(n):
            k = j / (n - 1)
            turn = (lambda f, k=k: side * flap(max(0.0, f - 7 * (1 - k)) if t.enters else f - 7 * (1 - k)) * (0.55 + 0.45 * (1 - k)))
            h = w.group(pivot=foot, r=B(turn, 3 if t.enters else every))
            ln = long * (0.52 + 0.48 * k ** 0.8)
            p = feather(ln, broad).rot(lerp(a0, a1, k), (0, 0))
            tip = (ln * sin(lerp(a0, a1, k)), -ln * cos(lerp(a0, a1, k)))
            if side < 0:
                p, tip = p.map(lambda x, y: (-x, y)).reverse(), (-tip[0], tip[1])
            p, tip = p.move(*foot), (foot[0] + tip[0], foot[1] + tip[1])
            h.stroke(p, PLAT.dark, 11)
            h.fill(p, lin(foot, tip, PLAT.fill[(r * 2) % 5], PLAT.fill[1], "#ffffff"))
            h.stroke(poly(*[(lerp(foot[0], tip[0], q), lerp(foot[1], tip[1], q)) for q in (0.4, 0.88)], closed=False), PLAT.line[1], 3, o=55, cap=1)


def veil(m, g, side, turn, part):
    """The same wing folded over the face of the medal, on the hinge at its side. turn(f): how far it has come round, 90 when it
    points at the eye, 180 when it lies on the face; part(f): how far the feathers are spread away from the middle, degrees."""
    hinge = (256 + side * 128, 384)
    w = g.group(pivot=hinge, s=B(lambda f: (100 * max(-cos(turn(f)), 0.03), 100 * (1 + 0.1 * abs(sin(turn(f))))), 2), o=B(lambda f: 100 if turn(f) > 90 else 0, 1))
    for r, (n, long, broad, a0, a1) in enumerate(((6, 218, 54, 86, 10), (5, 158, 48, 92, 14))):
        for j in range(n):
            k = j / (n - 1)
            a, ln = lerp(a0, a1, k), long * (0.74 + 0.26 * math.sin(math.pi * (0.2 + 0.75 * k)))
            p, tip = feather(ln, broad).rot(-side * a, (0, 0)).move(*hinge), (hinge[0] - side * ln * sin(a), hinge[1] - ln * cos(a))
            h = w.group(pivot=hinge, r=B(lambda f, k=k: side * part(f - 4 * k) * (0.6 + 0.4 * (1 - k)), 3))
            h.stroke(p, PLAT.dark, 11)
            h.fill(p, lin(hinge, tip, PLAT.fill[(r * 2) % 5], PLAT.fill[1], "#ffffff"))
            h.stroke(poly(*[(lerp(hinge[0], tip[0], q), lerp(hinge[1], tip[1], q)) for q in (0.4, 0.88)], closed=False), PLAT.line[1], 3, o=55, cap=1)


@trophy("copies_10000", fit=(0.95, (256, 0)), acts=True, plays=True)
def copies_10000(t):
    """Too great to be hung up: it comes flying on its own wings, rises into the clasp, and as it takes hold the
    wings open wide and the gold rays burst out behind it. Touched, it is shy: it hides its face behind its wings, looks out
    between them, hides again, and then flings them open."""
    peep, fling = 52, 88
    c, R = (256, 326), 132
    hook = 54
    yaw = add(come(t, (0, 58, "io"), (22, -34), (44, 16), (hook + 8, -10), (hook + 28, 5), (hook + 48, 0), (END, 0)), t.live(sway(15)))
    # The clasp hangs there empty, a little too high, till the weight comes on it.
    pull = come(t, (0, -86), (22, -86, "out"), (34, -6), (44, -16), (hook, -14, "out"), (hook + 10, 17), (hook + 25, -9), (hook + 40, 4), (hook + 54, 0), (END, 0))
    fly = come(t, (0, 150), (4, 150), (13, 60), (18, 74), (28, 6), (34, 30), (44, 32, "io"), (hook, -14), (END, 0))
    aside = come(t, (0, -150, "io"), (30, 26), (hook - 6, 0), (END, 0))
    size = come(t, (0, 0.0, "out"), (6, 0.14, "io"), (hook - 4, 0.96), (hook + 8, 1.03), (hook + 22, 1), (END, 1))
    roll = add(come(t, (0, 0), (hook, 0, "out"), (hook + 12, 3.4), (hook + 32, -2.2), (hook + 52, 1), (hook + 68, 0), (END, 0)), rolls(t, 2.0))
    if t.plays:
        roll = add(roll, act(t, (0, 0), (8, 1.5), (26, -4), (peep, -3), (peep + 14, 5), (fling - 6, 1.5), (fling + 10, -4), (fling + 30, 2.4), (fling + 50, 0), (END, 0)),
                   lambda f: 0.8 * during(f, 28, peep, 8) * math.sin(0.7 * f))
        yaw = add(yaw, act(t, (0, 0), (10, 5), (28, -14), (peep, -12), (peep + 13, 15), (peep + 24, 12), (fling - 6, 0), (fling + 10, -8), (fling + 30, 4), (fling + 48, 0), (END, 0)))
        pull = act(t, (0, 0), (8, -4), (26, 9), (peep, 5), (fling - 4, 11, "out"), (fling + 8, -15), (fling + 22, 8), (fling + 36, -3), (fling + 48, 0), (END, 0))
        size = act(t, (0, 1), (8, 1.012), (26, 0.955), (fling - 3, 0.94, "out"), (fling + 8, 1.035), (fling + 24, 0.992), (fling + 38, 1), (END, 1))
    m = Medal(t, PLAT, c[1], R, roll, yaw, pull, size, shift=(lambda f: (aside(f), fly(f) - pull(f)) if t.enters and f < hook else (0.0, 0.0)),
              tilt=come(t, (0, 24, "io"), (24, -11), (hook - 4, 0), (END, 0)), busy=hook + 8,
              step=beats(yaw, 141, 4, 2) if t.plays else None)
    m.ribbon(enamel("#2b46d8"), [(0.14, 0.26, "#ffdf7a"), (0.44, 0.56, "#ffffff"), (0.74, 0.86, "#ffdf7a")],
             bar=come(t, (0, 0.0), (20, 0.0, "out"), (31, 1.05), (39, 1), (END, 1)) if t.enters else None)
    m.eye()

    # Above zero the wings are down: three beats, then they open wide and fold a little.
    flap = add(come(t, (0, -30), (5, -30, "io"), (13, 36), (20, -28), (28, 36), (36, -26), (45, 32), (hook + 4, -21), (hook + 14, -25, "io"), (hook + 32, 9), (hook + 50, -4), (hook + 66, 0), (END, 0)),
               lambda f: (1 if not t.enters else smooth((f - 130) / 50)) * 3.2 * math.sin(TAU * 2 * f / END))
    wings = t.layer("wings", m.hang)
    # Round to the front: at 90 degrees they point at the eye, and the wing behind gives way to the one before the face.
    round_ = act(t, (0, 0), (9, -14, "in"), (28, 190, "out"), (35, 172), (43, 180), (peep, 180), (peep + 12, 135), (peep + 23, 138), (peep + 30, 183), (fling - 3, 188, "in"), (fling + 6, 26, "out"), (fling + 15, -20), (fling + 29, 11), (fling + 43, 0), (END, 0))
    if t.plays:
        flap = add(flap, act(t, (0, 0), (9, -9), (20, 0), (fling, 0), (fling + 7, 14, "out"), (fling + 17, -15), (fling + 32, 8), (fling + 47, 0), (END, 0)))
    for side in (-1, 1):
        g = wings.group(pivot=(256 + side * 118, 350), s=B(lambda f: (100 * max(cos(round_(f)), 0.03), 100), 2), o=B(lambda f: 100 if round_(f) < 90 else 0, 1)) if t.plays else wings
        wing(m, g, side, (256 + side * 30, 350), flap, ((6, 250, 48, 108, 34), (5, 196, 42, 102, 36)), [*range(0, 24, 4), *range(fling - 4, 140, 3), 150, 160, 170] if t.plays else 9)

    burst_ = hook + 10
    fan = t.layer("rays", m.hang, ip=burst_ - 1 if t.enters else 0)
    rays = star(*c, 166, 116, 16, rot=-78.75, round_out=4)
    breath = (lambda f: 1.3 * math.sin(TAU * 2 * f / END))
    grows = dict(pivot=c, s=K((0, (66, 66)), (burst_, (66, 66), "out"), (burst_ + 8, (110, 110)), (burst_ + 20, (96, 96)), (burst_ + 32, (100, 100)), (END, (100, 100))) if t.enters else B(lambda f: (100 + breath(f),) * 2, 9))
    if t.plays:
        # The rays draw in with it, and burst out as the wings fly open.
        proud = act(t, (0, 1), (10, 1.03), (30, 0.86), (fling, 0.84, "out"), (fling + 9, 1.13), (fling + 24, 0.97), (fling + 38, 1), (END, 1))
        grows = dict(pivot=c, s=B(lambda f: ((100 + breath(f)) * proud(f),) * 2, 3))
    m.at(fan, -20).group(**grows).paint(rays, (GOLD.dark, 100, 14), GOLD.side[1])
    g = m.at(fan, -10).group(**grows)
    g.paint(rays, (GOLD.dark, 100, 13), rad(c, 166, (0.62, "#d97f14"), (0.84, "#ffcf52"), (1, "#fff3a8")))

    m.plate(star(*c, 136, 118, 16, round_out=8, round_in=6))
    m.enamel(98, seal=False)
    rim = m.at(m.g, m.half + 2)
    for i in range(16):
        a = 22.5 * i - 78.75
        x, y = c[0] + 113 * cos(a), c[1] + 113 * sin(a)
        blue = i % 2
        rim.fill(ell(x, y, 9), PLAT.dark)
        at = burst_ + 14 + 2 * i
        if t.enters:
            rim.fill(ell(x, y, 5.8), "#3247a8")
        q = rim.group(pivot=(x, y), s=K((0, (0, 0)), (at, (0, 0), "out"), (at + 7, (150, 150)), (at + 17, (100, 100)), (END, (100, 100))) if t.enters else (100, 100))
        q.fill(ell(x, y, 6.2), rad((x - 2, y - 2), 9, "#ffffff", "#5cbcff" if blue else "#f4f8ff", "#1c49b8" if blue else "#a9b6ee"))

    # A star over the number and two sprigs under it, of gold.
    low = m.at(m.g, m.half - 5)
    signs = [star(c[0], c[1] - 60, 15, 6.6, 5, round_out=1.5)]
    for i, a in enumerate((100, 118, 136)):
        p = leaf(c[0] + 70 * cos(a), c[1] + 70 * sin(a), a + 204, 25, 12)
        signs += [p, p.mirror(c[0]).reverse()]
    for i, p in enumerate(signs):
        x0, y0, x1, y1 = p.bbox()
        at = burst_ + 48 if i == 0 else burst_ + 26 + 6 * ((i - 1) // 2)
        q = low.group(pivot=((x0 + x1) / 2, (y0 + y1) / 2), s=K((0, (0, 0)), (at, (0, 0), "out"), (at + 8, (155, 155)), (at + 18, (92, 92)), (at + 28, (100, 100)), (END, (100, 100))) if t.enters else (100, 100))
        q.paint(p, (PLAT.dark, 100, 8), lin(*diag((x0, y0, x1, y1), 50), *GOLD.fill[:5]))
    m.sign(text("10000", FONT, 55, 254, 326, -3))

    if t.enters:
        # Two feathers come loose as the wings snap open, and rock down.
        for x, y, t0, s in ((66, 300, hook + 10, 1), (450, 290, hook + 22, -1)):
            life = 74
            l = t.layer("feather", pivot=(0, 0), ip=t0, op=t0 + life, d=B(lambda f, x=x, y=y, t0=t0, s=s: (x + s * 22 * math.sin((f - t0) / 10), y + 180 * ((f - t0) / life) ** 0.9), 4, t0, t0 + life),
                        r=B(lambda f, t0=t0, s=s: 90 * s + 42 * s * math.cos((f - t0) / 10), 4, t0, t0 + life),
                        s=K((t0, (0, 0), "out"), (t0 + 9, (100, 100)), (t0 + life, (100, 100))), o=K((t0, 100), (t0 + life - 12, 100), (t0 + life, 0)))
            p = feather(56, 21).move(0, 28)
            l.paint(p, (PLAT.dark, 100, 9), lin((0, -28), (0, 28), "#ffffff", PLAT.fill[1], PLAT.fill[0]))
            l.stroke(poly((0, 36), (0, -8), closed=False), PLAT.line[1], 3, o=80, cap=1)
        spark(t, 150, 226, 128, 42, parent=m.hang, dur=44)
    elif t.plays:
        g = m.at(t.layer("veil", m.hang, ip=9, op=fling + 8), 30)
        part = keyed((0, 14), (26, -4), (36, 0), (peep, 0), (peep + 12, 42), (peep + 23, 39), (peep + 30, -3), (fling - 4, 0), (END, 0))
        for side in (-1, 1):
            veil(m, g, side, round_, part)
        spark(t, 150, 226, 122, 42, parent=m.hang, dur=44)
    else:
        spark(t, 150, 226, 24, 42, parent=m.hang, dur=44)
        spark(t, 352, 424, 112, 34, parent=m.hang, dur=42)
