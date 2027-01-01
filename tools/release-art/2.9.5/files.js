// story
"use strict";
// The torrent is the bar, its files are a long sheet that hangs out from under it. Two hundred and forty of them run up under the bar as one scrolls, and the bar stands, its buttons in reach. One press unticks them all, one yes deletes
// them, and the sheet is drawn up under the same bar like a blind, to its very end: the dark is gone from the picture, what it lay on is free, and the bar is still there. Let down again, it is the list of what can come back.
// Counted: 240 files, their sizes are summed up from ROWS_ (MB, 1024 to a GB); the one that comes back has 24.3 MB at 27 MB/s, 0.9 s.
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 the Files tab, at the first file                                                                                    still
//  0.50 the thumb is held and drawn down: 120 files go up under the bar, which stands (2.25)
//  3.25 the tick in the bar: the ticks go out row by row, the line with Apply comes up                                       still, one reads
//  4.25 "Apply and delete…": its button opens into the question                                                              5.5 still, the poster
//  6.75 "Delete": the question closes, the sheet gives a little and is drawn up under the bar, 120 more files and its end (the move of this film, 6.9 … 8.25); the bar feels it
//  8.40 "Deleted from the disk: 240 files", "No files chosen"                                                                 still
//  9.50 the sheet comes down again: the same files, "deleted", 10.75 one gets its tick, 11.50 Apply: it is here at 12.40
// 12.90 the next torrent comes up in the window: the beginning                                                                13.5
{
  const D = 13.5, H = 960, HOLD = .5, LET = 2.25, UNT = 3.25, ASK = 4.25, DEL = 6.75, UP = 6.88, GONE = 8.25, DOWN_ = 9.5, TICK = 10.75, APP = 11.5, DONE_ = 12.4, OUT = 12.9;
  const X0 = 40, Y0 = 36, CW = 1360, END = 924, HB = 270, RH_ = 94, N = 240, AT = 120, BACK = 122, F = { fam: "Inter", w: 500, track: 0 }, one_ = (g, fn) => g.carry ? g.carry(fn) : fn();
  const BIRDS = ["Blackbird", "Blackcap", "Blue tit", "Brambling", "Bullfinch", "Chaffinch", "Chiffchaff", "Coal tit", "Collared dove", "Crossbill", "Cuckoo", "Dunnock", "Fieldfare", "Firecrest", "Garden warbler", "Goldcrest", "Goldfinch", "Great tit", "Greenfinch", "Hawfinch", "House martin", "Jackdaw", "Jay", "Linnet", "Long-tailed tit", "Magpie", "Nightingale", "Nuthatch", "Redstart", "Redwing", "Robin", "Siskin", "Skylark", "Song thrush", "Starling", "Swallow", "Treecreeper", "Waxwing", "Woodpecker", "Wren"];
  const ROWS_ = Array.from({ length: N }, (_, i) => [String(i + 1).padStart(3, "0") + " " + BIRDS[Math.floor(i / 6)] + ".flac", i === BACK ? 24.3 : Math.round(140 + 260 * hash(i + 3)) / 10]), GB = (ROWS_.reduce((a, r) => a + r[1], 0) / 1024).toFixed(1) + " GB";
  const t_ = (g, s, x, y, z, c, o = {}) => txt(g, s, x, y, z, c, { ...F, ...o }), jolt = (t, T, a, f = 26, z = 9) => t < T ? 0 : a * Math.exp(-z * (t - T)) * Math.sin(f * (t - T));
  const TOP_ = AT * RH_, ALL = N * RH_, VIEW = END - HB, scroll = t => TOP_ * smooth(seg(t, HOLD, LET));
  // how far the sheet has been drawn up from where it stood at the press: a little down first, then at one speed, and its end comes in softly, so that one sees it
  const LONG = ALL - TOP_, V_ = 15500, SOFT = 7.5, run_ = q => { const d = V_ * (q - .08 * (1 - Math.exp(-q / .08))), far = LONG - V_ / SOFT; return d < far ? d : LONG - V_ / SOFT * Math.exp(-SOFT * (d - far) / V_); }, drawn = t => t < UP ? -16 * io(t, DEL + .02, UP) : t > GONE + .15 ? LONG : run_(t - UP) - 16 * (1 - io(t, UP, UP + .2)) + 1.5 * io(t, GONE - .2, GONE);
  const box = (g, x, y, on, part, z = 1) => { rr(g, x - 18 * z, y - 18 * z, 36 * z, 36 * z, 9, on || part ? C.acc : null, { line: on || part ? C.acc : "#8b8c92", lw: 3 }); if (part) rr(g, x - 9, y - 2, 18, 4, 2, C.onacc); else if (on) { g.save(); g.translate(x, y); g.scale(2.2 * z, 2.2 * z); g.strokeStyle = C.onacc; g.lineWidth = 1.7; g.lineCap = g.lineJoin = "round"; g.beginPath(); g.moveTo(-3.8, .2); g.lineTo(-1.1, 3); g.lineTo(4, -2.8); g.stroke(); g.restore(); } };
  const button_ = (g, r, y, s, w, p, bg, ink) => turned(g, r - w / 2, y, 0, 1 - .06 * p, 1 - .06 * p, () => { rr(g, -w / 2, -36, w, 72, 15, bg); t_(g, s, 0, 12, 34, ink, { al: "center", w: 600 }); });
  const edgeAt = (g, y) => { g.fillStyle = C.line; g.fillRect(138, y + RH_ - 2, CW, 2); };
  // one file, its upper edge at y. how: 0 ticked and here, 1 not ticked, 2 deleted; boxed: with its box
  function file_(g, i, y, how, boxed = true, plain = true) {
    const [n, mb] = ROWS_[i]; if (boxed) box(g, 102, y + 46, !how); icon(g, "music", 162, y + 46, 36, how ? C.t3 : C.t2); t_(g, n, 196, y + 60, 40, how ? C.t3 : C.text);
    if (!how) { if (plain) rr(g, 800, y + 40, 170, 12, 6, C.acc); t_(g, "100%", 1094, y + 59, 36, C.text, { al: "right" }); } else if (how === 2) t_(g, "deleted", 800, y + 59, 36, C.t3, { w: 400 }); t_(g, mb.toFixed(1) + " MB", 1336, y + 59, 36, how ? C.t3 : C.t2, { al: "right", w: 400 }); if (plain) edgeAt(g, y);
  }
  // many of them: boxes, ticks, bars and lines are one drawing each
  function many(g, a, b, how, a1, b1) {
    const all = (from, to, put, done) => { g.beginPath(); for (let i = from; i < to; i++) put((i - a) * RH_); done(); };
    all(a, b, y => g.rect(138, y + RH_ - 2, CW, 2), () => { g.fillStyle = C.line; g.fill(); }); all(a1, b1, y => g.roundRect(84, y + 28, 36, 36, 9), () => { if (!how) { g.fillStyle = C.acc; g.fill(); } g.strokeStyle = how ? "#8b8c92" : C.acc; g.lineWidth = 3; g.stroke(); });
    if (!how) { all(a, b, y => g.roundRect(800, y + 40, 170, 12, 6), () => { g.fillStyle = C.acc; g.fill(); }); g.lineCap = g.lineJoin = "round"; all(a1, b1, y => { g.moveTo(93.6, y + 46.4); g.lineTo(99.6, y + 52.6); g.lineTo(110.8, y + 39.8); }, () => { g.strokeStyle = C.onacc; g.lineWidth = 3.74; g.stroke(); }); }
    for (let i = a; i < b; i++) file_(g, i, (i - a) * RH_, how, false, false);
  }
  const range = (a, b, fn) => { for (let i = a; i < b; i++) fn(i); };
  // the thumb of the list
  const thumbY = s => HB + 12 + (VIEW - 24 - 90) * s / (ALL - VIEW), thumb = (g, s, hot = 0) => rr(g, 1380 - 2 * hot, thumbY(s), 10 + 4 * hot, 90, 7, mix("#55565d", "#8f9097", hot));
  // ---- the bar: the torrent, and what one can do with its files
  const ST = [["Seeding"], [GONE - .05, "No files chosen"], [APP + .1, "Downloading"], [DONE_ + .08, "Seeding"]], AS = [["↑ 1.2 MB/s"], [GONE - .05, "choose them on the Files tab"], [APP + .1, "↓ 27.0 MB/s"], [DONE_ + .08, ""]];
  function bar_(g, t, cast) {
    const sw = s => wide(g, s, 34, 600, "Inter", 0), wl = chase([[0, sw("Seeding"), 2, 1], [GONE - .14, sw("No files chosen"), 5, 1], [APP + .36, sw("Downloading"), 2.4, 1]], t);
    if (cast > .01) { g.save(); g.globalAlpha *= cast; [[22, .1], [14, .14], [7, .2]].forEach(([h, a]) => { g.save(); g.globalAlpha *= a; g.fillStyle = "#000"; g.fillRect(X0, HB, CW, h); g.restore(); }); g.restore(); }
    g.fillStyle = C.card; g.fillRect(X0, Y0 - 40, CW, HB - Y0 + 40); t_(g, "Garden birds", 84, Y0 + 68, 48, C.text, { fam: "InterDisplay", w: 600 }); { const w = t_w(g, "Audio", 34); rr(g, 1336 - w - 34, Y0 + 39, 20, 20, 6, tagInk("Audio")); t_(g, "Audio", 1336, Y0 + 62, 34, C.t2, { al: "right" }); }
    const on = t < GONE + .1 || t > APP + .25; rr(g, 86, Y0 + 99, 18, 18, 9, on ? C.acc : "#6a6b70"); turn(g, ST, t, 120, Y0 + 120, 34, C.text, { w: 600, track: 0 }); turn(g, AS, t, 120 + wl + 20, Y0 + 120, 34, C.t2, { w: 400, track: 0 });
    const y = Y0 + 186, p = presses([UNT], t), part = t > TICK + .03 && t < OUT + 9, pop = 1 + jolt(t, UNT + .03, .2, 22, 11) + jolt(t, TICK + .03, .16, 22, 11); box(g, 102, y, t < UNT, part, (1 - .16 * p) * pop); t_(g, "240 files", 138, y + 13, 38, C.t2);
    rr(g, 400, y - 34, 500, 68, 16, C.up); icon(g, "search", 440, y, 34, C.t2); t_(g, "Find a file", 472, y + 12, 36, C.t3); icon(g, "pencil", 1060, y, 36, C.text); t_(g, "Rename files…", 1092, y + 12, 36, C.text, { w: 600 });
    g.fillStyle = C.line; g.fillRect(X0, HB - 2, CW, 2);
  }
  const t_w = (g, s, z, w = 500) => wide(g, s, z, w, "Inter", 0);
  // ---- the line that asks, k: how far it has come up, bottom: where the window ends
  const FH = 156, FH2 = 224, AW = 346;
  function foot(g, k, fn, FH = 156) { if (k < .004) return; const y = END - FH * k; g.fillStyle = C.card; g.fillRect(X0, y, CW, FH + 80); g.fillStyle = C.line; g.fillRect(X0, y, CW, 2); g.save(); g.translate(0, y - (END - FH)); fn(END - FH / 2); g.restore(); }
  const M1 = END - FH2 + 64, M2 = END - 64, BTN = [1336 - AW, M1 - 36, AW, 72];
  // ---- the question, out of the button and back into its yes
  const Q = [230, 250, 980, 470], YES = [1160 - 166, 626, 166, 72], TEXT = [`This frees ${GB}. The files can't be restored. No file of`, "the torrent will be left on the disk. The torrent itself", "stays in the list, stopped, with no files chosen. To", "download a deleted file again, tick it."];
  function question(g, t) {
    if (t < ASK + .02 || t > DEL + .3) return; const k = spring(t - ASK - .03, 2.1, .86), q = into(t, DEL + .1, DEL + .28), dark = clamp(k) * (1 - q), [x, y, w, h] = Q, mid = b => [b[0] + b[2] / 2, b[1] + b[3] / 2], [bx, by] = mid(BTN), [cx, cy] = mid(Q), [yx, yy] = mid(YES), z = lerp(lerp(AW / w, 1, k), .12, q); g.save(); g.globalAlpha *= .5 * dark; rr(g, X0, Y0, CW, END - Y0, 36, "#000"); g.restore();
    turned(g, lerp(lerp(bx, cx, k), yx, q), lerp(lerp(by, cy, k), yy, q), 0, z, z, () => { g.translate(-cx, -cy); shade(g, x, y, w, h, 30, "0,0,0", .55 * dark, 16, 7, 2.6); rr(g, x, y, w, h, 30, C.card, { line: C.line2, lw: 2 });
      t_(g, "Delete 240 files from the disk?", 280, 334, 50, C.text, { fam: "InterDisplay", w: 600 }); TEXT.forEach((s, i) => OWN[i](() => t_(g, s, 280, 402 + 48 * i, 34, C.t2, { w: 400 }))); g.fillStyle = C.line; g.fillRect(x, 600, w, 2); button_(g, 972, 662, "Cancel", 170, 0, C.up, C.text); button_(g, 1160, 662, "Delete", 166, presses([DEL], t), C.red, "#1d0c0a"); });
  }
  function toast(g, t) { const k = spring(t - GONE - .15, 1.9, .82) - into(t, 10.35, 10.6); if (t < GONE + .15 || k < .01) return; const w = 830, x = 1400 - w, y = 960 - 158 * k; shade(g, x, y, w, 116, 28, "40,43,0", .42, 12, 5, 2.6); rr(g, x, y, w, 116, 28, C.up, { line: C.line2, lw: 2 }); rr(g, x + 38, y + 34, 48, 48, 24, C.acc); icon(g, "check", x + 62, y + 58, 28, C.onacc, { lw: 2.8 }); t_(g, "Deleted from the disk: 240 files", x + 108, y + 72, 40, C.text); }
  // the file that is ticked again
  function back(g, t) { const i = BACK, y = HB + RH_ * (i - AT), p = presses([TICK], t), lit = io(t, TICK, TICK + .2), f = clamp((t - APP - .1) / (DONE_ - APP - .1)), full = t >= DONE_, step = Math.floor((t - APP - .1) / .1 + 1e-6) * .1 / (DONE_ - APP - .1);
    box(g, 102, y + 46, t > TICK + .03, 0, (1 - .16 * p) * (1 + jolt(t, TICK + .03, .2, 22, 11))); icon(g, "music", 162, y + 46, 36, mix(C.t3, C.t2, lit)); t_(g, ROWS_[i][0], 196, y + 60, 40, mix(C.t3, C.text, lit)); t_(g, "24.3 MB", 1336, y + 59, 36, mix(C.t3, C.t2, lit), { al: "right", w: 400 });
    if (t < TICK + .1) t_(g, "deleted", 800, y + 59, 36, C.t3, { w: 400 }); else { const k = out(t, TICK + .1, TICK + .35); rr(g, 800, y + 40, 170 * k, 12, 6, C.track); if (f > .01) rr(g, 800, y + 40, 170 * f, 12, 6, full ? C.acc : C.text); t_(g, full ? "100%" : Math.floor(100 * clamp(step)) + "%", 1094, y + 59, 36, C.text, { al: "right", a: k }); } edgeAt(g, y); }
  // ---- one torrent at the time t
  function scene(g, t) {
    const s = scroll(t), away = drawn(t), down = spring(t - DOWN_, 1.45, .84), bot = t < DOWN_ ? Math.min(END, HB + LONG - away) : lerp(HB, END, down), open = bot > HB + 1;
    return { bot: Math.max(HB, bot), draw() {
      if (open) clip(g, X0, HB - 30, CW, bot - HB + 30, 0, () => {
        g.fillStyle = C.card; g.fillRect(X0, HB - 30, CW, H);
        if (t < UNT + .5) { const e = Math.floor(clamp((t - UNT - .02) / .045, 0, 8)); clip(g, X0, HB + RH_ * e, CW, H, 0, () => { g.save(); g.translate(0, HB - s); one_(g, () => many(g, 0, AT + 8, 0, 0, AT + 8)); g.restore(); }); }
        if (t > UNT && t < DOWN_) { const e = t > UNT + .5 ? 99 : Math.floor(clamp((t - UNT - .02) / .045, 0, 8)); clip(g, X0, HB - 30, CW, Math.min(H, 30 + RH_ * e), 0, () => { g.save(); g.translate(0, HB - away); one_(g, () => many(g, AT, N, 1, AT, N)); g.restore(); }); }
        if (t > UNT && t < UNT + .66) for (let i = 0; i < 7; i++) OWN[i](() => { const T = UNT + .02 + .045 * (i + 1), y = HB + RH_ * i + 46; if (t < T) return; g.fillStyle = C.card; g.fillRect(78, y - 24, 48, 48); box(g, 102, y, 0, 0, 1 + jolt(t, T, .2, 22, 11)); });
        if (t >= DOWN_) { g.save(); g.translate(0, bot - END); range(AT, AT + 7, i => { if (i !== BACK) OWN[i - AT](() => file_(g, i, HB + RH_ * (i - AT), 2)); }); back(g, t); g.restore(); }
        if (t < DOWN_) thumb(g, Math.min(ALL - VIEW, s + Math.max(0, away)), io(t, .25, .45) * (1 - io(t, LET + .1, LET + .4))); else { g.save(); g.translate(0, bot - END); thumb(g, TOP_); g.restore(); }
        foot(g, spring(t - UNT - .12, 1.9, .9) - into(t, DEL + .12, DEL + .34), () => { t_(g, `240 unticked files (${GB}) stay on the disk`, 84, M1 + 13, 36, C.text); button_(g, 1336, M1, "Apply and delete…", AW, presses([ASK], t), C.up, C.text); t_(g, "Nothing ticked: the torrent will stop", 84, M2 + 13, 36, C.t2); button_(g, 1184, M2, "Discard", 170, 0, C.up, C.text); button_(g, 1336, M2, "Apply", 136, 0, C.acc, C.onacc); }, FH2);
        foot(g, spring(t - TICK - .12, 1.9, .9) - spring(t - APP - .1, 1.9, 1), m => { t_(g, "1 file selected, 24.3 MB", 84, m + 12, 36, C.t2); button_(g, 1184, m, "Discard", 170, 0, C.up, C.text); button_(g, 1336, m, "Apply", 136, presses([APP], t), C.acc, C.onacc); });
      });
      bar_(g, t, io(t, HOLD, HOLD + .25) * (1 - io(t, LET - .2, LET + .1)) + io(t, UP, UP + .15) * (1 - io(t, GONE - .1, GONE)) + io(t, DOWN_, DOWN_ + .1) * (1 - io(t, DOWN_ + .35, DOWN_ + .6)));
    } };
  }
  film({ title: "The Files tab of a torrent with 240 files in BoltTorrent. The list is drawn down, the files run up under the bar with the buttons, and the bar stays. The tick in it unticks all of them, Apply and delete asks once, and at Delete the whole list is drawn up under the bar to its end: 240 files are gone from the disk, and the torrent is still there, No files chosen. The list comes back with deleted beside each file, one of them is ticked and downloads again.",
    w: FW, h: H, dur: D, calm: 5.5, rest: true, tol: .35, mtol: .5, ptol: 2, draw(g, t) { ground(g, H, () => {
      const sc = scene(g, t), dy = jolt(t, GONE - .2, -9, 24, 10) + jolt(t, DOWN_ + .28, 4, 22, 9); g.save(); g.translate(0, dy); shade(g, X0, Y0, CW, sc.bot - Y0, 36, "40,43,0", .42, 12, 5, 2.6);
      clip(g, X0, Y0, CW, sc.bot - Y0, 36, () => { const u = smooth((t - OUT) / .58) * (H - Y0); g.save(); g.translate(0, -u); sc.draw(); g.restore(); if (t > OUT) { g.save(); g.translate(0, H - Y0 - u); scene(g, Math.max(-1, t - D)).draw(); g.restore(); } }); rr(g, X0 + 1, Y0 + 1, CW - 2, sc.bot - Y0 - 2, 35, null, { line: C.edge, lw: 2 }); g.restore();
      question(g, t); toast(g, t);
      const hold = q => [1385, thumbY(scroll(q)) + 46], q = t > OUT ? t - D : t, way = [[LET + .05, ...hold(LET)], [UNT - .05, 106, Y0 + 192, .85, -.08], [ASK - .06, 1216, M1 + 6, .8, .1], [5.1, 1130, 690, .6, -.1], [DEL - .06, 1074, 668, .5, .1], [8.7, 560, 600, 1, -.1], [TICK - .06, 106, HB + RH_ * 2 + 52, .8, .1], [APP - .06, 1268, END - 70, .68, -.08], [D - .08, ...hold(0), .85, .1]];
      ptr(g, t, [], { s: 2.4, at: v => v < LET + .05 ? hold(v) : path2(way, v), press: [[HOLD, LET], UNT, ASK, DEL, TICK, APP] });
    }); } });
}
