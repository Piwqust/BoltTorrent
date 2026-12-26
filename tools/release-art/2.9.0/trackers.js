// story
"use strict";
// Four trackers are four shops, and the same thousand torrents stand before each. In 2.8.2 every torrent finds out for itself that a shop is shut, three times over, before the one that works hears of it. In 2.9 one of them
// knocks, and a shutter comes down for all. Beats (seconds of the film; cause -> answer -> settle):
//  0.00 a thousand in every shop, nobody has asked yet, 0:00                                                                              still
//  0.50 2.8.2: one after another they ask; amber is a try for nothing. The clock runs ten seconds in a quarter: 2:00 (3.5)                 4.1 still
//  4.25 2.9: all of it is swept away, the old time steps aside and stays; 4.75 one torrent of each shop goes up to the door and knocks, 5.00 5.25
//  5.50 nobody answers: three shutters crash down (the move of this film), 5.50 5.62 5.75; where somebody answers all of them pour in, faster and faster: 0:10 (6.5)      7.6 poster
//  8.25 the second tracker is back: the shutter jerks and flies up (8.5), and behind its edge a thousand are through at once               9.5 still
// 10.50 the program is started once more: the shutters go up, the shops are empty                                                         11.75
{
  const D = 11.75, H = 960, N = 4, PW = 325, GAPX = 20, X = i => 40 + i * (PW + GAPX), HEAD = 146, BOT = 792, FX_ = 20.5, FY_ = 164, PXC = 14.2, PYC = 12.2, COLS = 20, ROWS_ = 50, CW_ = 10.6, CH_ = 8.2, LIVE = 3, BACK = 1;
  const RUN = .5, TICK = .25, DONE = RUN + 12 * TICK, NEW = 4.25, GO = 4.75, KNOCK = [5, 5.25], FALL = [5.5, 5.62, 5.75], POUR = 5.45, FULL = 6.4, HOME = 8.5, AGAIN = 10.5;
  const IDLE = "#34353b", BAD = mix(C.win, C.amber, .74), SLAT = "#3a3b42", SEAM = "#292a2f", RAIL = "#54555e", OLIVE = "#596004";
  const jolt = (t, T, a, f = 26, z = 9) => t < T ? 0 : a * Math.exp(-z * (t - T)) * Math.sin(f * (t - T));
  // how far down a shutter is: it falls like a weight, and jumps once
  const drop = (t, T) => { const q = t - T; if (q <= 0) return 0; const d = .27; if (q < d) return Math.pow(q / d, 2.1); return 1 - .055 * Math.abs(Math.sin(Math.PI * (q - d) / .16)) * (q < d + .16 ? 1 : q < d + .27 ? 0 : 0) - (q > d + .16 && q < d + .26 ? .014 * Math.sin(Math.PI * (q - d - .16) / .1) : 0); };
  const lift = (t, T, d = .42) => 1 - smooth(Math.pow(seg(t, T, T + d), 1.25));
  const down = (t, i) => { if (i === LIVE) return 0; let v = drop(t, FALL[i]); if (i === BACK) v *= t < HOME ? 1 - .035 * io(t, HOME - .25, HOME - .18) * (1 - io(t, HOME - .17, HOME - .08)) : lift(t, HOME); else v *= lift(t, AGAIN + .07 * i, .5); return v; };
  // how much of the field has been through: in 2.8.2 evenly, and then as many again as before with every breath
  const evenly = t => seg(t, RUN + .04, DONE), pour = t => { const k = seg(t, POUR, FULL); return (Math.pow(2, 6 * k) - 1) / 63; }, sweep = (t, T) => 1 - smooth(seg(t, T, T + .4));
  const LAND = FALL.map(T => T + .27), shake = (t, i) => LAND.reduce((a, T, k) => a + jolt(t, T, i === k ? 9 : 3.5 / (1 + Math.abs(i - k) * .5), 30, 10), 0) + jolt(t, FULL - .02, i === LIVE ? 7 : 0, 28, 9) + jolt(t, HOME + .4, i === BACK ? -6 : 0, 28, 9);
  const cells = (g, c, a = 0, b = ROWS_) => { g.save(); g.setLineDash([CW_, PXC - CW_]); g.lineWidth = CH_; g.strokeStyle = c; g.beginPath(); for (let j = a; j < b; j++) { g.moveTo(FX_, FY_ + j * PYC); g.lineTo(FX_ + COLS * PXC - (PXC - CW_), FY_ + j * PYC); } g.stroke(); g.restore(); };
  const part = (g, y0, y1, fn) => { if (y1 - y0 < .5) return; g.save(); g.beginPath(); g.rect(0, y0, PW, y1 - y0); g.clip(); fn(); g.restore(); }, F0 = FY_ - PYC / 2, FH = ROWS_ * PYC;
  // ---- the head: the sign and the words of the program
  const NAMES = ["tracker1.example", "tracker2.example", "tracker3.example", "tracker4.example"], bad = T => [T, "fill/triangle-alert", C.amber], ok = T => [T, "circle-check", LEMON], wait_ = T => [T, "circle-dashed", C.t2], ask = T => [T, "refresh-cw", C.text];
  const SIGNS = [0, 1, 2, 3].map(i => i === LIVE ? [wait_(0), ask(RUN), ok(RUN + .5), wait_(NEW + .1), ask(KNOCK[0]), ok(POUR - .05), wait_(AGAIN + .2)] : [wait_(0), ask(RUN), bad(RUN + .5), wait_(NEW + .1), ask(KNOCK[0]), bad(FALL[i] - .05), ...(i === BACK ? [ok(HOME + .1)] : []), wait_(AGAIN + .2)]);
  const none = "not contacted yet", wt = "waiting for a reply", bd = "does not respond", rep = "replied just now", SAYS = [0, 1, 2, 3].map(i => [[none], [RUN, wt], [RUN + .5, i === LIVE ? rep : bd], [NEW + .1, none], [KNOCK[0], wt], [i === LIVE ? POUR - .05 : FALL[i] - .05, i === LIVE ? rep : bd], ...(i === BACK ? [[HOME + .1, rep]] : []), [AGAIN + .2, none]]);
  const EACH = Array.from({ length: 12 }, (_, k) => RUN + k * TICK + .06), KIND = ["ISO", "ZIP", "MKV", "FLAC"];   // in 2.8.2 there is a knock at every door all the time
  function head(g, t, i) { g.fillStyle = C.card; g.fillRect(0, -40, PW, HEAD + 40); g.fillStyle = C.line; g.fillRect(0, HEAD - 2, PW, 2); g.save(); g.translate(0, KNOCK.reduce((a, T) => a + jolt(t, T, -7, 40, 14), i === LIVE ? 0 : EACH.reduce((a, T) => a + jolt(t, T + .03 * i, -3.2, 44, 18), 0))); sign(g, SIGNS[i], t, 39, 66, 40); say(g, NAMES[i], 70, 62, 28, C.text, { w: 600 }); inZ(g, 70, 100, 2, () => fig(g, SAYS[i], t, 0, 0, 13.4, s => s === bd ? C.amber : s === rep ? LEMON : C.t2, { w: 500 })); g.restore(); }
  // the one who goes for all: out of the first place of the field to the door, two knocks
  function scout(g, t, i) {
    if (t < GO || t > (i === LIVE ? POUR + .2 : FALL[i] + .3)) return; const k = spring(t - GO, 2.2, .78), x0 = FX_ + CW_ / 2, y0 = FY_, x = lerp(x0, PW / 2, smooth(seg(t, GO, GO + .24))), knocks = KNOCK.reduce((a, T) => a + 28 * io(t, T - .1, T) * (1 - io(t, T, T + .1)), 0), y = lerp(y0, HEAD + 72, k) - knocks, w = lerp(CW_, 88, k), h = lerp(CH_, 88, k);
    const no = i === LIVE ? 0 : io(t, FALL[i] - .1, FALL[i]), c = mix(mix(IDLE, C.text, clamp(k * 2)), i === LIVE ? LEMON : C.amber, i === LIVE ? io(t, POUR - .08, POUR) : no), s = i === LIVE ? 1 - io(t, POUR + .04, POUR + .18) : 1; if (s < .02) return; turned(g, x, y, 0, s, s, () => { shade(g, -w / 2, -h / 2, w, h, 23 * k + 1, "0,0,0", .5 * clamp(k), 9, 4, 2.4); rr(g, -w / 2, -h / 2, w, h, 23 * k + 1, c); if (k > .4) txt(g, KIND[i], 0, 9.4, KIND[i].length > 3 ? 24 : 26, INK, { al: "center", w: 700, fam: "Inter", track: 0, a: clamp(k * 2.4 - 1) }); });
  }
  function shutter(g, t, i) {
    const d = down(t, i); if (d < .004) return; const h = BOT - HEAD, y = HEAD - h * (1 - d); g.save(); g.beginPath(); g.rect(0, HEAD, PW, h); g.clip(); g.save(); g.translate(0, y); const go = () => { rr(g, 0, 0, PW, h, 0, SLAT); g.beginPath(); for (let k = 1; k < 24; k++) { g.moveTo(0, k * 27); g.lineTo(PW, k * 27); } g.strokeStyle = SEAM; g.lineWidth = 4; g.stroke(); rr(g, 0, h - 46, PW, 46, 0, RAIL); rr(g, PW / 2 - 46, h - 29, 92, 12, 6, SEAM);
      rr(g, 34, 208, PW - 68, 216, 24, SEAM); icon(g, "fill/triangle-alert", PW / 2, 264, 62, C.amber); say(g, "1 asked,", PW / 2, 344, 41, C.text, { w: 600, al: "center" }); say(g, "1000 know", PW / 2, 392, 41, C.text, { w: 600, al: "center" }); }; g.carry ? g.carry(go) : go(); g.restore(); g.restore();
  }
  function shop(g, t, i) {
    const live = i === LIVE, c = live ? LEMON : BAD; shade(g, 0, -60, PW, BOT + 60, 30, "40,43,0", .42, 12, 5, 2.6); clip(g, 0, -60, PW, BOT + 60, 30, () => { g.fillStyle = C.win; g.fillRect(0, -60, PW, BOT + 60);
      const p = t < NEW ? evenly(t) * FH : 0, sw = t >= NEW && t < NEW + .42 ? sweep(t, NEW) * FH : 0, lit = live ? t > POUR ? pour(t) * FH * (t > AGAIN ? sweep(t, AGAIN) : 1) : 0 : i === BACK && t > HOME ? clamp((1 - down(t, i)) * 1.02) * FH * (t > AGAIN ? sweep(t, AGAIN) : 1) : 0, from = i === BACK && t > HOME && t < AGAIN ? FH - lit : 0;
      cells(g, IDLE); const a = Math.max(p, sw); part(g, F0, F0 + a, () => cells(g, c)); if (t > RUN && t < DONE) part(g, F0 + p - 1.4 * PYC, F0 + p, () => cells(g, C.text)); if (lit > 0) part(g, F0 + from, F0 + from + lit, () => cells(g, LEMON)); if (live && t > POUR && t < FULL) part(g, F0 + lit - Math.min(lit, 1.4 * PYC + .3 * lit * (1 - seg(t, POUR, FULL))), F0 + lit, () => cells(g, "#fbffc2"));
      scout(g, t, i); shutter(g, t, i); head(g, t, i); });
  }
  // ---- what it took: the time of now is large, the one of before steps aside and stays
  const mmss = s => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`, C1 = [["0:00"], ...Array.from({ length: 12 }, (_, k) => [RUN + (k + 1) * TICK - .12, mmss((k + 1) * 10)])], C2 = [["0:00"], ...[2, 4, 6, 8, 10].map((s, k) => [KNOCK[0] + .1 + k * .29, mmss(s)]), [AGAIN + .1, "0:00"]];
  const BIG = { fam: "InterDisplay", w: 600, track: -.04, d: .16, lag: .02 }, SZ = 150, BY_ = 925;
  function clocks(g, t) {
    const k = spring(t - NEW, 1.7, .86), off = into(t, AGAIN, AGAIN + .2); if (k < .001) odo(g, C1, t, 40, BY_, SZ, INK, BIG); else if (off < 1) { const z = lerp(1, 66 / SZ, clamp(k)) - .0 * k; inZ(g, lerp(40, 428, k), BY_ + 90 * off, z, () => txt(g, "2:00", 0, 0, SZ, mix(INK, OLIVE, clamp(k)), BIG)); const a = out(t, NEW + .56, NEW + .8); if (a > .01) { g.save(); g.beginPath(); g.rect(420, 822, 260, 46); g.clip(); say(g, "in 2.8.2", 430, 858 + 44 * (1 - a) + 44 * off, 34, OLIVE, { w: 500 }); g.restore(); } }
    if (t > NEW + .1) { const b = out(t, NEW + .26, NEW + .54); g.save(); g.beginPath(); g.rect(0, 806, 420, 160); g.clip(); g.translate(0, 150 * (1 - b)); odo(g, C2, t, 40, BY_, SZ, INK, BIG); g.restore(); }
    line(g, [["BoltTorrent 2.8.2"], [NEW, "BoltTorrent 2.9.0"], [AGAIN + .1, "BoltTorrent 2.8.2"]], t, 868, 46, INK, 600); line(g, [["each finds out for itself"], [NEW + .06, "one finds out for all"], [HOME, "back: all of them ask at once"], [AGAIN + .16, "each finds out for itself"]], t, 922, 36, OLIVE, 500);
  }
  const line = (g, l, t, y, s, c, w) => inZ(g, 1398, y, 2, () => fig(g, l, t, 0, 0, s / 2, c, { al: "right", w, track: -.012, fam: w > 500 ? "InterDisplay" : "Inter" }));
  film({ title: "Four trackers, and a thousand torrents before each of them. In version 2.8.2 each torrent finds out for itself that three do not respond, and the one that works has heard of all of them after two minutes. In 2.9 one torrent knocks at each: three shutters come down for all, and the thousand pour into the one that works, in ten seconds. When a tracker is back its shutter flies up and all of them are through at once.",
    w: FW, h: H, dur: D, calm: 7.6, rest: true, tol: .3, mtol: .5, draw(g, t) { ground(g, H, () => { for (let i = 0; i < N; i++) { g.save(); g.translate(X(i), shake(t, i)); const go = () => shop(g, t, i); g.carry ? g.carry(go) : go(); g.restore(); } clocks(g, t); }); } });
}
