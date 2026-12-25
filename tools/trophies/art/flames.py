"""Days in a row: 7, 30, 100, 365. One fire, carried higher: a candle lit by a flying spark, a torch that comes
whirling and flares up as it is caught, a bowl a ball of fire dives into, a sun with its year running round it.
All of them are solids that turn (`Turned`), with their stars, rings, wings and signs on them."""
from space import *  # noqa: F403
from art import trophy
from art.goblets import beats as paces


def blaze(g, cx, y, w, h, tall, wide, lean, foot=None, fire=FIRE, seed=0.0, step=3, line=8, cycles=3):
    """A flame that acts: `tall` and `wide` scale it, `lean` throws its tip aside (px), `foot` moves it."""
    dark, outer, inner, core = fire
    foot = foot or (lambda f: (0.0, 0.0))

    def tongue(kw, kh, up, ds, kl, lick):
        def at(f):
            dx, dy = foot(f)
            return flame_path(cx + dx, y + dy - h * tall(f) * up, w * wide(f) * kw, h * tall(f) * kh, f, seed + ds, lean(f) * kl, lick, cycles)
        return Morph(at, step)
    m = tongue(1, 1, 0, 0, 1, 1)
    g.stroke(m, dark, line * 2 - 1)

    def ends(k):
        return B(lambda f: (cx + foot(f)[0], y + foot(f)[1] - h * tall(f) * k), step)
    g.fill(m, lin(ends(1), ends(0), *outer))
    g.stroke(m.inset(line * 0.6), lin(ends(1), ends(0), (0, inner[1], 0.9), (0.6, inner[0], 0.2), (1, inner[0], 0)), 4)
    g.fill(tongue(0.62, 0.60, 0.045, 0.17, 0.6, 1.2), lin(ends(0.62), ends(0), *inner))
    g.fill(tongue(0.32, 0.30, 0.07, 0.4, 0.3, 1.3), core)


SPARKS = ("#ffd23f", "#ff8a1e", "#fff3b8")
LIVELY = [*range(0, 133, 3), *range(135, END, 9), END]      # the frames of a fire that plays, then those of the calm one


def ribbon(line, wide, s0=0.0, s1=1.0, n=9):
    """A closed shape along line(s) from s0 to s1, wide(s) to either side of it."""
    left, right = [], []
    for i in range(n + 1):
        s = lerp(s0, s1, i / n)
        (x, y), a, b = line(s), line(s - 0.02), line(s + 0.02)
        l = math.hypot(b[0] - a[0], b[1] - a[1]) or 1
        nx, ny = -(b[1] - a[1]) / l * wide(s), (b[0] - a[0]) / l * wide(s)
        left.append((x + nx, y + ny))
        right.append((x - nx, y - ny))
    return spline(*left, *reversed(right))
WAX = Mat(["#8a5a34", "#b98655", "#8a5a34"], ["#fffaf0", "#fbe8cb", "#e8c193"], "#ffffff", "#c08a52")


@trophy("streak_7", fit=(0.97, (256, 494)), acts=True, plays=True)
def candle(t):
    """A saucer is set down, a candle rises out of it, a spark comes flying to the wick, and the seven stars on
    the wax light up from the flame down, a day after a day. Touched, it is a trick candle: a breath blows it out, a thread of
    smoke goes up, one spark fails, and then it is alight again by itself."""
    lit = 58
    out, again = 32, 84
    yaw = add(come(t, (0, -190, "go"), (44, 8), (66, 0), (END, 0)), t.live(sway(16)))
    if t.plays:
        yaw = add(yaw, act(t, (0, 0), (8, 5), (out + 2, -34), (out + 24, -14), (again - 4, -30, "out"), (again + 14, 14), (again + 34, -5), (again + 52, 0), (END, 0)))
    step = Glide([*range(0, 45, 5), 54, 66, 78, 92, 110, 128, 146, 163], yaw, 44) if t.enters else paces(yaw, 140, 5) if t.plays else swing()
    s = Turned(yaw, foot=470, step=step)
    # It comes down from high up and far away, and rings out like a plate.
    high = come(t, (0, -150), (4, -150, "in"), (23, 0), (END, 0))
    size = come(t, (0, 0.0, "out"), (20, 0.96), (28, 1), (END, 1))
    flat = come(t, (0, 0), (18, -0.03), (23, -0.03, "out"), (28, 0.07), (38, -0.025), (48, 0), (lit, 0), (lit + 6, 0.02), (lit + 18, -0.012), (lit + 30, 0), (END, 0))
    rock = (lambda f: 3.2 * settle(f, 24, 1, 20, 0.075) * smooth((f - 23) / 4) if t.enters else 0.0)
    if t.plays:
        # The breath leans on it; and it jumps for joy as the flame is back.
        high = act(t, (0, 0), (again - 1, 0, "out"), (again + 12, -17, "in"), (again + 24, 0), (END, 0))
        rock = act(t, (0, 0), (8, 1.2), (22, -4.6), (out + 4, -5), (out + 20, 2), (out + 34, -0.6), (again - 1, 0, "out"), (again + 12, 3), (again + 24, 0), (again + 34, -1), (again + 46, 0), (END, 0))
        flat = act(t, (0, 0), (again - 20, 0), (again - 2, 0.07, "out"), (again + 5, -0.045), (again + 23, -0.03, "out"), (again + 28, 0.06), (again + 39, -0.02), (again + 50, 0), (END, 0))
    shadow_of(t, 474, 150, height=lambda f: high(f) - 120 * (1 - size(f)))
    root = pose(t, "body", None, (256, 470), d=lambda f: (0, high(f)), k=size, squash=flat, r=rock)
    burn = come(t, (0, 0.0), (lit, 0.0, "go"), (lit + 14, 1.1), (lit + 26, 0.94), (lit + 40, 1.03), (lit + 54, 1), (END, 1))
    if t.plays:
        burn = act(t, (0, 1), (7, 1.12), (18, 0.62), (23, 0.78, "in"), (out, 0.0), (57, 0.0, "out"), (61, 0.36, "in"), (68, 0.0), (again, 0.0, "go"), (again + 12, 1.2), (again + 25, 0.9), (again + 39, 1.04), (again + 52, 1), (END, 1))
        burn = (lambda f, full=burn: min(full(f), 1.06 if f < 40 else 1.02 if f < again + 24 else 1.05))

    def grip(behind, front):
        """The ring to carry it by, a tube in the plane of the axis."""
        loop = ell(178, 414, 43, 37, 12)
        for g, near in ((behind, False), (front, True)):
            show = B(lambda f, near=near: 100 if (cos(yaw(f) + 74) > 0) == near else 0, 1)
            if not any(show.fn(f) for f in range(END + 1)):
                continue
            k = s.morph(frozen(lambda f: loop.map(lambda x, y: s.at(f, x, y, 74)[:2]), lambda f, show=show: show.fn(f) > 0))
            h = g.group(o=show)
            h.paint(k, (BRONZE.dark, 100, 34), (lin((390, 370), (470, 452), *BRONZE.fill), 100, 19))
            h.stroke(k.move(-3, -4), lin((0, 376), (0, 452), (0, BRONZE.hi, 1), (0.6, BRONZE.hi, 0.1)), 4.4)
            h.stroke(k.move(4, 5), lin((0, 376), (0, 452), (0, BRONZE.lo, 0.1), (1, BRONZE.lo, 0.7)), 4)

    back = t.layer("holder", root)
    near_grip = Group()
    grip(back, near_grip)
    bowl_ = [(140, 412, 0), (124, 440), (80, 462, 0)]
    s.metal(back, [(74, 456, 0), (82, 468, 0)], BRONZE, up=0, down=0.4, strips=False)
    s.metal(back, bowl_, BRONZE, up=0.2, down=0.5, deep=True)
    r = radius(bowl_)
    s.bowl(back, 412, 140, BRONZE, "#7a3714", 15)
    for az in range(0, 360, 60):
        jewel(s.spot(back, r(456) + 2, 456, az), CX, 456, 14 if az % 180 == 0 else 8, "#e53443", BRONZE)
    glow(back.group(pivot=(CX, 408), s=B(lambda f: (100 * burn(f), 32 * burn(f)), 6)), (CX, 408), 150, "#ffb347", 0.75)
    back.items += near_grip.items

    def pods(front):
        """Star anise lying in the saucer round the candle."""
        g = t.layer("anise", root)
        for i, az in enumerate((-66, -32, 34, 68, 146, 214)):
            show = B(lambda f, az=az: 100 if (cos(az + yaw(f)) > 0) == front else 0, 1)
            if not any(show.fn(f) for f in range(END + 1)):
                continue
            h = g.group(d=B(lambda f, az=az: s.at(f, 96, 408, az)[:2], step), s=(100, 64), o=show)
            k = 25 if i % 2 else 20
            body(h, star(0, 0, k, k * 0.46, 6, rot=17 * i, round_out=4), enamel("#a94629"), w=6, edge=2)
            h.fill(ell(0, 0, k * 0.3), "#ffb64f")
    pods(False)
    sock = t.layer("socket", root)
    s.metal(sock, [(60, 388, 0), (66, 418, 0)], BRONZE, up=0.1, down=0.5, strips=False)
    sock.paint(s.ring(60, 388), (BRONZE.dark, 100, 13), "#4c1f0b")

    # The candle stands in the socket, and it comes up out of it.
    rise = come(t, (0, 230), (20, 230, "soft"), (44, -8), (53, 3), (61, 0), (END, 0))
    wax = t.layer("candle", root)
    if t.enters:
        wax.mask = join(arc(CX, 389, 60, 12, 0, 180, 6), Path([(100, -80) * 3, (412, -80) * 3], False))
    c = wax.group(d=B(lambda f: (0, rise(f)), 3), o=K((0, 0, "hold"), (20, 100, "hold"), (END, 100)) if t.enters else 100)
    R = 51

    def brim(az):
        """How far the melted edge stands above its mean height, round the candle."""
        return 7 * cos(2 * az + 30) + 5 * cos(3 * az - 70) + 2 * cos(5 * az)

    def edge(f, a, b, n, k=1.0):
        return spline(*[(CX + R * k * sin(v), 197 - brim(v - yaw(f)) + R * k * cos(v) * sin(PITCH)) for v in (lerp(a, b, i / n) for i in range(n + 1))], closed=False)
    far = s.morph(lambda f: edge(f, -90, 270, 12))
    c.paint(far, (WAX.dark, 100, 15), lin((CX - R, 190), (CX + R, 200), "#f6d6a4", "#fff0cf", "#e6bd86"))
    c.fill(ell(CX, 203, 40, 8), rad((CX, 203), 42, "#fff6c8", "#ffd97e", "#f0b45c"))
    c.stroke(spline((256, 203), (258, 180), (254, 157), closed=False), "#3a1d10", 9)
    side = s.morph(lambda f: join(edge(f, -90, 90, 8), Path([(CX + R + 1, 392) * 3], False), arc(CX, 392, R + 1, 10, 0, 180, 4)))
    c.paint(side, (WAX.dark, 100, 15), lin((CX - R, 200), (CX + R, 210), "#e9c79b", "#fff8ea", "#fffdf8", "#fbe4c2", "#e2b582"),
            lin((CX, 190), (CX, 398), (0, "#ffc25a", 0.7), (0.35, "#ffc25a", 0), (0.7, "#a8622a", 0), (1, "#a8622a", 0.45)))
    # The band with a star for every day of the week.
    band = c.group(o=s.facing(24, 30))
    band.paint(s.wrap(rrect(CX - 16, 224, 32, 152, 14), R, 24), (mix(WAX.dark, "#7a2408", 0.4), 100, 7), lin((CX + 4, 0), (CX + 38, 0), "#d3673c", "#f89037", "#b45129"))
    for i in range(7):
        y, on_ = 238 + i * 20.5, lit + 10 + 6 * i
        q = s.spot(c, R + 1, y, 24)
        if t.enters:
            glow(q, (CX, y), 24, "#ff9a2e", 1, opacity=K((0, 0), (on_, 0, "out"), (on_ + 8, 100), (on_ + 32, 0), (END, 0)))
            tint = B(lambda f, a=on_: mix("#a34a26", "#fff3a8", smooth((f - a) / 6)), [on_, on_ + 2, on_ + 4, on_ + 6])
            q.group(pivot=(CX, y), s=K((0, (72, 72)), (on_, (72, 72), "out"), (on_ + 7, (165, 165)), (on_ + 22, (100, 100)), (END, (100, 100)))).fill(spark_path(10.5, 0.46).move(CX, y), tint)
        elif t.plays:
            # The days go out with the flame, and come back with it.
            a, b = out + 2 * i, again + 5 + 4 * i
            glow(q, (CX, y), 24, "#ff9a2e", 1, opacity=K((0, 0), (b, 0, "out"), (b + 7, 100), (b + 28, 0), (END, 0)))
            tint = B(lambda f, a=a, b=b: mix("#a34a26", "#fff3a8", 1 - smooth((f - a) / 6) + smooth((f - b) / 5)), [a, a + 2, a + 4, a + 6, b, b + 2, b + 5])
            q.group(pivot=(CX, y), s=K((0, (100, 100)), (a, (100, 100)), (a + 6, (74, 74)), (b, (74, 74), "out"), (b + 6, (160, 160)), (b + 20, (100, 100)), (END, (100, 100)))).fill(spark_path(10.5, 0.46).move(CX, y), tint)
        else:
            a = 14 + 22 * i
            glow(q, (CX, y), 20, "#ffb347", 1, opacity=K((0, 0), (a, 0, "soft"), (a + 14, 75, "soft"), (a + 32, 0), (END, 0)))
            q.fill(spark_path(10.5, 0.46).move(CX, y), "#fff3a8")
    # What has run down: one long drip that is still on its way, and two that have set.
    for az, x, w, y0, y1, runs in ((-34, 0, 13, 196, 292, True), (76, 0, 11, 194, 262, False), (-78, 0, 10, 198, 250, False), (150, 0, 13, 196, 280, False)):
        if not any(s.facing(az, 14).fn(f) for f in range(END + 1)):
            continue
        run = come(t, (0, 0.34), (lit + 8, 0.34), (lit + 62, 1), (END, 1)) if runs else (lambda f: 1.0)

        def drip(f, w=w, y0=y0, y1=y1, az=az, run=run):
            low = lerp(y0 + 30, y1, run(f))
            top = y0 - brim(az)
            p = Path([(CX - w * 1.5, top, CX - w * 0.6, top - 6, CX - w * 0.9, top + 12), (CX - w * 0.72, low - w, CX - w * 0.72, low - w - 16, CX - w * 0.72, low - w * 0.2),
                      (CX, low, CX - w * 0.5, low, CX + w * 0.5, low), (CX + w * 0.72, low - w, CX + w * 0.72, low - w * 0.2, CX + w * 0.72, low - w - 16),
                      (CX + w * 1.5, top, CX + w * 0.9, top + 12, CX + w * 0.6, top - 6)])

            def to(x, y):
                a = clamp(az + yaw(f) + math.degrees((x - CX) / R), -96, 96)
                return CX + (R + 2) * sin(a), y + R * cos(a) * sin(PITCH)
            return p.map(to)
        m = Morph(drip, Glide([*step, *range(lit + 8, lit + 66, 9)], yaw, 44) if t.enters and runs else step)
        h = c.group(o=s.facing(az, 14))
        h.paint(m, ("#c98a4c", 100, 9), lin((CX, y0 - 10), (CX, y1), "#ffd98a", "#fff0c7", "#fff6de"))
        h.stroke(s.wrap(poly((CX - 2, y0 + 16), (CX - 2, y0 + 30), closed=False), R + 2, az), "#ffffff", 5, o=90)
    c.stroke(poly((219, 236), (219, 366), closed=False), "#ffffff", 7, o=60)
    s.lip(sock, 388, 60, BRONZE, 9)
    lip_ = t.layer("socket lip", root)
    s.lip(lip_, 388, 63, BRONZE, 9)
    pods(True)

    # The fire: a spark that finds the wick, and what comes of it.
    breath = t.live(lambda f: 0.035 * math.sin(TAU * 2 * f / END))
    warm = halo(t, (256, 112), 150, "#ff9a2a", 0.5, lambda f: burn(f) * (1 + breath(f)), root)
    fire = t.layer("flame", root, ip=lit if t.enters else 0, o=K((0, 100, "hold"), (out, 0, "hold"), (57, 100, "hold"), (68, 0, "hold"), (again, 100, "hold"), (END, 100)) if t.plays else 100)
    blow = add(come(t, (0, 0), (lit, 16), (lit + 12, -13), (lit + 26, 8), (lit + 42, 0), (END, 0)), t.live(sway(7, 2, 0.1)))
    wide = come(t, (0, 0.4), (lit, 0.4, "go"), (lit + 12, 1.14), (lit + 24, 0.93), (lit + 40, 1), (END, 1))
    if t.plays:
        blow = add(blow, act(t, (0, 0), (7, 14), (18, -78), (23, -52), (out, -104), (57, -8), (68, 4), (again, 0, "go"), (again + 11, 18), (again + 25, -11), (again + 39, 5), (again + 52, 0), (END, 0)))
        wide = act(t, (0, 1), (18, 0.86), (out, 0.55), (57, 0.34), (68, 0.4), (again, 0.5, "go"), (again + 11, 1.2), (again + 24, 0.92), (again + 39, 1.02), (again + 52, 1), (END, 1))
        warm.tr["d"] = B(lambda f: (0.5 * blow(f), 44 * (1 - min(burn(f), 1))), 4)
        # The wick glows on.
        coal = t.layer("coal", root, ip=out - 6, op=again + 4, pivot=(255, 158), s=B(lambda f: (100 + 22 * math.sin(0.42 * f),) * 2, 3))
        glow(coal, (255, 158), 34, "#ff6a1e", 0.85)
        coal.fill(ell(255, 158, 8.5, 9.5), rad((254, 156), 10, "#fff0a0", "#ff8a1e", "#e23a12"))
    blaze(fire, 256, 168, 78, 142, lambda f: max(burn(f) * (1 + breath(f)), 0.08), wide, blow, seed=0.1, cycles=2, step=[lit, *range(lit + 3, lit + 45, 4), *range(lit + 52, END, 9), END] if t.enters else LIVELY if t.plays else 9)
    if t.plays:
        # What the breath tears off, and then the smoke, one thread of it, that lets go of the wick at the end.
        for i, (x, y) in enumerate(((236, 96), (222, 128), (240, 70))):
            mote(t, [(x, y), (x - 58, y - 8 - 8 * i), (x - 118, y - 34 + 12 * i)], 15 + 5 * i, 42 + 6 * i, 7 - i, SPARKS[i], parent=root)
        top, foot = keyed((out - 2, 0.02, "out"), (out + 34, 1), (END, 1)), keyed((out, 0.0), (again - 12, 0.0, "in"), (again + 16, 0.98), (END, 0.98))

        def thread(f):
            def line(s):
                far = 6 + 26 * s
                return 255 - 12 * s + far * smooth(s * 3) * math.sin(5.2 * s * (1 + 0.3 * s) - 0.13 * f), 152 - 132 * s
            a, b = foot(f), max(top(f), foot(f) + 0.02)
            return ribbon(line, lambda s: (2.6 + 7.5 * s) * math.sin(math.pi * clamp((s - a) / (b - a) * 0.86 + 0.1)) + 0.4, a, b, 10)
        smoke = t.layer("smoke", root, ip=out - 2, op=again + 16, o=K((out - 2, 0), (out + 5, 92), (again - 14, 88), (again + 5, 0)))
        way = Morph(thread, 3, out - 2, again + 16)
        smoke.stroke(way, "#8c7b78", 7)
        smoke.fill(way, lin((250, 150), (250, 0), "#d9cbc6", "#f4ece8"))
        burst(t, root, (256, 130), 6, again + 2, lambda g, i: g.fill(ell(0, 0, 6 + i % 3), SPARKS[i % 3]), power=125, spread_=220, dur=36, fall=0.2, stagger=0.6, seed=7, turn=0)
        spark(t, 146, 404, 130, 32, parent=root, dur=40)
    elif t.enters:
        a = lit - 30
        path = spline((92, 300), (70, 190), (130, 92), (212, 96), (256, 150), closed=False).flat(8)
        way = (lambda f: path[min(round(smooth((f - a) / 30) * (len(path) - 1)), len(path) - 1)])
        fly = t.layer("spark in", None, pivot=(0, 0), ip=a, op=lit + 2, d=B(way, 2, a, lit + 2), s=K((a, (0, 0), "out"), (a + 10, (100, 100)), (lit, (130, 130)), (lit + 2, (100, 100))),
                      r=K((a, 0, "lin"), (lit + 2, 220)))
        glow(fly, (0, 0), 34, "#ff9a2e", 0.9)
        fly.fill(spark_path(20, 0.3), "#fff3b8")
        for i in range(5):
            b = a + 6 + 4 * i
            x, y = way(b)
            mote(t, [(x, y), (x + 3, y + 10), (x + 2, y + 26)], b, b + 22, 5, SPARKS[i % 3])
        burst(t, root, (256, 130), 6, lit + 1, lambda g, i: g.fill(ell(0, 0, 5 + i % 3), SPARKS[i % 3]), power=110, spread_=210, dur=34, fall=0.15, stagger=0.6, seed=7, turn=0)
        spark(t, 146, 404, 122, 32, parent=root, dur=40)
    else:
        spark(t, 146, 404, 40, 32, parent=root, dur=40)
        spark(t, 424, 392, 128, 34, parent=root, dur=40)


class Imp:
    """A tongue of fire that runs along a path in space: a round head, and a tail `long(f)` behind it.
    way(f): x, y on the screen and how near it is (under 0: behind the thing it runs round); size(f): of the head."""

    def __init__(self, way, t0, t1, size, long, step=3):
        self.t0, self.t1, self.size, self.long, self.step = t0, t1, size, long, step
        self.pts = [way(t0 + i / 4) for i in range((t1 - t0) * 4 + 1)]
        self.run = [0.0]
        for a, b in zip(self.pts, self.pts[1:]):
            self.run.append(self.run[-1] + math.dist(a, b))

    def at(self, f, s=0.0):
        """The point s of the way down the tail."""
        i = clamp((f - self.t0) * 4, 0, len(self.pts) - 1)
        far = self.run[int(i)] + (self.run[min(int(i) + 1, len(self.run) - 1)] - self.run[int(i)]) * (i % 1) - s * self.long(f)
        if far <= 0:
            return self.pts[0]
        j = next((k for k, v in enumerate(self.run) if v >= far), len(self.run) - 1) or 1
        return tuple(lerp(a, b, (far - self.run[j - 1]) / max(self.run[j] - self.run[j - 1], 1e-6)) for a, b in zip(self.pts[j - 1], self.pts[j]))

    def draw(self, g, near):
        """Only what is in front of the thing it runs round, or (near False: for the layer under that) all of it while a part is behind."""
        def side(f):
            seen = [i / 24 for i in range(25) if self.at(f, i / 24)[2] >= 0]
            if near:
                return (seen[0], seen[-1]) if len(seen) > 1 else None
            return (0.0, 1.0) if len(seen) < 25 else None
        span = {f: side(f) for f in range(self.t0, self.t1 + 1)}

        def shape(k, end):
            def now(f):
                a, b = span[round(f)] or (0.0, 1.0)
                b = min(b, end)
                a = min(a, b - 0.02)
                R = self.size(f) * k

                def wide(s):
                    q = clamp(s / end)
                    return R * (math.sqrt(max(1 - (1 - q / 0.28) ** 2, 0)) if q < 0.28 else (1 - (q - 0.28) / 0.72) ** 0.85) + 0.3
                left, right = [], []
                for q in (0, 0.07, 0.28, 0.62, 1):
                    s = lerp(a, b, q)
                    (x, y, _), u, v = self.at(f, s), self.at(f, s - 0.03), self.at(f, s + 0.03)
                    l = math.hypot(v[0] - u[0], v[1] - u[1]) or 1
                    nx, ny = -(v[1] - u[1]) / l * wide(s), (v[0] - u[0]) / l * wide(s)
                    left.append((x + nx, y + ny))
                    right.append((x - nx, y - ny))
                return spline(*left, *reversed(right))
            return Morph(frozen(now, lambda f: self.t0 <= f <= self.t1 and span[round(f)]), self.step, self.t0, self.t1)
        h = g.group(o=B(lambda f: 100 if span[f] else 0, 1, self.t0, self.t1))
        head = B(lambda f: self.at(f, 0.2)[:2], self.step, self.t0, self.t1)
        h.paint(shape(1, 1.0), (FIRE[0], 100, 15), rad(head, 100, (0, "#ffbc0a"), (0.45, "#ff7b00"), (1, "#ff3438")))
        h.fill(shape(0.6, 0.66), rad(head, 52, (0, "#fffde6"), (0.4, "#fff681"), (1, "#ffe01e")))


def burning_wheel(t, root, at, wheel, y, stops):
    """What the fire of a whirled torch leaves in the air: a comet bent into a circle, whose tail almost catches its head."""
    a0, a1, n = 20, stops + 12, 12
    # The tail is as long as the way it has come, up to almost a whole round; when the torch stops it runs home into the fire.
    ends = keyed((0, 330), (stops - 16, 330), (stops, 215, "in"), (a1, 0), (END, 0))
    long = (lambda f: min(wheel(f) - wheel(a0) + 4, ends(f)))
    # The place of each point of the tail is where the torch was; only how fat it is there changes.

    def shape(mid, fat, end):
        def now(f):
            pts = []
            for side in (1, -1):
                row = []
                for i in range(n + 1):
                    s = i / n * end
                    w = fat * (math.sqrt(clamp(1 - (1 - s / 0.05) ** 2)) if s < 0.05 else (1 - (s - 0.05) / max(end - 0.05, 0.01)) ** 0.75)
                    q = -s * long(f)
                    r = mid + 10 * s * math.sin(0.5 * f - 9 * s) + side * (w * (1 + 0.16 * math.sin(0.62 * f + 11 * s + side)) + 0.4)
                    row.append((256 + r * cos(q), 262 + r * sin(q)))
                pts += row if side > 0 else row[::-1]
            return spline(*pts)
        return Morph(now, [*range(a0, 47, 3), *range(47, stops, 5), *range(stops, a1, 3)], a0, a1)
    # All of it turns with the torch; the shape has only its tail and its flicker to change.
    l = t.layer("wheel", None, ip=a0, op=a1, pivot=(256, 262), d=B(lambda f: (0, y(f)), 3, a0, a1), r=B(lambda f: at(f) - 95, 2, a0, a1))
    t.layers.remove(l)
    t.layers.insert(t.layers.index(root), l)
    c = (256, 262)
    glow(l, c, 262, "#ff7a1e", 0.34, K((a0, 0), (48, 100), (stops, 80), (a1, 0)))
    big = shape(156, 44, 1)
    l.paint(big, (FIRE[0], 100, 15), rad(c, 206, (0.5, "#ffbc0a"), (0.76, "#ff7b00"), (1, "#ff3438")))
    l.fill(shape(150, 27, 0.8), rad(c, 190, (0.6, "#fff681"), (0.8, "#ffe01e"), (1, "#ffb20e")))
    l.fill(shape(147, 12, 0.55), "#fff3ae")
    for i in range(6):
        f0 = 30 + 10 * i
        q = at(f0) - 90
        x0, y0 = c[0] + 190 * cos(q), c[1] + 190 * sin(q)
        go = 40 * (1 if i % 2 else 0.7)
        mote(t, [(x0, y0), (x0 + go * cos(q + 70), y0 + go * sin(q + 70)), (x0 + 1.5 * go * cos(q + 60), y0 + 1.5 * go * sin(q + 60) + 12)], f0, f0 + 26, 7 - i % 3, SPARKS[i % 3])


@trophy("streak_30", fit=(0.96, (256, 268)), acts=True, plays=2)
def torch(t):
    """A torch comes whirling out of the distance with an ember in its bowl; it is caught, and the swing has fanned
    the ember into a blaze. Touched, a tongue of the fire jumps out, runs down round the handle like a squirrel, and leaps back
    into the bowl, which flares up. Or it is whirled as fire jugglers do: its fire draws a burning wheel, and as it stops dead the
    wheel runs into the flame."""
    TILT, caught = 20, 44
    off, on, leave, home = 6, 32, 74, 106        # it jumps out, is on the handle, leaves it, is in the fire again
    turn = add(come(t, (0, -440, "go"), (caught, 17), (caught + 14, -8), (caught + 28, 3.5), (caught + 44, 0), (END, 0)), t.live(sway(2.6, 1, 0.12)))
    yaw = add(come(t, (0, -14), (caught, 14), (caught + 26, 0), (END, 0)), t.live(sway(15)))
    size = come(t, (0, 0.0, "out"), (10, 0.34, "soft"), (caught, 0.97), (caught + 12, 1), (END, 1))
    x = come(t, (0, -120), (6, -118), (caught - 4, 12), (caught + 14, -4), (caught + 30, 0), (END, 0))
    y = add(come(t, (0, 60, "out"), (22, -34), (caught + 2, 16), (caught + 18, -6), (caught + 34, 0), (END, 0)), t.live(sway(5)))
    if t.plays:
        # The torch gives way under the little weight, now here, now there.
        turn = add(turn, act(t, (0, 0), (off, 2.5, "out"), (off + 12, -4.5), (on + 4, 5), (on + 18, -3), (leave, -5, "out"), (leave + 12, 6), (home - 2, 1, "out"), (home + 9, -5.5), (home + 24, 3), (home + 40, -1), (home + 54, 0), (END, 0)))
        y = add(y, act(t, (0, 0), (off, 4, "out"), (off + 10, -5), (on, -2, "out"), (on + 8, 8), (on + 22, 3), (leave - 2, 5, "out"), (leave + 10, -7), (home - 2, 0, "out"), (home + 8, 13), (home + 22, -4), (home + 38, 0), (END, 0)))
        yaw = add(yaw, act(t, (0, 0), (on - 6, 0), (leave, 20), (home + 4, -12), (home + 26, 4), (home + 44, 0), (END, 0)))
    step = Glide([*range(0, caught + 1, 6), 52, 62, 74, 90, 108, 126, 144, 162], yaw, caught) if t.enters else paces(yaw, 146, 5) if t.plays else swing()
    s = Turned(yaw, foot=474, step=step)
    root = pose(t, "torch", None, (256, 262), d=lambda f: (x(f), y(f)), r=lambda f: TILT + turn(f), k=size, step=2 if t.enters else [*range(0, 158, 2), *range(162, END, 9), END] if t.plays else 9)
    wheel, spun, stops = (lambda f: 0.0), 720, 105
    if t.again:
        # Wound up, set going, at an even speed for a second and more, and stopped with both hands: past the mark and back.
        back_, ahead, on_, off_ = -34, 16, 40, stops - 13
        rate = (spun + ahead - back_) / ((on_ - 15) / 2 + off_ - on_ + (stops - off_) / 2)
        run = [0.0]
        for f in range(15, stops):
            run.append(run[-1] + rate * smooth((f + 0.5 - 15) / (on_ - 15)) * (1 - smooth((f + 0.5 - off_) / (stops - off_))))
        ends_ = keyed((0, 0), (15, back_, "hold"), (stops, spun + ahead), (stops + 13, spun - 9), (stops + 26, spun + 3.5), (stops + 40, spun), (END, spun))
        wheel = (lambda f: back_ + lerp(run[int(f) - 15], run[min(int(f) - 14, len(run) - 1)], f % 1) if 15 <= f <= stops else ends_(f))
        y = add(y, anew(t, (0, 0), (15, 6), (34, -4), (stops, -2, "out"), (stops + 7, 9), (stops + 20, -4), (stops + 36, 0), (END, 0)))
        size = anew(t, (0, 1), (15, 0.97), (32, 0.91), (stops - 8, 0.91), (stops, 0.95, "out"), (stops + 12, 1.02), (stops + 28, 1), (END, 1))
        whole_ = [*range(0, 136, 2), *range(140, END, 8), END]
        root.tr.update(d=B(lambda f: (x(f), y(f)), whole_), r=B(lambda f: TILT + turn(f) + wheel(f), whole_), s=B(lambda f: (100 * size(f),) * 2, whole_))
        burning_wheel(t, root, lambda f: TILT + turn(f) + wheel(f), wheel, y, stops)
    drag = (lambda f: clamp(-(turn(min(f + 1, END)) - turn(max(f - 3, 0)) + wheel(min(f + 1, END)) - wheel(max(f - 3, 0))) * 2.2, -66, 66))
    burn = come(t, (0, 0.5), (caught - 8, 0.56), (caught + 2, 0.6, "go"), (caught + 18, 1.09), (caught + 32, 0.94), (caught + 48, 1), (END, 1))
    if t.plays:
        burn = act(t, (0, 1), (off - 2, 0.90, "out"), (off + 7, 1.05), (off + 22, 0.78), (home - 6, 0.74), (home, 0.70, "go"), (home + 11, 1.06), (home + 25, 0.93), (home + 40, 1.02), (home + 54, 1), (END, 1))
        legs = [spline(*q, closed=False).flat(24) for q in (((262, 170), (312, 84), (384, 78), (412, 160), (372, 262), (304, 300)), ((208, 456), (146, 446), (96, 366), (86, 250), (116, 136), (186, 84), (244, 170)))]

        def along(pts, q):
            """At an even pace, a little slower at the top."""
            run = [0.0]
            for a, b in zip(pts, pts[1:]):
                run.append(run[-1] + math.dist(a, b))
            far = run[-1] * clamp(q + 0.07 * math.sin(TAU * q))
            j = next((k for k, v in enumerate(run) if v >= far and k), len(run) - 1)
            q = (far - run[j - 1]) / (run[j] - run[j - 1])
            return lerp(pts[j - 1][0], pts[j][0], q), lerp(pts[j - 1][1], pts[j][1], q)

        def way(f):
            # It comes out from behind the fire, and goes back in there.
            if f < on:
                q = (f - off) / (on - off)
                return *along(legs[0], q), 90 * q - 20
            if f > leave:
                q = (f - leave) / (home - leave)
                return *along(legs[1], q), 200 * (0.84 - q)
            k = (f - on) / (leave - on)
            a = lerp(84, 630, k)
            return CX + 48 * sin(a), 300 + 156 * k ** 1.15, 48 * cos(a) + 6
        imp = Imp(way, off, home, keyed((off, 26), (off + 9, 33), (on - 4, 27), (on + 4, 19), (leave - 4, 19), (leave + 10, 34), (home, 28)),
                  keyed((0, 132), (on - 4, 118), (on + 6, 74), (leave - 2, 74), (leave + 12, 136), (END, 136)))
    if t.again:
        burn = anew(t, (0, 1), (15, 0.88, "out"), (30, 0.95), (stops - 4, 0.82, "go"), (stops + 9, 1.08), (stops + 22, 0.93), (stops + 38, 1.02), (stops + 54, 1), (END, 1))
    breath = t.live(lambda f: 0.03 * math.sin(TAU * 2 * f / END))
    prof = [(78, 200, 0), (74, 226), (50, 252), (34, 266, 0)]
    r = radius(prof)

    if t.enters:
        # What it sheds on the way stays where it was shed.
        for i in range(9):
            b = 8 + i * 4
            a = math.radians(TILT + turn(b))
            x0, y0 = 256 + x(b) + 120 * size(b) * math.sin(a), 262 + y(b) - 120 * size(b) * math.cos(a)
            k = 0.5 + 0.5 * ((i * 7) % 5) / 4
            mote(t, [(x0, y0), (x0 + 6 * math.sin(i), y0 + 8), (x0 + 9 * math.sin(i), y0 + 30 + 14 * k)], b, b + 32, 4 + 5 * k, ("#ffd23f", "#ff8a1e", "#ff5a1e")[i % 3])
    if t.enters:
        burst(t, root, (238, 130), 7, caught + 6, lambda g, i: g.fill(ell(0, 0, 5 + i % 3), SPARKS[i % 3]), power=140, spread_=160, dur=38, fall=0.1, stagger=0.8, seed=4, turn=0)
    warm = t.layer("halo", root, pivot=(250, 205), s=B(lambda f: (100 * burn(f) * (1 + breath(f)),) * 2, 4))
    glow(warm, (226, 124), 150, "#ff9a2a", 0.45)
    if t.plays:
        imp.draw(t.layer("imp behind", root, ip=off, op=home), False)
    l = t.layer("handle", root)
    grip = [(29, 262, 0), (27, 330), (20, 420), (15, 466, 0)]
    s.metal(l, grip, SILVER, up=0.05, down=0.35)
    g_at = radius(grip)
    for i in range(6):
        # A silk cord of three strands: as the torch turns, its windings climb.
        def cord(q, i=i, dy=0.0):
            pts = []
            for j in range(5):
                v = lerp(-90, 90, j / 4)
                yy = 310 + 24 * i - 24 * (v - yaw(q)) / 180
                pts.append((CX + (g_at(yy) + 0.5) * sin(v), yy + g_at(yy) * (cos(v) - 1) * sin(PITCH) + 6 + dy))
            return spline(*pts, closed=False)
        l.stroke(s.morph(cord), "#1f3f9e", 15)
        l.stroke(s.morph(cord), "#3f6be0", 8.5)
        l.stroke(s.morph(lambda q, c=cord: c(q, dy=-2.4)), "#a9c8ff", 2.6, o=90)
    knob = ell(256, 474, 23, 19)
    l.paint(knob, (SILVER.dark, 100, 15), rad((248, 466), 40, "#ffffff", SILVER.fill[4], SILVER.fill[5], SILVER.lo))
    for yy, rr in ((270, 33),):
        s.metal(l, [(rr, yy, 0), (rr + 2, yy + 11, 0)], GOLD, up=0, down=0.2, strips=False)
        l.paint(s.ring(rr, yy), GOLD.fill[1], (GOLD.line[1], 100, 4))
    f = t.layer("bowl", root)
    sh = s.metal(f, prof, SILVER, up=0.1, down=0.5, deep=True)
    f.fill(sh, lin((CX, 200), (CX, 280), (0, "#ffb347", 0.4), (0.4, "#ffffff", 0), (1, "#27324c", 0.4)))
    s.bowl(f, 200, 78, SILVER, "#a8480c", 12)
    f.fill(s.morph(lambda q: ell(CX, 205, 54, 9)), rad((CX, 206), 56, "#fff0a0", "#ff9a1e", ("#e23a12")))
    fire = t.layer("flame", root)
    keys = [*range(0, 78, 4), *range(80, END, 9), END] if t.enters else [*range(0, 157, 4), *range(162, END, 9), END] if t.plays or t.again else 9
    tall = (lambda q: burn(q) * (1 + breath(q)))
    girth = (lambda q: 0.72 + 0.28 * burn(q))

    def stands(rr, az):
        return lambda q: (rr * sin(az + yaw(q)), rr * cos(az + yaw(q)) * sin(PITCH))
    blaze(fire, 256, 212, 86, 132, tall, girth, lambda q: 16 - 0.7 * turn(q) * (q > caught) + 0.8 * drag(q), stands(44, 112), seed=0.5, cycles=2, step=keys)
    blaze(fire, 256, 212, 135, 178, tall, girth, lambda q: -34 - 0.9 * turn(q) * (q > caught) + drag(q), stands(17, -62), seed=0.3, cycles=2, step=keys)

    b = t.layer("wings", root)
    s.lip(b, 200, 78, SILVER, 12)
    # A wing on either side of the bowl, a little to the front, so that one of them is always nearer.
    for side in (-1, 1):
        for i in range(3):
            feather = leaf(36, 252 - i * 11, 54 + i * 11, 124 - 25 * i, 32 - 2 * i)

            def laid(p, side=side):
                return s.morph(lambda q: p.map(lambda u, v: s.at(q, u, v - 0.1 * u, 74 * side)[:2]))
            x0, y0, x1, y1 = laid(feather).bbox()
            e = [(x0, y1), (x1, y0)] if side > 0 else [(x1, y1), (x0, y0)]
            b.paint(laid(feather), (SILVER.dark, 100, 14), lin(*e, SILVER.fill[5], SILVER.fill[2], "#ffffff", SILVER.fill[4], SILVER.fill[0]), ("#ffffff", 70, 2.4))
            root_, tip = feather.pts[0][:2], feather.pts[1][:2]
            rib = poly((lerp(root_[0], tip[0], 0.3), lerp(root_[1], tip[1], 0.3)), (lerp(root_[0], tip[0], 0.84), lerp(root_[1], tip[1], 0.84)), closed=False)
            b.stroke(laid(rib), SILVER.line[1], 3.4, o=80)
    q = s.spot(b, r(246) + 3, 246, 0)
    jewel(q, CX, 246, 27, "#1764df", SILVER)
    st = star(CX, 245, 21, 10, 5, round_out=2)
    q.paint(st, (GOLD.dark, 100, 9), lin((CX - 16, 229), (CX + 16, 261), *GOLD.fill[:6]))
    if t.enters:
        q.fill(st, "#ffffff", o=K((0, 0), (caught + 8, 0, "out"), (caught + 15, 90), (caught + 36, 0), (END, 0)))
        spark(t, 160, 232, 112, 34, parent=root, dur=40)
    elif t.plays:
        q.fill(st, "#ffffff", o=K((0, 0), (home + 2, 0, "out"), (home + 9, 90), (home + 30, 0), (END, 0)))
        shine_ = t.layer("imp light", root, ip=off, op=home, pivot=(0, 0), d=B(lambda f: imp.at(f, 0.1)[:2], 3, off, home))
        glow(shine_, (0, 0), 62, "#ff9a2a", 0.5)
        imp.draw(t.layer("imp", root, ip=off, op=home), True)
        for i in range(5):
            b0 = leave - 32 + 13 * i
            x0, y0, _ = way(b0)
            mote(t, [(x0, y0), (x0 + 5 - 3 * i, y0 + 14), (x0 + 3, y0 + 36)], b0 + 3, b0 + 31, 6 - i % 2, SPARKS[i % 3], parent=root)
        burst(t, root, (236, 130), 6, home + 1, lambda g, i: g.fill(ell(0, 0, 6 + i % 3), SPARKS[i % 3]), power=125, spread_=170, dur=36, fall=0.15, stagger=0.7, seed=4, turn=0)
        spark(t, 160, 232, 132, 34, parent=root, dur=40)
    elif t.again:
        q.fill(st, "#ffffff", o=K((0, 0), (stops, 0, "out"), (stops + 7, 90), (stops + 28, 0), (END, 0)))
        burst(t, None, (346, 116), 6, stops - 1, lambda g, i: g.fill(ell(0, 0, 6 + i % 3), SPARKS[i % 3]), power=120, spread_=150, dur=36, fall=0.3, stagger=0.7, seed=4, turn=0, lead=-20)
        spark(t, 160, 232, 134, 34, parent=root, dur=40)
    else:
        spark(t, 160, 232, 24, 34, parent=root, dur=40)
        spark(t, 270, 226, 110, 36, parent=root, dur=40)


def tube(s, behind, front, line, az, mat, w, step=None):
    """A bent tube in the plane of the axis, `line(f)`: a path of (256 + radius, y). It passes behind the body and in front."""
    x0, y0, x1, y1 = Morph(line).bbox()
    for g, near in ((behind, False), (front, True)):
        show = B(lambda f, near=near: 100 if (cos(az + s.yaw(f)) > 0) == near else 0, 1)
        if not any(show.fn(f) for f in range(END + 1)):
            continue
        k = s.morph(frozen(lambda f: line(f).map(lambda x, y: s.at(f, x - CX, y, az)[:2]), lambda f, show=show: show.fn(f) > 0), step)
        h = g.group(o=show)
        h.paint(k, (mat.dark, 100, w + 15), (lin((0, y0), (0, y1), *mat.fill[:6]), 100, w))
        h.stroke(k.move(-w * 0.22, -w * 0.18), lin((0, y0), (0, y1), (0, mat.hi, 1), (0.8, mat.hi, 0.35)), w * 0.24)
        h.stroke(k.move(w * 0.27, w * 0.2), lin((0, y0), (0, y1), (0, mat.lo, 0.3), (1, mat.lo, 0.7)), w * 0.2)


def whirl(g, foot, high, R, t0, t1, step=3, pitch=0.30, rate=0.30):
    """A whirl of fire that stands on `foot`, `high` px tall and R wide to either side at its thickest: bands of light climb
    round it, and its sides bulge where they pass."""
    def far(h):
        return R * (1 - h) ** 0.86 * (0.74 + 0.30 * smooth(h / 0.25)) + 0.5

    def mid(f, h):
        return foot[0] + 26 * h * math.sin(4.2 * h - 0.15 * f)

    def wall(f):
        def side(k):
            return [(mid(f, h) + k * far(h) * (1 + 0.11 * math.sin(TAU * h / pitch - rate * f + k * 1.57)), foot[1] - high * h) for h in (0, 0.12, 0.26, 0.40, 0.54, 0.68, 0.82, 0.93)]
        return spline(*side(-1), (mid(f, 1), foot[1] - high), *reversed(side(1)), (foot[0], foot[1] + R * 0.2))
    w = Morph(wall, step, t0, t1)
    g.paint(w, (FIRE[0], 100, 15), lin((foot[0], foot[1] - high), foot, "#ff3438", "#ff6410", "#ff9a0a", "#ffc814"))
    for i in range(5):
        def low(f, i=i):
            return ((i + rate * f / TAU) * pitch) % (5 * pitch) - 0.24

        def band(f, low=low):
            def line(s):
                h = clamp(low(f) + pitch * 0.62 * s, 0, 1)
                a = lerp(-98, 98, s)
                return mid(f, h) + 0.93 * far(h) * sin(a), foot[1] - high * h + far(h) * cos(a) * 0.2
            return ribbon(line, lambda s: 1 + 18 * math.sin(math.pi * clamp(s, 0, 1)) * (1 - 0.72 * clamp(low(f) + 0.1)), n=6)
        show = B(lambda f, low=low: 100 * smooth((low(f) + 0.22) / 0.08) * (1 - smooth((low(f) - 0.74) / 0.1)), step, t0, t1)
        if any(show.fn(f) for f in range(t0, t1)):
            g.group(o=show).fill(Morph(frozen(band, lambda f, show=show: t0 <= f <= t1 and show.fn(f) > 0), step, t0, t1), lin((foot[0], foot[1] - high), foot, "#ffb91e", "#ffea4a", "#fffbd8"))


@trophy("streak_100", fit=(0.95, (256, 490)), acts=True, plays=True)
def brazier(t):
    """A squat bowl spins up out of the floor and stands up on its three legs; a ball of fire comes flying,
    dives into it, and the coals roar up in three flames. Touched, the three chase one another round the bowl, wind into one tall
    whirl, and fall apart again."""
    dive = 66
    wound, apart_ = 50, 98          # they are one whirl; they are three again
    yaw = add(come(t, (0, -250, "go"), (40, 8), (60, 0), (END, 0)), t.live(sway(14)))
    if t.plays:
        yaw = add(yaw, act(t, (0, 0), (9, -7), (46, 14), (apart_ - 4, 22, "out"), (apart_ + 14, -12), (apart_ + 34, 5), (apart_ + 52, 0), (END, 0)))
    step = Glide([*range(0, 41, 5), 50, 60, 74, 90, 108, 126, 144, 162], yaw, 40) if t.enters else Glide([0, 9, 28, 46, 70, 94, 103, 112, 122, 132, 150, 165], yaw, 0) if t.plays else swing()
    s = Turned(yaw, foot=474, step=step)
    size = come(t, (0, 0.0, "out"), (20, 0.9), (32, 1), (END, 1))
    chase = act(t, (0, 0), (8, -16, "in"), (26, 150, "lin"), (wound + 2, 470), (apart_ - 4, 560, "out"), (apart_ + 28, 720), (END, 720))
    # `low`: how far the bowl hangs under its place while the legs are not straight. The legs are its springs.
    low = come(t, (0, 104), (18, 104), (36, -9), (47, 4), (56, 0), (dive - 1, 0, "out"), (dive + 6, 24), (dive + 19, -8), (dive + 32, 3), (dive + 44, 0), (END, 0))
    shadow_of(t, 482, 150, height=lambda f: -150 * (1 - size(f)))
    if t.plays:
        # The bowl reels after the weight that runs round in it, and trembles under the whirl.
        root = pose(t, "body", None, (256, 480), d=lambda f: (0, -4 * during(f, 12, apart_ - 2, 16)), r=lambda f: 1.1 * sin(chase(f - 4)) * during(f, 8, wound + 6, 10) + 0.6 * during(f, wound, apart_, 8) * math.sin(0.72 * f) + ring(f, apart_, 1.6, 26, 0.07),
                    squash=act(t, (0, 0), (9, 0.03), (30, 0), (wound + 14, -0.03), (apart_ - 10, -0.02), (apart_ - 1, -0.045, "out"), (apart_ + 6, 0.055), (apart_ + 20, -0.02), (apart_ + 34, 0.006), (apart_ + 46, 0), (END, 0)))
    else:
        root = pose(t, "body", None, (256, 480), k=size)
    top = t.null("top", root, pivot=(256, 362), d=B(lambda f: (0, low(f)), 2)) if t.enters else root
    blast = come(t, (0, 0.0), (dive, 0.0, "out"), (dive + 8, 1.35), (dive + 24, 0.88), (dive + 40, 1.05), (dive + 56, 1), (END, 1))
    if t.plays:
        blast = act(t, (0, 1), (10, 0.92), (wound + 12, 1.12), (apart_, 1.12), (apart_ + 16, 0.95), (apart_ + 34, 1), (END, 1))
    breath = t.live(lambda f: 0.03 * math.sin(TAU * 2 * f / END))
    halo(t, (256, 190), 206, "#ff9a2a", 0.55, lambda f: blast(f) * (1 + breath(f)), top)

    # The three legs, the hoop that holds them together, a foot to each.
    legs, hoop, near_legs = t.layer("legs", root), Group(), Group()
    beats = Glide([*range(0, 41, 5), 47, 56, dive, dive + 6, dive + 13, dive + 19, dive + 26, dive + 32, dive + 44, 126, 144, 162], yaw, dive + 44) if t.enters else step

    def leg(f):
        d = low(f)
        out = 0.24 * d
        return spline((CX + 92, 332 + d), (CX + 116 + out, 398 + d * 0.62), (CX + 92 + out * 1.4, 438 + d * 0.26), (CX + 114, 468), closed=False)
    for az in (180, 62, -62):
        behind, front = legs.group(), near_legs.group()
        tube(s, behind, front, leg, az, GOLD, 19, beats)
        for g, near in ((behind, False), (front, True)):
            show = B(lambda f, az=az, near=near: 100 if (cos(az + yaw(f)) > 0) == near else 0, 1)
            if any(show.fn(f) for f in range(END + 1)):
                h = g.group(d=B(lambda f, az=az: s.at(f, 118, 470, az)[:2], step), o=show)
                body(h.stroke(ell(0, 0, 25, 14), GOLD.dark, 14), ell(0, 0, 25, 14), GOLD, w=5, edge=3)
    for near, g in ((False, hoop), (True, hoop)):
        k = s.half(86, 408, near, 0, 180, beats)
        if t.enters:
            k = Morph(lambda f, near=near: arc(CX, 408 + low(f) * 0.58, 86, 86 * sin(PITCH) * (1 if near else -1), 0, 180, 6), beats)
        g.stroke(k, GOLD.dark, 23)
        g.stroke(k, lin((164, 408), (348, 426), *GOLD.fill[:6]), 9)
    legs.items += [*hoop.items, *near_legs.items]

    prof = [(158, 252, 0), (138, 306), (80, 350), (34, 364, 0)]
    r = radius(prof)
    b = t.layer("bowl", top)
    near_grip = Group()
    for az in (102, -78):
        tube(s, b, near_grip, lambda f: spline((CX + 150, 268), (CX + 178, 242), (CX + 204, 262), (CX + 196, 298), (CX + 150, 304), closed=False), az, GOLD, 13)
        for g, near in ((b, False), (near_grip, True)):
            show = B(lambda f, az=az, near=near: 100 if (cos(az + yaw(f)) > 0) == near else 0, 1)
            if any(show.fn(f) for f in range(END + 1)):
                jewel(g.group(d=B(lambda f, az=az: s.at(f, 203, 282, az)[:2], step), o=show), 0, 0, 12, "#ff203c")
    s.metal(b, [(20, 366, 0), (25, 380), (10, 398, 0)], GOLD, up=0, down=0.6, strips=False)
    s.metal(b, prof, GOLD, up=0.1, down=0.75, deep=True)
    s.meridians(b, prof, 12, 300, 352, GOLD.dark, 50, 4, phase=15)
    for i in range(12):
        if i == 0:
            continue        # the sign hangs there
        q = s.spot(b, r(324) + 1, 324, 30 * i)
        st = star(CX, 324, 16, 8, 4, round_out=2)
        q.paint(st, (GOLD.dark, 100, 9), "#ff4d3d" if i % 2 else "#fff6cf")
    s.metal(b, [(163, 252, 0), (160, 270, 0)], GOLD, up=0.15, down=0.3, strips=False)
    s.bowl(b, 252, 163, GOLD, "#7a2c06", 14)
    # Coals: dark until the fire comes to them.
    for d, n, off, k in ((112, 11, 0, 21), (62, 6, 20, 24), (0, 1, 0, 25)):
        for i in range(n):
            az = 360 * i / n + off
            if cos(az) < -0.75:
                continue
            q = b.group(d=B(lambda f, d=d, az=az: s.at(f, d, 258 - (112 - d) * 0.07, az)[:2], step))
            q.fill(ell(0, 0, k, k * 0.6), "#4a1206")
            q.fill(ell(-1, -2, k * 0.76, k * 0.42), "#7a2a12")
            q.fill(ell(-1, -2, k * 0.76, k * 0.42), rad((0, -4), k, "#fff0a0", "#ff9a1e", "#e23a12"), o=B(lambda f: 100 * clamp(blast(f)), 4) if t.enters else 100)

    if t.enters:
        burst(t, top, (256, 240), 8, dive + 3, lambda g, i: g.fill(ell(0, 0, 5 + i % 4), SPARKS[i % 3]), power=250, up=0.75, spread_=150, dur=46, fall=0.7, stagger=0.5, seed=8, turn=0)
    fire = t.layer("fire", top, ip=dive if t.enters else 0)
    keys = [dive, *range(dive + 3, dive + 58, 4), *range(dive + 66, END, 9), END] if t.enters else 9
    tall = come(t, (0, 0.5), (dive, 0.52, "out"), (dive + 7, 0.36), (dive + 23, 1.05), (dive + 38, 0.95), (dive + 54, 1), (END, 1))
    wide = come(t, (0, 0.5), (dive, 0.56, "out"), (dive + 7, 1.12), (dive + 23, 0.94), (dive + 38, 1.03), (dive + 54, 1), (END, 1))
    apart = come(t, (0, 0), (dive, 0, "out"), (dive + 9, 40), (dive + 27, -6), (dive + 42, 0), (END, 0))

    def stands(rr, az):
        return lambda f: (rr * sin(az + yaw(f)), rr * cos(az + yaw(f)) * sin(PITCH))
    if t.plays:
        reach = act(t, (0, 0), (8, 0), (24, 1), (36, 1), (wound, 0.1), (apart_ - 4, 0.0, "out"), (apart_ + 9, 0.32), (apart_ + 30, 0), (END, 0))      # of the big one, from the middle
        near_in = act(t, (0, 1), (34, 1), (wound, 0.12), (apart_ - 4, 0.1, "out"), (apart_ + 8, 1.22), (apart_ + 24, 0.95), (apart_ + 38, 1), (END, 1))      # of the two small ones
        up_, thin = (act(t, (0, 1), (8, 0.9), (22, 1.04), (38, 1.06), (wound, a), (apart_ - 4, 0.5, "out"), (apart_ + 10, b), (apart_ + 24, 0.95), (apart_ + 38, 1), (END, 1)) for a, b in ((1.1, 1.1), (0.6, 1.02)))
        lag = act(t, (0, 0), (8, 9), (22, -24), (40, -20), (wound, 0), (apart_ - 4, 0, "out"), (apart_ + 9, 10), (apart_ + 25, -5), (apart_ + 39, 0), (END, 0))
        there = K((0, 100, "hold"), (wound + 1, 0, "hold"), (apart_ - 4, 100, "hold"), (END, 100))

        def runner(far, az, r, base, w, h, k, *look):
            """A flame that runs round the bowl: its shape is the calm one, only its place, its lean and its size are played."""
            def place(f):
                a = az + yaw(f) + chase(f)
                return r(f) * sin(a), r(f) * cos(a) * sin(PITCH) + (266 - base) * (1 if base > 266 else 0) * reach(f), cos(a)
            show = B(lambda f: 100 if (place(f)[2] < 0 if r(f) > 1 else False) == far else 0, 1)
            q = fire.group(o=there).group(pivot=(256, base), o=show, d=B(lambda f: place(f)[:2], LIVELY), r=B(lambda f: lag(f) * place(f)[2], LIVELY),
                                          s=B(lambda f: (100 * thin(f) * lerp(1, k, reach(f)), 100 * up_(f) * lerp(1, k, reach(f))), LIVELY))
            blaze(q, 256, base, w, h, *look, cycles=2, step=[f for f in range(0, END, 9) if any(show.fn(clamp(v, 0, END)) and not wound + 1 <= v < apart_ - 4 for v in range(f - 9, f + 10))])
        small = [(97 * side, lambda f: 82 * near_in(f), 266, 104, h, 1.12, lambda f: 1 + breath(f), lambda f: 1.0, lambda f, side=side: side * 8 + 4 * breath(f) / 0.03, None, FIRE, seed)
                 for side, h, seed in ((-1, 140, 0.55), (1, 148, 0.15))]
        big = (0, lambda f: 82 * reach(f), 274, 172, 232, 0.74, lambda f: 1 + breath(f), lambda f: 1.0, sway(8, 2, 0.1), None, FIRE, 0.0)
        runner(True, *big)
        for one in small:
            runner(True, *one)
        w = fire.group(pivot=(256, 268), o=K((0, 0, "hold"), (wound - 10, 100, "hold"), (apart_ + 5, 0, "hold"), (END, 0)),
                       s=B(lambda f: (100 * keyed((wound - 10, 0.5), (wound + 6, 1.12), (wound + 22, 0.94), (apart_ - 10, 1), (apart_ - 3, 1.2, "in"), (apart_ + 5, 0.9))(f),
                                      100 * keyed((wound - 10, 0.3), (wound + 14, 1.04), (wound + 26, 0.97), (apart_ - 12, 1.02), (apart_ - 5, 1.04, "in"), (apart_ + 5, 0.34))(f)), 2, wound - 10, apart_ + 5))
        whirl(w, (256, 268), 246, 96, wound - 10, apart_ + 5, 4)
        for one in small:
            runner(False, *one)
        runner(False, *big)
    for side, h, seed in ((-1, 140, 0.55), (1, 148, 0.15)) if not t.plays else ():
        blaze(fire, 256, 266, 104, h, lambda f: max(blast(f), 0.1) * (1 + breath(f)), lambda f: 0.6 + 0.4 * clamp(blast(f)), lambda f, side=side: side * (8 + apart(f)) + 4 * breath(f) / 0.03,
              stands(82, 97 * side), seed=seed, cycles=2, step=keys)
    if not t.plays:
        blaze(fire, 256, 274, 172, 232, lambda f: tall(f) * (1 + breath(f)), wide, t.live(sway(8, 2, 0.1)), seed=0.0, cycles=2, step=keys)

    l = t.layer("rim", top)
    s.lip(l, 252, 163, GOLD, 14)
    plate = s.wrap(rrect(CX - 56, 312, 112, 46, 14), 92)
    l.paint(plate, (GOLD.dark, 100, 21), (lin((200, 312), (312, 358), *GOLD.fill), 100, 9), lin((CX, 312), (CX, 358), "#e8323c", "#b81430", "#8c0f2c"))
    ls = s.wrap(text("100", FONT, 38, CX, 335, 0), 94)
    l.paint(ls, ("#6b0f1c", 100, 8), lin((210, 320), (302, 350), *[mix(q, GOLD.hi, 0.45) for q in GOLD.fill]))
    l.items += near_grip.items
    if t.enters:
        # The ball of fire: its tip trails behind it, so that it stands upright as it goes down into the bowl.
        a = 32
        path = spline((92, 214), (112, 118), (184, 62), (242, 104), (256, 262), closed=False).flat(10)
        way = (lambda f: path[min(round(((f - a) / (dive - a)) ** 1.25 * (len(path) - 1)), len(path) - 1)] if f > a else path[0])
        tip = keyed((a, -178), (a + 12, -150), (a + 22, -86), (dive - 4, -6), (dive, 0))
        ball = t.layer("ball", None, pivot=(0, 0), ip=a, op=dive + 1, d=B(way, 2, a, dive), r=B(tip, 2, a, dive),
                       s=K((a, (0, 0), "out"), (a + 14, (60, 60)), (dive, (100, 100))))
        glow(ball, (0, -40), 120, "#ff9a2a", 0.5)
        flame(ball, 0, 34, 96, 124, seed=0.3, step=[*range(a, dive, 5), dive], halo=False, cycles=9)
        for i in range(7):
            f0 = a + 7 + 4 * i
            x, y = way(f0)
            mote(t, [(x, y), (x + 2, y + 12), (x, y + 34)], f0, f0 + 26, 7 - i % 3, SPARKS[i % 3])
        t.layers.remove(l)
        t.layers.append(l)
        spark(t, 132, 268, 122, 36, parent=top, dur=40)
    elif t.plays:
        burst(t, root, (256, 150), 6, apart_ - 2, lambda g, i: g.fill(ell(0, 0, 7 + i % 3), SPARKS[i % 3]), power=190, up=0.8, spread_=190, dur=42, fall=0.35, stagger=0.4, seed=8, turn=0)
        spark(t, 122, 266, 134, 36, parent=root, dur=40)
    else:
        for i in range(3):
            mote(t, [(206 + 52 * i, 110 - 24 * (i % 2)), (214 + 48 * i, 70), (204 + 54 * i, 34)], 14 + 50 * i, 66 + 50 * i, 5.5, SPARKS[i], parent=root)
        spark(t, 122, 266, 30, 36, parent=root, dur=40)
        spark(t, 330, 312, 118, 34, parent=root, dur=40)


@trophy("streak_365", fit=(1.0, (256, 486)), acts=True, plays=True)
def year(t):
    """A sun is kindled, its rings and its stand grow out of it; the Earth runs its year round it, lights a bead for
    every month, and the sun shows its number. Touched, there is an eclipse: a dark moon comes out from behind the sun, goes round
    and covers it, the corona blazes, a diamond of light breaks out at the edge, and the moon goes on its way."""
    c = (256, 218)
    R, Q = 160, 196         # the upright ring, the orbit that lies slanted outside of it
    go, done = 46, 104      # the Earth sets off; the year is round
    yaw = add(come(t, (0, -330, "go"), (54, 10), (78, -3), (96, 0), (END, 0)), t.live(sway(14)))
    step = Glide([*range(0, 55, 3), 60, 68, 78, 88, 100, 114, 130, 146, 163], yaw, 54) if t.enters else swing()
    s = Turned(yaw, foot=476, step=step)
    born = come(t, (0, 0.0, "out"), (16, 1.08), (26, 0.97), (36, 1), (done - 3, 1, "out"), (done + 7, 1.12), (done + 22, 0.97), (done + 36, 1), (END, 1))
    beat = add(born, t.live(lambda f: 0.016 * math.sin(TAU * 2 * f / END)))
    first, last_ = 56, 86           # the moon has covered the sun; the first light comes back
    if t.plays:
        yaw = add(yaw, act(t, (0, 0), (30, 10), (first + 8, -9), (last_ + 4, -11, "out"), (last_ + 20, 9), (last_ + 42, 0), (END, 0)))
        step = paces(yaw, 144, 9)
        s = Turned(yaw, foot=476, step=step)
        dark = act(t, (0, 0), (first - 14, 0), (first + 5, 1), (last_ - 2, 1), (last_ + 14, 0), (END, 0))
    opens = come(t, (0, 0.0), (9, 0.0, "out"), (34, 1.05), (46, 0.985), (58, 1), (END, 1))
    wide = come(t, (0, 0.0), (15, 0.0, "out"), (40, 1.05), (52, 0.985), (64, 1), (END, 1))
    stands = come(t, (0, 0.0), (24, 0.0, "out"), (42, 1.06), (52, 0.98), (62, 1), (END, 1))
    day = add(come(t, (0, 128), (go, 128, "soft"), (done, 488), (END, 488)), t.live(sway(7, 1, 0.3)))

    # The orbit: its right end is raised by `up`, its near side lowered by `dip`.
    up, dip = 19, 8
    e1, e2 = (cos(up), -sin(up), 0.0), (sin(up) * sin(dip), cos(up) * sin(dip), cos(dip))

    def beyond(k, r):
        """While a ring is still smaller than the sun it is inside of it, out of sight."""
        return B(lambda f: 100 if k(f) * r > 72 else 0, 1)

    def lies(f, a, k=1.0):
        """A point of the orbit on the screen, and how near it is."""
        p = [Q * k * (cos(a) * u + sin(a) * v) for u, v in zip(e1, e2)]
        x, y, z = s.seen(f, p)
        return c[0] + x, c[1] + y, z / Q

    def orbit(name, near):
        g = t.layer(name, None, o=beyond(wide, Q))

        def half(f):
            a, b = s.seen(f, e1)[2], s.seen(f, e2)[2]
            mid = math.degrees(math.atan2(b, a)) + (0 if near else 180)
            k = max(wide(f), 0.02)
            return arc(0, 0, 1, 1, mid - 90, mid + 90, 4).map(lambda u, v: tuple(q + w for q, w in zip(c, s.seen(f, [Q * k * (u * p + v * r) for p, r in zip(e1, e2)])[:2])))
        p = Morph(half, step)
        g.stroke(p, PLAT.dark, 30, cap=1)
        g.stroke(p, lin((60, 120), (452, 320), *PLAT.fill), 15, cap=1)
        g.stroke(p.move(-1, -4), PLAT.hi, 3.6, o=85, cap=1)
        for i in range(12):
            a = 30 * i + 143
            show = B(lambda f, a=a: 100 if (lies(f, a)[2] > 0) == near and wide(f) > 0.5 else 0, 1)
            if not any(show.fn(f) for f in range(END + 1)):
                continue
            h = g.group(d=B(frozen(lambda f, a=a: lies(f, a, wide(f))[:2], lambda f, show=show: show.fn(f) > 0), step), o=show)
            h.fill(ell(0, 0, 10.5), PLAT.dark)
            if t.enters:
                # The month is over when the Earth has gone by.
                at = next(f for f in range(go, done + 1) if day(f) >= a)
                h.fill(ell(0, 0, 6.6), "#4454c4")
                h.fill(ell(0, 0, 6.6), rad((-2, -2), 9, "#ffffff", "#a8f2ff", "#5fc4ff"), o=K((0, 0), (at, 0), (at + 6, 100), (END, 100)))
                h.group(s=K((0, (30, 30)), (at, (30, 30), "out"), (at + 9, (100, 100)), (at + 26, (40, 40)), (END, (40, 40)))).fill(
                    spark_path(24, 0.2), "#ffffff", o=K((0, 0), (at, 0, "out"), (at + 7, 95), (at + 26, 0), (END, 0)))
            else:
                h.fill(ell(0, 0, 6.6), rad((-2, -2), 9, "#ffffff", "#a8f2ff", "#5fc4ff"))

    turns = lambda f: 360 * (f - (END if t.enters else 0)) / END + 40

    def earth(name, near):
        show = B(lambda f: 100 if (lies(f, day(f))[2] > 0) == near and wide(f) * Q > 72 else 0, 1)
        if not any(show.fn(f) for f in range(END + 1)):
            return
        beats = [*range(15, done + 12, 2), *range(done + 14, END, 9), END] if t.enters else 9
        g = t.layer(name, None, pivot=(0, 0), d=B(lambda f: lies(f, day(f), wide(f))[:2], beats), o=show, ip=15 if t.enters else 0,
                    s=B(lambda f: (100 * wide(f) * (1.08 + 0.2 * lies(f, day(f))[2]),) * 2, beats))
        ball, size = ell(0, 0, 32), (lambda y: math.sqrt(max(31.0 ** 2 - y * y, 60.0)))
        g.stroke(ball, "#12307a", 15)
        g.fill(ball, rad((-10, -12), 50, (0, "#c4f1ff"), (0.35, "#43b1ff"), (1, "#1546b8")))
        # Its day is one round of the loop: the lands go by.
        for az, p in ((0, spline((-15, -12), (-4, -23), (10, -18), (6, -6), (12, 4), (2, 18), (-7, 6))), (118, spline((-20, -16), (0, -24), (18, -14), (14, 0), (2, -2), (-8, 6), (-18, -4))),
                      (150, spline((-9, 12), (3, 8), (9, 15), (0, 22))), (236, spline((-10, -20), (6, -16), (4, -2), (10, 8), (0, 20), (-8, 4)))):
            e = Turned(lambda f, az=az: (az + turns(f) + 180) % 360 - 180, cx=0, foot=0, step=12)
            g.fill(e.wrap(p, size), "#4fd07a", o=B(lambda f, e=e: 100 * clamp(cos(e.yaw(f)) * 3 + 0.9), 4))
        g.fill(ball, rad((-6, -8), 40, (0, "#0c2470", 0), (0.62, "#0c2470", 0), (1, "#0c2470", 0.55)))
        g.stroke(arc(0, 0, 25, 25, 190, 258, 3), "#ffffff", 5, o=90)

    shadow_of(t, 486, 124, height=lambda f: -170 * (1 - stands(f)))
    halo(t, c, 215, "#4fa8ff", 0.6, lambda f: beat(f) ** 2)
    orbit("orbit far", False)
    earth("earth far", False)
    base = t.layer("stand", None, pivot=(256, 380), s=B(lambda f: (100 * (0.3 + 0.7 * stands(f)) if stands(f) > 0.01 else 0, 100 * max(stands(f), 0)), 3))
    foot_ = [(86, 446, 0), (96, 470, 0)]
    s.metal(base, foot_, PLAT, up=0, down=0.35, strips=False)
    base.paint(s.ring(86, 446), lin((170, 430), (342, 462), *PLAT.fill[::-1]), (lin((170, 446), (342, 446), *PLAT.line), 100, 5))
    base.stroke(s.half(81, 446, True, 20, 160), PLAT.hi, 3, o=80)
    for i in range(8):
        q = s.spot(base, 92, 477, 45 * i)
        jewel(q, CX, 477, 7, "#38c8ff", PLAT)
    s.metal(base, [(13, 378, 0), (26, 398), (13, 418), (48, 446, 0)], PLAT, up=0, down=0.2)
    s.meridians(base, [(13, 378, 0), (26, 398), (13, 418), (48, 446, 0)], 8, 420, 442, PLAT.dark, 60, 3.4)

    # The upright ring turns about its two pins.
    m = Turned(lambda f: yaw(f) + 24, foot=476, step=step)

    def meridian(name, front):
        g = t.layer(name, None, o=beyond(opens, R))
        for side in (1, -1):
            near = (lambda f, side=side: (sin(m.yaw(f)) < 0) == (side > 0))
            show = B(lambda f, near=near: 100 if near(f) == front else 0, 1)
            if not any(show.fn(f) for f in range(END + 1)):
                continue

            def way(f, side=side):
                k = R * max(opens(f), 0.02)
                return arc(0, 0, 1, 1, -90, 90, 4).map(lambda u, v: tuple(q + w for q, w in zip(c, m.seen(f, (side * u * k, v * k / cos(PITCH), 0))[:2])))
            p = Morph(frozen(way, lambda f, show=show: show.fn(f) > 0), step)
            h = g.group(o=show)
            h.stroke(p, PLAT.dark, 31, cap=1)
            h.stroke(p, lin((100, 60), (412, 380), *PLAT.fill), 16, cap=1)
            h.stroke(p.move(-1, -2), lin((100, 60), (380, 360), (0, "#ffffff", 1), (0.7, "#ffffff", 0.15)), 4, cap=1)
    meridian("meridian far", False)

    # Seven long tongues: a seventh of a turn looks the same again, so the loop closes.
    whirl = add(come(t, (0, -150, "out"), (70, 0), (END, 0)), lambda f: 360 / 7 * (f - (END if t.enters else 0)) / END)
    blazes = beat
    if t.plays:
        # In the dark the corona stands far out, and goes round faster.
        whirl = add(whirl, keyed((0, 0), (first - 16, 0), (last_ + 30, 360 / 7 * 2), (END, 360 / 7 * 2)))
        blazes = (lambda f: beat(f) * (act(t, (0, 1), (8, 0.92), (first - 14, 1), (first + 8, 1.3), (first + 18, 1.23), (last_ - 4, 1.3), (last_ + 16, 0.95), (last_ + 32, 1.02), (last_ + 46, 1), (END, 1))(f)))
        far_light = t.layer("far light", None, pivot=c, o=B(lambda f: 100 * dark(f), 3), s=B(lambda f: (100 + 5 * math.sin(0.4 * f),) * 2, 3))
        glow(far_light, c, 232, "#c8f0ff", 0.8)
        moon = keyed((0, 180), (first, 353), (last_, 369), (150, 540), (END, 540))
        orb = 122

        def moon_at(f):
            """Where it is, its size, and whether it is in front."""
            a = moon(f)
            return c[0] + orb * sin(a), c[1] + 26 * sin(a) + 9 * cos(a) - 9 * smooth(cos(a)), 60 * (1 + 0.27 * cos(a)), cos(a)

        def moon_(near):
            m = t.layer("moon near" if near else "moon far", None, pivot=(0, 0), ip=0, op=152, d=B(lambda f: moon_at(f)[:2], 2), s=B(lambda f: (moon_at(f)[2],) * 2, 2),
                        o=B(lambda f: 100 if (moon_at(f)[3] >= 0) == near and 2 < f < 148 else 0, 1), r=K((0, -30), (150, 40), (END, 40)))
            ball = ell(0, 0, 100)
            if near:
                # Light from behind it: a thin ring, all the way round while it is before the sun.
                m.group(o=B(lambda f: 100 * dark(f), 3)).stroke(ball, "#e8fbff", 22)
            m.stroke(ball, "#0a1030", 14)
            m.fill(ball, rad((0, 0), 100, (0, "#1c2556"), (0.7, "#232d66"), (1, "#3a4a92")))
            for x, y, k in ((-34, -30, 24), (36, 8, 30), (-20, 42, 17), (24, -56, 13), (-66, 18, 11)):
                m.fill(ell(x, y, k), "#151c46")
                m.stroke(arc(x, y, k - 2, k - 2, 20, 150, 3), "#5566b4", 4, o=80)
            # The side that looks at the sun is bright.
            day_ = m.group(r=B(lambda f: (0 if moon(f) < 360 else 180), 1), o=B(lambda f: 100 * abs(sin(moon(f))) ** 0.6 * (1 - dark(f)), 3))
            day_.fill(Path([(0, -100, 0, -100, 56, -100), (100, 0, 100, -56, 100, 56), (0, 100, 56, 100, 0, 100), (52, 0, 52, 56, 52, -56)]), lin((40, 0), (100, 0), (0, "#8fd4ff", 0.55), (1, "#f0fcff", 0.95)))
        moon_(False)
    sun = t.layer("sun", None, pivot=c, r=B(whirl, 3) if t.enters or t.plays else K((0, 0, "lin"), (END, 360 / 7)), s=B(lambda f: (100 * blazes(f),) * 2, 3))

    def corona(f, k=1.0, ph=0.0, n=14):
        pts = []
        for i in range(n * 2):
            a, tongue = TAU * i / (n * 2), i % 2 == 0
            far = 116 if i % 4 == 0 else 99
            r = (far + 4 * math.sin(TAU * 2 * f / END + i % 4 * 1.6 + ph) if tongue else 77) * k
            a += 0.10 if tongue else 0
            pts.append((c[0] + r * math.cos(a), c[1] + r * math.sin(a), 5 if tongue else 9))
        return poly(*pts)
    p = Morph(corona, 15)
    sun.stroke(p, BLUE_FIRE[0], 16)
    sun.fill(p, rad(c, 112, (0.45, "#8be4ff"), (0.75, "#4f9dff"), (1, "#3f63ff")))
    sun.fill(Morph(lambda f: corona(f, 0.83, 1.4), 18), rad(c, 92, (0.5, "#ffffff"), (1, "#a6ecff")), o=70)
    for i in range(7):
        a = i * TAU / 7
        jewel(sun, 256 + 92 * math.cos(a + 0.1), 218 + 92 * math.sin(a + 0.1), 8, "#61e5ff", PLAT)
    heart = t.layer("heart", None, pivot=c, s=B(lambda f: (100 * (1 + 1.1 * (beat(f) - 1)) if beat(f) > 0.1 else 0,) * 2, 3))
    k = ell(*c, 64)
    heart.stroke(k, "#3f7bff", 8, o=70)
    heart.fill(k, rad((240, 198), 88, (0, "#ffffff"), (0.45, "#dcf8ff"), (0.85, "#8ed8ff"), (1, "#69bcff")))
    # The number lies on the ball and goes round with it.
    number = heart.group(pivot=(256, 219), s=K((0, (0, 0)), (done, (0, 0), "out"), (done + 10, (120, 120)), (done + 22, (95, 95)), (done + 33, (100, 100)), (END, (100, 100))) if t.enters else (100, 100))
    reach = (lambda y: math.sqrt(max(64.0 ** 2 - (y - 218) ** 2, 900.0)))
    number.fill(s.wrap(text("365", FONT, 53, 255, 219, -2), reach, step=Glide([done, 114, 130, 146, 163], yaw, 54) if t.enters else step), "#2034b5")
    if t.plays:
        moon_(True)
    meridian("meridian near", True)
    pins = t.layer("pins", None, pivot=c, o=beyond(opens, R), s=B(lambda f: (100 * max(opens(f), 0),) * 2, 3))
    for y in (56, 380):
        cap = ell(256, y, 16)
        pins.stroke(cap, PLAT.dark, 14)
        body(pins, cap, PLAT, w=5, edge=3)
    orbit("orbit near", True)
    earth("earth near", True)
    if t.enters:
        spark(t, 148, 106, 128, 38, dur=44)
    elif t.plays:
        spark(t, c[0] + 62, c[1] + 22, first - 8, 34, dur=22, drift=(4, 4), tint="#bfeaff")
        spark(t, c[0] - 66, c[1] - 14, last_ - 4, 78, dur=34, drift=(-6, -2), tint="#bfeaff")
        spark(t, 196, 446, 134, 32, dur=40)
    else:
        spark(t, 148, 106, 30, 38, dur=44)
        spark(t, 196, 446, 112, 32, dur=40)
