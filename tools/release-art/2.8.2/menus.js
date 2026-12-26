// fold
// The right button opens a menu nearly everywhere, and the way into a list may cross other lines. One move, small and exact: the pointer goes from "Copy" to the far end of its list in one straight line, over
// "More", which has a list of its own, and nothing takes over. Its way is drawn while it goes. Beats, a round of 9.5 s:
//  0.00 a piece of the window: filters, list, status bar; the pointer is on a filter
//  0.50 the right button on a filter: its menu · 1.75 on the free space in the status bar: another one · 3.25 on a torrent: the whole menu
//  4.15 down to "Copy", each line it passes lights up and nothing opens; it rests, the list comes out beside the line (4.30)                     5.0 still
//  5.25 the straight way (the move of this film), 0.75 s: "Copy" stays in light, its list stays; "Content path" lights up                     6.05 poster
//  6.75 pressed: both are gone, "Content path copied" comes up (6.85) and goes by itself (8.6); the pointer is on the filter again
{
  const D = 9.5, z = PHONE ? .765 : .78, W2 = U / z, H2 = 406, H = H2 * z, P1 = .5, P2 = 1.75, P3 = 3.25, REST_ = 4.15, LIST = 4.3, GO = 5.25, THERE = 6, PICK = 6.75, HOME = 8.2, OFF_ = 8.6;
  const MENU = NIGHT ? "#28292e" : "#ffffff", LIT_ = NIGHT ? "#393a41" : "#e9e7df", RIM = NIGHT ? "#45464c" : "#d3d0c7", LN = 32, EDGE_ = 5, LTOP = 54, LBOT = LTOP + 6 * RH, SY = 386, BOTTOM = H2 - 8;
  // ---- the menus, line by line as in the program: [icon, words, keys, what it is]. "-" is a rule
  const M1 = [["check", "Select these"], ["pause", "Pause these", "", PHONE ? "off" : ""], ["play", "Resume these", "", PHONE ? "" : "off"]], M2 = [["hard-drive", "Free up space…"], ["folder-open", "Open folder"], "-", ["copy", "Copy"], ["copy", "Copy the folder's path"], ["settings", "Change the folder…"]];
  const M3 = [["pause", "Pause", "Space"], ["folder-open", "Open folder", "Ctrl+E"], ["info", "Details", "Enter"], "-", ["square-pen", "Category, tags, limits…", "Alt+Enter"], ["pencil", "Rename…", "F2"], ["folder-input", "Move files…"], ["file-check", "Check files", "Ctrl+Shift+R"], "-", ["chevrons-up-down", "Queue", "", "opens"], ["copy", "Copy", "", "opens"], ["ellipsis", "More", "", "opens"], "-", ["trash", "Remove…", "Del", "red"]];
  const M4 = [["copy", "Name", "Ctrl+C"], ["hash", "Info hash v1"], ["hash", "Info hash v2", "", "off"], ["magnet", "Magnet link", "Ctrl+Shift+C"], ["message-square", "Comment"], ["signpost", "Content path"]];
  const lay_ = l => { let y = EDGE_; const at = l.map(o => { const a = y; y += o === "-" ? 9 : LN; return a; }); return { at, h: y + EDGE_ }; }, K = PHONE ? 0 : 1, card_ = (l, x, y, w) => ({ l, x, y, w, ...lay_(l) });
  const Q1 = [PHONE ? 208 : 378, 31], Q2 = [PHONE ? W2 - 166 : W2 - 164, SY - 1], Q3 = [PHONE ? 7 : 334, LTOP + RH + 25], A = card_(M1, Math.min(Q1[0], W2 - 208), Q1[1], 200), B = card_(M2, 0, 0, 200), E = card_(M3, PHONE ? 3 : Q3[0], 0, PHONE ? 206 : 262), F = card_(M4, E.x + E.w + 3, 0, PHONE ? 178 : 208); B.x = Math.min(Q2[0], W2 - 8 - B.w); B.y = BOTTOM - B.h; E.y = BOTTOM - E.h; F.y = BOTTOM - F.h;
  const COPY = E.y + E.at[10] + LN / 2, S0 = [E.x + (PHONE ? 88 : 98), COPY], S1 = [F.x + (PHONE ? 122 : 128), F.y + F.at[5] + LN / 2 + 1];
  const HAND = [[-1, ...Q1], [P2 - .2, ...Q2, .8, .06], [P3 - .2, ...Q3, .8, -.08], [REST_, ...S0, .62, PHONE ? .12 : -.1], [THERE, ...S1, .75, 0], [HOME, ...Q1, .95, -.1]], pos = q => path2(HAND, q);
  // which line of a card the pointer is on
  const line_ = (c, q) => { const [x, y] = pos(q); if (x < c.x || x > c.x + c.w) return -1; return c.l.findIndex((o, i) => o !== "-" && o[3] !== "off" && y >= c.y + c.at[i] && y < c.y + c.at[i] + LN); };
  const come = (t, a, b) => spring(t - a - .02, 3.4, .95) * (1 - io(t, b, b + .12));
  function menu(g, t, c, k, lit, [ox, oy], side) {
    if (k < .02) return; const q = clamp(k), l = side ? c.x : lerp(clamp(ox, c.x, c.x + c.w), c.x, clamp(q * 1.8)), r = side ? lerp(c.x, c.x + c.w, q) : lerp(clamp(ox, c.x, c.x + c.w), c.x + c.w, clamp(q * 1.8)), a = side ? c.y : lerp(clamp(oy, c.y, c.y + c.h), c.y, q), b = side ? c.y + c.h : lerp(clamp(oy, c.y, c.y + c.h), c.y + c.h, q); if (r - l < 2 || b - a < 2) return;   // it opens from the pointer like a blind, the list from behind its menu: never through what lies under it
    lifted(g, l, a, r - l, b - a, 8, MENU, 1.1, { b: 16, dy: 6 }); g.save(); g.beginPath(); g.roundRect(l, a, r - l, b - a, 8); g.clip(); if (side) g.translate(-26 * (1 - q), 0);
    if (lit >= 0) rr(g, c.x + EDGE_, c.y + c.at[lit], c.w - 2 * EDGE_, LN, 5, LIT_);
    c.l.forEach((o, i) => { const y = c.y + c.at[i]; if (o === "-") { g.fillStyle = NIGHT ? "#3b3c42" : C.line; g.fillRect(c.x + 11, y + 4, c.w - 22, 1); return; } const [ic, s_, key_, what] = o, red = what === "red"; g.save(); if (what === "off") g.globalAlpha *= .4; icon(g, ic, c.x + 23, y + 16, 16, red ? C.red : C.t2); say(g, s_, c.x + 41, y + 20.7, 13, red ? C.red : C.text, { w: 400 }); if (key_ && K) say(g, key_, c.x + c.w - 15, y + 20, 11, C.t3, { al: "right", w: 400 }); if (what === "opens") icon(g, "chevron-right", c.x + c.w - 21, y + 16, 12, C.t3); g.restore(); });
    g.restore(); rr(g, l + .5, a + .5, r - l - 1, b - a - 1, 7.5, null, { line: RIM, lw: 1 });
  }
  // the right button: a small mouse beside the pointer, its right half in light
  const mouse = (g, t, T, [x, y], dx = -24, dy = 2, s = 1, stay = .45) => { const k = spring(t - T + .32, 3.4, .72) * (1 - io(t, T + stay, T + stay + .12)); if (k < .02) return; const p = io(t, T - .07, T) * (1 - io(t, T + .05, T + .22)); turned(g, x + dx, y + dy, 0, k * s, k * s, () => { rr(g, -10, -14, 20, 28, 10, NIGHT ? "#141517" : "#ffffff", { line: C.text, lw: 1.6 }); clip(g, .8, -13.2, 8.4, 11.4, 0, () => rr(g, -9.2, -13.2 + 1.6 * p, 18.4, 26.4, 9.2, NIGHT ? LEMON : C.acc)); g.fillStyle = C.text; g.fillRect(-9.6, -1.9, 19.2, 1.4); g.fillRect(-.7, -13.6, 1.4, 12); }); };
  inner({ title: "The right button opens a menu on a filter, on the free space in the status bar and on a torrent. In the torrent's menu the list of “Copy” opens beside its line. The pointer goes there in one straight line, over “More”, and the list stays.", dur: D, calm: 6.04, h: H + 15, draw(g, t) { g.scale(z, z);
    clip(g, 0, 0, W2, H2, 15, () => { g.fillStyle = C.win; g.fillRect(0, 0, W2, H2); window_(g, t);
      const inA = t > P1 && t < P2 ? line_(A, t) : -1, inB = t > P2 && t < P3 ? line_(B, t) : -1, inF = t > THERE - .3 && t < PICK ? line_(F, t) : -1, inE = t > P3 + .1 && t < PICK ? t > GO || t > REST_ - .02 ? 10 : line_(E, t) : -1;
      menu(g, t, A, come(t, P1, P2 - .02), inA, Q1); menu(g, t, B, come(t, P2, P3 - .02), inB, [Q2[0], BOTTOM]); menu(g, t, E, come(t, P3, PICK), inE, Q3); menu(g, t, F, come(t, LIST, PICK), inF, [F.x, COPY], 1);
      // the way, drawn while the pointer goes
      { const a = smooth(seg(t, THERE + .12, THERE + .5)), [x, y] = t < THERE + .6 ? pos(t) : S1, X = lerp(S0[0], S1[0], a), Y = lerp(S0[1], S1[1], a); if (t > GO + .04 && t < THERE + .5) clip(g, E.x, E.y, F.x - E.x, E.h, 0, () => { g.strokeStyle = C.acc; g.lineWidth = 2.4; g.lineCap = "round"; g.beginPath(); g.moveTo(X, Y); g.lineTo(x, y); g.stroke(); if (a <= 0) { const k = spring(t - GO - .04, 4, .7); turned(g, S0[0], S0[1], 0, k, k, () => rr(g, -4, -4, 8, 8, 4, C.acc)); } }); }
      toast(g, t); });
    rr(g, .5, .5, W2 - 1, H2 - 1, 14.5, null, { line: NIGHT ? C.line2 : C.line, lw: 1 });
    mouse(g, t, P1, Q1, 32, -17, .82); mouse(g, t, P2, Q2, -24, 2, 1, -.01); if (!PHONE) mouse(g, t, P3, Q3); ptr(g, t > D - .5 ? t - D : t, HAND, { s: 1.16, press: [P1, P2, P3, PICK], at: t > HOME + .2 ? () => Q1 : undefined });
  } });
  function toast(g, t) { const k = spring(t - PICK - .1, 2.2, .8) * (1 - into(t, OFF_, OFF_ + .25)), w = PHONE ? 300 : 379, x = W2 - 17 - w, y = LBOT - 50 + 100 * (1 - k); if (k < .02) return; lifted(g, x, y, w, 46, 12, NIGHT ? C.up : "#ffffff", 1, { b: 16, dy: 5 }); rr(g, x + .5, y + .5, w - 1, 45, 11.5, null, { line: RIM, lw: 1 }); icon(g, "fill/circle-check", x + 22, y + 23, 17, C.acc); say(g, "Content path copied", x + 40, y + 27.6, 13, C.text); icon(g, "x", x + w - 21, y + 23, 13, C.t2); }
  function window_(g, t) {
    // the filters
    let x = 13; const y = 28; if (!PHONE) { viewSwitch(g, x, y, 0); x = 81; } [["All", "8", 50], ["Active", "3", 74.4], ["Stopped", "2", 86.4], ["Completed", "3", 100]].slice(0, PHONE ? 3 : 4).forEach(([a, n, w], i) => { const on = i === (PHONE ? 2 : 3) && (t < P2 - .75 || t > HOME - .1) ? 1 : 0; if (!i) rr(g, x, y - 13, w, 26, 13, C.pill); say(g, a, x + (i ? 12 : 11), y + 4.5, 12.6, i ? on ? C.text : C.t2 : C.pillInk); say(g, n, x + w - 12, y + 4.5, 12.2, i ? C.t3 : C.pillN, { al: "right" }); x += w; });
    if (PHONE) { rr(g, W2 - 13 - 82, y - 16, 82, 32, 16, C.acc); icon(g, "plus", W2 - 73, y, 15, C.onacc, { lw: 2.4 }); say(g, "Add", W2 - 59, y + 4.7, 13.4, C.onacc, { w: 600 }); } else { rr(g, W2 - 13 - 82 - 158, y - 15, 148, 30, 9, C.up); icon(g, "search", W2 - 236, y, 14, C.t2); say(g, "Find in the list", W2 - 221, y + 4.5, 12.6, C.t3); rr(g, W2 - 95, y - 16, 82, 32, 16, C.acc); icon(g, "plus", W2 - 71, y, 15, C.onacc, { lw: 2.4 }); say(g, "Add", W2 - 57, y + 4.7, 13.4, C.onacc, { w: 600 }); }
    // the list: the torrent with the menu is the one chosen
    const w = W2 - 26, on = io(t, P3 - .02, P3 + .06) * (1 - io(t, HOME, HOME + .2)); g.save(); g.translate(13, LTOP); listBox(g, w, 6 * RH, () => FACES0.slice(0, 6).forEach((r, i) => { g.save(); g.translate(0, i * RH); const o = i === 1 ? { bg: mix(C.card, C.hov, on), mark: on } : { bg: C.card, mark: 0 }; newRow(g, w, { ...r, ...o, ...(PHONE ? { n: r.n.split(" — ")[0].replace(" Live", "").replace(" Open Movies 4K", " movies"), tag: "", rank: "", w1: 0, side: 84, facts: r.facts.slice(0, 1) } : { w1: 190 }) }, t, 0); g.restore(); })); g.restore();
    // the status bar
    const s = (str, X, al) => say(g, str, X, SY + 4.4, 12, C.t2, { w: 400, al: al || "left" }); if (PHONE) { s("↓ 7.9 MB/s", 14); } else { s("↓ 7.9 MB/s", 15); s("↑ 1.1 MB/s", 96); icon(g, "users", 182, SY, 12.5, C.t2); s("peers 42", 193); s("session ↓ 9.8 GB ↑ 6.2 GB", 262); }
    s("412 GB free on D:", W2 - 70, "right"); icon(g, "scroll-text", W2 - 46, SY, 12.5, C.t2); s("Log", W2 - 14, "right");
  }
}
