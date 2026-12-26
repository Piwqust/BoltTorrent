// fold
"use strict";
// The pointer is the wind. It goes along the milestones, and what it brushes leans away from it, one after the other, swings back and stands; a leaf lets go. It comes back, and all lean the other way.
// In the bar above nothing jumps any more: the pointer goes by three icons, stops on the fourth, and there the needle swings over. The moves are the program's own (motion/alive.rs), stem by stem.
// Beats, a round of 11 s:
//  0.00 the pointer waits on the left; the first two still sway a little from its coming back                                                                the first frame
//  0.75 along the road to the right (the move of this film): sprout, tree, flag, grove, forest, taiga bend one after the other (1.75); leaves come down (3.0)             1.75 poster, 3.75 still
//  4.50 back to the left, quicker: they bend the other way (5.25)                                                                                      6.5 still
//  6.60 up to the bar, brushing the first of them once more, and along it, by three icons, and nothing of them moves; it stops on the gauge (8.2): the needle swings over · 9.55 on the gear: it turns by two teeth
// 10.90 back where it began                                                                                                                              11.0
{
  const D = 11, H = PHONE ? 206 : 244, W2 = U, BAR = PHONE ? 48 : 54, GY = H - (PHONE ? 58 : 60), S = PHONE ? 78 : 112, z = S / 24, INK_ = C.text, AHEAD = NIGHT ? "#a2a3ab" : "#77756e";
  // ---- the moves, as in the program: a stem in a gust and a breath after it
  const STIFF = 1.3, soft = u => { u = clamp(u); return u * u * (3 - 2 * u); }, TABLES = {};
  const table = (beat, damp) => TABLES[beat + "/" + damp] ??= (() => { const w = TAU / (beat / 1000), dt = .004, out = []; let x = 0, v = 0; for (let now = 0; now < 2360; now += 4) { const br = f => now >= f && now < f + 380 ? Math.pow(Math.sin(Math.PI * (now - f) / 380), 2) : 0, gust = br(0) + .35 * br(1040); v += (w * w * (gust - x) - 2 * damp * w * v) * dt; x += v * dt; out.push(x); } return out; })();
  const lean = (ms, [, beat, damp]) => { if (ms <= 0 || ms >= 2300) return 0; return table(beat, damp)[Math.min(589, Math.round((ms + 50) / 4))] * (1 - soft((ms - 1600) / 700)); };
  const way = (l, ms) => { let i = 0; while (i + 1 < l.length && ms >= l[i + 1][0]) i++; if (ms <= l[0][0] || i + 1 >= l.length) return ms <= l[0][0] ? l[0][1] : l[i][1]; return lerp(l[i][1], l[i + 1][1], soft((ms - l[i][0]) / (l[i + 1][0] - l[i][0]))); };
  // a part: its line, its solid drawing ("t": a thicker line, "f": filled), the foot it leans about, [degrees, a swing in ms, how soon it tires, so much later]
  const LEAF_ = "M10.5 12a1.5 1.15 0 1 0 3 0a1.5 1.15 0 1 0-3 0Z", P_ = (a, b, k, x, y, ...stem) => ({ line: new Path2D(a), solid: new Path2D(b || a), k, x, y, stem });
  const PARTS = {
    shoot: [P_("M9 21V14.5", 0, "t", 9, 21, 7.6, 960, .22, 0), P_("M9 14.5C9 8.6 13 4.5 20.5 4.5C20.5 10.6 16.4 14.5 9 14.5Z", 0, "f", 9, 14.5, 27, 960, .22, 40), P_("M9 18.4C6.6 18.4 4.4 17.2 3.5 14.6", 0, "t", 9, 18.4, 24, 820, .22, 130)],
    tree: [P_("M12 21.2V9.4M12 14.6L14.8 12", "M12 21.2V10.2", "t", 12, 21.2, 18, 1080, .22, 0), P_("M12 2.8a6.4 6.4 0 1 1 0 12.8a6.4 6.4 0 1 1 0-12.8Z", 0, "f", 12, 21.2, 25.5, 1080, .22, 60)],
    grove: [P_("M8 21.2V8.6", 0, "t", 8, 21.2, 15.5, 1080, .22, 0), P_("M8 2.8a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z", 0, "f", 8, 21.2, 22, 1080, .22, 60), P_("M18.6 21.2V13.6", 0, "t", 18.6, 21.2, 15, 900, .22, 0), P_("M18.6 9.8a3.2 3.2 0 1 1 0 6.4a3.2 3.2 0 1 1 0-6.4Z", 0, "f", 18.6, 21.2, 21, 900, .22, 60)],
    forest: [P_("M8.6 21.2V16.2", 0, "t", 8.6, 21.2, 14.4, 1000, .25, 0), P_("M8.6 2.8L13.2 9.6H11.6L15 16.2H2.2L5.6 9.6H4Z", 0, "f", 8.6, 21.2, 18, 1000, .25, 20), P_("M18.6 21.2V16.2", 0, "t", 18.6, 21.2, 13.2, 860, .25, 0), P_("M17.4 8.8L22 16.2H18.6", 0, "f", 18.6, 21.2, 16.4, 860, .25, 20)],
    taiga: [P_("M5 20V16.4", 0, "t", 5, 20, 12.8, 860, .25, 0), P_("M5.4 8.6L2 16.4H7L8.2 13.2Z", 0, "f", 5, 20, 15.4, 860, .25, 20), P_("M12 21.2V16.4", 0, "t", 12, 21.2, 13.6, 1000, .25, 0), P_("M12 2.8L17 16.4H7Z", 0, "f", 12, 21.2, 17, 1000, .25, 20), P_("M19 20V16.4", 0, "t", 19, 20, 12.8, 860, .25, 0), P_("M18.6 8.6L22 16.4H17L15.8 13.2Z", 0, "f", 19, 20, 15.4, 860, .25, 20)] };
  const LEAVES = { tree: [12, 11.6, 7, 2.6], grove: [8, 10.6, 4.6, .7] }, leaf = new Path2D(LEAF_), POLE = new Path2D("M5 21.5v-18");
  // the road: what is reached is solid, what is ahead a line. 60 copies were given away
  const ROAD = [["shoot", "Sprout", "1×", 1], ["tree", "Tree", "10×", 1], ["flag", "", "50×", 1], ["grove", "Grove", "100×", 0], ["forest", "Forest", "1000×", 0], ["taiga", "Taiga", "10 000×", 0]].slice(0, PHONE ? 4 : 6), N = ROAD.length, CELL = (W2 - 24) / N, mx = i => 12 + CELL * (i + .5), wood = n => { const l = PARTS[n].map(p => p.x); return [Math.min(...l), Math.max(...l)]; };
  // ---- the hand
  const IC = ["telescope", "rss", "satellite-dish", "gauge", "settings"].slice(PHONE ? 1 : 0), IS = PHONE ? 24 : 27, IGAP = PHONE ? 38 : 48, ix = i => W2 - (PHONE ? 38 : 46) - (IC.length - 1 - i) * IGAP, IY = BAR / 2 + .5, gi = IC.indexOf("gauge"), Y0 = GY - S * .7, Y1 = GY - S * (PHONE ? .92 : 1.02), X0 = PHONE ? 8 : 12, X1 = W2 - (PHONE ? 34 : 46);
  const HAND = [[-1, X0, Y0], [1.95, X1, Y1, 1.25, PHONE ? .12 : .07], [5.45, X0, Y0, .98, PHONE ? -.12 : -.07], [7.35, ix(0) - IGAP * (PHONE ? .75 : 1.3), IY + 9, .85, .05], [8.2, ix(gi) + 3, IY + 5, .9, 0], [9.55, ix(gi + 1) + 3, IY + 5, .42, .12], [D - .05, X0, Y0, 1, .1]], pos = q => path2(HAND, q);
  // each coming of the hand to a mark is a gust from its side; the first brings a leaf down
  const GUSTS = ROAD.map(() => []); { let was = ROAD.map(() => 0); for (let f = 1; f < D * 240; f++) { const q = f / 240, [x, y] = pos(q), [px] = pos(q - 1 / 240); ROAD.forEach((_, i) => { const on = Math.abs(x - mx(i)) < S * .4 && y > GY - S * 1.2 && y < GY + 6 ? 1 : 0; if (on && !was[i]) GUSTS[i].push([q, x > px ? 1 : -1, GUSTS[i].length % 2 === 0]); was[i] = on; }); } }
  const since = (t, T) => ((t - T) % D + D) % D * 1000, latest = (G, t) => G.reduce((b, e) => !b || since(t, e[0]) < since(t, b[0]) ? e : b, 0);   // a gust goes on over the end of the round
  const draw = (g, p, k, c) => { g.lineCap = g.lineJoin = "round"; if (k === "f") { g.fillStyle = c; g.strokeStyle = c; g.lineWidth = 2; g.fill(p); g.stroke(p); } else { g.strokeStyle = c; g.lineWidth = k === "t" ? 2.4 : 2; g.stroke(p); } };
  function mark(g, t, i) {
    const [n, , , got] = ROAD[i], c = got ? INK_ : AHEAD, G = GUSTS[i]; g.save(); g.translate(mx(i) - S / 2, GY - S * (n === "taiga" ? .915 : n === "flag" ? .895 : .9)); g.scale(z, z);
    if (n === "flag") {   // its cloth: one wave long, it goes along by twice its length and the wind lifts it
      const m = latest(G, t), ms = m ? since(t, m[0]) : 0, on = m && ms < 2100 ? ms : 0, gone = TAU * way([[0, 0], [2080, 2]], on), high = -way([[0, .94], [620, 1.5], [1180, 1.36], [2080, .94]], on), Y = x => high * (Math.sin(TAU * (x - 5) / 15 - gone) + Math.sin(gone) * (1 - (x - 5) / 15)), M = 12; draw(g, POLE, got ? "t" : "l", c);
      g.beginPath(); for (let k = 0; k <= M; k++) { const x = 5 + 15 * k / M; k ? g.lineTo(x, 3.5 + Y(x)) : g.moveTo(x, 3.5 + Y(x)); } for (let k = M; k >= 0; k--) { const x = 5 + 15 * k / M; g.lineTo(x, 13.5 + Y(x)); } g.closePath(); g.lineJoin = "round"; g.lineWidth = 2; g.strokeStyle = c; if (got) { g.fillStyle = c; if (g.both) g.both(); else { g.fill(); g.stroke(); } } else g.stroke(); g.restore(); return; }
    const [w0, w1] = wood(n), F = LEAVES[n], m = latest(G.filter(e => e[2]), t);
    PARTS[n].forEach((p, j) => { const all = G.reduce((s, [T, side]) => s + side * lean(since(t, T) - (side > 0 ? p.x - w0 : w1 - p.x) * 13 - p.stem[3], p.stem), 0), a = p.stem[0] * STIFF * Math.tanh(all / STIFF); g.save(); g.translate(p.x, p.y); g.rotate(a * Math.PI / 180); g.translate(-p.x, -p.y); OWN[j](() => draw(g, got ? p.solid : p.line, got ? p.k : "l", c)); g.restore(); });
    if (F && m) { const s = clamp((since(t, m[0]) - 340) / 1300), fall = soft(s), rock = 2.6 * Math.sin(9 * s) * s * (1 - s), a = clamp(Math.min(s / .12, (1 - s) / .35)); if (a > .01) { g.save(); g.globalAlpha *= a; g.translate(F[0] + m[1] * (F[2] + F[3] * fall) + rock - 12, F[1] + 9.4 * fall - 12); g.fillStyle = c; g.fill(leaf); g.restore(); } }
    g.restore();
  }
  // ---- the bar: nothing jumps, two answer the hand that stays
  const T1 = 8.27, T2 = 9.62, NEEDLE = [[0, 0], [400, 54], [540, 54], [980, -9], [1260, 0]], TURN = [[0, 0], [720, 97], [1000, 90]];
  const DIAL = new Path2D("M4.5 19a9 9 0 1 1 15 0M13 14a1 1 0 1 1-2 0a1 1 0 1 1 2 0"), HANDLE = new Path2D("m12 14l3.5-3.5"), HUB = new Path2D("M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0"), GEAR = new Path2D("m18.99 10.26l2.51.39v2.7l-2.51.39a7.2 7.2 0 0 1-.82 1.97l1.51 2.05l-1.92 1.92l-2.05-1.51a7.2 7.2 0 0 1-1.97.82l-.39 2.51h-2.7l-.39-2.51a7.2 7.2 0 0 1-1.97-.82l-2.05 1.51l-1.92-1.92l1.51-2.05a7.2 7.2 0 0 1-.82-1.97l-2.51-.39v-2.7l2.51-.39a7.2 7.2 0 0 1 .82-1.97L4.32 6.24l1.92-1.92l2.05 1.51a7.2 7.2 0 0 1 1.97-.82l.39-2.51h2.7l.39 2.51a7.2 7.2 0 0 1 1.97.82l2.05-1.51l1.92 1.92l-1.51 2.05a7.2 7.2 0 0 1 .82 1.97");
  const HOT = IC.map((_, i) => { const l = [[-9, 0]]; for (let f = 1; f < D * 120; f++) { const [x, y] = pos(f / 120), on = +(Math.abs(x - ix(i)) < IGAP / 2 && y < BAR); if (on !== l[l.length - 1][1]) l.push([f / 120, on, 5, 1]); } return t => clamp(chase(l, t)); });
  function bar(g, t) {
    brandName(g, PHONE ? 14 : 18, BAR / 2 - 8.5, PHONE ? 104 : 124); IC.forEach((n, i) => { const h = HOT[i](t), c = mix(C.t2, C.text, h); if (h > .01) rr(g, ix(i) - IGAP / 2 + 2, IY - IGAP / 2 + 2, IGAP - 4, IGAP - 4, 9, mix(C.win, C.up, h)); if (n !== "gauge" && n !== "settings") return icon(g, n, ix(i), IY, IS, c, { lw: 2 });
      g.save(); g.translate(ix(i) - IS / 2, IY - IS / 2); g.scale(IS / 24, IS / 24); if (n === "gauge") { draw(g, DIAL, "l", c); g.save(); g.translate(12, 14); g.rotate(way(NEEDLE, (t - T1) * 1000) * Math.PI / 180); g.translate(-12, -14); draw(g, HANDLE, "l", c); g.restore(); } else { g.save(); g.translate(12, 12); g.rotate((t < T2 ? 0 : way(TURN, (t - T2) * 1000) % 90) * Math.PI / 180); g.translate(-12, -12); draw(g, GEAR, "l", c); g.restore(); draw(g, HUB, "l", c); } g.restore(); });
    g.fillStyle = C.line; g.fillRect(0, BAR - .5, W2, 1);
  }
  inner({ title: "The marks of the milestones stand on a road: sprout, tree, flag, grove, forest, taiga. The pointer goes along them, and they sway one after the other as in a light wind that comes from its side; leaves fall. It goes back, and they lean the other way. In the bar above, three icons stand still as the pointer passes, and the needle of the gauge swings when it stops there.", dur: D, calm: 1.75, h: H, draw(g, t) {
    clip(g, 0, 0, W2, H, 15, () => { g.fillStyle = C.win; g.fillRect(0, 0, W2, H); bar(g, t);
      const RY = GY + 1.5, step = (a, b, c) => rr(g, a, RY, b - a, 5, 2.5, c), at_ = ROAD.map((_, i) => mx(i)); step(14, at_[2] + CELL * .16, C.fill); step(at_[2] + CELL * .16 + 3, W2 - 14, C.track);
      ROAD.forEach((_, i) => OWN[i](() => mark(g, t, i))); ROAD.forEach(([, n, m, got], i) => { const w1 = n ? wd(g, n + " ", 13) : 0, w2 = wd(g, m, 13, 600), x = mx(i) - (w1 + w2) / 2; if (n) say(g, n, x, GY + 34, 13, got ? C.t2 : C.t3); say(g, m, x + w1, GY + 34, 13, got ? C.text : C.t2, { w: 600 }); }); });
    rr(g, .5, .5, W2 - 1, H - 1, 14.5, null, { line: NIGHT ? C.line2 : C.line, lw: 1 }); ptr(g, t, HAND, { s: PHONE ? 1.05 : 1.2 });
  } });
}
