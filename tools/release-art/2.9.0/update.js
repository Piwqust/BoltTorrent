// fold
"use strict";
// The light of an update, as in the program (views/update/light.rs): a broad band rises from the foot of the window, sea to lime to lemon, and what it leaves behind is the new version, with everything where it was.
// Beats, a round of 7 s (cause -> answer -> settle):
//  0.00 the window with its three downloads, figures run                                                       still
//  1.25 "Update and restart" is pressed: from here on the window is a still picture, its figures stand
//  2.00 the light comes up from the foot, the middle first (the move of this film)      2.75 it fills the window (poster)
//  3.60 it has gone out at the top: the button is gone, the figures run again
//  5.95 a version later: the button is there again                                                               7.0
{
  const D = 7, PRESS = 1.25, LIGHT = 1.95, LASTS_ = 1.7, AGAIN = 5.95, TB = 43, FB_ = 42, N_ = 3, WW_ = PHONE ? 284 : 664, WH_ = TB + FB_ + N_ * TRH, WX = (U - WW_) / 2, WY = 12, H = WH_ + WY + 22, BTN = PHONE ? 84 : 148, BXR = PHONE ? WW_ - 38 : WW_ - 96;
  // ---- the band: threads side by side, each a little ahead of its neighbour or behind it; the whole of it only rises
  const DAY_L = [[60, 200, 220], [40, 226, 168], [118, 238, 66], [198, 246, 0], [240, 246, 22], [255, 214, 30], [255, 170, 62], [255, 138, 120]], NIGHT_L = [[0, 104, 196], [0, 176, 176], [52, 226, 96], [178, 244, 0], [242, 250, 40], [196, 244, 0], [40, 214, 104], [0, 140, 186]], AT = NIGHT ? [0, .14, .29, .43, .56, .70, .85, 1] : [0, .15, .30, .45, .58, .74, .88, 1];
  const AHEAD = .82 * WH_, BEHIND = .9 * WH_, SPAN = AHEAD + BEHIND, THREAD = 4, n = Math.ceil(WW_ / THREAD);
  const veil = q => Math.min(smooth(clamp(q / .33)), smooth(clamp((1 - q) / .4))), hue = q => { let i = 0; while (i < 6 && q > AT[i + 1]) i++; const k = clamp((q - AT[i]) / (AT[i + 1] - AT[i])), a = (NIGHT ? NIGHT_L : DAY_L); return a[i].map((v, j) => Math.round(v + (a[i + 1][j] - v) * k)); };
  const wave = x => { const u = x / WW_; return WH_ * (.19 * (1 - (2 * u - 1) ** 2 - .6) + .11 * Math.sin(u * 4.6 + 1.2) + .035 * Math.sin(u * 9.7 + .4)); }, silk = i => { const h = Math.sin(i * 127.1 + 3.7) * 43758.5; return h - Math.floor(h); };
  const mid = t => { const q = clamp((t - LIGHT) / LASTS_), k = .38 * q + .62 * smooth(q); return lerp(WH_ + AHEAD + .16 * WH_, -BEHIND - .16 * WH_, k); };
  const SEAM = (() => { let t = LIGHT; while (mid(t) > 21) t += .005; return t; })(), BACK = (() => { let t = LIGHT; while (mid(t) > WH_ * .55) t += .005; return t; })();
  function light(g, t) {
    if (t < LIGHT || t > LIGHT + LASTS_) return; const G = [0, 1, 2, 3].map(j => { const q = g.createLinearGradient(0, -AHEAD, 0, BEHIND), up = (j - 1.5) * .011; for (let i = 0; i <= 20; i++) { const p = i / 20, c = hue(clamp(p + up * Math.sin(Math.PI * p))); q.addColorStop(p, `rgba(${c.join(",")},${num(veil(p))})`); } return q; });
    g.save(); g.translate(0, mid(t)); const go = () => { for (let i = 0; i < n; i++) { g.save(); g.translate(i * THREAD, -wave((i + .5) * THREAD) + (silk(i) - .5) * 1.6); g.fillStyle = G[Math.floor(silk(i + 40) * 4)]; g.fillRect(-.15, -AHEAD, THREAD + .3, SPAN); g.restore(); } }; g.carry ? g.carry(go) : go(); g.restore();
  }
  const num = v => Math.round(clamp(v) * 1e3) / 1e3;
  // ---- the window: figures stand from the press until the light has passed their row
  const runs = (l, i) => { const b = BACK + .5 - i * .1, L = l.slice(0, 1).map(s => [s]); [.35, .85].forEach((q, j) => L.push([q + i * .09, l[1 + j]])); [.1, .8, 1.5, 2.1].forEach((q, j) => L.push([b + q + i * .07, l[(3 + j) % l.length]])); return L; };
  const NOW = [["↓ 5.1 MB/s", "↓ 4.8 MB/s", "↓ 5.3 MB/s", "↓ 4.9 MB/s", "↓ 5.2 MB/s", "↓ 5.4 MB/s", "↓ 5.1 MB/s"], ["↓ 1.8 MB/s", "↓ 2.0 MB/s", "↓ 1.9 MB/s", "↓ 2.1 MB/s", "↓ 1.7 MB/s", "↓ 1.9 MB/s", "↓ 1.8 MB/s"], ["↓ 1.0 MB/s", "↓ 1.2 MB/s", "↓ 1.1 MB/s", "↓ 1.3 MB/s", "↓ 1.2 MB/s", "↓ 1.1 MB/s", "↓ 1.0 MB/s"]].map(runs);
  const SHORT = ["Arch Linux", "Europe map", "Kdenlive lessons"];
  function window_(g, t) {
    const w = WW_, h = WH_, lit = t >= LIGHT && t <= LIGHT + LASTS_;
    lifted(g, 0, 0, w, h, 13, C.win, 1, { b: 20, dy: 7 }); clip(g, 0, 0, w, h, 13, () => {
      g.fillStyle = C.win; g.fillRect(0, 0, w, h); brandName(g, 14, PHONE ? 15.5 : 14.5, PHONE ? 88 : 108); if (!PHONE) { rr(g, 136, 7, 116, 29, 11, NIGHT ? C.up : "#ffffff"); icon(g, "arrow-up-down", 153, 21.5, 14, C.acc, { lw: 2.4 }); say(g, "Torrents", 168, 26.2, 13.2, C.text, { w: 600 }); say(g, "3", 231, 26.2, 12.4, C.t3); icon(g, "chart-column", 277, 21.5, 14, C.t2); say(g, "Stats", 292, 26.2, 13.2, C.t2); }
      (PHONE ? [["close", w - 19, 14]] : [["minus", w - 74, 14], ["square", w - 47, 11.5], ["close", w - 20, 14.5]]).forEach(([s, x, z]) => icon(g, s, x, 21.5, z, C.t2, { lw: 1.9 }));
      const back = spring(t - AGAIN - .1, 2.3, .74), old = t < SEAM, show = old ? 1 : back, p = tap(t, PRESS), hv = hover(t, PRESS), z = 1 - .06 * p; if (show > .02 && (old || t > AGAIN)) turned(g, BXR - BTN / 2, 21.5, 0, z * show, z * show, () => { rr(g, -BTN / 2, -14, BTN, 28, 9, main(hv * (1 - io(t, 1.7, 1.9)), p)); if (PHONE) { icon(g, "refresh-cw", -26, 0, 14, C.onacc, { lw: 2.2 }); say(g, "Update", -14, 4.5, 12.8, C.onacc, { w: 600 }); } else { icon(g, "refresh-cw", -58, 0, 14, C.onacc, { lw: 2.2 }); say(g, "Update and restart", -46, 4.6, 12.8, C.onacc, { w: 600, track: -.012 }); } });
      g.fillStyle = C.line; g.fillRect(0, TB - .5, w, 1);
      const y = TB + FB_ / 2, F = PHONE ? [["All", "8", 12, 48], ["Active", "3", 62, 74]] : [["All", "8", 13, 50], ["Active", "3", 66, 76], ["Stopped", "2", 146, 84]]; F.forEach(([a, c, x, bw], i) => { if (i === 1) rr(g, x, y - 13, bw, 26, 13, C.pill); say(g, a, x + 12, y + 4.5, 12.6, i === 1 ? C.pillInk : C.t2, { w: i === 1 ? 600 : 500 }); say(g, c, x + bw - 11, y + 4.5, 12.2, i === 1 ? C.pillN : C.t3, { al: "right" }); });
      const fw = PHONE ? 116 : 176, fx = w - 13 - fw; rr(g, fx, y - 14, fw, 28, 9, C.up); icon(g, "search", fx + 17, y, 14, C.t2); say(g, PHONE ? "Find" : "Find in the list", fx + 32, y + 4.5, 12.8, C.t3);
      for (let i = 0; i < N_; i++) { g.save(); g.translate(0, TB + FB_ + i * TRH); const sel = i === 1 ? 1 : 0, r = ROWS0[i]; if (!PHONE) tableRow(g, w, { ...r, t, now: NOW[i], sel, last: i === N_ - 1 ? 1 : 0, bg: C.card }); else { const bg = sel ? mix(C.card, C.text, .07) : C.card; g.fillStyle = bg; g.fillRect(0, 0, w, TRH); g.save(); g.translate(12, 10); sheet(g, 35, { kind: r.kind, down: 1 }, bg); g.restore(); txt(g, SHORT[i], 58, 23.6, 14, C.text, { w: 500, ...INT }); say(g, r.size, 58, 42.4, 12.4, C.t3, { w: 400 }); rr(g, 104, 36, 62, 4, 2, mix(bg, C.text, .12)); rr(g, 104, 36, Math.max(4, 62 * r.f), 4, 2, C.down); pill(g, w - 14, TRH / 2, t, NOW[i], 1, bg); } g.fillStyle = C.line; g.fillRect(0, -.5, w, 1); g.restore(); }
      if (lit) light(g, t);
    }); rr(g, .5, .5, w - 1, h - 1, 12.5, null, { line: C.line2, lw: 1 });
  }
  film2({ title: "The window of BoltTorrent with three downloads. Update and restart is pressed, and a broad band of lime and lemon light rises from the foot of the window to the top. Behind it stands the new version: the same filter, the same torrent, and the figures run on.", h: H, dur: D, calm: 2.78, draw(g, t) {
    g.save(); g.translate(WX, WY); window_(g, t); g.restore();
    ptr(g, t, [[0, U * .8, H + 40], [PRESS - .22, WX + BXR - BTN * .3, WY + 26, .8, -.14], [PRESS + 1.6, U * .86, H + 44, .8, .12]], { s: PS, press: [PRESS], show: q => q < PRESS + 1.65 });
  } });
}
