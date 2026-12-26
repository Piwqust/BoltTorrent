// story
// What is in it. A list of eight files says only MKV, FLAC, EXE. Their sheets leap out of it and are a wall, and each file opens: a lighthouse, a cover, an icon, a photo come out of it. The wall is dealt back, a picture to the
// head of each row, and the rows are drawn out from under them: a table. Then the headings: one press sorts, the same press again turns the order round. Beats (seconds of the film; cause -> answer -> settle):
//  0.00 the next eight of a long list have come up, sorted by their totals: only letters, three of them blue (they are still on their way)            still
//  0.30 the sheets leap out of their rows (the move of this film), the rows run back behind the edge, the headings go up                                0.95
//  1.05 the files open one after another, each picture puts itself together from its own layers: lighthouse, cover, photo, icon, houses
//  2.05 the third blue one is here to the last byte: its bar is full, the blue goes and the dunes come out of it                                       2.75 still, one looks
//  3.30 the wall is dealt back; a sheet lands at the head of its row and draws the row out to the right; the headings come down last                    4.6 still, the poster
//  5.25 a press on Activity: the fastest on top, blue among lemon      6.25 a press on Total: the biggest on top      7.50 the same again: the order turns round, the smallest on top
//  8.40 still     9.15 the list runs on to its next eight, which have no pictures yet: the beginning
{
  const D = 10, H = 960, S = 1.85, X0 = 40, Y0 = 36, CW = 1360, CH = 888, WPX = CW / S, RU = TRH * S, LEAP = .3, OPEN = 1.05, FULL = 2.05, DEAL = 3.3, P1 = 5.25, P2 = 6.25, P3 = 7.5, RUN = 9.15;
  // ---- the eight. f0: how much was here at the beginning; the figures of what is still on its way go on once a second
  const GO = v => [[v[0]], [2.6, v[1]], [4.9, v[2]], [8.7, v[4]]], ROWS = [
    { n: "Europe map", kind: "ZIP", size: "3.9 GB", tags: ["Maps"], down: 1, num: "22%", goal: "28 min left", f: .222, total: GO(["885 MB", "890 MB", "895 MB", "898 MB", "900 MB"]), now: "↓ 1.8 MB/s" },
    { n: "Arch Linux", kind: "ISO", size: "1.3 GB", tags: ["Linux"], down: 1, num: GO(["71%", "72%", "73%", "73%", "74%"]), goal: "1 min left", f: t => .71 + .0038 * t, total: GO(["945 MB", "960 MB", "974 MB", "980 MB", "988 MB"]), now: "↓ 5.1 MB/s" },
    { n: "Red dunes", kind: "MKV", size: "1.9 GB", tags: ["Video"], fin: 1, pic: "dunes", at: FULL },
    { n: "Old town at night", kind: "MKV", size: "1.2 GB", tags: ["Video"], pic: "town", at: 1.6, num: "2.0×", goal: "limit 2×", f: 1, total: "2.4 GB", now: "Limit reached", stops: 1 },
    { n: "Alpine lakes", kind: "JPG", size: "2.1 GB", tags: ["Photos"], pic: "lakes", at: 1.33, num: "1.3×", goal: "2×", f: .645, total: "2.7 GB", now: "↑ 412 KB/s" },
    { n: "Paper Planes 2.1", kind: "EXE", size: "86.0 MB", tags: ["Games"], pic: "planes", at: 1.46, icon_: 1, num: "46×", goal: "50×", f: .927, total: "3.9 GB", now: "↑ 96.2 KB/s" },
    { n: "Night drive", kind: "FLAC", size: "412 MB", tags: ["Music"], pic: "night", at: 1.19, num: "35×", goal: "50×", f: .7, total: "14.1 GB", now: "3 h ago" },
    { n: "Harbour at dawn", kind: "MKV", size: "4.4 GB", tags: ["Video"], pic: "harbour", at: OPEN, num: "4.8×", goal: "5×", f: .96, total: "21.1 GB", now: "↑ 2.2 MB/s" }];
  // which place each of them has: at the beginning, dealt back (the dunes have only begun to give), by speed, by total, turned round
  const FIRST = [0, 1, 2, 3, 4, 5, 6, 7], BACK = [1, 2, 0, 3, 4, 5, 6, 7], FAST_ = [3, 0, 1, 7, 4, 5, 6, 2], BIG = BACK.map(v => 7 - v), Z_ = [2, 5, 0, 4, 1, 3, 6, 7];   // Z_: who lies over whom, the ones that travel far on top
  const LATE = i => .125 * (3.5 - Math.abs(3.5 - BIG[i]));   // the outer two change places first, the inner two last
  const slot = (i, t) => BACK[i] + (FAST_[i] - BACK[i]) * spring(t - P1 - .04 - .05 * FAST_[i], 1.9, .86) + (BIG[i] - FAST_[i]) * spring(t - P2 - .04 - .055 * BIG[i], 1.9, .86) + (BACK[i] - BIG[i]) * spring(t - P3 - .04 - LATE(i), 2, .86);
  const air = (i, t) => [[P1 + .05 * FAST_[i], FAST_[i] - BACK[i]], [P2 + .055 * BIG[i], BIG[i] - FAST_[i]], [P3 + LATE(i), BACK[i] - BIG[i]]].reduce((m, [T, d]) => Math.max(m, d < 0 ? clamp(-d / 3) * io(t, T + .02, T + .12) * (1 - io(t, T + .24, T + .5)) : 0), 0);
  const rowY = s => Y0 + (1 + THH + s * TRH) * S, TILE = 38 * S, ROWTILE = s => [X0 + 16 * S, rowY(s) + 8.5 * S];
  // ---- the wall: four by two on the list's own card. A cell: the sheet, under it the name, and what is still on its way has its bar with it
  const BIGT = 284, GX = 44, LH_ = 350, CX = X0 + (CW - 4 * BIGT - 3 * GX) / 2, CELL = 402, CY = Y0 + (CH - CELL - LH_) / 2 + 2, PLACE = [3, 0, 2, 1, 7, 5, 6, 4], cellAt = i => { const k = PLACE[i]; return [CX + (k % 4) * (BIGT + GX), CY + (k >> 2) * CELL]; };
  const outAt = i => LEAP + .03 * (3 - PLACE[i] % 4) + .012 * i, inAt = i => DEAL + .055 * BACK[i], lands = i => inAt(i) + .4, wall = (i, t, late = 0) => { const a = spring(t - outAt(i) - late, 1.5, .8), b = smooth(seg(t, inAt(i) + late, inAt(i) + late + .46)); return b > 0 ? 1 - b : a; };
  const pairAt = (i, t) => { const k = wall(i, t), back = t > 2, [x0, y0] = ROWTILE(back ? BACK[i] : FIRST[i]), [x1, y1] = cellAt(i), bow = (back ? -60 : 46) * Math.sin(Math.PI * clamp(k)) * (i % 2 ? 1 : -1) * .5, sq = back ? thud(t, lands(i), 0, 1.4) : 0; return [lerp(x0, x1, k) + bow * .4, lerp(y0, y1, k) + bow + sq * 2, lerp(TILE, BIGT, k)]; };
  const tile = (g, i, t, edge = 1) => { const o = ROWS[i], q = o.pic && t < RUN + 1 ? t - o.at : -1, k = o.pic ? 1 - Math.pow(1 - clamp(q / .55), 3) : 0, d = o.down || o.fin ? 1 - (o.fin ? io(q, 0, .2) : 0) : 0, off = o.stops ? io(t, lands(i) + .1, lands(i) + .4) : 0; sheet(g, 38, { kind: o.kind, down: d, off, covers: !o.icon_, edge, show: k, pic: o.pic && q > 0 ? artOf(o.pic, q) : null }); };
  // ---- a row without its picture and name; k: how far it is drawn out from under the picture
  const DUNES = t => t < 2 ? { down: 1, num: "98%", goal: "2 s left", f: .98, total: "1.9 GB", now: "↓ 18.4 MB/s" } : { num: [["0.00×"], [8.7, "0.01×"]], goal: "1×", f: .002 + .001 * t, total: [["3.1 MB"], [4.9, "8.8 MB"], [8.7, "20.4 MB"]], now: "↑ 3.1 MB/s" };
  let plan; const rest = (g, i, t, up, last) => { const o = ROWS[i], old = t < 2, run = old ? 1 : spring(t - lands(i) - .14, 1.5, .92), x = { ...o, ...(o.fin ? DUNES(t) : {}) }; if (typeof o.f === "function") x.f = o.f(t); tableRow(g, WPX - 2, { ...x, pic: null, f: x.f * run, off: o.stops ? 1 : 0, t, plan, bare: 1, last, bg: up > .01 ? mix(C.card, C.up, up) : C.card, round: up > .01 ? 7 * up : 0 }); };
  const one_ = (g, fn) => g.carry ? g.carry(fn) : fn(), OWN8 = [f => f(), f => f(), f => f(), f => f(), f => f(), f => f(), f => f(), f => f()];
  // a whole row lying at y (units)
  function whole(g, i, t, y, up, last) { g.save(); g.translate(X0 + S, y); if (up > .01) { const s = 1 + .012 * up; g.translate(CW / 2, RU / 2); g.scale(s, s); g.translate(-CW / 2, -RU / 2); rr(g, 6, 9 * up, CW - 14, RU, 18, `rgba(0,0,0,${(.24 * up).toFixed(3)})`); } g.scale(S, S); one_(g, () => { rest(g, i, t, up, last); g.save(); g.translate(15, 8.5); tile(g, i, t); g.restore(); }); g.restore(); }
  const HAND = [[4.5, 1500, 760], [P1 - .06, 0, 0, .72, -.12], [P2 - .06, 0, 0, .5, -.16], [P3 + .02, 0, 0, .3, 0], [8.62, 1530, 620, .78, .14]];
  film({ title: "A list of eight torrents that says only MKV, FLAC or EXE. The sheets of the files leap out of it, and each opens into what is in it: a lighthouse from a film, the cover of an album, a photo of a lake, the icon of a game. They are dealt back to the heads of their rows, and the list is a table: downloads blue with an arrow down, seeds white and lemon with an arrow up. A press on the heading Activity sorts by speed, a press on Total by size, and another press turns the order round.",
    w: FW, h: H, dur: D, from: 4.8, calm: 4.84, rest: true, tol: .3, mtol: .4, draw(g, t) { plan ??= tablePlan(g, WPX - 2, ROWS.map(r => ({ n: r.n, now: typeof r.now === "string" ? r.now : "" }))); ground(g, H, () => {
      const HW = [plan.ax + plan.now - wide(g, "Activity", 12, 500, "Inter", 0) * .42, plan.sx + plan.sum - wide(g, "Total", 12, 500, "Inter", 0) * .45].map(x => X0 + S + x * S), hy = Y0 + S + 22 * S; HAND[1][1] = HW[0]; HAND[2][1] = HW[1]; HAND[3][1] = HW[1]; HAND[1][2] = HAND[2][2] = HAND[3][2] = hy;
      shade(g, X0, Y0, CW, CH, 15 * S, "40,43,0", .42, 12, 5, S); rr(g, X0, Y0, CW, CH, 15 * S, C.card);
      clip(g, X0, Y0, CW, CH, 15 * S, () => {
        const inList = t < LEAP || t >= 4.5, head = t < LEAP ? 0 : t < 2 ? into(t, LEAP, LEAP + .22) : 1 - spring(t - 3.95, 1.7, .8), page = 8 * smooth(seg(t, RUN, RUN + .75));
        if (inList) clip(g, X0, Y0 + (1 + THH) * S, CW, CH, 0, () => { Z_.forEach(i => OWN8[i](() => { const s = slot(i, t); if (t < 2 || page > 7.99) return; const up = air(i, t), y = rowY(s - page); if (y > Y0 - RU) whole(g, i, Math.min(t, RUN), y, up, page <= 0 && s > 6.98); })); if (page > 0 || t < 2) FIRST.forEach(i => OWN8[i](() => { const y = rowY(i + (t < 2 ? 0 : 8 - page)); if (y < Y0 + CH) whole(g, i, 0, y, 0, i === 7); })); });
        else {
          // the rows run back behind the edge, or are drawn out from under the pictures
          FIRST.forEach(i => OWN8[i](() => { const back = t > 2, k = back ? spring(t - lands(i) + .04, 1.6, .95) : 1 - smooth(seg(t, outAt(i) - .02, outAt(i) + .24)); if (k < .004) return; const y = rowY(back ? BACK[i] : FIRST[i]), x = X0 + (15 + 19) * S; clip(g, x, y, (CW - (15 + 19) * S) * Math.min(1, k), RU, 0, () => { g.save(); g.translate(X0 + S - 60 * (1 - k), y); g.scale(S, S); one_(g, () => rest(g, i, t, 0, (back ? BACK[i] : i) === 7)); g.restore(); }); }));
          // the names under the sheets, and the bar and the percent of what is still on its way
          FIRST.forEach(i => OWN8[i](() => { const o = ROWS[i], [tx, ty] = cellAt(i), come = spring(t - .84 - .02 * PLACE[i], 1.9, .86), go = into(t, DEAL - .16 + .012 * BACK[i], DEAL + .02 + .012 * BACK[i]), e = come - go; if (e > .02) clip(g, tx - 2, ty + BIGT + 11, BIGT + 6, 42, 0, () => txt(g, o.n, tx + 2, ty + BIGT + 41 + 42 * (1 - e), 32, C.text, { w: 500, ...INT }));
            if (!(o.down || o.fin)) return; const done = o.fin ? into(t, FULL + .3, FULL + .5) : 0, a = spring(t - 1 - .05 * i, 1.7, .9) * (1 - into(t, DEAL - .16, DEAL + .02)), b = a * (1 - done), f = o.fin ? .98 + .02 * smooth(seg(t, 1.3, 1.85)) : i ? .72 : .222; if (b > .01) { rr(g, tx, ty + BIGT + 57, BIGT * b, 9, 4.5, mix(C.card, C.text, .1)); if (BIGT * b * f > 9) rr(g, tx, ty + BIGT + 57, BIGT * b * f, 9, 4.5, C.down); }
            const c = spring(t - 1.1 - .05 * i, 2, .9) * (1 - into(t, DEAL - .16, DEAL)) * (1 - done); if (c > .02) clip(g, tx + BIGT - 110, ty + BIGT + 11, 114, 42, 0, () => cell(g, o.fin ? [["98%"], [1.42, "99%"], [1.76, "100%"]] : i ? "72%" : "22%", t, tx + BIGT - 1, ty + BIGT + 41 + 42 * (1 - c), 32, C.downText, { al: "right", w: 600 })); }));
          Z_.forEach(i => OWN8[i](() => { const [x, y, s] = pairAt(i, t); g.save(); g.translate(x, y); g.scale(s / 38, s / 38); one_(g, () => tile(g, i, t, TILE / s)); g.restore(); }));
        }
        if (head < .999) { g.save(); g.translate(X0 + S, Y0 + S - THH * S * head); g.scale(S, S); one_(g, () => tableHead(g, WPX - 2, { t, plan, by: [["total"], [P1 + .02, "now"], [P2 + .02, "total"]], turn: [[1], [P1 + .02, 0], [P3 + .02, 1]], press: { now: press(t, P1), total: Math.max(press(t, P2), press(t, P3)) }, hot: { now: io(t, P1 - .16, P1 - .04) * (1 - io(t, P2 - .46, P2 - .3)), total: io(t, P2 - .16, P2 - .04) } })); g.restore(); }
      });
      rr(g, X0 + 1, Y0 + 1, CW - 2, CH - 2, 15 * S - 1, null, { line: C.line, lw: S });
      ptr(g, t, HAND, { s: 1.85, press: [P1, P2, P3], show: q => q > 3.9 && q < 8.62 });
    }); } });
}
