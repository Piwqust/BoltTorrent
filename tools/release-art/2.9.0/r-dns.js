// fold
// A line of the page: a name runs against a gate and comes back; then it goes over the gate, and the line to the tracker stands.
rowFilm({ title: "Trackers behind a proxy in TUN mode: a name comes back from the gate, then the system is asked, and the line to the tracker stands", dur: 24, from: 0, calm: 2, draw(g, t) {
  const TRY = 5, ASK = 9, BACK = 21, y = PHONE ? RC + 9 : RC, H = PHONE ? 14 : 28, z = H / 28, x0 = RBX, x1 = RBX + RB, gx = RBX + RB * .6, full = io(t, ASK + 1.1, ASK + 1.6) * (1 - io(t, BACK, BACK + .4)), red = io(t, TRY + .42, TRY + .5) * (1 - io(t, TRY + 1.5, TRY + 1.9)), acc = NIGHT ? LEMON : C.acc;
  prow(g, t, { n: "Trackers behind a proxy in TUN mode", nS: "Trackers behind a proxy", sub: "Ask the system for their addresses", subS: "Ask the system instead", sign: [[0, "radio-tower", C.t2], [ASK + 1.3, "radio-tower", C.acc], [BACK, "radio-tower", C.t2]], right: [["no address"], [ASK + 1.2, "found"], [BACK, "no address"]], rc: s => s === "found" ? C.text : C.t2 });
  rr(g, x0, y - 1.5 * z, RB, 3 * z, 1.5 * z, C.track); if (full > .001) rr(g, x0, y - 1.5 * z, RB * full, 3 * z, 1.5 * z, acc);
  [[-H / 2, H * .34], [H * .16, H * .34]].forEach(([dy, h]) => rr(g, gx - 1.8 * z, y + dy, 3.6 * z, h, 1.8 * z, mix(C.t2, C.red, red)));
  const w = 30 * z, name = (x, yy, c) => rr(g, x - w / 2, yy - 4.6 * z, w, 9.2 * z, 4.6 * z, c), run = seg(t, TRY, TRY + .42), home = out(t, TRY + .46, TRY + 1.3);
  if (t > TRY && t < TRY + 1.3) clip(g, x0, y - H / 2, RB, H, 0, () => name(lerp(x0 - w, gx - w / 2 - 2 * z, run * run) - home * (gx - x0 + w), y, mix(C.text, C.red, red)));
  const q = seg(t, ASK, ASK + 1.1); if (q > 0 && q < 1) { const s = smooth(q); clip(g, x0, y - H / 2 - 1, RB, H + 2, 0, () => name(lerp(x0 - w, x1 + w, s), y - Math.sin(Math.PI * s) * H * .34, acc)); }
} });
