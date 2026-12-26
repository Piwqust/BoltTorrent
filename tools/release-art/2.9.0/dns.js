// fold
"use strict";
// A name is too thick for the gap, a connection is not. The proxy program lets no question for an address out through Ethernet: the name of the tracker runs against its gate and comes back. With the setting on
// the name goes into the system and comes out as an address, and the connection itself runs out along Ethernet as before, through the gap in the gate.
// Beats, a round of 10 s:
//  0.00 BoltTorrent, a tracker, Ethernet between them with a gate in it; the setting is off
//  0.50 the name sets off, 1.00 it runs against the gate, which shakes; back it goes: "The tracker's address was not found"                                     1.75 still
//  2.50 the setting is turned on: a way to the system opens beside Ethernet
//  3.00 the name goes along it and into the system (3.70), and what comes out is an address (the move of this film); that goes home (4.70)
//  4.75 a line runs out along Ethernet, through the gap of the gate, to the tracker (5.20): it answers, pieces run home                                   6.1 poster, still but for the pieces
//  8.75 turned off again: the line comes back in, the way to the system closes                                                                             10.0
{
  const D = 10, ASK = .5, HIT = 1, ON = 2.5, UP = 3, INTO = 3.7, FROM = 3.88, IN = 4.75, OUT_ = 4.75, THERE = 5.2, OFF = 8.75, W2 = U, RH_ = PHONE ? 62 : 92, SH_ = PHONE ? 186 : 190, H = SH_ + RH_, LY = PHONE ? 130 : 126, TS = PHONE ? 50 : 64, AX = PHONE ? 38 : 56, BX_ = W2 - AX, GX_ = PHONE ? 208 : 478, SX_ = PHONE ? 208 : 372, SY_ = 34, NAME_ = "opentrackr.org", IP = "198.51.100.7", PH_ = 32, OK = C.acc;
  const pen = document.createElement("canvas").getContext("2d"), wOf = s => wd(pen, s, 14, 600) + 26, w0 = wOf(NAME_), w1 = wOf(IP), jolt = (t, T, a, f = 34, z_ = 10) => t < T ? 0 : a * Math.exp(-z_ * (t - T)) * Math.sin(f * (t - T)), hill = (t, T) => t < T - .08 || t > T + .18 ? 0 : Math.sin(Math.PI * seg(t, T - .08, T + .18));
  const on = t => spring(t - ON - .03, 2.6, .85) * (1 - io(t, OFF + .02, OFF + .24)), open_ = t => io(t, ON + .06, ON + .42) - io(t, OFF + .2, OFF + .5), live = t => io(t, THERE, THERE + .14) * (1 - io(t, OFF + .1, OFF + .3));
  // the way to the system: up from home and over to it; past its end straight on, into the tile. A pill w wide is wholly inside at last(w)
  const EX = SX_ - 24, way_ = k => k <= 1 ? [AX + k * k * (EX - AX), SY_ + (1 - k) * (1 - k) * (LY - SY_)] : [EX + 2 * (EX - AX) * (k - 1), SY_], last = w => 1 + (w / 2 + 7) / (2 * (EX - AX)), STOP = GX_ - 7 - w0 / 2;
  // ---- the name against the gate and back; then into the system, and home as an address
  const pillAt = (g, x, y, w, s, c, ink, z_, sq = 0, rim = 0) => turned(g, Math.max(x, z_ * w / 2 + 9) + sq * w * .5, y, 0, z_ * (1 - sq), z_ * (1 + sq), () => { rr(g, -w / 2, -PH_ / 2, w, PH_, PH_ / 2, c); if (rim) rr(g, -w / 2 + .5, -PH_ / 2 + .5, w - 1, PH_ - 1, PH_ / 2, null, { line: C.line2, lw: 1 }); say(g, s, 0, 5, 14, ink, { al: "center", w: 600 }); }), PLAIN = NIGHT ? "#3c3d44" : "#ffffff";
  // small enough to lie under the tile it comes from, its own size when it is out
  const size_ = q => .3 + .7 * smooth(clamp(q));
  function asked(g, t) {
    if (t < ASK || t > HIT + .78) return; const home = io(t, HIT + .14, HIT + .8), x = t < HIT ? lerp(AX, STOP, Math.pow(seg(t, ASK, HIT), 1.5)) : lerp(STOP - 16 * Math.sin(Math.PI * seg(t, HIT, HIT + .34)) * (1 - home), AX, home), bad = io(t, HIT - .01, HIT + .05), sq = t > HIT - .02 ? .09 * Math.sin(Math.PI * seg(t, HIT - .02, HIT + .15)) : 0;
    pillAt(g, x, LY, w0, NAME_, mix(PLAIN, C.red, .85 * bad), mix(C.text, NIGHT ? "#1b1c1f" : "#ffffff", bad), size_((x - AX) / 90), sq, !NIGHT && !bad);
  }
  const said_ = (g, t) => clip(g, -60, 0, SX_ - 17 + 60, SH_, 0, () => {
    if (t >= UP && t < INTO + .02) { const k = last(w0) * Math.pow(smooth(seg(t, UP, INTO) * .86) / smooth(.86), 1), [x, y] = way_(k); pillAt(g, x, y, w0, NAME_, PLAIN, C.text, size_(k / .45), 0, !NIGHT); }
    if (t >= FROM && t < IN + .02) { const k = last(w1) * (1 - smooth(Math.pow(seg(t, FROM, IN), .8))), [x, y] = way_(Math.max(0, k)); pillAt(g, x, y, w1, IP, OK, C.onacc, size_(k / .45)); }
  });
  function scene(g, t) {
    const op = open_(t), Lv = live(t), l0 = AX + TS / 2 + 5, l1 = BX_ - TS / 2 - 5;
    if (op > .01) { const w = EX - AX + 20; clip(g, AX - 10, SY_ - 10, w * op, LY - SY_, 0, () => { g.save(); g.lineCap = "round"; g.lineWidth = 3.4; g.strokeStyle = NIGHT ? "#6a6b73" : "#a9a69c"; g.setLineDash([.1, 9]); g.beginPath(); g.moveTo(AX, LY); g.quadraticCurveTo(AX, SY_, EX, SY_); g.stroke(); g.restore(); }); }
    // Ethernet: a channel, and in it the gate, open by a finger's breadth
    const shake = jolt(t, HIT, 5), GU = 40, GD = PHONE ? 22 : 30, red = io(t, HIT, HIT + .05) * (1 - io(t, HIT + .7, HIT + 1)); rr(g, l0, LY - 5, l1 - l0, 10, 5, C.track); [[LY - GU - 5, GU - 2], [LY + 7, GD]].forEach(([y, h]) => rr(g, GX_ - 5 + shake, y, 10, h, 5, mix(C.t3, C.red, red)));
    say(g, PHONE ? "Proxy (TUN)" : "Proxy program (TUN)", PHONE ? GX_ - 14 : GX_, PHONE ? LY - 20 : LY - GU - 13, 12.5, C.t2, { al: PHONE ? "right" : "center" }); if (!PHONE) icon(g, "network", l0 + 14, LY + 25, 15, C.t2); say(g, "Ethernet", l0 + (PHONE ? 4 : 27), LY + 29.4, 12.5, C.t2);
    // the connection, and what comes home on it
    const e = t < OFF ? lerp(l0, l1, Math.pow(seg(t, OUT_, THERE), 1.3)) : lerp(l1, l0, io(t, OFF + .08, OFF + .5)); if (t > OUT_ && e > l0 + 2) rr(g, l0, LY - 3, e - l0, 6, 3, OK);
    if (Lv > .02) { g.save(); g.beginPath(); g.rect(l0, LY - 8, Math.max(0, Math.min(e, l1) - l0), 16); g.clip(); g.lineCap = "round"; g.lineWidth = 13 * Lv; g.strokeStyle = OK; g.setLineDash([.1, 46]); g.lineDashOffset = 92 * t; g.beginPath(); g.moveTo(l0 - 20, LY); g.lineTo(l1 + 60, LY); g.stroke(); g.restore(); }
    asked(g, t); said_(g, t);
    // the system: a name goes in, an address comes out
    const pop = 1 + .13 * Math.sin(Math.PI * seg(t, INTO - .06, INTO + .2)); turned(g, SX_, SY_, 0, pop, pop, () => { rr(g, -20, -20, 40, 40, 11, mix(C.up, NIGHT ? "#4a4b53" : "#cfccc3", op)); icon(g, "monitor", 0, 0, 21, mix(C.t2, C.text, op)); }); say(g, "System", SX_ + 29, SY_ + 4.8, 13.5, mix(C.t2, C.text, op), { w: 600 });
    // home, and the tracker
    const z_ = 1 + jolt(t, IN - .16, .09, 24, 9) + jolt(t, HIT + .72, .06, 24, 9) - .05 * (hill(t, ASK) + hill(t, UP) + hill(t, OUT_)); turned(g, AX, LY, 0, z_, z_, () => mark(g, 0, 0, TS));
    const q = 1 + jolt(t, THERE, .1, 22, 8); turned(g, BX_, LY, 0, q, q, () => { rr(g, -TS / 2, -TS / 2, TS, TS, TS * .27, mix(C.up, OK, Lv)); icon(g, "radio-tower", 0, 0, TS * .5, mix(C.t2, C.onacc, Lv), { lw: 2 }); });
    // what the program says of the tracker
    const not = PHONE ? "the address was not found" : "The tracker's address was not found", w = [[NAME_], [HIT + .1, not], [THERE + .06, "replied just now"], [OFF + .3, NAME_]]; val(g, w, t, W2 - (PHONE ? 14 : 24), LY + TS / 2 + (PHONE ? 21 : 22), 13, s => /not found/.test(s) ? C.red : C.text, { al: "right", w: 500 });
  }
  // ---- the setting under it
  const KX = W2 - (PHONE ? 36 : 44), KY = SH_ + RH_ / 2;
  function setting(g, t) {
    const x = PHONE ? 16 : 24, p = presses([ON, OFF], t); g.fillStyle = C.line; g.fillRect(0, SH_ - .5, W2, 1);
    if (PHONE) { say(g, "Ask the system for", x, KY - 4, 13.5, C.text, { w: 600 }); say(g, "tracker addresses", x, KY + 14, 13.5, C.text, { w: 600 }); }
    else { say(g, "Ask the system for tracker addresses", x, KY - 20, 14, C.text, { w: 600 }); ["For when a proxy program (TUN) lets no DNS out through this adapter and", "trackers don't answer. Trackers and peers are still connected to through", "the adapter only."].forEach((s, i) => say(g, s, x, KY - 1 + 17 * i, 12.5, C.t2, { w: 400 })); }
    turned(g, KX, KY, 0, 1.12 - .09 * p, 1.12 - .09 * p, () => knob(g, 0, 0, clamp(on(t))));
  }
  const REST_ = PHONE ? [W2 - 92, KY - 12] : [W2 - 118, KY - 12], HAND = [[-1, ...REST_], [ON - .06, KX + 4, KY + 1, .62, .1], [3.75, ...REST_, .85, .12], [OFF - .06, KX + 4, KY + 1, .62, .1], [D - .1, ...REST_, .8, .12]];
  inner({ title: "BoltTorrent asks for the address of the tracker opentrackr.org through Ethernet. The name runs against the gate of a proxy program and comes back: the address was not found. The setting “Ask the system for tracker addresses” is turned on. The name goes into the system and comes out as 198.51.100.7, and the connection to the tracker runs through Ethernet as before.", dur: D, calm: 6.1, h: H, draw(g, t) {
    clip(g, 0, 0, W2, H, 15, () => { g.fillStyle = C.card; g.fillRect(0, 0, W2, H); scene(g, t); setting(g, t); }); rr(g, .5, .5, W2 - 1, H - 1, 14.5, null, { line: NIGHT ? C.line2 : C.line, lw: 1 }); ptr(g, t, HAND, { s: PHONE ? 1.05 : 1.2, press: [ON, OFF] });
  } });
}
