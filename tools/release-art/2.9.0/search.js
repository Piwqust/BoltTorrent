// story
"use strict";
// One source takes the whole list. The answers come from everywhere; a name is chosen in the menu beside the categories, and on "Search" that name bursts out of its field, shoves the old answers out of the window and fills
// it. Then it is cut into its own answers, and each strip draws back into the column "From". Beats (seconds of the film; cause -> answer -> settle):
//  0.00 "Only enabled": seven answers for "blender" from three sources, mixed                                                              still
//  0.75 the field beside the categories is pressed, its menu comes down · 2.00 "Open Films" is pressed: the tick runs to it, the menu goes back up and the name is in the field
//  3.00 Search · 3.10 the move of this film: the name swells out of its field, pushes the whole list down and out, and is as large as the list was (3.6); a second tab counts      4.1 poster
//  4.50 it is cut into strips from the top; each runs back into its place under "From" and leaves an answer behind (5.1)                       5.3 still
//  6.75 the second tab is closed: the first list comes up again from where it was pushed, "Only enabled" with it                          7.5 still
{
  const D = 8.5, H = 960, Z_ = 2.8, w = 1360 / Z_, h = 880 / Z_, OX = 40, OY = 40, SEL = .75, PICK = 2, GO = 3, CUT = 4.5, SHUT = 6.75, TOP = 95, Y0 = 118, RH_ = (h - Y0) / 7, U_ = C.up, MENU = "#28292e";
  const CX_ = 144, CW_ = 124, SX = 276, SW = 140, GX = 424, GW = 42, FY = 36, mid = i => Y0 + RH_ * (i + .5), LN = 33, MY = 61, lineY = i => MY + 7 + LN * (i + .5) + (i > 2 ? 10 : 0), MH = 7 + LN * 5 + 10 + 7, MW = 190, FROM_ = SX + 10;
  const ROWS_ = [["Big Buck Bunny 60fps 4K", "311", "Jackett"], ["Big Buck Bunny (2008) 1080p", "233", "Open Films"], ["Sintel 4K", "208", "Jackett"], ["Sintel (2010) 4K", "187", "Open Films"], ["Elephants Dream (2006) HD", "54", "Open Films"], ["Blender Open Movies collection", "22", "Open Films"], ["Sintel, the open movie of the Blender Foundation", "—", "Internet Archive"]], OURS = ROWS_.filter(r => r[2] === "Open Films");
  const LINES = ["Only enabled", "All plugins", "Internet Archive", "Jackett", "Open Films"], P_ = (x, y) => [OX + Z_ * x, OY + Z_ * y], jolt = (t, T, a, f = 28, z = 10) => t < T ? 0 : a * Math.exp(-z * (t - T)) * Math.sin(f * (t - T));
  const HAND = [[0, 1500, 800], [SEL - .14, ...P_(378, 41), .58, -.1], [PICK - .2, ...P_(388, lineY(4) + 3), .95, .06], [GO - .2, ...P_(449, 41), .7, .1], [GO + 1.2, ...P_(446, 262), .95, .14], [SHUT - .22, ...P_(206, 82), 1.05, -.12], [D - .08, 1500, 800, 1.2, .12]];
  const cutTo = (g, s, m) => { if (wd(g, s, 13.5, 600) <= m) return s; while (s.length && wd(g, s + "…", 13.5, 600) > m) s = s.slice(0, -1); return s.trimEnd() + "…"; };
  const row_ = (g, [n, p, from], hot = 0) => { say(g, cutTo(g, n, 194), 30, 4.8, 13.5, C.text, { w: 600 }); say(g, p, 262, 4.8, 13.5, C.text, { w: 600, al: "right" }); say(g, from, FROM_, 4.8, 13.5, mix(C.t2, LEMON, hot), { w: 500 }); icon(g, "download", 451, 0, 15, C.t2, { lw: 2 }); g.fillStyle = C.line; g.fillRect(20, RH_ / 2 - .5, w - 40, 1); };
  // a sheet: the headings and its answers, it begins under the line of the tabs
  const sheet_ = (g, rows, hot) => { g.fillStyle = C.win; g.fillRect(0, TOP, w, h - TOP + 4); say(g, "Name", 30, 111.4, 12, C.t3, { w: 600 }); say(g, "Seeds", 262, 111.4, 12, C.t2, { w: 600, al: "right" }); say(g, "From", FROM_, 111.4, 12, C.t3, { w: 600 }); g.fillStyle = C.line; g.fillRect(20, Y0 - .5, w - 40, 1); rows.forEach((r, i) => OWN[i](() => { g.save(); g.translate(0, mid(i)); row_(g, r, hot); g.restore(); })); };
  // ---- the name as large as the list: four edges, each with its own spring; the lower one falls first and pushes
  const slab = t => { const q = t - GO - .1, gather = io(t, GO + .02, GO + .1) * (1 - io(t, GO + .1, GO + .2)); return { l: lerp(SX, 0, spring(q - .03, 1.75, .92)) + 3 * gather, r: lerp(SX + SW, w, spring(q - .05, 1.75, .92)) - 3 * gather, t: lerp(FY - 18, TOP, spring(q - .14, 1.9, .9)) + 2 * gather, b: lerp(FY + 18, h + 1, spring(q, 1.7, .86)) - 2 * gather }; };
  const pushed = t => t < GO + .1 ? 0 : t < SHUT ? Math.max(0, slab(t).b - TOP) : (h - TOP + 6) * (1 - spring(t - SHUT - .08, 1.65, .86));
  // the strips: headings, four answers, the empty rest
  const back_ = (t, i) => smooth(Math.pow(seg(t, CUT + .1 + .075 * i, CUT + .46 + .075 * i), .9)), gapOf = t => 1.6 * io(t, CUT, CUT + .1), LW_ = 74;
  function name_(g, t) {
    if (t < GO + .02 || t > CUT + 1.3) return;
    const s = slab(t), kw = clamp((s.r - s.l - SW) / (w - SW)), kh = clamp((s.b - s.t - 36) / (h - TOP - 36)), BIG = 74, BX = 27, BY = 212, O = { fam: "Inter", w: 600, track: -.03 }, word = (x, y, z) => txt(g, "Open Films", x, y, z, INK, O);
    if (t < CUT) { rr(g, s.l, s.t, s.r - s.l, s.b - s.t, lerp(6, 0, kh), LEMON); clip(g, s.l, s.t, s.r - s.l, s.b - s.t, 0, () => { word(s.l + lerp(10, BX, kw), s.t + lerp(23, BY - TOP, kh), lerp(14, BIG, kw)); const a = out(t, GO + .5, GO + .78) - into(t, CUT - .22, CUT - .04); if (a > .01) clip(g, 20, 229, 260, 32, 0, () => say(g, "4 results", 31, 250 + 30 * (1 - a), 20, INK, { w: 600 })); }); return; }
    // one word of the whole block, a slice of it in every strip; each strip makes it its own
    const gp = gapOf(t), up = smooth(seg(t, CUT + .06, CUT + .34)), dn = Math.pow(seg(t, CUT + .3, CUT + .62), 2); if (up < 1) clip(g, 0, TOP, w, (Y0 - TOP - gp) * (1 - up), 0, () => { g.fillStyle = LEMON; g.fillRect(0, TOP, w, Y0 - TOP); });
    OURS.forEach((_, i) => OWN[i](() => { const b = back_(t, i), off = io(t, CUT + .62 + .075 * i, CUT + .8 + .075 * i); if (off >= 1) return; const y = Y0 + RH_ * i, x0 = lerp(lerp(0, FROM_ - 7, b), FROM_ + LW_, off), x1 = lerp(w, FROM_ + LW_, b), pad = lerp(0, 3.5, b), hh = RH_ - gp - 2 * pad; clip(g, x0, y + pad, x1 - x0, hh, lerp(0, 6, b), () => { g.fillStyle = LEMON; g.fillRect(0, y, w, RH_); word(lerp(BX, FROM_, b), lerp(BY, mid(i) + 4.8, b), lerp(BIG, 13.5, b)); }); }));
    if (dn < 1) clip(g, 0, Y0 + RH_ * 4 + (h - Y0 - RH_ * 4) * dn, w, h, 0, () => { g.fillStyle = LEMON; g.fillRect(0, Y0 + RH_ * 4, w, h); });
  }
  // ---- the line over it: what, which kind, from whom, go
  const field = (g, x, wd_, line_) => rr(g, x + .5, FY - 17.5, wd_ - 1, 35, 6, U_, { line: line_ || mix(U_, C.line2, .7), lw: 1 }), chev = (g, x, k = 0) => turned(g, x, FY + .5, Math.PI * k, 1, 1, () => icon(g, "chevron-down", 0, 0, 13, C.t2, { lw: 2.2 }));
  const open_ = t => spring(t - SEL - .04, 2.1, .84) * (1 - io(t, PICK + .12, PICK + .36));
  function bar(g, t) {
    field(g, 20, 116); icon(g, "search", 38, FY, 15.5, C.t2, { lw: 2 }); say(g, "blender", 53, FY + 5, 14, C.text); field(g, CX_, CW_); say(g, "All categories", CX_ + 10, FY + 5, 14, C.text); chev(g, CX_ + CW_ - 12);
    const p = presses([SEL], t), on = clamp(open_(t) * 2), z = 1 - .035 * p; turned(g, SX + SW / 2, FY, 0, z, z, () => { g.translate(-SX - SW / 2, -FY); field(g, SX, SW, mix(mix(U_, C.line2, .7), C.t2, on)); const q = t - PICK - .12; clip(g, SX + 4, FY - 16, SW - 28, 32, 0, () => { if (q < 0) say(g, "Only enabled", FROM_, FY + 5, 14, C.text); else if (q < .16) say(g, "Only enabled", FROM_, FY + 5 - 26 * into(q, 0, .16), 14, C.text); else if (q > .3 && t < SHUT + .2) say(g, "Open Films", FROM_, FY + 5, 14, C.text); else if (t >= SHUT + .2) fig(g, [["Open Films"], [SHUT + .2, "Only enabled"]], t, FROM_, FY + 5, 14, C.text, { track: -.006 }); }); chev(g, SX + SW - 12, clamp(open_(t))); });
    const pg = presses([GO], t), busy = io(t, GO + .06, GO + .16) * (1 - io(t, CUT, CUT + .14)), zg = 1 - .1 * pg; turned(g, GX + GW / 2, FY, 0, zg, zg, () => { rr(g, -GW / 2, -18, GW, 36, 6, mix(LEMON, U_, busy)); if (busy < .98) icon(g, "search", 0, 0, 17 * (1 - .3 * busy), INK, { lw: 2.3, a: 1 - busy }); if (busy > .02) { g.save(); g.globalAlpha *= busy; g.rotate(TAU * 1.5 * (t - GO)); g.beginPath(); g.arc(0, 0, 7.5, 0, Math.PI * 1.35); g.strokeStyle = LEMON; g.lineWidth = 2.2; g.lineCap = "round"; g.stroke(); g.restore(); } });
  }
  // ---- the tabs: one for each search
  function tabs(g, t) {
    const k = spring(t - GO - .3, 2, .84) * (1 - io(t, SHUT + .04, SHUT + .26)), at2 = 116, y = 83, tab = (x, on, n) => { say(g, "blender", x, y, 13.4, mix(C.t3, C.text, on), { w: 600 }); fig(g, n, t, x + 57, y, 12.8, C.t3, { w: 500 }); }; g.fillStyle = C.line; g.fillRect(20, TOP - .5, w - 40, 1); tab(30, 1 - clamp(k), [["7"]]); icon(g, "close", 107, y - 4.4, 11, C.t3, { lw: 2 });
    if (k > .02) clip(g, at2, 62, 116 * clamp(k) + 4, 34, 0, () => { g.save(); g.translate(0, 26 * (1 - k)); tab(at2 + 14, clamp(k), [["0"], [GO + .62, "4"]]); const p = presses([SHUT], t), hv = io(t, SHUT - .34, SHUT - .2); turned(g, at2 + 90, y - 4.4, 0, 1 - .16 * p, 1 - .16 * p, () => { if (hv > .02) rr(g, -9.5, -9.5, 19, 19, 5, mix(C.win, C.ghost, hv)); icon(g, "close", 0, 0, 11, mix(C.t3, C.text, hv), { lw: 2 }); }); g.restore(); });
    rr(g, lerp(20, at2 + 4, k), 93.6, lerp(98, 100, k), 2, 1, C.text);
  }
  // ---- the menu, line by line as in the program
  function menu(g, t) {
    const o = open_(t); if (o > .01) { const q = clamp(o), hh = MH * lerp(.12, 1, o), [, py] = path2(HAND, t), yy = (py - OY) / Z_; shade(g, SX, MY, MW, hh, 9, "0,0,0", .55 * q, 14, 6, Z_); clip(g, SX, MY, MW, hh, 9, () => { g.fillStyle = MENU; g.fillRect(SX, MY, MW, hh); const p = presses([PICK], t), chosen = io(t, PICK + .02, PICK + .14); g.save(); g.translate(0, -26 * (1 - q)); let near_ = -1; LINES.forEach((_, i) => { if (t > SEL + .3 && Math.abs(yy - lineY(i)) <= LN / 2) near_ = i; });
      LINES.forEach((s, i) => { const y = lineY(i), z = i === 4 ? 1 - .035 * p : 1; if (near_ === i) rr(g, SX + 5, y - LN / 2 + 1.5, MW - 10, LN - 3, 6, "#393a41"); turned(g, SX + MW / 2, y, 0, z, z, () => { const lit = i === 0 ? 1 - chosen : i === 4 ? chosen : 0; if (!(i === 4 && t > PICK + .12)) say(g, s, -MW / 2 + 34, 4.9, 14, mix(C.text, LEMON, lit), { w: 500, a: i === 4 ? 1 : 1 - io(t, PICK + .09, PICK + .17) }); }); });
      g.fillStyle = C.line2; g.fillRect(SX + 14, MY + 7 + LN * 3 + 4.5, MW - 28, 1); icon(g, "check", SX + 21, lerp(lineY(0), lineY(4), spring(t - PICK - .01, 3.4, .86)), 13, LEMON, { lw: 2.6 }); g.restore(); }); rr(g, SX + .5, MY + .5, MW - 1, Math.max(0, hh - 1), 8.5, null, { line: C.line2, lw: 1 }); }
    if (t >= PICK + .12 && t < PICK + .42) { const k = smooth(seg(t, PICK + .12, PICK + .4)); say(g, "Open Films", lerp(SX + 34, FROM_, k), lerp(lineY(4) + 4.9, FY + 5, k), 14, mix(LEMON, C.text, smooth(seg(t, PICK + .3, PICK + .42)))); }
  }
  film({ title: "The search of BoltTorrent has a list of sources beside the categories. The answers for blender come from three sources. Open Films is chosen in the menu, and Search is pressed: the name bursts out of its field, pushes the old answers out of the window and fills it, and is cut into four answers, all from Open Films, in a tab of their own. That tab is closed, and the first search is there again.",
    w: FW, h: H, dur: D, calm: 4.1, rest: true, tol: .3, mtol: .5, draw(g, t) { ground(g, H, () => {
      const kick = jolt(t, GO + .36, 5, 24, 9); shade(g, OX, OY + kick, 1360, 880, 34, "40,43,0", .42, 12, 5, 2.6); g.save(); g.translate(OX, OY + kick); g.scale(Z_, Z_); clip(g, 0, 0, w, h, 34 / Z_, () => { g.fillStyle = C.win; g.fillRect(0, 0, w, h);
        clip(g, 0, TOP, w, h - TOP, 0, () => { const off = pushed(t); if (t > GO + .5 && t < SHUT + .9) sheet_(g, OURS, 1 - io(t, 5.9, 6.4)); if (off < h - TOP) { g.save(); g.translate(0, off); const go = () => { sheet_(g, ROWS_, 0); if (off > .5) { g.fillStyle = C.line2; g.fillRect(0, TOP - .5, w, 1); } }; g.carry ? g.carry(go) : go(); g.restore(); } });
        tabs(g, t); bar(g, t); name_(g, t); menu(g, t); }); g.restore();
      ptr(g, t, HAND, { s: 2.7, press: [SEL, PICK, GO, SHUT] });
    }); } });
}
