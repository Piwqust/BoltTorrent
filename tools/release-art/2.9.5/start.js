// story
"use strict";
// The drive is a cabinet of sixteen drawers, and in them stand the folders of 300 torrents. BoltTorrent 2.9.4 pulls out one drawer after another and looks through it, folder by folder. 2.9.5 pulls out all sixteen at once: the whole
// front of the cabinet goes down, and the folders come up in all of them together. Sixteen is the program's own number: up to sixteen folders are listed at once on a drive.
// Counted: 300 torrents, 18 or 19 in a drawer. 2.9.4 takes 19 seconds (18 to 20 in the test), 2.9.5 four, and those four are real time: a second of the film is a second. In 2.9.4 the clock runs faster after the first one and a half.
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 the cabinet is shut, 0 of 300                                                                                      still
//  0.50 2.9.4: one drawer comes out, its folders light one after another, in real time; 2.00 the clock begins to run, drawer after drawer, 4.25 "19 s", 300          still, one reads
//  5.25 2.9.5: the drawers shut, the clock goes back to 0
//  6.00 all sixteen come out at once (the move of this film), and until 10.00 their folders light in real time             10.00 "4 s", 300          still, the poster
// 11.75 the drawers shut: the beginning                                                                                    12.50
{
  const D = 12.5, H = 960, X0 = 40, Y0 = 36, CW = 1360, CH = 888, F = { fam: "Inter", w: 500, track: 0 }, t_ = (g, s, x, y, z, c, o = {}) => txt(g, s, x, y, z, c, { ...F, ...o });
  const GO1 = .5, RUN = 2, END1 = 4.25, NEW = 5.25, GO2 = 6, END2 = 10, SHUT = 11.75, ALL = 300, OLD = 19, NOW = 4;
  const NC = 4, NR = 4, CX = 64, CY_ = 232, PX = 330, PY = 141, DW = 322, DH = 133, IN = 14, count_ = i => i < 12 ? 19 : 18, before = Array.from({ length: 17 }, (_, i) => Math.min(12, i) * 19 + Math.max(0, i - 12) * 18);
  // the real second of each moment, and how many folders have been looked through by then
  const real = t => t < GO1 ? 0 : t < RUN ? t - GO1 : t < END1 ? 1.5 + 17.5 * Math.pow(seg(t, RUN, END1), 1.45) : t < NEW ? OLD : t < GO2 ? 0 : t < END2 ? t - GO2 : NOW;
  const secs = t => t >= NEW && t < GO2 ? 0 : t >= SHUT ? 0 : Math.floor(real(t) + 1e-6), seen = t => t < NEW ? Math.min(ALL, Math.floor(ALL * real(t) / OLD + 1e-6)) : IN_.reduce((a, i) => a + lit(i, t), 0);
  // in 2.9.5 every drawer goes at a pace of its own; the last of them is done at 4.0
  const IN_ = Array.from({ length: 16 }, (_, i) => i), PACE = IN_.map(i => i === 9 ? 1 : .86 + .13 * hash(i * 3 + 2));
  const when1 = n => { let a = GO1, b = END1; for (let i = 0; i < 24; i++) { const m = (a + b) / 2; if (ALL * real(m) / OLD < n) a = m; else b = m; } return b; }, OPENS = IN_.map(i => when1(before[i])), DONE1 = IN_.map(i => when1(before[i + 1]));
  const late = i => .012 * (i % NC) + .022 * Math.floor(i / NC), car = (g, fn) => g.carry ? g.carry(fn) : fn();
  // the moments at which folder j of drawer i is looked through, in the one and in the other, and when its drawer is shut again
  const AT1 = IN_.map(i => Array.from({ length: count_(i) }, (_, j) => when1(before[i] + j + 1))), AT2 = IN_.map(i => Array.from({ length: count_(i) }, (_, j) => GO2 + .12 + (j + 1) / count_(i) * (NOW * PACE[i] - .12)));
  const litOf = (i, j, t) => t < GO2 ? [AT1[i][j], NEW + late(i) * 2 + .24] : [AT2[i][j], SHUT + late(i) * 2 + .27], lit = (i, t) => { let n = 0; for (let j = 0; j < count_(i); j++) { const [x, y] = litOf(i, j, t); if (t >= x && t < y) n++; } return n; };
  // how far the front of drawer i is down. Before all sixteen go they are drawn in a little
  const open_ = (i, t) => t < NEW ? spring(t - Math.max(GO1, OPENS[i] - .1), 2.6, .8) : t < GO2 - .1 ? 1 - smooth((t - NEW - late(i) * 2) / .26) : t < SHUT ? spring(t - GO2 - late(i), 1.9, .72) : 1 - smooth((t - SHUT - late(i) * 2) / .3);
  const drawn = t => .035 * io(t, GO2 - .2, GO2 - .03) * (1 - io(t, GO2, GO2 + .1));
  // a folder that hangs in its drawer: a card with a tab, each one behind stands a little higher, its tab one place further
  const TABS = 5, TW = 50, CARD = IN_.map(i => Array.from({ length: 19 }, (_, j) => { const x0 = 16, x1 = DW - 16, tx = x0 + 6 + ((j * 2 + i * 3 + 1) % TABS) * ((x1 - x0 - 12 - TW) / (TABS - 1)), y = 85 - 3.55 * j; return g => { g.beginPath(); g.moveTo(x0, y + 40); g.lineTo(x0, y); g.lineTo(tx, y); g.lineTo(tx + 5, y - 13); g.lineTo(tx + TW - 5, y - 13); g.lineTo(tx + TW, y); g.lineTo(x1, y); g.lineTo(x1, y + 40); g.closePath(); }; }));
  const LIT = ["#e4f21a", "#bccb0f", "#d6e417", "#aebc0c", "#cad813"], WAITS = ["#62636d", "#4b4c55", "#5b5c66", "#45464e", "#53545d"], FD = 86;
  function drawer(g, i, t) {
    const x = CX + PX * (i % NC), y = CY_ + PY * Math.floor(i / NC), k = open_(i, t), n = lit(i, t), all = count_(i), z = 1 - drawn(t), done = n === all && k > .5;
    clip(g, x, y, DW, DH, 14, () => { g.fillStyle = "#101113"; g.fillRect(x, y, DW, DH);
      clip(g, x + 8, y + 2, DW - 16, DH - 14, 0, () => { g.save(); g.translate(x, y + 62 * (1 - k)); car(g, () => { for (let j = all - 1; j >= 0; j--) { const [T, off] = litOf(i, j, t), on = t >= T && t < off ? 1 : 0, c = j % 5; g.save(); g.translate(0, on ? -6 * spring(t - T, 3.2, .6) : 0); CARD[i][j](g); g.fillStyle = mix(WAITS[c], LIT[c], on ? clamp((t - T) / .07) : 0); g.strokeStyle = "#1a1b1e"; g.lineWidth = 1.2; g.lineJoin = "round"; g.both ? g.both() : (g.stroke(), g.fill()); g.restore(); } }); g.restore(); });
      // the front of the drawer, with its handle
      g.save(); g.translate(x, y + FD * k); car(g, () => { rr(g, 0, 0, DW, DH, 14, "#383940"); rr(g, 1, 1, DW - 2, DH - 2, 13, null, { line: "#50515a", lw: 2 }); rr(g, DW / 2 - 50, 17, 100, 15, 7.5, done ? LEMON : "#8d8e97"); }); g.restore();
      if (z < .999) rr(g, x - 3, y - 3, DW + 6, DH + 6, 16, null, { line: C.card, lw: 6 + 10 * (1 - z) / .035 });
    });
  }
  const OWN2 = [f => f(), f => f(), f => f(), f => f(), f => f(), f => f(), f => f(), f => f()];
  const SWITCH_ = (g, x, y) => { rr(g, x, y - 23, 84, 46, 23, LEMON); g.beginPath(); g.arc(x + 61, y, 16, 0, TAU); g.fillStyle = "#151600"; g.fill(); };
  function head(g, t) {
    brandName(g, 72, 66, 270); fig(g, [["2.9.4"], [NEW, "2.9.5"], [SHUT + .1, "2.9.4"]], t, 366, 100, 42, C.text, { ...F, w: 600 });
    // the clock and the count: the two figures of this film
    const list = []; let was = null; for (let q = 0; q < D; q += 1 / 60) { const s = String(secs(q)); if (s !== was) list.push(was === null ? [s] : [q, s]); was = s; }
    const now = String(secs(t)), fast = t > RUN && t < END1; font(g, 104, 600, "InterDisplay", -.012); const d0 = g.measureText("0").width * 1.02, kd = t < NEW ? clamp((t - when1(ALL * 10 / OLD) + .14) * 8) : 1 - io(t, NEW, NEW + .3); if (fast) num(g, now, 72, 200, 104, C.text, { fam: "InterDisplay", w: 600 }); else odo(g, list, t, 72, 200, 104, C.text, { d: .26 }); t_(g, "s", 72 + d0 * (1 + kd) + 12, 200, 54, C.t2, { fam: "InterDisplay", w: 600 });
    turn(g, [["one folder at a time"], [NEW + .1, "up to 16 folders at once"], [SHUT + .1, "one folder at a time"]], t, 410, 197, 42, C.text, F);
    const n = seen(t); num(g, String(n), 1196, 200, 104, n === ALL ? LEMON : C.text, { al: "right", fam: "InterDisplay", w: 600 }); t_(g, "of 300", 1212, 200, 50, C.t2, { w: 600 }); t_(g, "torrents seeding", 1368, 100, 42, C.t2, { al: "right" });
  }
  film({ title: "A cabinet of sixteen drawers, the folders of 300 torrents on a drive. In BoltTorrent 2.9.4 one drawer comes out after another, and all 300 torrents seed after 19 seconds. In 2.9.5 all sixteen drawers come out at once, the folders in them light up together, and all 300 seed after 4 seconds. Under it a switch is on: Seed at once, check each piece on its first upload.",
    w: FW, h: H, dur: D, calm: 10.8, rest: true, tol: .35, mtol: .5, draw(g, t) { ground(g, H, () => { const q = t - GO2 - .1, dy = q > 0 ? 9 * Math.exp(-9 * q) * Math.sin(24 * q) : 0; g.save(); g.translate(0, dy);
      shade(g, X0, Y0, CW, CH, 36, "40,43,0", .42, 12, 5, 2.6); rr(g, X0, Y0, CW, CH, 36, C.card); rr(g, X0 + 1, Y0 + 1, CW - 2, CH - 2, 35, null, { line: C.edge, lw: 2 });
      head(g, t); for (let i = 0; i < 16; i++) (i < 8 ? OWN[i] : OWN2[i - 8])(() => drawer(g, i, t));
      t_(g, "Seed at once, check each piece on its first upload", 72, 866, 42, C.text, { w: 500 }); SWITCH_(g, 1284, 852); g.restore();
    }); } });
}
