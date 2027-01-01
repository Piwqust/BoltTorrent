// story
"use strict";
// The mark of a category is its folder. Four downloads finish above one wide folder that all of them used to go to. As each is complete, the small square of its category drops out of its row, lands beside that folder and grows into one
// of its own, as large as a third of the picture, and the one for all gives way; the file falls into the folder that came for it. The fourth has no category, and it goes where "Move finished downloads to" says.
// It runs in real time: what is left at 0.00 is the speed times the seconds to the end (1.4 GB at 52 MB/s, 412 MB at 24, 2.1 GB at 61, 1.9 GB at 45).
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 four downloads, one folder for all                                                            still, one reads
//  1.25 the first is complete: its green square falls (1.60), grows into D:\Films and pushes the wide folder aside (the move of this film), the picture lands in it (2.25)
//  2.25 the second, D:\Audio · 2.75 the third, E:\Photos: the same push, each time the one for all is narrower
//  3.50 the fourth has no category: into D:\Finished (4.45)                                            still, 5.75 the poster
//  7.00 the list runs on to the next four, the folders go down one after another, the one for all comes up, wide: the beginning                                 8.00
{
  const D = 8, H = 960, X0 = 40, CW = 1360, CY = 32, RH_ = 106, FB = 924, FH = 334, PIT = 222, LANE = 345, FW_ = 325, OUT = 7, F = { fam: "Inter", w: 500, track: 0 };
  const L_ = [["Harbour at dawn", "harbour", 1434, "1.4 GB", 52, 1.25, "Films", "D:\\Films", "↑ 3.4 MB/s"], ["Night drive", "night", 412, "412 MB", 24, 2.25, "Audio", "D:\\Audio", "↑ 1.1 MB/s"], ["Alpine lakes", "lakes", 2150, "2.1 GB", 61, 2.75, "Photos", "E:\\Photos", "↑ 2.6 MB/s"], ["Red dunes", "dunes", 1946, "1.9 GB", 45, 3.5, "", "D:\\Finished", "↑ 1.9 MB/s"]];
  const LANDS = .36, IN = .98, t_ = (g, s, x, y, z, c, o = {}) => txt(g, s, x, y, z, c, { ...F, ...o }), tw = (g, s, z, w = 500) => wide(g, s, z, w, "Inter", 0), jolt = (t, T, a, f = 24, z = 9) => t < T ? 0 : a * Math.exp(-z * (t - T)) * Math.sin(f * (t - T));
  const have = (i, t) => clamp(1 - L_[i][4] * (L_[i][5] - t) / L_[i][2]), PC = L_.map((r, i) => { const l = [[Math.floor(100 * have(i, 0)) + "%"]]; for (let T = .25; T < r[5] - .1; T += .25) { const s = Math.floor(100 * have(i, T)) + "%"; if (s !== l.at(-1).at(-1)) l.push([T, s]); } return [...l, [r[5], "100%"], [r[5] + IN + .05, "0.00×"]]; }), NOW = L_.map(r => [["↓ " + r[4].toFixed(1) + " MB/s"], [r[5] + .04, "Moving"], [r[5] + IN + .15, r[8]]]);
  const art = (g, n, x, y, s, r) => clip(g, x, y, s, s, r, () => { g.save(); g.translate(x, y); g.scale(s / 100, s / 100); ART[n](g, 99); g.restore(); }), DOTX = L_.map(r => 160 + [84, 110, 84, 0][L_.indexOf(r)] + 36);
  function row_(g, i, t) {
    const [n, a, , size, , T, cat] = L_[i], y = CY + RH_ * i, end = t > T, flown = t > T + .08, back = spring(t - T - .5, 2, .8), lit = io(t, T, T + .1) * (1 - io(t, T + .5, T + 1));
    if (lit > .01) { g.fillStyle = mix(C.card, C.text, .07 * lit); g.fillRect(X0, y, CW, RH_ - 1); }
    rr(g, 64, y + 16, 74, 74, 18, mix(C.card, C.text, .09)); if (!flown) art(g, a, 64, y + 16, 74, 18); else if (back > .01) clip(g, 64, y + 16, 74, 74, 18, () => art(g, a, 64, y + 16 + 78 * (1 - back), 74, 18));
    t_(g, n, 160, y + 48, 40, C.text); t_(g, size, 160, y + 86, 31, C.t3, { w: 400 }); if (cat) { const k = end ? spring(t - T - .55, 2.2, .7) : 1; if (k > .01) turned(g, DOTX[i], y + 75.5, 0, k, k, () => rr(g, -10, -10, 20, 20, 6, tagInk(cat))); t_(g, cat, DOTX[i] + 22, y + 86, 31, C.t3, { w: 400 }); }
    const sd = io(t, T + IN, T + IN + .35), f = have(i, t); fig(g, PC[i], t, 660, y + 48, 40, C.text, { w: 600, track: 0 }); rr(g, 660, y + 70, 380, 12, 6, mix(C.card, C.text, .12)); const w = lerp(380 * f, 12, sd); rr(g, 660, y + 70, w, 12, 6, mix(C.down, C.text, io(t, T, T + .2)));
    g.save(); g.translate(1352, y + 53); g.scale(2.75, 2.75); pill(g, 0, 0, t, NOW[i], 1 - io(t, T + .2, T + .3)); g.restore(); if (i < 3) { g.fillStyle = C.line; g.fillRect(160, y + RH_ - 1, CW, 2); }
  }
  // a folder: its back with the tab, what is in it, its front with the words. x its left edge, w, h its size, k how far it is there
  const back_ = (g, x, w, h, c, dy) => { const y = FB - h + dy, k = clamp(h / FH), tw_ = Math.min(w * .5, 190); rr(g, x, y - 30 * k, tw_, 80 * k, 18 * k, c); rr(g, x, y, w, h - 8, Math.min(26, h / 2.5), c); }, front_ = (g, x, w, h, c, dy) => { const fh = PIT * h / FH; rr(g, x, FB - fh + dy, w, fh, Math.min(26, fh / 2.5), c); };
  const push = (i, t) => spring(t - L_[i][5] - LANDS, 1.75, .74), DARK_ = "#2b2c31", DARKB = "#17181a";
  function folders(g, t) {
    const down = i => 480 * into(t, OUT + .05 * i, OUT + .42 + .05 * i), room = [0, 1, 2].reduce((a, i) => a + LANE * Math.max(0, push(i, t)), 0), gx = X0 + room, gw = X0 + CW - gx, hit = i => jolt(t, L_[i][5] + IN, 13);
    // where the file is: out of its tile, over its folder, in it
    const file = i => { const [, a, , , , T] = L_[i], q = t - T - .08; if (q <= 0) return; const u = smooth(q / .62), v = ei((q - .6) / .3), s = lerp(74, 250, smooth(q / .5)), x = lerp(64, X0 + LANE * i + (FW_ - 250) / 2, u), y = lerp(lerp(CY + RH_ * i + 16, 470, u) - 30 * Math.sin(Math.PI * u), FB - FH - 42, v) + (v >= 1 ? hit(i) * 1.4 : 0) + down(i); const air = Math.sin(Math.PI * clamp(q / .9)); if (air > .02) shade(g, x, y, s, s, 24, "0,0,0", .4 * air, 12, 6, 2.6); art(g, a, x, y, s, lerp(18, 24, u)); };
    back_(g, gx, gw, FH, DARKB, down(3)); for (let i = 0; i < 3; i++) OWN[i](() => { const h = 22 + (FH - 22) * spring(t - L_[i][5] - LANDS, 1.9, .72), T = L_[i][5] + LANDS; if (t < T) return; const c = tagInk(L_[i][6]); back_(g, X0 + LANE * i, lerp(22, FW_, push(i, t)), h, mix(c, INK, .34), down(i)); });
    for (let i = 0; i < 4; i++) OWN[i](() => file(i));
    { const dy = hit(3) + down(3); front_(g, gx, gw, FH, DARK_, dy); const gone = io(t, L_[2][5] + .16, L_[2][5] + .36), up = io(t, L_[2][5] + .36, L_[2][5] + .62); clip(g, gx, FB - PIT + dy, gw, PIT, 26, () => { if (gone < 1) clip(g, gx, FB - 166 + dy, gw, 54, 0, () => t_(g, "Move finished downloads to", gx + 34, FB - 128 + dy - 60 * gone, 36, C.t2)); t_(g, "D:\\Finished", gx + lerp(34, 26, up), FB - 62 + dy - 24 * up, lerp(56, 48, up), C.text, { w: 600 }); }); }
    for (let i = 0; i < 3; i++) OWN[i](() => {
      const [, , , , , T, cat, path] = L_[i], t0 = t - T; if (t0 < .02) return; const c = tagInk(cat), x = X0 + LANE * i;
      if (t0 < LANDS) { const k = t0 / LANDS, px = lerp(DOTX[i], x + 11, out(t0, 0, LANDS)), y0 = CY + RH_ * i + 75.5, py = y0 - 26 * Math.sin(Math.PI * clamp(k * 2.4)) * (k < .417 ? 1 : 0) + (FB - 11 - y0) * ei(k), z = lerp(20, 24, k); rr(g, px - z / 2, py - z / 2, z, z, 7, c); return; }
      const h = 22 + (FH - 22) * spring(t0 - LANDS, 1.9, .72), w = lerp(22, FW_, push(i, t)), dy = hit(i) + down(i); front_(g, x, w, h, c, dy); const q = spring(t0 - LANDS - .1, 1.9, .9); clip(g, x, FB - PIT * h / FH + dy, w, PIT * h / FH, 20, () => t_(g, path, x + 26, FB - 86 + dy + 130 * (1 - q), 48, INK, { w: 600 }));
    });
  }
  // the one for all, as it comes up for the next four
  const wide_ = (g, t) => { const dy = 480 * (1 - spring(t - OUT - .32, 1.7, .84)); if (dy > 470) return; back_(g, X0, CW, FH, DARKB, dy); front_(g, X0, CW, FH, DARK_, dy); t_(g, "Move finished downloads to", X0 + 34, FB - 128 + dy, 36, C.t2); t_(g, "D:\\Finished", X0 + 34, FB - 62 + dy, 56, C.text, { w: 600 }); };
  film({ title: "Four downloads in BoltTorrent over one wide folder, D:\\Finished, the one from Move finished downloads to. Each time one is complete, the coloured square of its category falls out of its row and grows into a folder of its own, D:\\Films, D:\\Audio, E:\\Photos, and the wide one gives way. The file falls into the folder of its category. The fourth has no category and goes to D:\\Finished.",
    w: FW, h: H, dur: D, calm: 5.75, rest: true, tol: .35, mtol: .5, draw(g, t) { ground(g, H, () => {
      const run = smooth((t - OUT) / .75), ch = RH_ * 4; shade(g, X0, CY, CW, ch, 34, "40,43,0", .42, 12, 5, 2.6);
      clip(g, X0, CY, CW, ch, 34, () => { g.fillStyle = C.card; g.fillRect(X0, CY, CW, ch); g.save(); g.translate(0, -ch * run); for (let i = 0; i < 4; i++) OWN[i](() => row_(g, i, t)); g.restore(); if (run > 0) { g.save(); g.translate(0, ch * (1 - run)); for (let i = 0; i < 4; i++) OWN[i + 4](() => row_(g, i, Math.max(-1, t - D))); g.restore(); } }); rr(g, X0 + 1, CY + 1, CW - 2, ch - 2, 33, null, { line: C.edge, lw: 2 });
      if (t < OUT + .62) folders(g, t); if (t > OUT + .3) wide_(g, t);
    }); } });
}
