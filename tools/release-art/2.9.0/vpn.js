// story
"use strict";
// The switch is the cover. Your address stands in its track, bare; the knob goes over it, and where the knob has been there is lemon with the address of the VPN. When the VPN goes, one edge of amber runs over
// the whole picture: the cover stays shut, its digits fall flat, and the torrents stop where they are, one after the other. The strip of the week carries that hour away with it.
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 "Your address is not hidden", 203.0.113.24 for everybody to read; three torrents run                                                               the first frame says it
//  1.00 the switch is pressed: its knob goes half-way and waits, nothing has changed yet
//  2.25 the VPN answers, the move of this film: lemon runs into the track, takes the knob along over the address and leaves 185.65.134.12 behind it          3.0 still
//  4.75 the VPN is gone: amber runs from edge to edge, ground, block and switch (5.20); digit after digit falls flat, torrent after torrent stops; in the strip an amber piece grows, 1 h … 4 h     5.4 still
//  7.25 it is back: the amber runs home, the digits stand up, the torrents go on by themselves
//  7.60 the week goes on, the amber piece goes away into it (9.2) · 9.50 the pointer is on it: when it was and for how long; the others step back               9.6 still
// 11.00 the switch is pressed: the knob goes back, and the address is bare again                                                                                 12.0
{
  const D = 12, H = 960, ON = 1, GO = 2.25, GONE = 4.75, BACK = 7.25, POINT = 9.45, OFF = 11, AMB = "#ffbd59", BLUE = "#6cb2ff", MINE = "203.0.113.24", THEIRS = "185.65.134.12", jolt = (t, T, a, f = 26, z = 9) => t < T ? 0 : a * Math.exp(-z * (t - T)) * Math.sin(f * (t - T));
  const L = 72, R = 1368, BX = 64, BY_ = 54, BW_ = 1312, BH = 428, TX_ = 88, TW_ = 1264, TY_ = 212, TH_ = 244, KR = 90, KL = TX_ + 32 + KR, KE = TX_ + TW_ - 32 - KR, KM = (KL + KE) / 2, KY = TY_ + TH_ / 2;
  const words = (g, l, t, x, y, s, c, o) => inZ(g, x, y, 3, () => fig(g, l, t, 0, 0, s / 3, c, o));
  // ---- the knob, the lemon behind it, the amber edge that runs over everything
  const knob = t => chase([[0, KL], [ON + .02, KM, 2.1, .8], [GO - .1, KM - 26, 3.4, 1], [GO + .13, KE, 1.9, .8], [OFF + .02, KL, 1.6, .86]], t);
  // the lemon is as long as the knob has gone; when the VPN answers it first has to come to where the knob waits
  const full = t => { if (t < GO) return 0; const e = TX_ + TW_ * clamp((knob(t) - KL) / (KE - KL)), c = t < GO + .3 ? Math.min(e, TX_ + 640 * Math.pow((t - GO) / .15, 1.3)) : e; return t > OFF && c < TX_ + 5 ? 0 : c > TX_ + TW_ - 2 ? TX_ + TW_ : c; };
  const front = t => t < GONE || t > BACK + .5 ? -20 : t < BACK ? lerp(-20, W + 20, smooth(Math.pow(seg(t, GONE, GONE + .5), .85))) : lerp(W + 20, -20, smooth(Math.pow(seg(t, BACK, BACK + .5), .85)));
  const cross = (x, a, up) => { let t = a; while (t < a + .5 && (up ? front(t) < x : front(t) > x)) t += 1 / 120; return t; }, halt = x => cross(x, GONE + .001, 1), again = x => cross(x, BACK + .001, 0);
  // ---- the torrents: what runs in each, until the edge gets there
  const TOR = [["Arch Linux", "ISO", 1, "↓ 4.1 MB/s"], ["OpenStreetMap", "ZIP", 1, "↓ 2.3 MB/s"], ["Sintel 4K", "MKV", 0, "↑ 817 KB/s"]], CW_ = 424, CX = i => BX + i * (CW_ + 20), CY = 504, CH_ = 148, PITCH = 46;
  const stops = TOR.map((_, i) => [halt(CX(i) + CW_ / 2), again(CX(i) + CW_ / 2)]), way = stops.map(([a, b]) => { const f = [0]; for (let k = 1; k <= D * 120; k++) { const t = k / 120, v = (1 - io(t, a, a + .2)) + io(t, b, b + .45); f.push(f[k - 1] + v / 120); } return f; }), ran = (i, t) => { const q = clamp(t, 0, D) * 120, k = Math.min(D * 120 - 1, Math.floor(q)); return lerp(way[i][k], way[i][k + 1], q - k) / way[i][D * 120] * PITCH * [54, 38, 30][i]; };
  function torrent(g, t, i) {
    const [n, kind, down, rate] = TOR[i], [a, b] = stops[i], wait = io(t, a, a + .16) - io(t, b, b + .2), x = CX(i) + jolt(t, GO + .42 + .04 * i, 6, 22, 8) + jolt(t, a, 9, 20, 9) - jolt(t, b, 6, 20, 9), hue = down ? BLUE : LEMON, tone_ = mix(hue, "#5d5e65", wait); g.save(); g.translate(x, CY); rr(g, 0, 0, CW_, CH_, 26, C.card); rr(g, 1, 1, CW_ - 2, CH_ - 2, 25, null, { line: C.line, lw: 2 });
    rr(g, 18, 18, 76, 76, 20, mix(down ? "#38424f" : "#3b3e25", "#303135", wait)); say(g, kind, 56, 65, 26, mix(down ? "#b5d6fb" : "#dfe98a", C.t3, wait), { al: "center", w: 700 }); say(g, n, 112, 52, 34, mix(C.text, C.t2, wait), { w: 600 });
    words(g, [[rate], [a + .02, "waiting for network"], [b + .1, rate]], t, 112, 90, 29, s => /[↓↑]/.test(s) ? hue : C.t2, { w: 500 });
    clip(g, 18, 108, CW_ - 36, 24, 12, () => { g.fillStyle = C.win; g.fillRect(18, 108, CW_ - 36, 24); g.save(); g.lineCap = "round"; g.lineWidth = 13; g.strokeStyle = tone_; g.setLineDash([14, PITCH - 14]); g.lineDashOffset = (down ? 1 : -1) * ran(i, t); g.beginPath(); g.moveTo(-40, 120); g.lineTo(CW_ + 40, 120); g.stroke(); g.restore(); }); g.restore();
  }
  // how wide a text is whose figures stand in columns of one width
  const tall = (g, s, size) => { font(g, size, 500, "Inter", -.004); return g.measureText(s.replace(/[0-9]/g, "")).width + (s.match(/[0-9]/g) || []).length * g.measureText("0").width * 1.02; };
  // ---- the week: 42 pieces of 4 hours; in one round of the film 14 of them go by, so its end is its beginning. n = 0 is the piece that begins with the film
  const P1 = 31, CELL = 25, was = n => { const k = ((n % 14) + 14) % 14; return k === 3 ? 2 : k > 11 ? 0 : 1; }, past = t => 1.4 * io(t, GO + .2, GO + .9) + 1.6 * io(t, 3.1, GONE) + seg(t, GONE + .05, BACK - .05) + 8 * smooth(seg(t, BACK + .3, POINT - .2)) + 2 * io(t, OFF + .15, 11.98), CT = 748, CB = 830, OVER = 20;
  function week(g, t) {
    icon(g, "history", L + 17, 692, 34, C.t2); say(g, "The last 7 days", L + 48, 704, 35, C.text, { w: 600 }); say(g, "Gone 3 times, for 12 h in all", R, 703, 30, C.t2, { al: "right" });
    const A = past(t), dim = io(t, POINT, POINT + .16) - io(t, 10.3, 10.5); clip(g, L, CT - OVER - 6, R - L, CB - CT + OVER + 6, 7, () => { g.save(); g.translate(R - A * P1, 0); for (let n = -42; n < 14; n++) { const w = was(n), up = w === 2 ? (n === 3 ? OVER * spring(t - GONE - .06, 2.6, .6) : OVER) : 0, back = n === 3 ? 0 : dim; OWN[w](() => rr(g, n * P1 + (P1 - CELL), CT - up, CELL, CB - CT + up, 6, mix([mix(C.win, C.t3, .45), "#d3df1e", AMB][w], C.win, .62 * back))); } g.restore(); });
    const y = 880, say_ = (l, x) => words(g, l, t, x, y, 32, AMB, { w: 500 }), A1 = "Gone since 01:14, for ", x1 = L + tall(g, A1, 32); say_([[""], [GONE + .3, A1], [BACK + .1, ""], [POINT + .02, "Fri, 25 Dec, 01:14–05:14 · gone for 4 h, the torrents waited"], [10.35, ""]], L);
    say_([[""], [GONE + .3, "1"], ...[2, 3, 4].map(h => [GONE + .05 + (BACK - GONE - .1) * (h - .1) / 4.05, String(h)]), [BACK + .1, ""]], x1); say_([[""], [GONE + .3, "h: the torrents wait"], [BACK + .1, ""]], x1 + 29); say(g, "now", R, y, 30, C.t3, { al: "right" });
  }
  // ---- the block: the answer, and the switch that gives it
  const TITLE = [["Your address is not hidden"], [ON + .08, "Connecting to nl-ams…"], [GO + .12, "Your address is hidden"], [GONE + .1, "The VPN is gone, the torrents wait"], [BACK + .36, "Your address is hidden"], [OFF + .16, "Your address is not hidden"]];
  const SUB = [["Torrents go straight, and peers see " + MINE], [ON + .1, "Until it answers, everything stays as it was"], [GO + .17, `Peers see ${THEIRS}, not your usual address`], [GONE + .13, "nl-ams: the VPN server does not answer. Nothing has gone around the VPN"], [BACK + .4, `Peers see ${THEIRS}, not your usual address`], [OFF + .2, "Torrents go straight, and peers see " + MINE]];
  const HOW = [[0, "globe", C.t2], [ON + .06, "fill/shield-half", C.t2], [GO + .16, "fill/shield-check", "#171803"], [halt(142), "fill/shield-x", "#1b1c1f"], [again(142), "fill/shield-check", "#171803"], [OFF + .14, "globe", C.t2]];
  // an address, digit by digit; flat(x): how far the digit there has fallen
  function address(g, s, cx, c, flat) {
    const S = 142; font(g, S, 600); const wd_ = ch => g.measureText(ch).width, d = wd_("0"), all = [...s].reduce((m, ch) => m + wd_(ch), 0), y = KY + S * .364; let x = cx - all / 2;
    for (const ch of s) { font(g, S, 600); const w = wd_(ch), m = x + w / 2, k = ch !== "." && flat ? flat(m) : 0; if (k < .995) turned(g, m, KY, 0, 1, 1 - .94 * clamp(k), () => txt(g, ch, 0, y - KY, S, c, { al: "center", w: 600 })); if (k > .9) rr(g, m - w * .38, KY - 9, w * .76, 18, 9, c); x += w; }
  }
  function block(g, t) {
    const F = front(t), edge = full(t), k = knob(t), p = presses([ON, OFF], t), pop = [GO + .16, halt(142), again(142)].reduce((m, T) => m + (t > T ? .09 * Math.sin(Math.PI * seg(t, T, T + .28)) : 0), 1);
    g.save(); g.translate(jolt(t, GO + .36, 9, 20, 8) - jolt(t, OFF + .42, 7, 20, 8), 0); rr(g, BX, BY_, BW_, BH, 32, C.card); if (F > BX) clip(g, BX, BY_, BW_, BH, 32, () => { g.fillStyle = "#463e34"; g.fillRect(BX, BY_, Math.min(BW_, F - BX), BH); }); rr(g, BX + 1, BY_ + 1, BW_ - 2, BH - 2, 31, null, { line: C.line, lw: 2 });
    turned(g, 142, 132, 0, pop, pop, () => { const lit = io(t, GO + .14, GO + .26) - io(t, OFF + .1, OFF + .24), am = io(t, halt(142) - .03, halt(142) + .05) - io(t, again(142) - .03, again(142) + .05); rr(g, -54, -54, 108, 108, 30, mix(mix("#393a3e", LEMON, lit), AMB, am)); sign(g, HOW, t, 0, 0, 50); });
    words(g, TITLE, t, 224, 124, 53, C.text, { fam: "InterDisplay", w: 600, track: -.012 }); words(g, SUB, t, 224, 174, 31, C.t2, { w: 500, track: -.006 });
    // the track: grey with your address, over it lemon with theirs, over that the amber
    rr(g, TX_, TY_, TW_, TH_, TH_ / 2, "#393a3e"); rr(g, TX_ + 1.5, TY_ + 1.5, TW_ - 3, TH_ - 3, TH_ / 2, null, { line: "#4b4c53", lw: 3 });
    clip(g, TX_, TY_, TW_, TH_, TH_ / 2, () => {
      if (edge < TX_ + TW_) clip(g, Math.max(TX_, edge), TY_, TX_ + TW_ - Math.max(TX_, edge), TH_, 0, () => address(g, MINE, (KL + KR + TX_ + TW_) / 2 - 4, C.text));
      if (edge > TX_) clip(g, TX_, TY_, edge - TX_, TH_, 0, () => { g.fillStyle = LEMON; g.fillRect(TX_, TY_, TW_, TH_); if (F > TX_) { g.fillStyle = AMB; g.fillRect(TX_, TY_, F - TX_, TH_); }
        address(g, THEIRS, (KE - KR + TX_) / 2 + 4, "#171803", x => { const a = halt(x), b = again(x); return t < a ? 0 : t < b ? spring(t - a, 2.6, .9) : 1 - spring(t - b, 2.3, .66); }); });
    });
    const z = 1 - .1 * p, on = io(t, GO + .09, GO + .19) - io(t, OFF + .02, OFF + .3), half = io(t, ON, ON + .15) - io(t, GO + .09, GO + .19); turned(g, k, KY, 0, z, z, () => { rr(g, -KR, -KR + 5, 2 * KR, 2 * KR, KR, "rgba(0,0,0,.28)"); rr(g, -KR, -KR, 2 * KR, 2 * KR, KR, mix(mix(C.t2, C.text, half), "#171803", on)); }); g.restore();
  }
  // ---- the hand: the switch, a place out of the way, the piece of the week, the switch, and over to where it began
  const cellX = R - 9 * P1 + CELL / 2 + 6, LAPS = [[ON, KL + 14, KY + 16], [2.35, 1112, 868, 1.1, -.12], [POINT, cellX, 786, .8, .12], [OFF - .02, KE + 14, KY + 16, .75, -.1], [ON + D - .02, KL + 14, KY + 16, 1.45, -.13]], hand_ = q => path2(LAPS, ((q - ON - .16) % D + D) % D + ON + .16);
  film({ title: "Settings, VPN in BoltTorrent. A large switch has your address in it, 203.0.113.24, bare. The switch is pressed, waits half-way until the VPN answers, then its knob goes over the address, and lemon covers it: others see 185.65.134.12. The VPN goes away: everything turns amber, the address stays covered and three torrents stand still. The VPN is back, they go on, and the strip of the last 7 days keeps the time it was gone.",
    w: FW, h: H, dur: D, calm: 4.3, rest: true, tol: .3, mtol: .5, draw(g, t) { ground(g, H, () => {
      const F = front(t); if (F > 0) { g.fillStyle = AMB; g.fillRect(0, 0, Math.min(W, F), H); }
      shade(g, 40, 30, 1360, 900, 38, "40,43,0", .42, 12, 5, 2.6); rr(g, 40, 30, 1360, 900, 38, C.win);
      block(g, t); TOR.forEach((_, i) => torrent(g, t, i)); week(g, t); ptr(g, t, [], { s: 2.7, at: hand_, press: [ON, OFF] });
    }); } });
}
