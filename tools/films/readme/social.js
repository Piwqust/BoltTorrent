"use strict";
// The card a link to the repository shows (docs/media/social-preview.png, 1280 x 640, build.py --social): the name, one line, the window of today, wide enough for all its columns and large enough to be read when it is small.
film({ title: "BoltTorrent, a fast BitTorrent client for Windows, macOS and Linux", w: 1280, h: 640, dur: 1, calm: 0, draw(g, t) {
  g.fillStyle = LEMON; g.fillRect(0, 0, 1280, 640); brandName(g, 40, 38, 318, INK, INK); txt(g, "A fast BitTorrent client for Windows, macOS and Linux", 1240, 73, 27, INK, { al: "right", w: 600, track: -.016 });
  const W2 = 960, Z = 1200 / W2, H2 = 470; inZ(g, 40, 108, Z, () => { for (let i = 0; i < 16; i++) { const e = (i + .5) / 16, s = 13 * (1 - 2 * e); g.save(); g.globalAlpha *= .34 * Math.exp(-Math.pow((e - .5) * 3.2, 2)) * 1.62 / 16; rr(g, -s, -s + 5, W2 + 2 * s, H2 + 2 * s, 15 + s, "#1e2100"); g.restore(); } rr(g, 0, 0, W2, H2, 15, C.win); tablo(g, 0, { h: H2, w: W2, rows: [ROWS0[0], { ...ROWS0[6], pic: artOf("lakes"), covers: 1 }, ...ROWS0.slice(1, 4)] }); rr(g, .5, .5, W2 - 1, H2 - 1, 14.5, null, { line: C.edge, lw: 1 }); });
} });
