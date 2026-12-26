// story
"use strict";
// A disc is a torrent, and as large as what is kept ready for it. In 2.8.2 a thousand of them burn all day; then a wave of sleep runs through them and leaves a night sky. One that somebody asks for swells, opens and works,
// and is a dot again. At last the window itself is put away: half a minute in the tray and it shuts, until the icon is pressed. Beats (seconds of the film; cause -> answer -> settle):
//  0.00 2.8.2: a thousand discs, all alight, 114 MB                                                                                      still
//  1.00 the version turns, the wave of sleep (the move of this film) runs from corner to corner, each disc swells once and falls to a dot; the figure falls with the front: 44 (2.4)      2.6 still
//  2.75 somebody asks for Tears of Steel: the dot swells, is the sign of an upload, and its card opens · 3.25 Arch Linux · 3.75 Sintel; here and there one wakes for a moment              4.6 poster
//  5.00 5.25 the first two have nothing to do and are dots again · 5.50 the window is closed and runs into its icon in the tray; its print stays on the ground, for it is only out of sight
//  6.35 10 s, 20 s, 30 s · 7.25 the print shuts too and slips into the icon, which feels it (7.7): 4 to 10 MB                             8.1 still
//  9.25 the icon is pressed: the window is back, Sintel is open where it was, the others sleep                                           10.2 still
// 11.25 the version turns back, all of them have to be kept ready again                                                                 13.0
{
  const D = 13, H = 960, WX = 40, WY = 194, WW = 1360, WH_ = 610, COLS = 50, ROWS_ = 20, PT = 26, FX0 = 43, FY0 = 84, BIG = 20, DOT = 8, NEW = 1, SLEEP = 1.08, SHUT = 5.5, AWAY = 7.25, OPEN = 9.25, OLD = 11.25, SWELL = OLD + .08, N = COLS + ROWS_ - 1;
  const TX_ = 1062, TY_ = 822, TW_ = 338, TH_ = 80, IX = TX_ + 104, IY = TY_ + TH_ / 2, DIM_ = "#5a5b63", OLIVE = "#596004", PRINT = mix(LEMON, "#7d860a", .2);
  const at_ = (i, j) => [FX0 + i * PT, FY0 + j * PT];
  // a course in straight pieces, a point every so many frames: each diagonal has the same one some frames later, so the file stays small
  const course = (l, f) => { if (f <= l[0][0]) return l[0][1]; for (let i = 1; i < l.length; i++) if (f <= l[i][0]) return lerp(l[i - 1][1], l[i][1], (f - l[i - 1][0]) / (l[i][0] - l[i - 1][0])); return l[l.length - 1][1]; };
  const FALL = [[0, 0], [5, .12], [9, .3], [12, .3], [16, -.2], [20, -.8], [23, -1.06], [26, -1.2], [30, -1.16], [35, -1.02], [41, -.99], [47, -1]], RISE = [[0, 0], [4, .1], [8, .5], [12, 1.02], [15, 1.24], [18, 1.27], [22, 1.1], [27, .97], [33, .985], [39, 1]];
  const f0 = (T, k, sec) => Math.round((T + sec * k / N) * FPS), size_ = (t, k) => { const f = still(t) * FPS, a = course(FALL, f - f0(SLEEP, k, .95)), b = course(RISE, f - f0(SWELL, k, .8)); return a > 0 ? BIG + 14 * a : BIG + (BIG - DOT) * a + (BIG - DOT) * b; };
  const lit_ = (t, k) => { const f = still(t) * FPS, a = f - f0(SLEEP, k, .95), b = f - f0(SWELL, k, .8); return 1 - clamp((a - 13) / 12) + clamp((b - 3) / 8); };
  // ---- who has work: [column, row, wakes, sleeps, name, kind, how fast]
  const CARDS = [[5, 3, 2.75, 5, "Tears of Steel", [["↑ 1.4 MB/s"], [3.4, "↑ 2.2 MB/s"], [4.1, "↑ 1.9 MB/s"]]], [29, 2, 3.25, 5.25, "Arch Linux", [["↑ 640 KB/s"], [3.95, "↑ 817 KB/s"]]], [19, 12, 3.75, OLD - .1, "Sintel 4K", [["↑ 380 KB/s"], [4.1, "↑ 639 KB/s"], [10.4, "↑ 702 KB/s"]]]], CW_ = [366, 322, 312], CH_ = 4 * PT - 6;
  const WINKS = [[42, 13, 3, 3.9], [9, 15, 3.5, 4.7], [37, 9, 4.05, 5.05], [46, 5, 4.75, 5.45], [3, 11, 4.85, 5.6], [33, 17, 4.9, 5.7], [14, 8, 10.1, 11], [43, 12, 10.35, 11.1], [36, 6, 10.6, 11.2]];
  const work = q => CARDS.filter(c => q >= c[2] && q < c[3]).length + WINKS.filter(c => q >= c[2] && q < c[3]).length, WORK = (() => { const l = [["0 with work"]]; let was = 0; for (let f = 156; f < 13 * 60; f += 6) { const q = f / FPS, n = q < SHUT ? work(q) : q < OLD ? 1 + WINKS.filter(c => q >= c[2] && q < c[3]).length : was; if (n !== was) l.push([q, `${was = n} with work`]); } return l; })();
  const SAYS = [["BoltTorrent 2.8.2"], [NEW, "BoltTorrent 2.9.0"], [SHUT + .12, "In the tray"], [OPEN + .08, "BoltTorrent 2.9.0"], [OLD, "BoltTorrent 2.8.2"]], UNDER = [[0, "1000 torrents kept ready"], [NEW + .06, 0], [SHUT + .18, "the window is still kept"], [AWAY + .42, "with a short list"], [OPEN + .14, 0], [OLD + .06, "1000 torrents kept ready"]], SECS = [["0 s"], [SHUT + .85, "10 s"], [SHUT + 1.15, "20 s"], [SHUT + 1.45, "30 s"]];
  const FIG = [["114"], [SLEEP + .22, "97"], [SLEEP + .5, "79"], [SLEEP + .78, "61"], [SLEEP + 1.06, "44"], [AWAY + .4, "4 to 10"], [OPEN + .1, "44"], [SWELL + .2, "61"], [SWELL + .44, "79"], [SWELL + .68, "97"], [SWELL + .92, "114"]];
  // ---- the window: where it is, how large; it is one thing all the way
  function place(t) {
    if (t < SHUT + .05) { const p = io(t, SHUT - .08, SHUT) * .006; return [WX + WW * p / 2, WY + WH_ * p / 2, 1 - p]; }
    const a = t < OPEN ? 1 - Math.pow(seg(t, SHUT + .04, SHUT + .46), 1.7) * .965 : lerp(.035, 1, spring(t - OPEN - .05, 1.6, .83)); return [IX + (WX - IX) * a, IY + (WY - IY) * a, a];   // straight into the icon and out of it, never over the picture's edge
  }
  const here = t => t < SHUT + .46 || t > OPEN + .05;
  // while it is only out of sight it is still kept: its print on the ground. Half a minute, and that shuts too
  function print_(g, t) {
    if (t < SHUT + .04 || t > AWAY + .5) return; const up = 9 * io(t, AWAY - .02, AWAY + .1) * (1 - io(t, AWAY + .1, AWAY + .2)), k = Math.pow(seg(t, AWAY + .08, AWAY + .36), 2), q = Math.pow(seg(t, AWAY + .2, AWAY + .5), 1.8), h = lerp(WH_ + up, 46, k), w = lerp(WW, 46, q), cx = lerp(WX + WW / 2, IX, q), by = lerp(WY + WH_, IY + 23, q), y = by - h, c = mix(PRINT, INK, .0 + q * .25);
    rr(g, cx - w / 2, y, w, h, 34, c); if (k < .98) clip(g, cx - w / 2, y, w, h, 34, () => { g.save(); g.translate(0, by - WH_); g.lineCap = "round"; g.lineWidth = DOT; g.setLineDash([.01, PT - .01]); g.strokeStyle = mix(LEMON, "#7d860a", .36); g.beginPath(); for (let j = 0; j < ROWS_; j++) { if (j > 6 && j < 15) { g.moveTo(WX + FX0, FY0 + j * PT); g.lineTo(WX + FX0 + 16 * PT + .02, FY0 + j * PT); g.moveTo(WX + FX0 + 33 * PT, FY0 + j * PT); g.lineTo(WX + FX0 + 49 * PT + .02, FY0 + j * PT); } else { g.moveTo(WX + FX0, FY0 + j * PT); g.lineTo(WX + FX0 + 49 * PT + .02, FY0 + j * PT); } } g.stroke(); inZ(g, WX + WW / 2 - 8, 398, 2, () => fig(g, SECS, t, 0, 0, 92, OLIVE, { al: "center", fam: "InterDisplay", w: 600, track: -.03, d: .22 })); g.restore(); });
  }
  function field(g, t) { g.save(); g.lineCap = "round"; g.setLineDash([.01, PT * Math.SQRT2 - .01]); for (let k = 0; k < N; k++) { const j0 = Math.max(0, k - COLS + 1), j1 = Math.min(ROWS_ - 1, k), [x0, y0] = at_(k - j0, j0), [x1, y1] = at_(k - j1, j1); g.lineWidth = size_(t, k); g.strokeStyle = mix(DIM_, LEMON, lit_(t, k)); g.beginPath(); g.moveTo(x0, y0); g.lineTo(x1 - .02, y1 + .02); g.stroke(); } g.restore(); }
  const dot = (g, x, y, d, c) => rr(g, x - d / 2, y - d / 2, d, d, d / 2, c);
  function winks(g, t) { for (const [i, j, a, b] of WINKS) { if (t < a || t > b + .5) continue; const [x, y] = at_(i, j), k = spring(t - a, 2.6, .55) - spring(t - b, 2.4, .8); dot(g, x, y, lerp(DOT, 24, k), mix(DIM_, LEMON, clamp(k * 1.6))); } }
  function card_(g, t, [i, j, a, b, n, v], m) {
    if (t < a || t > b + .62) return; const [x, y] = at_(i, j), k = spring(t - a, 2.6, .6) - spring(t - b - .16, 2.4, .85), o = spring(t - a - .14, 1.9, .8) - io(t, b, b + .26), q = clamp(o), X = x - 18, Y = y - 36, cx = lerp(x, X + CH_ / 2, q), cy = lerp(y, Y + CH_ / 2, q), w = lerp(26, CW_[m], o), h = lerp(26, CH_, clamp(o * 1.7) + .04 * Math.sin(Math.PI * clamp(o * 1.7)));
    if (q > .01) { const L = cx - lerp(13, CH_ / 2, q), T = cy - h / 2; shade(g, L, T, w, h, h / 2, "0,0,0", .5 * q, 11, 4, 2); rr(g, L, T, w, h, h / 2, C.up); if (q > .3) clip(g, L, T, w, h, h / 2, () => { const dx = 26 * (1 - out(t, a + .2, a + .5)); say(g, n, X + CH_ + 2 + dx, Y + 45, 33, C.text, { w: 600 }); fig(g, v, t, X + CH_ + 2 + dx * 1.6, Y + 81, 29, LEMON, { w: 600 }); }); }
    const d = lerp(DOT, lerp(24, 62, q), k); dot(g, cx, cy, d, mix(DIM_, LEMON, clamp(k * 1.6))); const s = spring(t - a - .2, 2.4, .6) - io(t, b, b + .12); if (s > .03) turned(g, cx, cy, 0, s, s, () => icon(g, "arrow-up", 0, 0, 38, INK, { lw: 2.7 }));
  }
  function window_(g, t) {
    shade(g, 0, 0, WW, WH_, 34, "40,43,0", .42, 12, 5, 2.6); rr(g, 0, 0, WW, WH_, 34, C.win); brandName(g, 34, 24, 158); const p = presses([SHUT], t), hv = io(t, SHUT - .32, SHUT - .16) * (1 - io(t, SHUT + .1, SHUT + .3)); icon(g, "minus", 1220, 38, 27, C.t2, { lw: 2 }); icon(g, "square", 1270, 38, 21, C.t2, { lw: 2.2 }); turned(g, 1322, 38, 0, 1 - .14 * p, 1 - .14 * p, () => { if (hv > .02) rr(g, -24, -22, 48, 44, 12, mix(C.win, C.ghost, hv)); icon(g, "close", 0, 0, 28, mix(C.t2, C.text, hv), { lw: 2 }); });
    field(g, t); winks(g, t); CARDS.forEach((c, m) => card_(g, t, c, m));
  }
  // ---- the tray and its icon, every push it gets
  const PUSH = [[SHUT + .43, .16], [AWAY + .47, .3], [OPEN, .22]], push = t => PUSH.reduce((a, [T, k]) => a + (t < T ? 0 : k * io(t, T - .02, T + .035) * Math.exp(-9 * Math.max(0, t - T - .03)) * Math.cos(25 * Math.max(0, t - T - .03))), 0);
  function tray(g, t) {
    const c = "#c9cad0"; shade(g, TX_, TY_, TW_, TH_, 26, "40,43,0", .34, 8, 4, 2.6); rr(g, TX_, TY_, TW_, TH_, 26, C.win); icon(g, "chevron-up", TX_ + 42, IY, 28, c, { lw: 2 }); g.strokeStyle = c; g.lineWidth = 3.2; g.lineCap = "round"; for (const r of [9, 17, 25]) { g.beginPath(); g.arc(TX_ + 176, IY + 11, r, -Math.PI * .75, -Math.PI * .25); g.stroke(); } rr(g, TX_ + 173.4, IY + 7.4, 5.2, 5.2, 2.6, c); say(g, "16:20", TX_ + TW_ - 28, IY + 10.5, 30, c, { al: "right" });
    const s = push(t), up = t < AWAY + .56 ? 0 : 15 * Math.exp(-6 * (t - AWAY - .56)) * Math.abs(Math.sin(12 * (t - AWAY - .56))) * (t < OPEN ? 1 : 0), S = 54; g.save(); g.translate(IX, IY + S / 2 - up); g.scale(1 + .5 * s, 1 - s); rr(g, -S / 2, -S, S, S, S * .26, LEMON); g.translate(0, -S * .8); g.scale(S * .57, S * .57); g.fillStyle = INK; g.fill(BRAND.sign); g.restore();
  }
  // ---- what it takes, on the ground: figures turn, words go up behind an edge
  function big_(g, t) {
    let i = 0; while (i + 1 < FIG.length && t >= FIG[i + 1][0]) i++; const s = i ? FIG[i][1] : FIG[0][0], was = i ? (i > 1 ? FIG[i - 1][1] : FIG[0][0]) : s, T = i ? FIG[i][0] : -9, word = /to/.test(s + was), S = 170, X = 42, Y = 160, o = { fam: "InterDisplay", w: 600, track: -.045 }, wW = z => wide(g, z, S, 600, "InterDisplay", -.045), k = io(t, T, T + (word ? .3 : .22)), h = S * .92, rest_ = k >= 1;
    if (rest_) txt(g, s, X, Y, S, INK, o); else { g.save(); g.beginPath(); g.rect(0, Y - S * .8, 900, S * .84); g.clip(); if (word) { const a = into(t, T, T + .12), b = out(t, T + .1, T + .32); if (a < 1) txt(g, was, X, Y - h * a, S, INK, o); if (b > 0) txt(g, s, X, Y + h * (1 - b), S, INK, o); }
      else { const n = Math.max(s.length, was.length), A = was.padStart(n), B = s.padStart(n), up = +s > +was ? 1 : -1; let x = X; for (let j = 0; j < n; j++) { const kj = io(t, T + (n - 1 - j) * .02, T + .2 + (n - 1 - j) * .02), w = lerp(A[j] === " " ? 0 : wW(A[j]), B[j] === " " ? 0 : wW(B[j]), kj); if (A[j] === B[j]) txt(g, A[j], x, Y, S, INK, o); else { if (A[j] !== " " && kj < 1) txt(g, A[j], x, Y - up * h * kj, S, INK, o); if (B[j] !== " " && kj > 0) txt(g, B[j], x, Y + up * h * (1 - kj), S, INK, o); } x += w; } } g.restore(); }
    txt(g, "MB", X + lerp(wW(was), wW(s), word ? s.length > was.length ? io(t, T - .1, T + .12) : io(t, T + .1, T + .34) : k) + 26, Y, 66, INK, { fam: "InterDisplay", w: 600, track: -.02 });
  }
  const line = (g, l, t, y, s, c, w) => inZ(g, 1396, y, 2, () => fig(g, l, t, 0, 0, s / 2, c, { al: "right", w, track: -.012, fam: w > 500 ? "InterDisplay" : "Inter" }));
  // how many have work: only that figure turns
  function under_(g, t) {
    let i = 0; while (i + 1 < UNDER.length && t >= UNDER[i + 1][0]) i++; const q = t - UNDER[i][0], o = { w: 500, track: -.012, al: "right" }, S = 36, put = (s, dy, a) => { if (a < .02) return; g.save(); g.globalAlpha *= a; g.translate(0, dy); if (s) say(g, s, 1396, 146, S, OLIVE, o); else { fig(g, WORK, t, 1396, 146, S, OLIVE, { w: 500, track: -.012, al: "right" }); say(g, "1000 torrents,", 1386 - wide(g, " with work", S, 500, "Inter", -.012) - wide(g, "0", S, 500, "Inter", -.012), 146, S, OLIVE, o); } g.restore(); };
    if (q > .3 || !i) return put(UNDER[i][1], 0, 1); const a = into(q, 0, .1), b = out(q, .1, .29); g.save(); g.beginPath(); g.rect(800, 110, 610, 48); g.clip(); put(UNDER[i - 1][1], -40 * a, 1 - a); put(UNDER[i][1], 40 * (1 - b), b); g.restore();
  }
  film({ title: "A thousand torrents as a thousand lit discs: version 2.8.2 keeps all of them ready and takes 114 MB. In 2.9 a wave of sleep runs through them, each falls to a dot, and it is 44 MB. Three are asked for: they swell, open and send, and are dots again. The window is closed to the tray; half a minute later it shuts and slips into the icon, 4 to 10 MB with a short list. A press on the icon, and it is back as it was.",
    w: FW, h: H, dur: D, calm: 4.6, rest: true, tol: .3, mtol: .5, draw(g, t) { ground(g, H, () => {
      print_(g, t); big_(g, t); line(g, SAYS, t, 92, 46, INK, 600); under_(g, t); if (t < SHUT || t > OPEN + .6) tray(g, t);
      if (here(t)) { const [x, y, z] = place(t); g.save(); g.translate(x, y); g.scale(z, z); const go = () => window_(g, t); g.carry ? g.carry(go) : go(); g.restore(); }
      if (t >= SHUT && t <= OPEN + .6) tray(g, t);
      ptr(g, t, [[0, 1500, 640], [SHUT - .22, WX + 1332, WY + 50, 1, -.12], [SHUT + 1.5, 1180, 690, 1.1, .14], [OPEN - .25, IX + 10, IY + 10, .95, -.14], [OPEN + 1.4, 1510, 720, .95, .1]], { s: 2.7, press: [SHUT, OPEN], show: q => q > SHUT - 1.3 && q < OPEN + 1.45 });
    }); } });
}
