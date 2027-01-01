// story
"use strict";
// The router is the page. One file goes onto a USB drive, the drive goes into the router, its lights come on, and then the box itself opens into the page that manages it: it grows, its aerials still stand on it, the drive is still in
// its side, and each of its five lights goes to a row of the list and is the sign of that torrent. What is pressed on the page is seen on the lights when the box closes again.
// Nobody's router and no promise of a speed: the page is the program's own (crates/bolttorrent_services/src/webui, Classic) with the columns Name, Progress and State; the address is the one of docs/SERVER.md.
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 a router, a USB drive beside it, and over them one file                                            still
//  0.75 the file goes onto the drive, 1.25 it is there       1.75 the drive is in the router, its lights come on one by one
//  2.75 the router opens into the page (the move of this film), 3.50 it stands                             still, one reads
//  4.75 a paused torrent is chosen, 5.50 Resume: its light turns blue, 6.50 a piece of it comes to the drive       7.65 the poster
//  8.50 the page closes into the router, its lights say the same                                           still
// 10.25 the next one: the beginning                                                                        11.50
{
  const D = 11.5, H = 960, F = { fam: "Inter", w: 500, track: 0 }, t_ = (g, s, x, y, z, c, o = {}) => txt(g, s, x, y, z, c, { ...F, ...o }), car = (g, fn) => g.carry ? g.carry(fn) : fn(), jolt = (t, T, a, f = 26, z = 9) => t < T ? 0 : a * Math.exp(-z * (t - T)) * Math.sin(f * (t - T));
  const FILE = .75, ON = 1.25, PLUG = 1.75, OPEN = 2.75, ROW = 4.75, RES = 5.5, CLOSE = 8.5, NEXT = 10.25, N_ = { ground: "#0b0b0d", bg: "#17171a", line: "#29292d", sel: "#2b2b30", t2: "#a9a9b1", t3: "#8b8b93", blue: "#5a97ff", track: "#303035", text: "#f2f2f3" }, BOX = "#2d2e35", OFF = "#55565f";
  // the box: closed, and as the page
  const A = [150, 600, 860, 206], B = [40, 176, 1108, 748], open_ = t => spring(t - OPEN - .05, 1.5, .88) - spring(t - CLOSE - .12, 1.75, 1), box = k => A.map((v, i) => lerp(v, B[i], k)), body = t => { const k = open_(t) - .035 * io(t, OPEN - .14, OPEN) * (1 - io(t, OPEN + .03, OPEN + .12)), b = box(k); b[0] += jolt(t, PLUG, -13, 28, 10); return b; };
  const BAR = 84, TOOLS = 92, TOP = B[1] + BAR + TOOLS, HEAD = 66, RHH = 97, rowY = i => TOP + HEAD + RHH * i, SX = B[0] + 766;
  const ROWS = [["Arch Linux 2026.12.01", .644, 1], ["Kdenlive, editing lessons", .07, 1], ["Freesound, nature sounds", .41, 2], ["Debian 13.2 DVD 1–3", 1, 0], ["Moby-Dick, audiobook", 1, 0]];
  const runs = (i, t) => ROWS[i][2] === 1 || ROWS[i][2] === 2 && t >= RES + .08, part = (i, t) => { const f = ROWS[i][1]; if (f === 1) return 1; const q = ROWS[i][2] === 2 ? Math.max(0, t - RES - .1) : Math.max(0, t - PLUG); return f + [.0016, .0007, .0022][i] * q; }, say_ = v => `${(Math.floor(v * 1000 + 1e-6) / 10).toFixed(1)} %`, PCT = [0, 1, 2].map(i => { const l = [[say_(part(i, 0))]]; for (let T = 3.25; T < CLOSE; T += .5) { const s = say_(part(i, T)); if (s !== l.at(-1).at(-1)) l.push([T, s]); } return l; });
  const hue = (i, t) => { const on = io(t, PLUG + .25 + .11 * i, PLUG + .33 + .11 * i); return ROWS[i][2] === 2 ? mix(OFF, N_.blue, io(t, RES + .08, RES + .2)) : mix(OFF, ROWS[i][2] ? N_.blue : LEMON, on); };
  // ---- the drive: paper white, the file on it, and its pieces
  const DW = 216, DH = 300, out_ = t => t < PLUG - .5 ? 1 : 1 - Math.pow(seg(t, PLUG - .5, PLUG), 2.2), PIECES = 8;
  const drivePos = t => { const b = body(t), k = open_(t); return [b[0] + b[2] + 34 + 130 * out_(t) - 9 * io(t, PLUG - .62, PLUG - .5) * 0, lerp(A[1] + A[3] / 2, 560, k) - DH / 2 + jolt(t, ON, 10, 24, 9)]; };
  const tile_ = (g, s) => { rr(g, 0, 0, s, s, s * .24, LEMON); g.save(); g.translate(s / 2, s * .2); g.scale(s * .56, s * .56); g.fillStyle = INK; g.fill(BRAND.sign); g.restore(); };
  function drive(g, t) {
    const [x, y] = drivePos(t); shade(g, x, y, DW, DH, 30, "40,43,0", .4, 12, 5, 2.4); g.save(); g.translate(x, y); car(g, () => {
      rr(g, -46, DH / 2 - 42, 60, 84, 8, "#b9bac0"); rr(g, -34, DH / 2 - 24, 14, 16, 3, "#6d6e76"); rr(g, -34, DH / 2 + 8, 14, 16, 3, "#6d6e76"); rr(g, 0, 0, DW, DH, 30, "#f1f0ea"); rr(g, 1.5, 1.5, DW - 3, DH - 3, 28.5, null, { line: "#ffffff", lw: 3 });
      rr(g, 22, 22, 84, 84, 20, "#dcdbd3"); t_(g, "USB", 124, 78, 34, "#77766f", { w: 700 });
      for (let i = 0; i < 12; i++) { const px = 22 + 44.6 * (i % 4), py = 134 + 48 * Math.floor(i / 4); rr(g, px, py, 38, 38, 9, "#dcdbd3"); const T = i < 6 ? -9 : i === 6 ? 6.5 : i === 7 ? 7.75 : 99, z = clamp(spring(t - T, 3, .62), 0, 1.15); if (T < 90 && z > .02) turned(g, px + 19, py + 19, 0, z, z, () => rr(g, -19, -19, 38, 38, 9, "#2468d8")); }
    }); g.restore();
  }
  // ---- the one file: a card that becomes its own sign on the drive
  function file(g, t) {
    const k = t < FILE ? 0 : smooth(seg(t, FILE + .08, ON)), lift = io(t, FILE - .12, FILE) * (1 - k), [dx, dy] = drivePos(t), Q = [210, 84, 760, 170], x = lerp(Q[0], dx + 22, k) + 60 * Math.sin(Math.PI * k), y = lerp(Q[1], dy + 22, Math.pow(k, 1.5)) - 12 * lift, s = lerp(118, 84, k), p = lerp(26, 0, k), w = lerp(Q[2], s + 2 * p, smooth(seg(t, FILE, FILE + .24))), h = lerp(Q[3], s + 2 * p, smooth(seg(t, FILE, FILE + .24)));
    if (k < 1) shade(g, x, y, w, h, lerp(36, 20, k), "40,43,0", .42 * (1 - .6 * k), 12, 5, 2.4); if (k < .995) clip(g, x, y, w, h, lerp(36, 20, k), () => { g.fillStyle = C.card; g.fillRect(x, y, w, h); g.save(); g.translate(x + 172, y); car(g, () => { t_(g, "bolttorrent-server", 0, 80, 54, C.text, { w: 600 }); t_(g, "64-bit ARM or x86-64", 0, 134, 40, C.t2); }); g.restore(); });
    g.save(); g.translate(x + p, y + (h - s) / 2); g.scale(s / 100, s / 100); car(g, () => tile_(g, 100)); g.restore();
  }
  // ---- the aerials stand behind the box and go up with it
  const aerials = (g, t) => { const b = body(t), k = open_(t); [.09, .5, .91].forEach((f, i) => { const k2 = t < CLOSE ? spring(t - OPEN - .05 - .04 * (i + 1), 1.5, .8) : k, x = b[0] + b[2] * f, y = lerp(A[1] - 300, 30, k2); turned(g, x, b[1] + 40, .05 * (i - 1) * (1 - clamp(k2)) + .004 * jolt(t, PLUG, 9, 24, 6), 1, 1, () => { const top = y - b[1] - 40; rr(g, -17, top, 34, 460 - 60, 17, "#3a3b43"); rr(g, -17, top + 46, 34, 5, 2, "#55565f"); }); }); };
  const SEL = t => io(t, ROW, ROW + .12);
  function page(g, t) {
    const x0 = B[0], x1 = B[0] + B[2]; g.fillStyle = N_.ground; g.fillRect(0, 100, 1240, 860);
    // the browser's line with the address
    g.fillStyle = "#222327"; g.fillRect(0, 100, 1240, B[1] + BAR - 100); icon(g, "chevron-left", x0 + 50, B[1] + 43, 38, N_.t3, { lw: 2.2 }); icon(g, "refresh-cw", x0 + 104, B[1] + 43, 32, N_.t3, { lw: 2.2 }); rr(g, x0 + 150, B[1] + 14, B[2] - 180, 57, 28, "#131316"); t_(g, "192.168.1.1", x0 + 182, B[1] + 56, 39, N_.text, { w: 600 }); t_(g, ":8080", x0 + 182 + wide(g, "192.168.1.1", 39, 600, "Inter", 0), B[1] + 56, 39, N_.t2);
    // the page's own buttons
    const ty = B[1] + BAR + TOOLS / 2; g.save(); g.translate(x0 + 24, ty - 31); car(g, () => tile_(g, 62)); g.restore(); rr(g, x0 + 106, ty - 31, 264, 62, 18, LEMON); icon(g, "plus", x0 + 140, ty, 32, INK, { lw: 2.5 }); t_(g, "Add torrent", x0 + 166, ty + 12.5, 35, INK, { w: 600 });
    const s = SEL(t), p = presses([RES], t), hv = io(t, RES - .25, RES - .1) * (1 - io(t, RES + .3, RES + .5)), can = mix(N_.t3, N_.text, s * (1 - io(t, RES + .1, RES + .25))); turned(g, x0 + 486, ty, 0, 1 - .07 * p, 1 - .07 * p, () => { if (hv > .01) rr(g, -96, -31, 192, 62, 16, mix(N_.ground, "#34343a", hv)); icon(g, "fill/play", -62, 0, 32, can); t_(g, "Resume", -36, 12.5, 35, can, { w: 600 }); });
    const can2 = mix(N_.t3, N_.text, s * io(t, RES + .1, RES + .25)); icon(g, "fill/pause", x0 + 626, ty, 32, can2); t_(g, "Pause", x0 + 652, ty + 12.5, 35, can2, { w: 600 }); icon(g, "trash", x0 + 800, ty, 34, mix(N_.t3, N_.text, s)); icon(g, "settings", x1 - 52, ty, 36, N_.t2);
    // the list
    rr(g, x0 + 14, TOP, B[2] - 28, 558, 20, N_.bg); rr(g, x0 + 15, TOP + 1, B[2] - 30, 556, 19, null, { line: N_.line, lw: 2 }); t_(g, "Name", x0 + 44, TOP + 45, 34, N_.t3); t_(g, "Progress", x0 + 494, TOP + 45, 34, N_.t3); t_(g, "State", x0 + 748, TOP + 45, 34, N_.t3);
    ROWS.forEach(([n, f, kind], i) => OWN[i](() => { const k = t < CLOSE ? 1 - spring(t - OPEN - .2 - .05 * i, 1.7, .86) : 0, y = rowY(i) + 90 * k, m = y + RHH / 2; g.fillStyle = N_.line; g.fillRect(x0 + 40, y, B[2] - 80, 2);
      if (i === 2 && s > 0) { rr(g, x0 + 22, y + 6, B[2] - 44, RHH - 10, 16, mix(N_.bg, N_.sel, s)); rr(g, x0 + 22, y + 26, 6, RHH - 50, 3, mix(N_.bg, LEMON, s)); }
      t_(g, n, x0 + 44, m + 12.5, 34, N_.text); const live = runs(i, t), v = part(i, t); if (f < 1) { rr(g, x0 + 496, m - 6, 86, 12, 6, N_.track); rr(g, x0 + 496, m - 6, Math.max(12, 86 * v), 12, 6, kind === 2 ? mix(N_.t3, N_.blue, io(t, RES + .08, RES + .25)) : N_.blue); cell(g, PCT[i], t, x0 + 716, m + 12.5, 34, N_.text, { al: "right", w: 600 }); } else t_(g, "100 %", x0 + 716, m + 12.5, 34, N_.t3, { al: "right" });
      fig(g, kind === 2 ? [["Paused"], [RES + .08, "Downloading"]] : [[kind ? "Downloading" : "Seeding"]], t, SX + 34, m + 12.5, 35, N_.t2, F); }));
  }
  // ---- the five lights: in a line on the box, or each at its row
  function lights(g, t) {
    for (let i = 0; i < 5; i++) OWN[i](() => {
      const k = t < CLOSE ? spring(t - OPEN - .1 - .045 * i, 1.55, .84) : 1 - spring(t - CLOSE - .1 - .03 * (4 - i), 1.9, 1), q = clamp(k), b = body(t), x = lerp(b[0] + 74 + 74 * i, SX, k), y = lerp(b[1] + b[3] - 62, rowY(i) + RHH / 2, k) - 50 * Math.sin(Math.PI * q) * (i / 4), c = hue(i, t), sign_ = k > .93 && (t < CLOSE || k > .93), ic = ROWS[i][2] === 2 && t < RES + .12 ? "circle-pause" : ROWS[i][2] ? DOWN : UPL;
      const pop = (t > PLUG + .2 && ROWS[i][2] !== 2 ? .5 * Math.exp(-9 * Math.max(0, t - PLUG - .25 - .11 * i)) * (t > PLUG + .25 + .11 * i ? 1 : 0) : 0) + (i === 2 && t > RES + .08 ? .4 * Math.exp(-8 * (t - RES - .08)) : 0), r = lerp(15, 18, q) * (1 + pop); if (sign_) icon(g, ic, x, y, 42 * (1 + pop * .6), i === 2 && t < RES + .12 ? N_.t3 : c, { lw: 2 }); else { g.beginPath(); g.arc(x, y, r, 0, TAU); g.fillStyle = c; g.fill(); }
    });
  }
  function scene(g, t) {
    const b = body(t), k = open_(t), q = clamp(k), r = lerp(44, 34, q); drive(g, t); if (k < .5) { rr(g, b[0] + 70, b[1] + b[3] - 12, 90, 30, 8, "#1d1e22"); rr(g, b[0] + b[2] - 160, b[1] + b[3] - 12, 90, 30, 8, "#1d1e22"); } aerials(g, t); shade(g, b[0], b[1], b[2], b[3], r, "40,43,0", .42, 12, 5, 2.6);
    clip(g, b[0], b[1], b[2], b[3], r, () => { if (k > .004) page(g, t); const top = b[1] + (b[3] + 6) * (t < CLOSE ? smooth(clamp((k - .42) * 1.72)) : 1 - io(t, CLOSE, CLOSE + .24)); if (top < b[1] + b[3]) { g.fillStyle = BOX; g.fillRect(b[0] - 2, top, b[2] + 4, b[3] + 8); if (k < .9) { g.fillStyle = "#3d3e46"; g.fillRect(b[0] - 2, top, b[2] + 4, 5); for (let i = 0; i < 9; i++) rr(g, b[0] + b[2] - 330 + 32 * i, top + 46, 14, 74, 7, "#1f2025"); } } });
    rr(g, b[0] + 1, b[1] + 1, b[2] - 2, b[3] - 2, r - 1, null, { line: mix("#44454e", C.edge, q), lw: 2 }); lights(g, t); if (t > FILE || t < NEXT) file(g, t);
  }
  film({ title: "A router with three aerials, a USB drive, and over them one file, bolttorrent-server, for 64-bit ARM or x86-64. The file goes onto the drive, the drive into the router, and its five lights come on. Then the router itself opens into the page of BoltTorrent at 192.168.1.1:8080, and each light becomes the sign of a torrent in the list. A paused torrent is resumed there, the page closes, and its light on the router is blue as well.",
    w: FW, h: H, dur: D, calm: 7.65, rest: true, tol: .35, mtol: .5, ptol: 1.6, draw(g, t) { ground(g, H, () => {
      const k = smooth(seg(t, NEXT, NEXT + .85)); if (t < NEXT) scene(g, t); else { if (k < 1) { g.save(); g.translate(-1500 * k, 0); scene(g, NEXT - .01); g.restore(); } g.save(); g.translate(1500 * (1 - k), 0); OWN[7](() => scene(g, 0)); g.restore(); }
      const C0 = [1270, 1010]; ptr(g, t, [[-1, ...C0], [ROW - .05, B[0] + 330, rowY(2) + 64, .95, .12], [RES - .05, B[0] + 500, B[1] + BAR + 62, .6, -.12], [7, ...C0, 1.1, .1]], { s: 2.4, press: [ROW, RES] });
    }); } });
}
