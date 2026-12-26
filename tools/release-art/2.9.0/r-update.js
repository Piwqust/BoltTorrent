// fold
// A line of the page: a light rises through a small window, and what it leaves behind is the new version.
rowFilm({ title: "An update you can see: a wave of lime light rises through a small window and leaves it as it was, one version on", dur: 24, from: 0, calm: 7.25, draw(g, t) {
  const GO = 6.5, LAST = 1.5, BACK = 20.5, y = PHONE ? RC + 9 : RC, H = PHONE ? 14 : 29, r = PHONE ? 3.5 : 7, z = H / 29, n = 3, st = (H - 7 * z) / n, on = NIGHT ? LEMON : C.acc;
  prow(g, t, { n: "An update you can see", nS: "An update you can see", sub: "A wave of light, and the new version is there", subS: "A wave of light", sign: [[0, "refresh-cw", C.t2], [GO, "refresh-cw", C.acc], [GO + LAST + .3, "check", C.acc], [BACK, "refresh-cw", C.t2]], right: [["2.9.0"], [GO + .8, "the next one"], [BACK, "2.9.0"]], rc: s => s[0] === "2" ? C.t2 : C.text });
  clip(g, RBX, y - H / 2, RB, H, r, () => {
    g.fillStyle = C.track; g.fillRect(RBX, y - H / 2, RB, H); rr(g, RBX + 6 * z, y - H / 2 + 3.4 * z, 26 * z, 2.4 * z, 1.2 * z, C.t2); const b = t < GO + LAST * .62 ? 1 : spring(t - BACK, 2, .8); if (b > .02) turned(g, RBX + RB - 14 * z, y - H / 2 + 4.6 * z, 0, b, b, () => rr(g, -8 * z, -2.2 * z, 16 * z, 4.4 * z, 2 * z, on));
    for (let i = 0; i < n; i++) { const yy = y - H / 2 + 7 * z + st * (i + .5); rr(g, RBX + 6 * z, yy - 1.4 * z, RB * [.34, .46, .28][i], 2.8 * z, 1.4 * z, C.t2); rr(g, RBX + RB * .62, yy - 1.1 * z, RB * .3, 2.2 * z, 1.1 * z, mix(C.track, C.text, .16)); rr(g, RBX + RB * .62, yy - 1.1 * z, RB * .3 * [.72, .3, .52][i], 2.2 * z, 1.1 * z, C.down); }
    if (t > GO && t < GO + LAST) { const q = (t - GO) / LAST, k = .4 * q + .6 * smooth(q), A = H * 1.05, G = g.createLinearGradient(0, -A, 0, A), P = NIGHT ? [[0, "0,176,176", 0], [.2, "40,220,110", .75], [.36, "178,244,0", 1], [.52, "242,250,40", 1], [.68, "178,244,0", .95], [.84, "40,214,104", .5], [1, "0,150,170", 0]] : [[0, "40,226,168", 0], [.2, "118,238,66", .8], [.36, "198,246,0", 1], [.52, "240,246,22", 1], [.68, "255,214,30", .95], [.84, "255,170,62", .5], [1, "255,138,120", 0]];
      P.forEach(([o, c, a]) => G.addColorStop(o, `rgba(${c},${a})`)); g.save(); g.translate(RBX, y + lerp(H / 2 + A, -H / 2 - A, k)); g.fillStyle = G; g.fillRect(0, -A, RB, 2 * A); g.restore(); }
  }); rr(g, RBX + .5, y - H / 2 + .5, RB - 1, H - 1, r - .5, null, { line: C.line2, lw: 1 });
} });
