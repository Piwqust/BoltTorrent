"""Uploaded in all: 100 GB, 1 TB, 10 TB. Higher each time: a balloon that is lit from inside, a rocket with somebody at
the wheel, a planet whose great storm is an eye and whose moon plays with its ring."""
from space import *  # noqa: F403
from art import trophy
from art.air import Beat, Flex, blinks, bolts, eyes, mouth_of, trail
from art.flames import LIVELY


def cloud(t, x, y, k, d=None, squash=None, colour="#dfe9f7", parent=None, o=100, grow=None):
    """A small cloud; d(f) is where it has drifted to, squash(f) how far it is sat upon, grow(f) how much nearer it is."""
    squash, grow = squash or (lambda f: 0.0), grow or (lambda f: 1.0)
    l = t.layer("cloud", parent, pivot=(x, y + 18), d=B(d or (lambda f: (0.0, 0.0)), 4), o=o,
                s=B(lambda f: (100 * k * grow(f) * (1 + squash(f)), 100 * k * grow(f) / (1 + squash(f))), 3))
    p = spline((x - 62, y + 18, 0), (x - 70, y - 2), (x - 46, y - 18), (x - 28, y - 40), (x + 6, y - 44), (x + 28, y - 22),
               (x + 56, y - 22), (x + 70, y + 2), (x + 60, y + 18, 0))
    l.stroke(p, tone(colour, -0.32, 2.4), 9 / k)
    l.fill(p, lin((x, y - 44), (x, y + 18), "#ffffff", colour, tone(colour, -0.1, 1.6)))
    l.stroke(spline((x - 34, y - 12), (x - 18, y - 30), (x + 4, y - 33), closed=False), "#ffffff", 5, o=95)
    l.stroke(spline((x - 48, y + 9), (x - 8, y + 5), (x + 44, y + 9), closed=False), tone(colour, -0.1, 1.8), 4, o=70)
    return l


# ---- 100 GB ------------------------------------------------------------------------------------------

ENVELOPE = ((0, 32), (84, 53), (138, 112), (145, 184), (100, 266), (38, 328))


@trophy("up_100g", fit=(0.985, (256, 256)), acts=True, plays=2)
def balloon(t):
    """A balloon comes floating out of the distance, the burner roars and lights it up from inside, and it hangs
    there and slowly turns. Touched, it is off for a jump: a cloud hurries in under the basket, and the balloon bounces on it as
    on a trampoline, three times and each time lower. Or a fat gull comes down on its crown: the balloon sinks under it, the gull
    looks at us, makes itself comfortable with one more hop, and when it flies off the balloon shoots up after it."""
    neck, tilt = 328, 15
    hits = (42, 76, 101)
    # Everything on it is there six times round, so a sixth of a turn closes the loop.
    yaw = add(come(t, (0, -230, "go"), (112, 0), (END, 0)), lambda f: 60 * (f - (END if t.enters else 0)) / END)
    keys = Glide([*range(0, 60, 6), 60, 68, 78, 90, 104, 120, 136, 152, 166], yaw, 60) if t.enters else 12
    s = Turned(yaw, lambda f: PITCH, foot=neck, step=keys)
    dip = math.sin(math.radians(tilt))

    def at(f, r, y, az):
        a = az + yaw(f)
        return CX + r * sin(a), y + r * cos(a) * dip, cos(a)
    far = come(t, (0, 0.0, "out"), (44, 0.84), (66, 1), (END, 1))
    lift = come(t, (0, 176, "out"), (44, 20), (58, 24), (80, -13), (102, 6), (122, 0), (END, 0))
    side = come(t, (0, 70, "out"), (44, -14), (74, 6), (100, 0), (END, 0))
    bob, lull = t.live(sway(5, 1, 0.25)), t.live(sway(1.2))
    a, b, e = hits
    sat = (lambda f: 0.0)
    if t.plays:
        # It is a little farther away while it jumps, or there would be no room over it.
        far = act(t, (0, 1), (5, 1.015), (26, 0.83), (e + 4, 0.83), (e + 42, 1), (END, 1))
        lift = act(t, (0, 0), (6, 8), (25, -44, "in"), (a, 0, "out"), (a + 5, 21), (a + 10, 0, "out"), (a + 23, -50, "in"), (b, 0, "out"), (b + 4, 15), (b + 8, 0, "out"), (b + 17, -26, "in"),
                   (e, 0, "out"), (e + 5, 9), (e + 17, -11), (e + 40, 2), (e + 54, 0), (END, 0))
        side = act(t, (0, 0), (25, -6), (a, 0), (a + 22, 12), (b, 2), (b + 16, -8), (e, 0), (END, 0))
        sat = act(t, (0, 0), (a - 1, 0, "out"), (a + 5, 0.30), (a + 13, -0.13), (a + 22, 0.05), (b - 1, 0, "out"), (b + 4, 0.22), (b + 11, -0.09), (b + 19, 0.03), (e - 1, 0, "out"), (e + 5, 0.13), (e + 14, -0.05), (e + 24, 0), (END, 0))
        soft = act(t, (0, 0), (8, 0.03), (24, -0.02), (a - 2, -0.045, "out"), (a + 6, 0.085), (a + 16, -0.05), (a + 26, 0), (b - 2, -0.03, "out"), (b + 5, 0.06), (b + 14, -0.035), (e - 2, 0, "out"), (e + 6, 0.035), (e + 18, -0.012), (e + 32, 0), (END, 0))
    sits, hops, again_, flies = 34, 62, 78, 98
    if t.again:
        # It gives way before the guest who comes from above, and there is room for him over it.
        far = anew(t, (0, 1), (6, 1.01), (sits - 2, 0.82), (flies, 0.82), (flies + 20, 0.96), (flies + 40, 1.01), (flies + 54, 1), (END, 1))
        lift = anew(t, (0, 0), (7, -5), (sits - 2, 34, "out"), (sits + 6, 74), (sits + 16, 52), (sits + 25, 63), (hops - 3, 66, "out"), (hops + 8, 68, "io"), (again_, 68, "out"), (again_ + 6, 84), (again_ + 13, 62), (flies - 5, 74), (flies, 80, "out"),
                    (flies + 14, -12), (flies + 28, 7), (flies + 42, -2), (flies + 56, 0), (END, 0))
        side = anew(t, (0, 0), (sits - 2, -4, "out"), (sits + 8, -11), (54, -5), (again_, -4, "out"), (again_ + 8, -10), (flies, -3, "out"), (flies + 14, 10), (flies + 32, -5), (flies + 50, 0), (END, 0))
        soft = anew(t, (0, 0), (sits - 1, -0.015, "out"), (sits + 6, 0.13), (sits + 15, -0.02), (sits + 24, 0.05), (hops - 4, 0.09, "out"), (hops + 6, -0.03), (again_, 0.01, "out"), (again_ + 6, 0.12), (again_ + 14, 0.02), (flies - 5, 0.10), (flies, 0.11, "out"),
                    (flies + 9, -0.09), (flies + 22, 0.04), (flies + 36, -0.015), (flies + 50, 0), (END, 0))
    acts_ = t.plays or t.again
    root = pose(t, "float", None, (CX, 250), d=lambda f: (side(f), lift(f) + bob(f)), k=far, r=lambda f: -0.16 * side(f) + lull(f), squash=soft if acts_ else None, step=3 if t.enters else [*range(0, 157, 2), *range(160, END, 5)] if acts_ else swing())
    puff = [come(t, (0, 0), (a, 0, "out"), (a + 18, 1.08), (a + 30, 1), (END, 1)) for a in (4, 10)]
    cloud(t, 82, 226, 0.78, lambda f: (come(t, (0, 60), (70, 0), (END, 0))(f) + t.live(sway(9))(f), 0), grow=puff[1])
    # The basket hangs from the bag and swings after it.
    loose = trail(lambda f: side(f) * 1.2, 0.02, 0.05, 1.0, 40) if t.enters else (lambda f: 0.0)
    lag = t.live(sway(1.6, 1, -0.12))
    if t.plays:
        lag = add(lag, lambda f: ring(f, a, 7, 30, 0.05) - ring(f, b, 5, 28, 0.05))
    if t.again:
        lag = add(lag, lambda f: (ring(f, sits, 8, 30, 0.05) - ring(f, again_, 6, 28, 0.06) + ring(f, flies + 6, 9, 30, 0.06)) * (1 - smooth((f - 150) / 24)))
    hang = B(lambda f: 0.62 * loose(f) + lag(f), 3 if t.enters else LIVELY if acts_ else swing())
    behind = t.layer("basket", root, pivot=(CX, neck), r=hang)
    roar = come(t, (0, 0.6), (50, 0.6, "out"), (60, 2.1), (76, 1.9), (94, 0.9), (112, 1), (END, 1))
    if t.plays:
        roar = act(t, (0, 1), (6, 1), (12, 1.7), (22, 1.0), (e + 8, 1.0, "out"), (e + 18, 1.8), (e + 34, 1.5), (e + 48, 1), (END, 1))
    if t.again:
        # Full fire under the weight.
        roar = anew(t, (0, 1), (sits, 1), (sits + 12, 1.9), (hops - 4, 1.35), (again_ + 4, 1.4), (again_ + 14, 2.0), (flies, 1.7), (flies + 22, 1), (END, 1))
    wicker, sack = enamel("#a9672f"), enamel("#d9a45a")
    dry = Turned(yaw, lambda f: tilt, foot=392, step=keys)

    def rig(g, near):
        """Six ropes and six sandbags: the half of them behind the basket, or the half in front."""
        for i in range(6):
            shows = B(lambda f, a=60 * i: 100 if (cos(a + yaw(f)) > 0) == near else 0, 1)
            if not any(shows.fn(f) for f in range(END + 1)):
                continue
            h = g.group(o=shows)
            line = Morph(frozen(lambda f, a=60 * i: poly(at(f, 33, neck + 14, a)[:2], at(f, 47, 390, a)[:2], closed=False), lambda f, o=shows: o.fn(f) > 0), keys)
            h.stroke(line, "#5b2a0c", 8)
            h.stroke(line, "#e2a76c", 3)

            def bag_at(f, a=60 * i + 30):
                x, y, z = at(f, 53, 408, a)
                return x - CX, y - 408, z
            shows = B(lambda f, at_=bag_at: 100 if (at_(f)[2] > 0) == near else 0, 1)
            held = frozen(bag_at, lambda f, o=shows: o.fn(f) > 0)
            b = g.group(pivot=(CX, 408), d=B(lambda f, h=held: h(f)[:2], keys), s=B(lambda f, h=held: (round(88 + 12 * abs(h(f)[2])), 100), keys), o=shows)
            b.stroke(poly((CX, 400), (CX, 418), closed=False), "#5b2a0c", 5)
            body(b, spline((CX, 412), (CX + 11, 425), (CX + 10, 441), (CX, 445), (CX - 10, 441), (CX - 11, 425)), sack, w=6, edge=3)
    rig(behind, False)
    dry.bowl(behind, 392, 50, BRONZE, "#5a2408", 10)
    dry.metal(behind, [(15, 368, 0), (19, 390, 0)], SILVER, up=0, down=0.2, strips=False, dark=11)
    behind.paint(dry.ring(15, 368), "#33405c", (SILVER.hi, 90, 3))
    jet = behind.group(pivot=(CX, 370), s=B(lambda f: (100 * roar(f) ** 0.45, 100 * roar(f)), 3 if t.enters else LIVELY if acts_ else 60))
    flame(jet, CX, 370, 30, 46, seed=0.2, line=5, halo=False, cycles=4, step=5)
    basket = [(48, 394, 0), (47, 420), (40, 456, 0)]
    dry.metal(behind, basket, wicker, up=0.2, down=0.45, strips=False)
    for y in (418, 437):
        r = radius(basket)(y) + 1
        behind.stroke(dry.half(r, y), wicker.dark, 4, o=65)
        behind.stroke(dry.half(r, y + 3.5), wicker.hi, 2.4, o=45)
    dry.meridians(behind, basket, 12, 398, 454, wicker.dark, 66, 4)
    dry.lip(behind, 392, 50, BRONZE, 10)
    rig(behind, True)

    # ---- the bag
    env = t.layer("envelope", root)
    side_ = spline(*[(r, y, *([0] if i == 5 else [])) for i, (r, y) in enumerate(ENVELOPE)], closed=False).pts
    side_ = [(*side_[0][:4], 44, 32), *side_[1:]]        # the crown is round, not pointed

    def meridian(f, a):
        a = clamp((a + yaw(f) + 180) % 360 - 180, -90, 90)
        u, v = sin(a), cos(a) * dip
        return [tuple(q for i in (0, 2, 4) for q in (CX + p[i] * u, p[i + 1] + p[i] * v)) for p in side_]

    def strip(f, a0, a1):
        left, right = meridian(f, a0), Path(meridian(f, a1), False).reverse().pts
        return Path([(*left[0][:2], *right[-1][2:4], *left[0][4:]), *left[1:], *right[:-1]])

    def edge(a):
        return [tuple(q for i in (0, 2, 4) for q in (CX + p[i] * a, p[i + 1])) for p in side_]
    whole = join(Path(edge(1), False), arc(CX, neck, 38, 38 * dip, 0, 180, 4), Path(edge(-1), False).reverse())
    env.stroke(whole, "#5a1f0a", 17)
    env = t.layer("cloth", root).clip(whole)
    cream, red = "#fff3c9", "#fc4635"
    env.fill(whole, lin((110, 80), (402, 260), tone(cream, 0.03), cream, tone(cream, -0.13, 1.1, -8)))

    def seen(a, wide=15):
        return lambda f: abs((a + yaw(f) + 180) % 360 - 180) < 90 + wide
    for i in range(6):
        on = seen(60 * i)
        if any(on(f) for f in range(END + 1)):
            m = Morph(frozen(lambda f, a=60 * i: strip(f, a - 15, a + 15), on), keys)
            env.group(o=B(lambda f, on=on: 100 if on(f) else 0, 1)).paint(m, lin((110, 80), (402, 260), tone(red, 0.06), red, tone(red, -0.13, 1.1, -8)), ("#8a3a12", 55, 3))
    # The apron hangs in six swags round the widest place, a stone at the lowest point of each.
    reach, teal = radius([(r, y - r * sin(PITCH)) for r, y in ENVELOPE]), enamel("#108ab2")

    def swag(f, k, top=False):
        c = 60 * k
        pts = [(c - 30, 196), (c - 15, 219), (c, 228), (c + 15, 219), (c + 30, 196)]
        a = [clamp((c + yaw(f) + 180) % 360 - 180 + p[0] - c, -90, 90) for p in pts]
        low = [(CX + reach(p[1]) * sin(q), p[1] + reach(p[1]) * cos(q) * dip) for p, q in zip(pts, a)]
        high = [(CX + reach(176) * sin(q), 176 + reach(176) * cos(q) * dip) for q in (a[4], a[2], a[0])]
        return spline((*low[0], 0), *low[1:4], (*low[4], 0), (*high[0], 0), high[1], (*high[2], 0))
    for k in range(6):
        on = seen(60 * k, 30)
        if any(on(f) for f in range(END + 1)):
            m = Morph(frozen(lambda f, k=k: swag(f, k), on), keys)
            env.group(o=B(lambda f, on=on: 100 if on(f) else 0, 1)).paint(m, (teal.dark, 100, 7), lin((112, 176), (400, 240), *teal.fill))
    hem = arc(CX, 178, reach(178), reach(178) * dip, 0, 180, 6)
    env.stroke(hem, "#8a5a10", 11, cap=1)
    env.stroke(hem, "#ffd465", 6.5, cap=1)
    for k in range(6):
        def gem_at(f, a=60 * k):
            x, y, z = at(f, reach(222), 222, a)
            return round(x - CX, 1), round(y - 260, 1), z
        held = frozen(gem_at, lambda f, g=gem_at: g(f)[2] > 0.2)
        jewel(env.group(pivot=(CX, 260), d=B(lambda f, h=held: h(f)[:2], keys), s=B(lambda f, h=held: (round(100 * max(h(f)[2], 0.05)), 100), keys),
                        o=B(lambda f, g=gem_at: 100 if g(f)[2] > 0.2 else 0, 1)), CX, 260, 11, "#ff6539")
    # The fire seen through the cloth, light and shade.
    env.fill(whole, rad((CX, neck), 270, (0, "#fff6b0", 0.95), (0.35, "#ffb52e", 0.62), (1, "#ff7a1e", 0)), o=B(lambda f: 12 + 5 * t.live(sway(1, 2))(f) + 72 * clamp((roar(f) - 1) / 1.1), 4 if t.enters else LIVELY if acts_ else 9))
    env.fill(whole, lin((120, 60), (400, 300), (0, "#ffffff", 0.42), (0.35, "#ffffff", 0), (0.55, "#7a2408", 0), (1, "#5a1406", 0.6)))
    env.fill(ell(190, 112, 28, 46, 28), rad((190, 112), 46, (0, "#ffffff", 0.95), (0.5, "#ffffff", 0.5), (1, "#ffffff", 0)))
    env = t.layer("line", root)
    env.stroke(whole, lin((110, 40), (400, 330), "#8f3812", "#6a240b", "#4c1606"), 8)
    collar = Turned(yaw, lambda f: tilt, foot=neck, step=keys)
    collar.metal(env, [(39, neck, 0), (31, neck + 20, 0)], BRONZE, up=0.1, down=0.4, strips=False)
    env.stroke(arc(CX, neck, 39, 39 * dip, 10, 170, 4), BRONZE.hi, 3.4, o=90)
    slide = (lambda f: (0.0, 0.0))
    if t.plays:
        over, under = act(t, (0, 0), (8, 12), (33, -166), (a, -158), (e + 6, -158), (e + 40, 6), (e + 54, 0), (END, 0)), act(t, (0, 0), (8, 0), (32, 30), (e + 6, 30), (e + 36, 0), (END, 0))
        slide = (lambda f: (over(f), under(f) + 24 * max(sat(f), 0)))
    cloud(t, 414, 438, 1.0, lambda f: (come(t, (0, -70), (70, 0), (END, 0))(f) + t.live(sway(-8))(f) + slide(f)[0], slide(f)[1]), squash=sat if t.plays else None, grow=puff[0])
    if t.enters:
        spark(t, 168, 84, 120, 40, parent=root, dur=40)
    elif t.plays:
        spark(t, 176, 78, 134, 38, parent=root, dur=40)
    elif t.again:
        def crown(f):
            """Where the top of the balloon is on the canvas."""
            a = -0.16 * side(f) + lull(f)
            v = -219 * far(f) / (1 + soft(f))
            return 256 + side(f) - v * sin(a), 250 + lift(f) + bob(f) + v * cos(a)
        gull(t, crown, sits, hops, again_, flies)
        spark(t, 176, 78, 136, 38, parent=root, dur=38)
    else:
        spark(t, 176, 78, 24, 38, parent=root, dur=40)
        spark(t, 352, 214, 112, 36, parent=root, dur=40)


def gull(t, crown, sits, hops, again_, flies):
    """The guest of the balloon: a fat white bird. It comes from far on the right, sits on the crown, and is gone on the left."""
    gone, plume = flies + 44, Mat(["#33416f", "#4d5d8f", "#33416f"], ["#ffffff", "#eef3ff", "#bccaea"], "#ffffff", "#8b9cc8")
    grey = Mat(["#33416f"] * 3, ["#c3d0ec", "#92a5d0", "#6478ae"], "#eef3ff", "#4a5c92")
    off = crown(flies)

    def at(f):
        if f < sits:
            k = f / sits
            x, y = crown(sits)
            return lerp(478, x, 1 - (1 - k) ** 1.5), lerp(92, y, smooth(k)) - 44 * math.sin(math.pi * k) * k * 0.9 + 14 * (1 - k) * math.sin(0.5 * f)
        if f <= flies:
            x, y = crown(f)
            k = clamp((f - hops) / (again_ - hops))
            return x, y + 3 - 16 * 4 * k * (1 - k)
        k = (f - flies) / (gone - flies)
        return lerp(off[0], 34, k ** 0.72), lerp(off[1], 96, k) - 30 * math.sin(math.pi * k ** 0.8)
    big = keyed((0, 0.0, "out"), (5, 0.34), (sits - 6, 0.80), (sits, 0.83), (flies, 0.83), (gone - 8, 0.40, "in"), (gone, 0), (END, 0))
    bend = keyed((0, 0), (sits, -0.04, "out"), (sits + 5, 0.20), (sits + 13, -0.05), (sits + 21, 0.03), (hops - 6, 0.03), (hops - 1, 0.17, "out"), (hops + 5, -0.10), (again_ - 1, -0.06, "out"), (again_ + 5, 0.20), (again_ + 14, -0.03), (again_ + 20, 0.02), (flies - 4, 0.18, "out"), (flies + 5, -0.10), (flies + 16, 0), (END, 0))
    air = (lambda f: f < sits or f > flies)
    fly = lambda f: 1 - during(f, sits - 2, flies + 2, 6)

    def beat(f):
        """How far the wings are up, degrees: they beat in the air, spread for the hop, and are folded on the balloon."""
        jump = during(f, hops - 3, again_ + 5, 5)
        return fly(f) * (-14 + 46 * math.sin(0.62 * f)) + (1 - fly(f)) * (lerp(38, -6 + 24 * math.sin(0.62 * f), jump))
    l = t.layer("gull", None, pivot=(0, 0), op=gone, d=B(at, 2, 0, gone), s=B(lambda f: (100 * big(f) * (1 + bend(f)), 100 * big(f) / (1 + bend(f))), 2, 0, gone), r=B(keyed((0, 14), (sits - 8, 10), (sits, 0), (flies, 0), (flies + 8, 16), (gone, 8), (END, 8)), 3, 0, gone))

    def wing(g, x, mat, late_):
        # Folded it lies along the back; opened it stands out from the shoulder.
        w = g.group(pivot=(x, -54), r=B(lambda f: beat(f - late_), 2, 0, gone), s=B(lambda f: (100, 100 * lerp(0.82, 1.12, max(fly(f), during(f, hops - 3, again_ + 5, 5)))), 3, 0, gone))
        p = spline((x - 12, -52), (x + 10, -72), (x + 48, -76), (x + 86, -58, 0), (x + 66, -44), (x + 74, -34, 0), (x + 48, -28), (x + 14, -32))
        body(w, p, mat, w=6, edge=4)
        w.stroke(spline((x + 20, -50), (x + 44, -54), (x + 64, -52), closed=False), mat.dark, 4, o=60)
    wing(l, -8, grey, 1.5)
    for x in (-10, 12):
        foot = l.group(o=B(lambda f: 0 if air(f) else 100, 1))
        foot.stroke(poly((x, -10), (x, -1), (x - 13, 1), closed=False), "#8a3a08", 11)
        foot.stroke(poly((x, -10), (x, -1), (x - 13, 1), closed=False), "#ff9a2e", 5.5)
    body(l, spline((40, -56), (78, -66, 0), (74, -44, 0), (46, -32)), plume, w=6, edge=4)
    body(l, spline((-46, -50), (-28, -74), (14, -74), (50, -52), (38, -18), (0, -6), (-36, -16)), plume, w=7, edge=5)
    turn = keyed((0, 0), (sits + 14, 0), (sits + 20, -13), (sits + 26, -13), (hops - 8, 6), (hops, 0), (again_ + 8, 0), (again_ + 13, 10), (flies - 6, 4), (flies, -8), (END, -8))
    h = l.group(pivot=(-26, -66), r=B(turn, 3, 0, gone))
    beak = spline((-50, -90), (-86, -78, 0), (-52, -68))
    low = h.group(pivot=(-50, -76), r=B(lambda f: -17 * max(during(f, sits + 18, sits + 27, 3), during(f, again_ + 10, again_ + 17, 3)), 2, 0, gone))
    low.stroke(poly((-48, -76), (-76, -74), (-50, -66)), "#8a3a08", 9)
    low.fill(poly((-48, -76), (-76, -74), (-50, -66)), "#e8641a")
    h.stroke(beak, "#8a3a08", 11)
    h.fill(beak, lin((-50, -92), (-56, -68), "#ffd25a", "#ff8a1e"))
    skull = ell(-30, -84, 27, 26)
    body(h, skull, plume, w=7, edge=5)
    eyes(h, (-40, -88), 0, 6.2, 8, lambda f: (0, 0), blinks(sits + 30, again_ + 22), wide=lambda f: 1 + 0.25 * during(f, sits - 2, sits + 12, 4), ink="#1b2345", step=3)
    h.fill(ell(-24, -74, 7, 4.6), "#ff9db0", o=70)
    wing(l, 0, grey, 0)


# ---- 1 TB --------------------------------------------------------------------------------------------

def rocket_flame(g, x, y, w, h, step=5):
    def at(f, k=1.0, seed=0.0):
        p = flame_path(0, 0, w * k, h * k, f, seed, 0, 1.0, 4)
        long = 1 + 0.07 * math.sin(TAU * (4 * f / END + seed))
        return p.map(lambda a, b: (x + a, y - b * long))
    m = Morph(lambda f: at(f), step)
    glow(g, (x, y + h * 0.35), h * 0.9, "#ff8a1e", 0.5)
    g.paint(m, ("#b3240a", 100, 15), lin((x, y), (x, y + h), "#ffd23f", "#ff8a1e", "#ff4a16"))
    g.fill(Morph(lambda f: at(f, 0.62, 0.2), step), lin((x, y), (x, y + h * 0.6), "#fff6c4", "#ffd23f"))
    g.fill(Morph(lambda f: at(f, 0.32, 0.5), step), "#ffffff")


@trophy("up_1t", acts=True, plays=2)
def rocket(t):
    """A cloud puffs up out of nothing, glows from within, and the rocket bursts out of it, rolls to face us and hovers on its
    flame. Touched, its nose opens like a lid: the pilot shoots up out of it, throws three parcels overboard to everybody, and
    pulls the lid shut after him. Or the engine coughs and dies: the nose sinks in the silence, two dry clicks, and at the
    third one it catches with a bang and throws the rocket back on its course."""
    axis, bang = 32, 42
    yaw = add(come(t, (0, -215), (bang, -215, "go"), (106, 9), (126, -3), (142, 0), (END, 0)), t.live(sway(15)))
    keys = Glide([*range(bang - 2, 106, 5), 106, 116, 128, 142, 160], yaw, 92) if t.enters else swing()
    s = Turned(yaw, foot=404, step=keys)
    back = t.null("sky", pivot=(256, 256), r=axis)
    fast = [*range(0, 151, 2), *range(154, END, 6), END]
    # Stars: some stand there, others pass by slowly.
    for i, (x, y, r, a) in enumerate(((70, 150, 20, 88), (424, 330, 22, 96), (46, 232, 15, 104))):
        size = add(come(t, (0, 0), (a, 0, "out"), (a + 14, 1.15), (a + 26, 1), (END, 1)), t.live(sway(0.22, 2, i / 3)))
        l = t.layer("star", back, pivot=(x, y), s=B(lambda f, z=size: (100 * z(f),) * 2, 5))
        glow(l, (x, y), r * 1.4, "#ffe9a8", 0.6)
        l.fill(spark_path(r, 0.16).move(x, y), ("#ffe38a", "#ffffff", "#bfe6ff")[i])
    if not t.enters and not t.again:
        for i, (x, y, r, a, dur) in enumerate(((432, 120, 17, 6, 90), (56, 296, 16, 56, 90), (446, 210, 14, 84, 88))):
            l = t.layer("star", back, pivot=(0, 0), ip=a, op=a + dur, d=K((a, (x, y), "lin"), (a + dur, (x, y + 92))),
                        s=K((a, (0, 0), "soft"), (a + dur // 2, (100, 100), "soft"), (a + dur, (0, 0))))
            l.fill(spark_path(r, 0.16), ("#ffffff", "#bfe6ff", "#ffe38a")[i])

    # ---- how all of it moves
    far = come(t, (0, 0.30), (bang - 2, 0.30, "out"), (bang + 22, 1.03), (bang + 42, 0.985), (bang + 60, 1), (END, 1))
    way = come(t, (0, 62), (bang - 2, 62, "out"), (bang + 24, -18), (bang + 48, 9), (bang + 70, -2), (bang + 86, 0), (END, 0))
    nose = add(come(t, (0, 4), (bang, 4), (bang + 24, -7), (bang + 48, 5), (bang + 68, -2), (bang + 86, 0), (END, 0)), t.live(sway(2.2, 1, 0.2)))
    hover = t.live(sway(5.5))
    blast = add(come(t, (0, 0.0), (bang - 6, 0.2, "out"), (bang + 6, 1.08), (bang + 24, 1.16), (bang + 44, 0.82), (bang + 62, 1.06), (bang + 80, 1), (END, 1)), t.live(sway(0.06, 2)))
    ducks, knocks, pops, shuts = 4, (15, 22), 30, 128
    if t.plays:
        # Every throw pushes it a little the other way; the lid that falls shut presses it down.
        way = act(t, (0, 0), (ducks + 6, 9), (pops - 2, 12, "out"), (pops + 6, 40), (pops + 22, 31), (shuts - 3, 31, "out"), (shuts + 5, 25), (shuts + 17, -5), (shuts + 32, 0), (END, 0))
        far = act(t, (0, 1), (pops - 6, 0.985, "out"), (pops + 6, 0.90), (shuts - 2, 0.90), (shuts + 13, 1.012), (shuts + 27, 1), (END, 1))
        nose = add(nose, act(t, (0, 0), (pops, -2, "out"), (pops + 8, 4), (54, 4), (62, -3), (74, -4), (82, 4), (92, 3), (100, -3), (112, 0), (shuts, 0, "out"), (shuts + 6, 2.4), (shuts + 18, -1.4), (shuts + 32, 0), (END, 0)))
        blast = add(blast, act(t, (0, 0), (pops, -0.16, "out"), (pops + 8, -0.30), (pops + 22, -0.16), (shuts - 14, -0.16), (shuts, 0, "out"), (shuts + 5, -0.26), (shuts + 18, 0.12), (shuts + 34, 0), (END, 0)))
    dies, clicks, catches = 26, (62, 76), 92
    if t.again:
        # Two coughs, silence, two clicks, and the bang that swings it round again.
        a, b = clicks
        turn = anew(t, (0, 0), (7, -3), (12, 6), (18, -4), (24, 8), (dies + 3, 5, "in"), (50, 92, "out"), (57, 101), (a, 95, "out"), (a + 4, 87), (b, 96, "out"), (b + 4, 85), (catches, 98, "in"), (108, 10, "out"), (116, -15), (131, 7), (146, -2), (158, 0), (END, 0))
        nose = add(nose, turn)
        far = anew(t, (0, 1), (dies, 0.99), (52, 0.95), (catches, 0.95, "out"), (catches + 5, 0.90), (106, 0.91), (120, 1.02), (134, 0.99), (150, 1), (END, 1))
        sinks = anew(t, (0, 0), (dies, 4, "in"), (54, 26), (a, 20, "out"), (a + 3, 13), (b, 22, "out"), (b + 3, 13), (catches, 26, "in"), (110, -10, "out"), (124, 8), (142, 0), (END, 0))
        blast = add(blast, anew(t, (0, 0), (6, 0.13), (11, -0.70), (14, -0.62), (18, 0.10), (23, -0.80), (dies, -0.72), (dies + 3, -0.30), (dies + 8, -1.0), (a, -1.0, "out"), (a + 2, -0.45), (a + 7, -1.0), (b, -1.0, "out"), (b + 2, -0.25),
                                (b + 7, -1.0), (catches, -1.0, "out"), (catches + 4, -0.02), (106, 0.02), (114, 0.10), (130, -0.12), (146, 0), (END, 0)))
        # It is thrown forward by the blast, or its fire would leave the picture.
        way = add(way, anew(t, (0, 0), (7, -7), (12, 9), (18, -7), (24, 10), (dies + 9, 0), (catches, 0, "out"), (catches + 6, 5), (112, -24), (134, 0), (END, 0)))
        ship = pose(t, "ship", back, (256, 280), d=lambda f: (sinks(f) * sin(axis) + way(f) * -sin(turn(f)), sinks(f) * cos(axis) + way(f) * cos(turn(f)) + hover(f)), r=nose, k=far, step=fast)
    else:
        ship = pose(t, "ship", back, (256, 280), d=lambda f: (0, way(f) + hover(f)), r=nose, k=far, step=3 if t.enters else fast if t.plays else swing())

    def fires(f):
        return 100 * (0.72 + 0.28 * blast(f)) * clamp(blast(f) / 0.12), 100 * max(blast(f), 0)
    fire = t.layer("fire", ship, pivot=(256, 392), s=B(fires, 3 if t.enters else LIVELY if t.plays else [*range(0, 38, 2), *range(60, 84, 1), *range(84, 150, 2), *range(150, END, 6)] if t.again else swing(2)))
    rocket_flame(fire, 256, 384, 76, 126)
    red = enamel("#e8313d")
    # Four fins a quarter of a turn apart: each a blade that is thick at its root and sharp outside.
    blade = ((58, 292), (122, 346), (150, 432), (98, 410), (46, 402))
    first = bang - 2 if t.enters else 0

    def fin(g, az, near):
        def now(f, face):
            pts = [s.at(f, r, y, az)[:2] for r, y in blade]
            x, y, z = s.at(f, 60, 352, az)
            m = (x + face * 15 * z, y - face * 15 * sin(az + yaw(f)) * sin(PITCH))
            return spline((*pts[0], 0), pts[1], (*pts[2], 0), pts[3], (*pts[4], 0), m, k=0.5)
        shows = B(lambda f: 100 if (cos(az + yaw(f)) > 0.02) == near else 0, 1)
        if not any(shows.fn(f) for f in range(first, END + 1)):
            return
        for side in (1, -1):
            # The face that looks at the eye is drawn last.
            o = B(lambda f, side=side: 100 if shows.fn(f) and (sin(az + yaw(f)) >= 0) == (side > 0) else 0, 1)
            if not any(o.fn(f) for f in range(first, END + 1)):
                continue
            h = g.group(o=o)
            for face in (side, -side):
                p = Morph(frozen(lambda f, face=face: now(f, face), lambda f, o=o: o.fn(f) > 0), keys)
                h.stroke(p, red.dark, 15)
            for face in (side, -side):
                p = Morph(frozen(lambda f, face=face: now(f, face), lambda f, o=o: o.fn(f) > 0), keys)
                h.paint(p, lin((106, 296), (406, 430), *(("#ff8d86", "#f0323e", "#d01f2e") if face < 0 else ("#f0323e", "#c21527", "#8d0a1a"))), ("#ff9d97" if face < 0 else "#e0404a", 60, 3))
    behind = t.layer("fins behind", ship)
    for az in (180, 90, 270):
        fin(behind, az, False)
    if t.enters:
        fin(behind, 0, False)

    # ---- the hull; in the first play its nose is a lid on a hinge at the left
    whole = spline((256, 26, 0), (318, 110), (340, 220), (322, 320), (300, 384, 0), (212, 384, 0), (190, 320), (172, 220), (194, 110))
    foot = arc(256, 384, 44, 9, 0, 180, 4)
    hull = join(Path(whole.pts[:5], False), foot, Path([whole.pts[5], *whole.pts[6:]], False))
    seam = arc(256, 110, 62, 62 * sin(PITCH), 0, 180, 4)
    lid = act(t, (0, 0), (knocks[0], 0, "out"), (knocks[0] + 3, -9), (knocks[0] + 6, 0), (knocks[1], 0, "out"), (knocks[1] + 3, -15), (knocks[1] + 6, 0), (pops - 2, 0, "out"), (pops + 9, -184), (pops + 21, -158), (pops + 34, -168), (shuts - 15, -165, "in"), (shuts, 0), (END, 0))
    if t.plays:
        inner = t.layer("mouth", ship)
        inner.paint(ell(256, 110, 62, 62 * sin(PITCH)), (SILVER.dark, 100, 15), lin((194, 100), (318, 120), "#1a2140", "#39456e"))

        def place(f, x, y):
            # Through the ship and the sky to the canvas.
            a, k = nose(f), far(f)
            x, y = (x - 256) * k, (y - 280) * k
            x, y = x * cos(a) - y * sin(a), 24 + way(f) + hover(f) + x * sin(a) + y * cos(a)
            return 256 + x * cos(axis) - y * sin(axis), 256 + x * sin(axis) + y * cos(axis)
        fly = pilot_out(t, ship, place, pops, shuts)
        fly(False)
        hull = join(Path(whole.pts[1:5], False), foot, Path(whole.pts[5:], False), seam.reverse())
    l = t.layer("rocket", ship)
    s.metal(l, [(43, 380, 0), (54, 404, 0)], enamel("#59657f"), up=0.1, down=0.4, strips=False)
    l.stroke(hull, SILVER.dark, 15)
    l.fill(hull, lin((170, 200), (342, 222), "#8392ad", "#dfe7f1", "#ffffff", "#e9eff6", "#b6c3d6", "#8b9ab4", "#66748f", "#8897b1"))
    skin = t.layer("paint", ship).clip(hull)
    cap = join(poly((120, 0), (392, 0), closed=False), arc(256, 116, 64, 64 * sin(PITCH), 0, 180, 4))
    reds = lin((190, 60), (322, 74), "#b81526", "#ff5a5f", "#ff8f8c", "#f0323e", "#b3101f", "#8d0718")
    if not t.plays:
        skin.fill(cap, reds)
        skin.stroke(arc(256, 116, 64, 64 * sin(PITCH), 0, 180, 4), SILVER.dark, 7)
    skin.stroke(arc(256, 123, 67, 67 * sin(PITCH), 0, 180, 4), "#ffffff", 4, o=70)

    def belly(f, dy=0.0):
        # A wave painted round the hull: it runs along as the hull turns.
        return spline(*[(256 + 80 * sin(a), 288 + dy + 22 * sin(a - yaw(f) + 30) + 16 * cos(a)) for a in range(-100, 101, 25)], closed=False)
    skin.fill(Morph(lambda f: Path([*belly(f).pts, (350, 400) * 3, (162, 400) * 3]), keys), lin((172, 290), (342, 310), "#0b4aa0", "#3fa6ff", "#9ae6ff", "#1a6fe0", "#0c3f9e", "#1b2475"))
    edge_ = Morph(belly, keys)
    skin.paint(edge_, (SILVER.dark, 100, 11), ("#ffd45e", 100, 5))
    ring_ = arc(256, 354, 62, 62 * sin(PITCH), 0, 180, 4)
    skin.stroke(ring_, red.dark, 14)
    skin.stroke(ring_, lin((180, 0), (332, 0), "#ff7a78", "#e8313d", "#9c0d1d"), 8)
    light = lin((170, 80), (300, 300), (0, "#ffffff", 1), (0.5, "#ffffff", 0.25), (1, "#ffffff", 0))
    gleam = join(Path(whole.pts[:5], False), foot, Path([whole.pts[5], *whole.pts[6:]], False)).inset(8)
    skin.stroke(gleam, light, 6)
    for i in range(8):
        j = s.spot(skin, 70, 144, 45 * i + 22)
        j.fill(ell(256, 144, 6), SILVER.dark)
        j.fill(ell(255, 142.5, 3), "#ffffff")
    # The window stands out of the hull: the side of its frame shows as it turns.
    c = (256, 210)

    def port_at(r, y=210):
        def now(f):
            x, yy, z = s.at(f, r, y, 0)
            return x - 256, yy - y - r * sin(PITCH), max(z, 0.05)
        return now
    shown = B(lambda f: 100 if cos(yaw(f)) > 0.12 else 0, 1)
    rim = skin.group(o=shown)
    for r in (70, 80):
        at = frozen(port_at(r), lambda f: cos(yaw(f)) > 0.12)
        port = rim.group(pivot=c, d=B(lambda f, at=at: at(f)[:2], keys), s=B(lambda f, at=at: (128 * at(f)[2], 128), keys))
        port.fill(ell(*c, 47 if r == 70 else 45), SILVER.dark if r == 70 else GOLD.dark)
    port.fill(ell(*c, 41), lin((222, 172), (292, 244), *GOLD.fill[:7]))
    port.fill(ell(*c, 32), GOLD.dark)
    port.fill(ell(*c, 28), rad((248, 198), 46, (0, "#8fe6ff"), (0.4, "#2f8cf0"), (1, "#102a8c")))
    if t.plays:
        # He leaves the window downwards and comes back from there: what of him is not in the glass is cut off.
        at = port_at(80)
        inside = t.layer("inside", ship).clip(Morph(lambda f: ell(256 + at(f)[0], 210 + at(f)[1], 1.28 * 28 * at(f)[2], 1.28 * 28), keys))
        port = inside.group(pivot=c, d=B(lambda f: at(f)[:2], keys), s=B(lambda f: (128 * at(f)[2], 128), keys))
        port = port.group(d=B(act(t, (0, 0), (ducks, -5, "in"), (ducks + 9, 62), (shuts + 3, 62, "out"), (shuts + 14, -6), (shuts + 25, 0), (END, 0)), 2).map(lambda v: (0, v)))
    # Somebody is at the wheel. He sits deeper than the glass, so he moves less than the frame.
    pilot = port.group(d=B(lambda f: (-9 * sin(yaw(f)) + 0.10 * clamp(nose(f), -20, 20), 0), keys if not t.again else fast))
    pilot.fill(Path([(233, 226, 233, 226, 238, 216), (279, 226, 274, 216, 268, 238), (256, 238, 264, 238, 244, 238)]), lin((236, 216), (276, 238), "#ffb35a", "#e8622c"))
    # When the rocket hangs head down he does not turn with it all the way: he holds on.
    held = pilot.group(pivot=(256, 214), r=B(lambda f: -0.42 * (nose(f) - t.live(sway(2.2, 1, 0.2))(f)), fast)) if t.again else pilot
    held.fill(ell(256, 211, 21.5, 19.5), "#7a3a1c")
    held.fill(ell(256, 211, 18.5, 16.5), lin((244, 196), (268, 228), "#fff4e2", "#ffcf9e"))
    face = held.group(d=B(lambda f: (7 * sin(yaw(f)), 0), keys))
    for q in (-1, 1):
        face.fill(ell(256 + q * 12.5, 216, 3.8, 2.6), "#ff8f8f", o=80)
    thrill = come(t, (0, 1), (96, 1), (126, 0), (END, 0))
    look, shut, wide, narrow = (lambda f: (0, 0)), blinks(130) if t.enters else blinks(46, 128), (lambda f: 1 + 0.25 * thrill(f)), None
    spans = ((0, 60), (60, 8), (128, 60))
    if t.plays:
        thrill = act(t, (0, 0), (ducks, 0.7), (shuts, 1), (shuts + 26, 1), (shuts + 44, 0), (END, 0))
        look, shut = B(act(t, (0, 0), (4, -4), (30, -4), (60, 0), (END, 0)), 4), blinks(shuts + 30)
        look, spans = (lambda f, v=look: (0, v.fn(f))), ((0, 6), (30, 60), (shuts + 14, 7))
    if t.again:
        a, b = clicks
        fear = anew(t, (0, 0), (8, 0.5), (dies + 4, 1), (catches, 1), (catches + 8, 0), (END, 0))
        joy = anew(t, (0, 0), (catches, 0, "out"), (catches + 7, 1), (138, 1), (156, 0), (END, 0))
        thrill = (lambda f: 0.75 * fear(f) * (0.75 + 0.25 * math.sin(0.5 * f)) + joy(f))
        narrow = (lambda f: 0.8 * fear(f))
        wide = (lambda f: 1 + 0.42 * fear(f) + 0.2 * joy(f))
        shut = (lambda f, w=blinks(a - 2, b - 2, 160): w(f))
        gaze = anew(t, (0, 0), (10, 0), (18, 3), (dies + 10, 4), (a - 6, 0), (END, 0))
        look, spans = (lambda f: (0, gaze(f))), ((0, 5), (catches, 3), (catches + 9, 12), (138, 6), (160, 40))
    eyes(face, (256, 209), 7.2, 3.1, 4.5, look, shut, wide=wide, ink="#2b1230", w=3)
    mouth_of(face, 256, 216, 4.6, lambda f: 0.8 * thrill(f), narrow=narrow, ink="#2b1230", line=2.2, spans=spans)
    port.stroke(arc(*c, 20.5, 20.5, 190, 258, 3), "#ffffff", 5, o=85) if not t.plays else None
    if t.plays:
        glass = t.layer("glass", ship).group(pivot=c, d=B(lambda f: at(f)[:2], keys), s=B(lambda f: (128 * at(f)[2], 128), keys))
        glass.stroke(arc(*c, 20.5, 20.5, 190, 258, 3), "#ffffff", 5, o=85)
    if not t.enters and not t.plays:
        shine(skin, hull, hull.bbox(), 70, 128, 0.5) if not t.again else None
    box_ = (172, 60, 340, 360)
    if t.plays:
        line = t.layer("line", ship)
        outline(line, [Path(whole.pts[1:5], False), foot, Path(whole.pts[5:], False)], SILVER, 8, box_)
        line.stroke(arc(256, 116, 64, 64 * sin(PITCH), 0, 180, 4), SILVER.dark, 7)
        # The lid: the nose, hollow, and lined with red.
        top = t.layer("lid", ship, pivot=(194, 112), r=B(lid, 1))
        side = Path([*whole.pts[8:], *whole.pts[:2]], False)
        shell = join(side, seam)
        top.stroke(shell, SILVER.dark, 15)
        top.fill(shell, reds)
        under = top.group(o=B(lambda f: 100 if lid(f) < -1 else 0, 1))
        under.paint(ell(256, 110, 62, 62 * sin(PITCH)), (SILVER.dark, 100, 8), lin((194, 110), (318, 110), "#5c0914", "#8d1020", "#4a0610"))
        top = t.layer("lid light", ship, pivot=(194, 112), r=B(lid, 1)).clip(shell)
        top.stroke(gleam, light, 6)
        top = t.layer("lid line", ship, pivot=(194, 112), r=B(lid, 1))
        outline(top, side, SILVER, 8, box_)
    else:
        outline(t.layer("line", ship), hull, SILVER, 8, box_)
    near = t.layer("fins", ship)
    for az in (90, 270, 180) if t.enters else (90, 270):
        fin(near, az, True)
    fin(near, 0, True)
    if t.again:
        # A dry click is a spark at the nozzle; when it catches, five of them fly.
        for i, a in enumerate(clicks):
            spark(t, 256, 402, a - 1, 46 + 14 * i, parent=ship, dur=11, turn=60, drift=(0, 14), tint="#ffb13d")
        burst(t, ship, (256, 396), 5, catches, sparks_of(), power=150, up=0.7, spread_=100, dur=30, fall=0.0, seed=4, stagger=0.6, lead=90)
    if t.enters:
        for l in t.layers:
            if l.parent is ship:
                l.ip = first
        bursts_out(t, bang)
        spark(t, 226, 92, 132, 42, parent=ship, dur=40)
    elif t.plays:
        fly(True)
        spark(t, 222, 92, 136, 40, parent=ship, dur=38)
    elif t.again:
        spark(t, 222, 92, 134, 40, parent=ship, dur=38)
    else:
        spark(t, 222, 92, 20, 40, parent=ship, dur=40)
        spark(t, 312, 250, 104, 34, parent=ship, dur=40)


def sparks_of(r=9):
    def draw(g, i):
        colour = ("#ffd23f", "#ff8a1e", "#fff3b8")[i % 3]
        glow(g, (0, 0), r * 2.6, colour, 0.55)
        g.fill(ell(0, 0, r - i % 3), colour)
    return draw


def parcel(g, r, mat):
    """A box with a ribbon round it, seen on its edge, round (0, 0)."""
    h, w = r, r * 0.87
    whole = poly((0, -h), (w, -h / 2), (w, h / 2), (0, h), (-w, h / 2), (-w, -h / 2), r=3)
    g.stroke(whole, mat.dark, 10)
    g.fill(poly((0, -h), (w, -h / 2), (0, 0), (-w, -h / 2)), mat.shade(0.88))
    g.fill(poly((-w, -h / 2), (0, 0), (0, h), (-w, h / 2)), mat.shade(0.55))
    g.fill(poly((w, -h / 2), (0, 0), (0, h), (w, h / 2)), mat.shade(0.3))
    q = 0.17
    for a, b, d in (((-w, -h / 2), (0, 0), (0, h)), ((w, -h / 2), (0, 0), (0, h))):
        p0, p1 = [tuple(lerp(u, v, k) for u, v in zip(a, b)) for k in (0.5 - q, 0.5 + q)]
        g.fill(poly(p0, p1, (p1[0], p1[1] + d[1]), (p0[0], p0[1] + d[1])), "#fff6dc", o=96 if a[0] < 0 else 78)
        o = (-a[0], a[1])
        g.fill(poly(p0, p1, *[(u + o[0], v - h / 2) for u, v in (p1, p0)]), "#ffffff", o=96)
    g.stroke(whole, mat.dark, 3)


def pilot_out(t, ship, place, pops, shuts):
    """The pilot of the rocket out of its open nose, down to his belt, and the three parcels he throws. `place(f, x, y)`:
    where a point of the rocket is on the canvas."""
    a0, a1 = pops - 2, shuts - 3
    up = act(t, (0, 74), (a0, 74, "out"), (pops + 9, -34), (pops + 21, -17), (pops + 32, -22), (shuts - 22, -20), (shuts - 16, -27, "in"), (shuts - 4, 74), (END, 74))
    throws = ((53, -1, "#2f8cff"), (73, 1, "#ffb81f"), (92, -1, "#34c77b"))
    lean = act(t, (0, 0), (pops + 8, 0), (49, 14), (56, -18), (64, -6), (69, -15), (76, 18), (84, 5), (88, 14), (95, -18), (107, 3), (115, 0), (END, 0))
    man = t.layer("pilot out", ship, pivot=(256, 120), ip=a0, op=a1, d=B(lambda f: (0, up(f)), 2, a0, a1), r=B(lean, 2, a0, a1))
    suit, skin = enamel("#ef6a2a"), "#7a3a1c"
    y = 82                                          # the middle of his head
    hands = {}
    for q in (-1, 1):
        # Up in the air when he comes. For each throw the hand goes down for a parcel, up over the head, and lets go.
        ks = [(0, 150), (pops + 4, 160), (pops + 14, 132)]
        for f0, way, _ in throws:
            if way == q:
                ks += [(f0 - 13, 8), (f0 - 3, 176, "in"), (f0 + 3, 74, "out"), (f0 + 13, 118)]
        ks += [(shuts - 20, 150), (END, 150)]
        reach = keyed(*ks)

        def arm(f, q=q, reach=reach):
            x0, y0, w = 256 + q * 26, y + 45, reach(f)
            m = (x0 + q * 25 * sin(w * 0.86), y0 + 25 * cos(w * 0.86))
            return Path([(x0, y0) * 3, (*m, *[lerp(u, v, 0.7) for u, v in zip((x0, y0), m)], m[0] + q * 6 * sin(w), m[1] + 6 * cos(w)), (m[0] + q * 27 * sin(w), m[1] + 27 * cos(w)) * 3], False)

        def hand(f, arm=arm):
            return arm(f).pts[-1][:2]
        hands[q] = hand
        p = Morph(arm, 2, a0, a1)
        man.stroke(p, suit.dark, 28)
        man.stroke(p, lin((200, y), (312, y + 60), *suit.fill), 16)
        g = man.group(d=B(hand, 2, a0, a1))
        g.stroke(ell(0, 0, 10), "#8d9ab3", 11)
        g.fill(ell(0, 0, 11), "#ffffff")
    chest = Path([(222, y + 120) * 3, (222, y + 48, 222, y + 60, 224, y + 32), (290, y + 48, 288, y + 32, 290, y + 60), (290, y + 120) * 3])
    man.stroke(chest, suit.dark, 13)
    man.fill(chest, lin((222, y + 30), (292, y + 90), *suit.fill))
    man.stroke(arc(256, y + 34, 25, 7, 5, 175, 3), "#ffffff", 8)
    man.fill(ell(256, y, 45), rad((244, y - 16), 60, (0, "#dff6ff", 0.55), (0.7, "#6fc4ff", 0.42), (1, "#2f7fe0", 0.8)))
    head = man.group(pivot=(256, y + 30), r=B(lambda f: -0.35 * lean(f), 3, a0, a1))
    head.fill(ell(256, y + 2, 36, 33), skin)
    head.fill(ell(256, y + 2, 31, 28), lin((238, y - 22), (276, y + 28), "#fff4e2", "#ffcf9e"))
    for q in (-1, 1):
        head.fill(ell(256 + q * 21, y + 10, 5.5, 3.8), "#ff8f8f", o=85)
    eyes(head, (256, y - 1), 12, 5.2, 7.8, lambda f: (0, 0), blinks(112), wide=lambda f: 1.12, ink="#2b1230", w=5, step=3)
    mouth_of(head, 256, y + 9, 9, lambda f: 0.95, ink="#2b1230", line=3.4, spans=((0, 60),))
    man.stroke(ell(256, y, 45), "#3b5ea8", 7)
    man.stroke(ell(256, y, 44), "#d9f1ff", 3.4)
    man.stroke(arc(256, y, 35, 35, 196, 262, 3), "#ffffff", 6, o=92)

    def held(f, q):
        """Where a parcel in his hand is on the canvas: a little beyond the hand."""
        x, v = hands[q](f)
        x0, v0 = 256 + q * 26, y + 45
        k = 1 + 20 / max(math.dist((x, v), (x0, v0)), 1)
        x, v = x0 + (x - x0) * k - 256, v0 + (v - v0) * k - 120
        a = lean(f)
        return place(f, 256 + x * cos(a) - v * sin(a), 120 + up(f) + x * sin(a) + v * cos(a))

    def fly(after):
        """In his hand they are behind the wall of the rocket, in the air before everything."""
        for i, (f0, q, colour) in enumerate(throws):
            dur, t0 = 46, f0 - 12
            p0 = held(f0, q)
            p1, high = (((64, 190), 104), ((470, 330), 66), ((130, 84), 26))[i]

            def at(f, p0=p0, p1=p1, high=high, f0=f0, q=q):
                if f <= f0:
                    return held(f, q)
                k = clamp((f - f0) / dur) ** 0.8
                return lerp(p0[0], p1[0], k), lerp(p0[1], p1[1], k) - high * math.sin(math.pi * k) * 1.0

            def big(f, f0=f0):
                k = clamp((f - f0) / dur)
                return (100 * (1.06 - 0.36 * k) * (1 - smooth((k - 0.74) / 0.26)),) * 2
            a, b = (f0, f0 + dur) if after else (t0, f0)
            l = t.layer("parcel", None, pivot=(0, 0), ip=a, op=b, d=B(at, 2, a, b), s=B(big, 3, a, b), r=B(lambda f, f0=f0, q=q: q * (10 + 5 * max(f - f0, 0)), 4, a, b))
            parcel(l, 35, enamel(colour))
    return fly


def bursts_out(t, bang):
    """The cloud the rocket comes out of: it swells, glows from within, and is torn to pieces."""
    c, colour = (206, 322), "#dfe9f7"
    puffs = ((-78, 24, 56), (-34, -34, 62), (36, -42, 66), (86, 14, 58), (30, 42, 62), (-30, 38, 58))
    swells = keyed((0, 0.0, "out"), (16, 0.82), (24, 0.76), (30, 0.92, "in"), (36, 0.86), (bang, 1.10), (END, 1.10))
    lit_ = keyed((0, 0), (16, 0), (27, 0.75), (32, 0.45), (bang, 1), (END, 1))
    l = t.layer("cloud", None, pivot=c, op=bang, s=B(lambda f: (100 * swells(f) * (1 + 0.035 * math.sin(0.62 * f) * lit_(f)), 100 * swells(f) * (1 - 0.035 * math.sin(0.62 * f) * lit_(f))), 2, 0, bang))
    glow(l, c, 214, "#ff9a3c", 0.5, B(lambda f: 100 * lit_(f), 3, 0, bang))
    shapes = [ell(c[0] + x, c[1] + y, r) for x, y, r in puffs]
    l.stroke(shapes, tone(colour, -0.32, 2.4), 15)
    for p in shapes:
        x0, y0, x1, y1 = p.bbox()
        l.fill(p, lin((x0, y0), (x0 + 20, y1), "#ffffff", colour, tone(colour, -0.1, 1.6)))
    l.fill(ell(*c, 78), rad(c, 118, (0, "#ffffff"), (0.4, colour), (1, colour, 0)))
    l.fill(ell(*c, 132, 104), rad(c, 132, (0, "#fff2b0", 1), (0.4, "#ffb13d", 0.85), (1, "#ff7a1e", 0)), o=B(lambda f: 96 * lit_(f), 3, 0, bang))
    for x, y in ((-34, -34), (36, -42)):
        l.stroke(arc(c[0] + x, c[1] + y, 46, 46, 200, 290, 3), "#ffffff", 7, o=90)
    # Its pieces fly away from where the rocket goes, and are gone in the end.
    for i, (x, y, r) in enumerate(puffs):
        a = math.degrees(math.atan2(y, x))
        far = (58, 104, 74, 128, 66, 60)[i]
        dur = 34 + 4 * (i % 3)
        g = t.layer("rag", None, pivot=(0, 0), ip=bang, op=bang + dur, d=K((bang, (c[0] + x * 1.1, c[1] + y * 1.1), "out"), (bang + dur, (c[0] + x * 1.1 + far * cos(a), c[1] + y * 1.1 + far * sin(a) + 14))),
                    s=K((bang, (110, 110), "out"), (bang + 8, (88, 88), "in"), (bang + dur, (0, 0))))
        p = [ell(0, 0, r), ell(-0.62 * r, 0.42 * r, 0.52 * r), ell(0.66 * r, 0.34 * r, 0.5 * r)]
        g.stroke(p, tone(colour, -0.32, 2.4), 13)
        for q in p:
            x0, y0, x1, y1 = q.bbox()
            g.fill(q, lin((x0, y0), (x0 + 20, y1), "#ffffff", colour, tone(colour, -0.1, 1.6)))


# ---- 10 TB -------------------------------------------------------------------------------------------

@trophy("up_10t", acts=True, plays=2)
def planet(t):
    """A planet comes rolling out of the distance, its moon flies round it and draws the ring behind it as it goes, and where
    the ends meet it flashes and the stones light up. Touched, its great storm opens and is an eye: it looks left, looks right,
    catches the moon staring, the moon hides behind the planet, and the eye winks at us and is a storm again. Or the moon jumps
    down onto the ring, rides round it as on a roller coaster, the stones hopping out of its way, and leaps back to its place."""
    c, R = (256, 256), 142
    paints, closed = 44, 92           # the moon begins to draw the ring; the ends meet
    begins = 205                         # degrees round the ring: where it begins, behind on the left
    lull = t.live(sway(1))
    # How far the pole leans to the eye.
    lean = add(come(t, (0, 17), (END, 17)), t.live(sway(4)))
    roll = add(come(t, (0, -62), (46, -10, "out"), (66, -20), (88, -16), (END, -17)), t.live(sway(2.4, 1, 0.2)))
    yaw = add(come(t, (0, -520, "go"), (118, 0), (END, 0)), t.live(sway(17)))
    opens, shuts = 26, 124
    if t.plays:
        # The storm comes round to the middle, and a little farther with each look.
        yaw = add(yaw, act(t, (0, 0), (6, -6), (opens, 34), (38, 34), (46, 22), (56, 22), (64, 45), (74, 45), (82, 39), (98, 39), (106, 33), (shuts, 34), (152, 0), (END, 0)))
        # The ring stays where it is: only the head nods a little with the look.
        roll = add(roll, act(t, (0, 0), (opens, 1.5), (46, 3.6), (56, 3.6), (66, -1.5), (82, -3.4), (98, -3.4), (110, 3), (shuts, 3), (150, 0), (END, 0)))
    lands, leaves, home = 24, 112, 134            # the moon on the ring
    if t.again:
        # The weight that comes down and runs round tips the planet a little: the ring does not leave its plane.
        roll = add(roll, anew(t, (0, 0), (lands, 0, "out"), (lands + 6, 1.8), (lands + 20, -0.6), (lands + 34, 0), (leaves, 0, "out"), (leaves + 7, -1.6), (leaves + 22, 0.6), (leaves + 36, 0), (END, 0)))
    keys = Glide([*range(0, 72, 6), 72, 80, 90, 102, 116, 132, 148, 164], None, 60) if t.enters else [*range(0, 156, 4), *range(156, END, 6), END] if t.plays else swing()
    fine = [*range(0, 152, 3), *range(156, END, 6), END]
    big = come(t, (0, 0.0, "out"), (38, 1.06), (54, 0.98), (70, 1), (END, 1))
    if t.plays:
        big = act(t, (0, 1), (opens - 4, 0.985), (opens + 7, 1.035), (opens + 18, 1), (76, 1), (84, 1.02), (96, 1), (shuts - 4, 1), (shuts + 4, 0.985), (shuts + 18, 1), (END, 1))
    if t.again:
        big = anew(t, (0, 1), (lands, 1, "out"), (lands + 4, 0.985), (lands + 14, 1.006), (lands + 24, 1), (END, 1))
    side = come(t, (0, -118, "out"), (38, 10), (56, -3), (72, 0), (END, 0))
    far_ = t.layer("halo", pivot=c, s=B(lambda f: (100 * big(f) + 3 * lull(f),) * 2, 5 if t.enters else fine if t.plays or t.again else swing()))
    glow(far_, c, 246, "#ff9d3e", 0.42)
    root = t.null("planet", pivot=c, d=B(lambda f: (side(f), -0.7 * side(f) + 5 * t.live(sway(1, 1, 0.3))(f)), 3 if t.enters else swing()), r=B(roll, 3 if t.enters else fine if t.plays or t.again else swing()), s=(86, 86))
    flat = (lambda f: sin(lean(f)))
    size = B(lambda f: (100, 100 * flat(f)), keys)
    # Ten stones on ten places: a tenth of a turn, twice, closes the loop.
    run = lambda f: 72 * (f - (END if t.enters else 0)) / END

    # ---- the moon goes round on an ellipse with the planet in its focus: it stands where it is farthest out
    e_, half_axis = 0.25, 178
    clock = t.live(sway(7, 1, 0.1))

    def orbit(f):
        m = a = math.radians(clock(f) + 180)
        for _ in range(8):
            a -= (a - e_ * math.sin(a) - m) / (1 - e_ * math.cos(a))
        u, v = -half_axis * (math.cos(a) - e_), -half_axis * math.sqrt(1 - e_ * e_) * math.sin(a)
        return c[0] + u * 0.74 + v * 0.60, c[1] - u * 0.68 + v * 0.62

    def on_ring(f, a, r=241, up=0.0):
        """A point over the ring, `a` degrees round it (90: nearest to us), on the canvas."""
        x, y, q = 0.86 * r * cos(a), 0.86 * (r * flat(f) * sin(a) - up), roll(f)
        dx, dy = side(f), -0.7 * side(f) + 5 * t.live(sway(1, 1, 0.3))(f)
        return c[0] + dx + x * cos(q) - y * sin(q), c[1] + dy + x * sin(q) + y * cos(q)

    def hop(f, a, b, p, q, high):
        """From p to q between the frames a and b, over the top."""
        k = clamp((f - a) / (b - a))
        return lerp(p[0], q[0], k), lerp(p[1], q[1], k) - high * 4 * k * (1 - k)
    small = come(t, (0, 0.0), (28, 0.0, "out"), (paints, 0.92), (closed, 1), (END, 1))
    # What it is drawn in: behind the planet or before it.
    moon_at, behind_at, rolls = orbit, (lambda f: False), None
    pencil = keyed((0, begins), (paints, begins, "in"), (paints + 12, begins + 62, "lin"), (closed - 10, begins + 318, "out"), (closed, begins + 360), (END, begins + 360))
    if t.enters:
        def moon_at(f):
            if f < paints:
                return on_ring(f, begins + 0.9 * (f - paints), 236, 6)
            if f <= closed:
                return on_ring(f, pencil(f), 238, 6)
            a, b = closed, closed + 34
            k = keyed((a, 0, "out"), (b - 8, 1.05), (b + 8, 1), (END, 1))(f)
            p, q = on_ring(f, begins + 360, 238, 6), orbit(f)
            # Round behind the planet, over its top, to its place.
            w = 95 * math.sin(math.pi * clamp(k))
            return lerp(p[0], q[0], k), lerp(p[1], q[1], k) - w
        behind_at = (lambda f: sin(pencil(f)) < 0 if f <= closed else f < closed + 17)
    if t.plays:
        # Stared at, it jumps, steals away behind the planet, looks out from there, and comes back when the eye is shut.
        jump = act(t, (0, 0), (78, 0, "out"), (82, -20, "in"), (87, 0), (END, 0))
        gone = act(t, (0, 0), (89, 0), (101, 1), (107, 0.72), (118, 0.74), (shuts + 2, 0.72), (shuts + 20, -0.03), (shuts + 32, 0), (END, 0))
        shy = (lambda f: 2.2 * during(f, 84, 92, 3) * math.sin(1.5 * f))

        def moon_at(f):
            x, y = orbit(f)
            return lerp(x, 330, gone(f)) + shy(f), lerp(y, 176, gone(f)) + jump(f)
        behind_at = (lambda f: 91 <= f < shuts + 9)
    if t.again:
        a_ = keyed((0, 322), (lands, 322, "in"), (lands + 11, 372, "lin"), (leaves - 10, 992, "lin"), (leaves, 1048), (END, 1048))

        def moon_at(f):
            if f < lands:
                w = keyed((0, 0), (8, 9, "out"), (9, 9), (END, 9))
                if f <= 8:
                    x, y = orbit(f)
                    return x, y + keyed((0, 0), (8, 8), (END, 8))(f)
                x, y = orbit(8)
                return hop(f, 8, lands, (x, y + 8), on_ring(lands, 322, 241, 26), 34)
            if f <= leaves:
                return on_ring(f, a_(f), 241, 26 + 6 * max(sin(a_(f)), 0) + abs(ring(f, lands, 9, 16, 0.12)))
            x, y = orbit(f)
            if f < home:
                return hop(f, leaves, home, on_ring(leaves, a_(leaves), 241, 26), orbit(home), 46)
            return x, y + ring(f, home, 9, 22, 0.09)
        behind_at = (lambda f: lands <= f <= leaves and sin(a_(f)) < 0)
        small = (lambda f: 1 + 0.26 * sin(a_(f)) * during(f, lands - 2, leaves + 10, 12))
        rolls = keyed((0, 0), (lands, 60, "in"), (lands + 16, 230, "lin"), (leaves, 1500, "out"), (home + 14, 1800), (END, 1800))

    def moon(name, back):
        ons = [f for f in range(END + 1) if behind_at(f) == back]
        if not ons or (back and not (t.enters or t.plays or t.again)):
            return
        busy = 2 if t.again else 2 if t.enters else [*range(0, 74, 6), *range(76, 160, 2), *range(160, END, 5), END] if t.plays else swing()
        l = t.layer(name, pivot=(0, 0), ip=28 if t.enters else 0, d=B(lambda f: tuple(round(v, 1) for v in moon_at(f)), busy), s=B(lambda f: (100 * small(f),) * 2, 3 if t.enters or t.again else 60),
                    o=100 if len(ons) > END else B(lambda f: 100 if behind_at(f) == back else 0, 1))
        l.fill(ell(0, 0, 33), "#3a3f78")
        l.fill(ell(0, 0, 26), rad((-7, -8), 34, (0, "#f4f6ff"), (0.5, "#b9c2ee"), (1, "#6d78c0")))
        for az, h, r in ((-22, -9, 6.5), (24, -4, 5), (-4, 11, 7.5), (38, 11, 3.5), (-58, 6, 4), *(((150, -6, 7), (205, 9, 6)) if rolls or t.enters else ())):
            q = math.sqrt(26 * 26 - h * h)

            def turn(f, az=az):
                own = 0 if t.enters else 1.3 * t.live(sway(17))(f)
                return az + own + (rolls(f) if rolls else 0) + (1.6 * (pencil(f) - begins - 360) if t.enters else 0)
            steps = 2 if rolls else 3 if t.enters else swing()
            on = B(lambda f, turn=turn: 100 if cos(turn(f)) > 0.04 else 0, 1)
            if not any(on.fn(f) for f in range(END + 1)):
                continue
            p = l.group(pivot=(0, h), d=B(lambda f, turn=turn, q=q: (q * sin(turn(f)), 0), steps), s=B(lambda f, turn=turn: (100 * max(cos(turn(f)), 0.1), 100), steps), o=on if rolls or t.enters else 100)
            p.fill(ell(0, h, r), "#6d78bd")
            p.stroke(arc(0, h, r - 0.6, r - 0.6, 20, 160, 3), "#ffffff", 2.2, o=80)
        if t.plays and back is False:
            # It sees that it is seen.
            for q in (-1, 1):
                e = l.group(pivot=(q * 9, 0), s=B(act(t, (0, 0), (72, 0, "out"), (78, 1.15), (84, 1), (100, 1), (104, 0), (END, 0)), 2).map(lambda v: (100 * v,) * 2))
                e.fill(ell(q * 9.6, 0, 9, 11), "#ffffff")
                e.fill(ell(q * 9.6 - 1.8, 1.6, 4.8, 6), "#23204e")
        if t.plays and back:
            for q in (-1, 1):
                e = l.group(pivot=(q * 9, -8), s=B(act(t, (0, 0), (84, 0, "out"), (88, 1), (109, 1), (111, 0.1), (114, 1), (shuts, 1), (shuts + 6, 0), (END, 0)), 2).map(lambda v: (100 * min(3 * v, 1), 100 * v)))
                e.fill(ell(q * 9.6, -8, 9, 11), "#ffffff")
                e.fill(ell(q * 9.6 - 2, -5.4, 4.8, 6), "#23204e")

    def half(a0, r1, r2, lap=0):
        return join(arc(*c, r1, r1, a0 - lap, a0 + 180 + lap, 6), arc(*c, r2, r2, a0 + 180 + lap, a0 - lap, 6))

    def drawn(a0, r1, r2, lap=0):
        """As much of a half as the moon has drawn: from where it began, round to where it is. The half behind has two such
        pieces, for it begins in the middle of it."""
        if not t.enters:
            return half(a0, r1, r2, lap)
        out = []
        for lo, hi in ((a0 - lap, a0 + 180 + lap), (a0 - lap + 360, a0 + 180 + lap + 360)):
            lo, hi = max(lo, begins - (1.5 if lap else 0)), min(hi, begins + 360)
            if hi <= lo:
                continue

            def now(f, lo=lo, hi=hi):
                b = clamp(pencil(f), lo + 0.05, hi) if pencil(f) < hi else hi
                return join(arc(*c, r1, r1, lo, b, 6), arc(*c, r2, r2, b, lo, 6))
            seen = [f for f in range(END + 1) if lo < pencil(f)]
            a, b = max(min(seen) - 1, 0), min([f for f in range(END + 1) if pencil(f) >= hi] or [END])
            out.append(Morph(now, [a, *range(a + 2, b, 2), b]))
        return out

    def ring_half(name, a0):
        # A circle seen at an angle is a circle made flat: one scale tips the whole ring. It is a plate with a side.
        l = t.layer(name, root, ip=paints if t.enters else 0)
        lap = 0 if a0 else 2                 # the front half laps over the back one, or a hair of light shows between them
        g = l.group(pivot=c, s=size, d=B(lambda f: (0, 9 * cos(lean(f))), keys))
        g.fill(drawn(a0, 281, 199, lap), "#7a3a04")
        g = l.group(pivot=c, s=size)
        g.fill(drawn(a0, 280, 200, lap), GOLD.dark)
        g.fill(drawn(a0, 270, 237, lap), lin((0, 100), (512, 420), "#fff2a0", "#f0ae3c", "#ffe68c", "#fff9cf", "#f3b845", "#d98b22", "#ffe17a"))
        g.fill(drawn(a0, 254, 250), "#a85510", o=75)
        g.fill(drawn(a0, 230, 210, lap), lin((0, 100), (512, 420), "#bff6ff", "#4fb4e6", "#d8fbff", "#7fd6f5", "#2f86cf", "#a6ecff"))
        shine_ = arc(*c, 266, 266, a0 + 4, a0 + 176, 8)
        g.stroke(shine_, "#fffbd8", 3.4, o=B(lambda f: 85 * smooth((f - closed + 4) / 10), 3) if t.enters else 85)

    def rocks(name, front):
        for i in range(10):
            def ang(f, i=i):
                return 36 * i + 20 + run(f)
            here = B(lambda f, ang=ang: 100 if (sin(ang(f)) > 0) == front else 0, 1)
            if not any(here.fn(f) for f in range(END + 1)):
                continue
            k, pace, up, pop = 0.98 if i % 2 else 0.8, 9, (lambda f: 0.0), (lambda f: 1.0)
            if t.enters:
                # It lights up when the moon has been there, one after another.
                met = next((f for f in range(paints, closed + 1) if pencil(f) >= begins + (ang(f) - begins) % 360), closed) + 5
                pop, pace = keyed((0, 0.0), (met, 0.0, "out"), (met + 7, 1.5), (met + 17, 0.9), (met + 27, 1), (END, 1)), [0, met, *range(met + 2, met + 28, 3), *range(met + 34, END, 9)]
            if t.again:
                # They hop out of its way.
                hits = [f for f in range(lands, leaves) if ((a_(f) - ang(f) + 14) % 360) < ((a_(f + 1) - ang(f + 1) + 14) % 360) - 180 or ((a_(f) - ang(f) + 14) % 360) - 180 > ((a_(f + 1) - ang(f + 1) + 14) % 360)]
                up = (lambda f, hits=hits: max([46 * 4 * q * (1 - q) for h in hits for q in [clamp((f - h + 3) / 20)]] or [0]))
                pace = sorted({*range(0, END, 9), END, *[g for h in hits for g in range(h - 3, h + 19, 3) if 0 < g < END]})
            l = t.layer(name, root, pivot=(0, 0), d=B(frozen(lambda f, ang=ang, up=up: (c[0] + 253 * cos(ang(f)), c[1] - 4 + 253 * flat(f) * sin(ang(f)) - up(f)), lambda f, h=here: h.fn(f) > 0), pace),
                        s=B(lambda f, ang=ang, k=k, pop=pop: (100 * k * pop(f) * (1 + 0.2 * sin(ang(f))),) * 2, pace), o=here)
            col = ("#ff245c", "#54dcff")[i % 2]
            g = poly((-11, -4), (-4, -12), (6, -11), (12, -2), (5, 11), (-7, 9))
            l.stroke(g, GOLD.dark, 9)
            l.fill(g, lin((-10, -10), (10, 10), tone(col, 0.18, 0.6), col, tone(col, -0.2)))
            l.fill(poly((-11, -4), (-4, -12), (0, -2)), "#ffffff", o=70)

    ring_half("ring back", 180)
    rocks("rock back", False)
    moon("moon behind", True)

    # ---- the ball: its pole leans to the eye as the ring does
    hub = t.null("ball", root, pivot=c, s=B(lambda f: (100 * big(f),) * 2, 3 if t.enters or t.plays or t.again else 60))
    ball = t.layer("ball", hub)
    b = ell(*c, R)
    ball.stroke(b, "#7d2c12", 17)
    ball.fill(b, rad((204, 196), 236, (0, "#fff6c4"), (0.3, "#ffd267"), (0.58, "#f59b3a"), (0.82, "#d9602a"), (1, "#8c2a3c")))
    skin = t.layer("bands", hub).clip(b)

    def lat(f, h, amp=0.0, m=3, ph=0.0):
        """The circle at height h above the middle (down is positive), as much of it as is seen."""
        r, p = math.sqrt(R * R - h * h), lean(f)
        edge_ = math.degrees(math.acos(clamp(h * sin(p) / (r * cos(p)), -1, 1)))
        out = []
        for i in range(-4, 5):
            a = edge_ * i / 4
            out.append((c[0] + r * 1.02 * sin(a), c[1] + (h + amp * sin(m * (a - yaw(f)) + ph)) * cos(p) + r * 1.02 * cos(a) * sin(p)))
        return out

    def belt(h0, h1, col, o, amp, m, ph):
        def at(f):
            return Path([*spline(*lat(f, h0, amp, m, ph), closed=False).pts, *spline(*reversed(lat(f, h1, amp, m, ph + 60)), closed=False).pts])
        skin.fill(Morph(at, keys if not t.plays else [*range(0, 156, 6), *range(156, END, 6), END]), col, o=o)
    belt(-131, -112, "#c94a2c", 80, 2, 3, 20)
    belt(-86, -68, "#fff2c0", 85, 3, 3, 110)
    belt(-54, -30, "#dd5b33", 78, 4, 2, 0)
    belt(-7, 15, "#1f9fae", 82, 4, 2, 150)
    belt(40, 54, "#fff0b0", 70, 3, 3, 70)
    belt(74, 112, "#a83248", 78, 3, 3, 45)
    # Storms cross the face; the great one has an eye.
    for a0, h, r, col, rim in ((-34, -19, 26, "#ff5a3c", "#fff0c0"), (46, -80, 13, "#ffe08a", "#b8452a"), (150, -40, 17, "#fff6d0", "#e8763a"), (232, 30, 15, "#ffe08a", "#b8452a")):
        q = math.sqrt(R * R - h * h)

        def spot_at(f, a0=a0, h=h, q=q):
            a, p = a0 + yaw(f), lean(f)
            return round(q * sin(a), 1), round(h * cos(p) + q * cos(a) * sin(p), 1), cos(a) * cos(p) - h / R * sin(p)
        if all(spot_at(f)[2] <= 0.05 for f in range(END + 1)):
            continue
        held = frozen(spot_at, lambda f, g=spot_at: g(f)[2] > 0.05)
        at_, wide_, on = B(lambda f, g=held: g(f)[:2], keys), (lambda f, g=held, a0=a0: 100 * max(abs(cos(a0 + yaw(f))), 0.08) if g(f)[2] > 0.05 else 8), B(lambda f, g=spot_at: 100 if g(f)[2] > 0.05 else 0, 1)
        if t.plays and r == 26:
            awake(t, skin.group(pivot=c, d=at_, s=B(lambda f, w=wide_: (w(f), 100), keys)), hub, held, wide_, keys, c, r, col, rim, opens, shuts)
            continue
        s = skin.group(pivot=c, d=at_, s=B(lambda f, w=wide_: (w(f), 100), keys), o=on)
        storm(s, c, r, col, rim)
    # The light does not lean with the ball: it comes from the upper left.
    light = t.layer("light", hub).clip(b)
    light.fill(b, rad((200, 190), 240, (0, "#ffffff", 0.42), (0.28, "#ffffff", 0), (0.58, "#5a1430", 0), (1, "#3a0a34", 0.8)))
    dim = t.layer("shadow of the ring", root).clip(b)
    if t.enters:
        dim.tr["o"] = B(lambda f: 100 * smooth((f - closed + 14) / 20), 4)
    cast = dim.group(pivot=c, d=(0, 26), s=size)
    cast.fill(half(0, 262, 214), "#4a1030", o=34)
    light2 = t.layer("rim", hub).clip(b)
    light2.stroke(arc(*c, R - 8, R - 8, -8, 92), "#ff8a5c", 10, o=75)
    light2.stroke(arc(*c, R - 10, R - 10, 180, 274, 5), "#fffce0", 8, o=90)
    light2.fill(ell(198, 178, 26, 15, -38), "#ffffff", o=62)
    t.layer("edge", hub).stroke(b, lin((150, 150), (360, 380), "#c9601a", "#a03c1c", "#5e1c2c"), 8)
    ring_half("ring front", 0)
    rocks("rock front", True)
    if t.enters:
        # What it draws with: a light that runs before it and goes out where the ends meet.
        x, y = on_ring(closed, begins + 360, 238, 0)
        spark(t, x, y, closed - 5, 74, dur=28, drift=(0, 0), tint="#ffd98a")
    moon("moon", False)
    if t.enters:
        spark(t, 196, 168, 128, 44, parent=root, dur=40)
    elif t.plays:
        spark(t, 196, 168, 138, 44, parent=root, dur=36)
    elif t.again:
        spark(t, 196, 168, 136, 44, parent=root, dur=38)
    else:
        spark(t, 196, 168, 22, 42, parent=root, dur=40)
        spark(t, 336, 316, 108, 38, parent=root, dur=40)


def storm(s, c, r, col, rim):
    """A storm on the face of the planet."""
    s.fill(ell(*c, r * 1.62, r * 0.98), rim, o=90)
    s.fill(ell(*c, r * 1.34, r * 0.75), col)
    s.stroke(arc(*c, r * 0.9, r * 0.42, 150, 380, 4), mix(col, "#ffffff", 0.55), 3.6, o=90)
    s.fill(ell(*c, r * 0.42, r * 0.2), mix(col, "#7a1420", 0.55))


def awake(t, s, hub, at, wide, keys, c, r, col, rim, opens, shuts):
    """The great storm, which is an eye: it grows, its lids open, and there is somebody. `s`: its place on the planet."""
    grown = act(t, (0, 0), (8, 0), (opens, 1), (shuts + 4, 1), (shuts + 24, 0), (END, 0))
    up = (lambda f: -26 * grown(f))
    # How far the lids are apart: a crack, and then at once; a wink with the lower lid coming up.
    open_ = act(t, (0, 0), (opens - 3, 0), (opens + 1, 0.10), (opens + 6, 0.10, "out"), (opens + 13, 1.12), (opens + 21, 1), (58, 1), (61, 0.05), (66, 1), (75, 1, "out"), (81, 1.2), (96, 1.12), (103, 0.95), (108, 0.95), (112, 0.0), (118, 0.0), (shuts - 3, 0.6), (shuts + 1, 0.5), (shuts + 7, 0), (END, 0))
    lx = act(t, (0, 0), (opens + 12, 0), (40, 0), (45, -22), (55, -22), (63, 22), (73, 22), (80, 24), (98, 24), (105, 0), (END, 0))
    ly = act(t, (0, 0), (45, 0), (55, 1), (63, 2), (73, 2), (79, -15), (98, -15), (105, 2), (END, 0))
    glad = act(t, (0, 0), (100, 0), (110, 1), (118, 1), (shuts - 2, 0), (END, 0))
    quick = [*range(0, 24, 4), *range(24, 150, 2), *range(152, END, 7), END]

    def lids(f, grow=0.0):
        """The slit between the lids round (0, 0): an almond."""
        q, w = open_(f), 58 * lerp(0.42, 1, grown(f)) + grow
        a, b, e = 42 * q + grow, 34 * q + grow, 24 * glad(f)
        return Path([(-w, 0, -w * 0.86, b * 0.86 - 0.7 * e, -w * 0.86, -a * 0.86 - 0.7 * e), (0, -a - e, -w * 0.46, -a - e, w * 0.46, -a - e), (w, 0, w * 0.86, -a * 0.86 - 0.7 * e, w * 0.86, b * 0.86 - 0.7 * e), (0, b - e, w * 0.46, b - e, -w * 0.46, b - e)])

    def placed(f):
        x, y, _ = at(f)
        return c[0] + x, c[1] + y + up(f), wide(f) / 100
    # The storm grows into what lies round an eye.
    g = s.group(pivot=c, d=B(lambda f: (0, up(f)), 3), s=B(lambda f: (100 * lerp(1, 1.86, grown(f)), 100 * lerp(1, 2.32, grown(f))), 3))
    g.fill(ell(*c, r * 1.62, r * 0.98), rim, o=90)
    g.fill(ell(*c, r * 1.34, r * 0.75), col)
    h = g.group(o=B(lambda f: 100 * (1 - smooth(grown(f) * 2.2)), 3))
    h.stroke(arc(*c, r * 0.9, r * 0.42, 150, 380, 4), mix(col, "#ffffff", 0.55), 3.6, o=90)
    h.fill(ell(*c, r * 0.42, r * 0.2), mix(col, "#7a1420", 0.55))
    a, b = opens - 6, shuts + 14

    def lay(path):
        """Onto the canvas of the ball."""
        def now(f):
            x, y, k = placed(f)
            return path(f).map(lambda u, v: (x + u * k, y + v))
        return Morph(now, quick, 0, END)
    line = t.layer("lashes", hub, ip=a, op=b, o=K((a, 0), (a + 5, 100), (b - 7, 100), (b, 0)))
    slit = lay(lids)
    line.stroke(slit, "#6d1b16", 15)
    eye = t.layer("eye", hub, ip=a, op=b).clip(slit)
    ball_ = eye.group(d=B(lambda f: placed(f)[:2], quick))
    ball_.fill(ell(0, 0, 80, 60), rad((-10, -14), 78, (0, "#ffffff"), (0.6, "#fdf6e6"), (1, "#e6c9b0")))
    iris = ball_.group(d=B(lambda f: (lx(f), ly(f)), quick), s=B(act(t, (0, 100), (75, 100, "out"), (81, 84), (96, 88), (106, 112), (shuts, 112), (END, 100)), 3).map(lambda v: (v, v)))
    iris.fill(ell(0, 0, 30), "#0b3f55")
    iris.fill(ell(0, 0, 25.5), rad((0, 9), 30, (0, "#7ff0ee"), (0.5, "#1fb0c2"), (1, "#0f6c8e")))
    iris.fill(ell(0, 0, 14), "#120c26")
    iris.fill(ell(-9, -10, 7.5), "#ffffff")
    iris.fill(ell(8, 9, 3.6), "#ffffff", o=85)
    ball_.fill(ell(0, -44, 74, 26), "#5a1430", o=26)
