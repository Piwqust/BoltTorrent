// story
// The cover, "BoltTorrent 2.9.0: a thousand torrents, 44 MB". Every megabyte is a block. The corner says which version it is: with 2.8.2 the blocks fill 114 places, 2.9.0 comes, and 70 of them lose their hold and fall out of the picture.
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 2.9.0, 44 blocks, the still of the cover                                              until 2.0
//  2.00 the corner turns back to 2.8.2; the blocks fill up from left to right, 114            3.2 still
//  5.00 2.9.0: a short breath upwards, then the last column lets go first and the rest after it (5.2 to 5.8); 44 stay and feel it    6.8 still, until 9.0
{
  const D = 9, H = 480, BACK = 2, NEW = 5, X = 60, COLS = 57, KEEP = 22, P = 1320 / COLS, BW = 16.6, BH = 74, GAP = 8, Y = 262, SZ = 86, F = { w: 600, track: -.03 }, HOLE = "#ccd90f";
  const G = 3300, ring = (q, a, f, d) => q <= 0 ? 0 : a * Math.exp(-d * q) * Math.sin(f * q);
  // when a block lets go: the right end first, the lower row before the upper one
  const goes = (c, r) => NEW + .24 + (COLS - 1 - c) * .0125 + (r ? 0 : .05) + .03 * hash(c * 2 + r), comes = (c, r) => BACK + .16 + (c - KEEP) * .021 + (r ? 0 : .045);
  film({ title: "BoltTorrent 2.9.0: a thousand torrents, 44 MB. Every megabyte is a dark block on lemon. In 2.8.2 a thousand torrents filled 114 of them. 2.9.0 comes, seventy blocks let go and fall out of the picture, and 44 stay.", w: FW, h: H, dur: D, calm: .8, tol: .3, rest: true, mtol: .5, draw(g, t) { ground(g, H, () => {
    brandName(g, 60, 47, 262, INK, INK); odo(g, [["2.9.0"], [BACK, "2.8.2"], [NEW, "2.9.0"]], t, FW - 60, 81, 47, INK, { al: "right", track: -.02, d: .34 });
    txt(g, "1,000 torrents", 55, 206, SZ, INK, F); odo(g, [["44 MB of memory"], [BACK + .3, "114 MB of memory"], [NEW + .42, "44 MB of memory"]], t, FW - 57, 206, SZ, INK, { al: "right", track: -.03, d: .5 });
    for (let c = KEEP; c < COLS; c++) for (let r = 0; r < 2; r++) rr(g, X + c * P + (P - BW) / 2, Y + r * (BH + GAP), BW, BH, 5, HOLE);
    for (let c = 0; c < COLS; c++) for (let r = 0; r < 2; r++) {
      const x = X + c * P + P / 2, y = Y + r * (BH + GAP);
      if (c < KEEP) { // these stay: the push of the ones that go runs through them from the right
        const lag = (KEEP - c) * .012, dx = ring(t - NEW - .62 - lag, -5, 21, 7) + ring(t - BACK - .12 - lag, -3, 21, 8); rr(g, x - BW / 2 + dx, y, BW, BH, 5, INK); continue;
      }
      if (t < comes(c, r)) continue;
      const T = goes(c, r), up = spring(t - comes(c, r), 2.6, .74), breath = -7 * Math.sin(Math.PI * seg(t, T - .16, T + .02)); if (t < T) { const h = BH * up; rr(g, x - BW / 2, y + BH - h + breath, BW, h, 5, INK); continue; }
      const q = t - T, fy = G * q * q / 2, h1 = hash(c * 7 + r * 3); if (y + fy > H + 60) continue;
      turned(g, x + (h1 - .42) * 90 * q, y + BH / 2 + fy, (h1 - .5) * 2.6 * q, 1, 1, () => rr(g, -BW / 2, -BH / 2, BW, BH, 5, INK));
    }
  }); } });
}
