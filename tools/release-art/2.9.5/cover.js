// story
"use strict";
// The cover, "BoltTorrent 2.9.5: quiet awards". With 2.9.4 an award is a card that lies down on the very word it is about. With 2.9.5 the same card goes into the bar below as one line, the line folds up into a small cup, and the
// word can be read again.
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 2.9.5: the words, and under them the bar with the cup, the still of the cover                              until 2.0
//  2.00 the corner turns back to 2.9.4: the cup bursts out of the bar as the card and covers "awards" (2.5)        still until 4.5
//  4.50 2.9.5: the card draws together and lands in the bar as its line (5.1), the bar feels it                    one reads
//  6.50 the line folds to the right, the rocket leaves, the cup stands in its place (7.0)                          still until 9.0
{
  const D = 9, H = 480, OLD = 2, NEW = 4.5, FOLD = 6.5, SZ = 248, BX = 60, BY = 380, BW = 1320, BH = 76, MID = BY + BH / 2, CARD = [598, 96, 782, 274], PLATE = "#26272c", T2 = "#a6a7ae", TS = 36, SIGN = 60, XR = BX + BW - 28;
  const tro = (g, x, y, s) => { g.save(); g.translate(x - s / 2, y - s / 2); g.scale(s / 100, s / 100); g.drawImage({ href: "trophy:up_1t@2" }, 0, 0, 100, 100); g.restore(); };
  // 1 the card, 0 in the bar · 1 the line with its words, 0 the cup
  const card_ = t => t < OLD ? 0 : t < NEW ? 1 : 1 - spring(t - NEW - .04, 1.75, .9), pop_ = t => t < NEW ? spring(t - OLD - .05, 2, .78) : 1, line_ = t => t < OLD ? 0 : t < FOLD ? 1 : 1 - smooth((t - FOLD) / .46);
  const jolt = (t, T, a) => t < T ? 0 : a * Math.exp(-10 * (t - T)) * Math.sin(25 * (t - T)), F = { fam: "Inter", track: -.01 };
  film({ title: "BoltTorrent 2.9.5: quiet awards. In 2.9.4 a card with a rocket, New award, Terabyte, lies over the word awards. In 2.9.5 it goes into the thin bar below as one line, and the line folds up into a small cup.", w: FW, h: H, dur: D, calm: .8, tol: .3, mtol: .5, ptol: 3, rest: true, draw(g, t) { ground(g, H, () => {
    const m = card_(t), k = clamp(m), f = line_(t), by = jolt(t, NEW + .36, 9) + jolt(t, OLD + .02, -6);
    txt(g, "quiet awards", 46, 306, SZ, INK, { w: 600, track: -.045 });
    brandName(g, 60, 42, 262, INK, INK); odo(g, [["2.9.5"], [OLD, "2.9.4"], [NEW, "2.9.5"]], t, FW - 60, 76, 47, INK, { al: "right", track: -.02, d: .34 });
    // the bar
    rr(g, BX, BY + by, BW, BH, 24, INK); [["arrow-down", "6.0 MB/s", 104], ["arrow-up", "2.0 MB/s", 338]].forEach(([ic, s, x], i) => OWN[i](() => { icon(g, ic, x, MID + by, 30, T2, { lw: 2.4 }); txt(g, s, x + 26, MID + by + 12.5, TS, T2, { ...F, w: 500 }); }));
    // the line in the bar: its words are as wide as f lets them
    const a = "New award:", b = "Terabyte", wa = wide(g, a, TS, 500, "Inter", -.01), wb = wide(g, b, TS, 600, "Inter", -.01), all = 18 + wa + 11 + wb, room = all * f, sx = XR - room - SIGN / 2;
    // out of the cup it comes whole, and grows
    g.save(); { const z = pop_(t); g.translate(XR - SIGN / 2, MID); g.scale(z, z); g.translate(SIGN / 2 - XR, -MID); }
    if (m > .003 && pop_(t) > .01) { const L0 = [XR - all - SIGN - 12, BY + 5, all + SIGN + 24, BH - 10], r = L0.map((v, i) => lerp(v, CARD[i], m)), q = smooth(k * 1.6); shade(g, ...r, lerp(20, 40, k), "40,43,0", .5 * k, 12, 6, 3 * k + .01); rr(g, ...r, lerp(20, 40, k), mix(INK, PLATE, q)); if (k > .25) icon(g, "close", r[0] + r[2] - 46, r[1] + 46, 32 * io(k, .25, .9), T2, { lw: 2 }); }
    // the words go from their places on the card to those of the line, the name first to the side and then down, so that neither runs over the other
    const cx = CARD[0] + 306, ta = lerp(XR - all + 18, cx, m), ya = lerp(MID + 12.5 + by, CARD[1] + 122, m), sb = lerp(TS, 88, k * k), edge = lerp(XR + 12, CARD[0] + CARD[2], m) - lerp(12, 40, k) - wb * sb / TS, tb = Math.min(edge, lerp(XR - wb, cx - 3, k * k * k)), yb = lerp(MID + 12.5 + by, CARD[1] + 200, m), words = () => { const c = mix(T2, LEMON, k); txt(g, "New award", ta, ya, lerp(TS, 40, m), c, { ...F, w: 500 }); if (k < .2) txt(g, ":", XR - 11 - wb, ya, TS, c, { ...F, w: 500, al: "right", a: 1 - k * 5 }); inZ(g, tb, yb, sb / 88, () => txt(g, b, 0, 0, 88, "#f2f2f3", { ...F, w: 600 })); };
    if (f > .01 && pop_(t) > .01) { if (f < 1) clip(g, XR - room, BY, room, BH, 0, () => { g.save(); g.translate(all - room, 0); words(); g.restore(); }); else words(); }
    // the rocket, and the cup in its place
    const go = t < OLD ? 1 : t < FOLD ? 1 - smooth((t - OLD) / .12) : 0, fly = t < FOLD ? 0 : smooth((t - FOLD - .1) / .3), cup = t < OLD ? 1 : t < FOLD ? go : spring(t - FOLD - .3, 2.3, .66), X = XR - SIGN / 2;
    if (t > OLD && fly < 1) { const z = 1 - fly; if (z > .01 && pop_(t) > .01) tro(g, lerp(sx, CARD[0] + 160, m), lerp(MID + by, CARD[1] + CARD[3] / 2, m), lerp(SIGN, 262, m) * z); }
    g.restore();
    if (cup > .01) turned(g, X, MID + by, 0, cup, cup, () => icon(g, "trophy", 0, 1, 50, LEMON, { lw: 2.1 }));
  }); } });
}
