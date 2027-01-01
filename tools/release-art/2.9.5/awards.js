// story
"use strict";
// Somebody is at work in the list, and an award comes: it is said in the bar at the bottom, folds up into a cup, and nothing over it has moved. Only when the pointer rests on the cup does it open, and out of a thing of fourteen
// pixels comes the rocket, in the program's own scene (tools/films/trophy.py: a cloud, the fire in it, the rocket out of it).
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 the line stands: "New award: Terabyte"; 0.75 and 1.75 two rows are pressed, work goes on
//  2.75 the words fold to the right, the rocket of the line leaves and the cup stands there (3.2)
//  4.20 the pointer is on the cup: the card opens out of it (4.5), the cloud 4.3, the fire 4.8, the rocket is out 5.2, alive from 7.2      until 9.2, one reads
//  9.25 the pointer leaves: the card goes back into the cup, and the cup, looked at, goes (9.7)
// 10.25 the first row is pressed · 10.75 its total turns from 999 GB to 1.0 TB, and the line comes up in the bar (10.9)                     12.0
{
  const D = 12, H = 960, Z_ = 2.9, WX = 36, WY = 30, W2 = 1368 / 2.9, H2 = 304, BAR = 29, BY = H2 - BAR, LY = BY + 14.5, P1 = .75, P2 = 1.75, FOLD = 2.75, OPEN = 4.2, SHUT = 9.3, P3 = 10.25, TURN = 10.75, COME = 10.9, PX = 10, PY = 53, PW = W2 - 20, XR = 400, CX = W2 - 272, CW = 264, CY = 11, CH = 259.5;
  const tro = (g, ref, x, y, s) => { g.save(); g.translate(x - s / 2, y - s / 2); g.scale(s / 100, s / 100); g.drawImage({ href: "trophy:" + ref }, 0, 0, 100, 100); g.restore(); };
  const PLAN_ = { w: PW - 2, pic: 38, nx: 64, name: 170, wx: 0, way: 0, day: 0, dx: 0, sum: 72, sx: 253, now: 92, ax: 345, more: 0, slim: 0, by: 37.5 };
  // 999 GB becomes 1.0 TB as a whole: digit by digit a nine would pass over the point
  const tera = (g, p) => { const k = ROWS_.now < 7 ? 1 : io(ROWS_.now, TURN, TURN + .34), x = p.sx + p.sum, u = lerp(wide(g, "GB", 12, 500, "Inter", .005), wide(g, "TB", 12, 500, "Inter", .005), k), n = lerp(wide(g, "999", 13.5, 500, "Inter", .005), wide(g, "1.0", 13.5, 500, "Inter", .005), k); roll(g, "GB", "TB", k, x, 32.4, 12, C.t3, { ...INT, w: 500, al: "right" }); roll(g, "999", "1.0", k, x - u - 4, 32.4, 13.5, C.text, { ...INT, w: 500, al: "right" }); icon(g, "arrow-up", x - u - 4 - n - 9, TRH / 2, 12, C.t3); };
  // the totals go on; what is behind the card turns back there (at 7), so that the round closes
  const ROWS_ = [
    { kind: "MKV", n: "Blender Open Movies 4K", size: "64.0 GB", over: tera, now: [["↑ 2.0 MB/s"], [2.5, "↑ 2.1 MB/s"], [7, "↑ 2.0 MB/s"]], sel: [[1], [P1, 0], [P3, 1]] },
    { kind: "ISO", n: "Arch Linux 2026.12.01", size: "1.3 GB", tags: ["Linux"], down: 1, total: [["874 MB"], [1.5, "881 MB"], [3, "888 MB"], [7, "867 MB"], [10, "874 MB"]], now: "↓ 4.7 MB/s", sel: [[0], [P1, 1], [P2, 0]] },
    { kind: "MKV", n: "Kdenlive — editing lessons", size: "6.2 GB", tags: ["Video"], down: 1, total: [["448 MB"], [2, "451 MB"], [7, "448 MB"]], now: [["↓ 1.3 MB/s"], [3.5, "↓ 1.5 MB/s"], [7, "↓ 1.3 MB/s"]], sel: [[0], [P2, 1], [P3, 0]], last: 1 }];
  const U = (x, y) => [WX + x * Z_, WY + y * Z_], rowY = i => PY + 1 + THH + TRH * (i + .5), CUP = XR - 15;
  const HAND = [[P1, ...U(212, rowY(1) + 8)], [P2, ...U(206, rowY(2) + 8), .6, -.1], [OPEN - .1, ...U(CUP + 5, LY + 3), 1, -.14], [SHUT - .75, ...U(CUP + 6, LY + 3), .5, 0], [P3, ...U(212, rowY(0) + 8), 1.05, .14], [P1 + D, ...U(212, rowY(1) + 8), .6, .12]], hand_ = q => path2(HAND, ((q - P1 - .2) % D + D) % D + P1 + .2);
  const open_ = t => t < OPEN ? 0 : t < SHUT ? spring(t - OPEN, 2.5, .8) : 1 - smooth((t - SHUT) / .24);
  film({ title: "The status bar of BoltTorrent says New award: Terabyte, while two rows are picked in the list over it, and folds the words into a small cup. The pointer rests on the cup, and a card opens out of it: a cloud lights up, a rocket flies out of it. Terabyte, Upload 1 TB in all. The pointer leaves, and the card goes back.",
    w: FW, h: H, dur: D, calm: 8.5, rest: true, tol: .3, ptol: 3, mtol: .5, draw(g, t) { ground(g, H, () => { inZ(g, WX, WY, Z_, () => {
      shade(g, 0, 0, W2, H2, 14, "40,43,0", .42, 12, 5, Z_); clip(g, 0, 0, W2, H2, 14, () => {
        g.fillStyle = C.win; g.fillRect(0, 0, W2, H2); brandName(g, 14, 14.5, 108); [["settings", W2 - 124, 15], ["minus", W2 - 84, 14], ["square", W2 - 53, 11.5], ["close", W2 - 21, 14.5]].forEach(([s, x, z]) => icon(g, s, x, 21.5, z, C.t2, { lw: 1.9 })); g.fillStyle = C.line; g.fillRect(0, 42.5, W2, 1);
        // the list
        const h = 2 + THH + 3 * TRH; clip(g, PX, PY, PW, h, 15, () => { g.fillStyle = C.card; g.fillRect(PX, PY, PW, h); g.fillStyle = mix(C.card, C.text, .018); g.fillRect(PX, PY, PW, THH); g.fillStyle = C.line; g.fillRect(PX, PY + THH, PW, 1); [["Name", 15, "left"], ["Total", PLAN_.sx + PLAN_.sum, "right"], ["Activity", PLAN_.ax + PLAN_.now, "right"]].forEach(([s, x, al]) => txt(g, s, PX + 1 + x, PY + 23.4, 12, C.t3, { w: 500, ...INT, al }));
          ROWS_.now = t; ROWS_.forEach((r, i) => OWN[i](() => { g.save(); g.translate(PX + 1, PY + 1 + THH + i * TRH); tableRow(g, PW - 2, { t, plan: PLAN_, ...r }); g.restore(); })); }); rr(g, PX + .5, PY + .5, PW - 1, h - 1, 14.5, null, { line: C.line, lw: 1 });
        // the bar
        g.fillStyle = C.line; g.fillRect(0, BY - .5, W2, 1); icon(g, "arrow-down", 20, LY, 11.5, C.t2, { lw: 2.3 }); cell(g, [["6.0 MB/s"], [3.5, "6.2 MB/s"], [7, "6.0 MB/s"]], t, 29, LY + 4.2, 11.5, C.t2); icon(g, "arrow-up", 96, LY, 11.5, C.t2, { lw: 2.3 }); cell(g, [["2.0 MB/s"], [2.5, "2.1 MB/s"], [7, "2.0 MB/s"]], t, 105, LY + 4.2, 11.5, C.t2); icon(g, "scroll-text", 422, LY, 12, C.t2, { lw: 2 }); txt(g, "Log", 433, LY + 4.2, 11.5, C.t2, { w: 500, ...INT });
        // the line: the sign, the words, and the cup they fold into
        const wa = wide(g, "New award: ", 11.5, 500, "Inter", .005), wb = wide(g, "Terabyte", 11.5, 600, "Inter", .005), all = 6 + wa + wb + 1, f = t > SHUT ? (t > COME - .1 ? 1 : 0) : 1 - smooth((t - FOLD) / .42), room = all * f, sx = XR - 6 - room - 9, up = t > 10.5 ? 1 - spring(t - COME, 2.1, .8) : t > SHUT ? smooth((t - SHUT - .16) / .22) : 0, hot = clamp(open_(t) * 1.2), fly = smooth((t - FOLD - .1) / .28);
        if (up < .995) clip(g, 196, BY + .5, 212, BAR - .5, 0, () => { g.save(); g.translate(0, 27 * up);
          if (hot > .01) rr(g, sx - 15, LY - 11, room + 30, 22, 5, mix(C.win, C.up, hot));
          if (f > .01) { const put = () => { txt(g, "New award: ", XR - 6 - all + 6, LY + 4.2, 11.5, C.t2, { w: 500, ...INT }); txt(g, "Terabyte", XR - 7 - wb, LY + 4.2, 11.5, C.text, { w: 600, ...INT }); }; if (f < 1) clip(g, XR - 6 - room, LY - 11, room, 22, 0, () => { g.save(); g.translate(all - room, 0); put(); g.restore(); }); else put(); }
          if (t < FOLD + .4 || t > COME - .1) { const z = t > 10.5 ? 1 : 1 - fly; if (z > .01) tro(g, "up_1t", sx, LY, 19 * z); }
          const c = t < 10.5 ? spring(t - FOLD - .28, 2.4, .64) : 0; if (c > .01) turned(g, CUP, LY, 0, c, c, () => { icon(g, "trophy", 0, 0, 14.5, mix(C.t2, C.text, hot), { lw: 2 }); rr(g, 4, -9, 5.4, 5.4, 2.7, LEMON); }); g.restore(); });
      }); rr(g, .5, .5, W2 - 1, H2 - 1, 13.5, null, { line: C.edge, lw: 1 });
      // the card, out of the cup and back into it
      const k = open_(t); if (k > .02) turned(g, CUP, LY - 8, 0, k, k, () => { g.translate(-CUP, 8 - LY); const mx = CX + CW / 2; shade(g, CX, CY, CW, CH, 16, "0,0,0", .6, 14, 6, Z_); rr(g, CX, CY, CW, CH, 16, "#27282c"); rr(g, CX + .5, CY + .5, CW - 1, CH - 1, 15.5, null, { line: C.line2, lw: 1 });
        tro(g, t < OPEN + 3 ? "up_1t_in@" + OPEN : "up_1t@" + (OPEN + 3), mx, CY + 90, 150); txt(g, "Terabyte", mx, CY + 184, 15, C.text, { w: 600, ...INT, al: "center" }); txt(g, "Upload 1 TB in all", mx, CY + 202.8, 12, C.t2, { w: 400, ...INT, al: "center" }); rr(g, mx - 43, CY + 217, 86, 28, 14, "#38393e"); txt(g, "All awards", mx, CY + 235.3, 12, C.text, { w: 600, ...INT, al: "center" }); });
    }); ptr(g, t, [], { s: 2.3, at: hand_, press: [P1, P2, P3] }); }); } });
}
