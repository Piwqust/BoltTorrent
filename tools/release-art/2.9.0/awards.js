// story
"use strict";
// The same hand on the same trophy, and another answer each time. The window of awards with its large one: the magnet is pointed at, and its cube jumps over and rolls in it; pointed at once more before it has come
// to rest, and its poles change, so that nothing can land. Then the planet is picked: it flies out of the list as the magnet flies back into it, and its moon rides the ring. The program's own files (tools/films/trophy.py).
// Beats (seconds of the film; cause -> answer -> settle):
//  0.00 the large magnet stands still, the pointer is on its way
//  0.75 pointed at: the cube jumps over, rolls down and up in the U, and lands on its place again                                                          2.6 only settles
//  3.75 pointed at again: the first play ends in the picture the second begins with, so there is no cut. The poles change, all cubes are thrown up and hang there      6.2 at rest
//  6.75 the planet is pressed in the list: the two change places in the air (7.4), the names after them
//  7.60 pointed at: the moon jumps onto the ring and rides it round, the balls of the ring fly up before it                                               8.6 poster
// 10.60 the magnet is pressed, and it is as it was in the beginning                                                                                       12.0
{
  const D = 12, H = 960, ONE = .75, TWO = 3.75, PICK = 6.75, RIDE = 7.6, HOME = 10.6, LX_ = 64, LW_ = 388, CH_ = 264, SX_ = 476, SW = 900, SY = 60, SH_ = 840, S = [640, 790], S1 = 178, SMX = SX_ + SW / 2, SMY = SY + 28 + 320, cy = i => SY + i * (CH_ + 24), cmx = LX_ + LW_ / 2, cmy = i => cy(i) + 20 + S1 / 2;
  const LIST = [["downloads_10", "Ten downloads"], ["up_10t", "Ten terabytes"], ["streak_30", "Marathon"]], WORDS = [["Ten downloads", "Download 10 torrents", "Earned 29 Jul 2026"], ["Ten terabytes", "Upload 10 TB in all", "Earned 25 Dec 2026"]];
  const tro = (g, ref, x, y, s) => { g.save(); g.translate(x - s / 2, y - s / 2); g.scale(s / 100, s / 100); g.drawImage({ href: "trophy:" + ref }, 0, 0, 100, 100); g.restore(); };
  // 0: the magnet is the large one, 1: the planet
  const swap = t => chase([[0, 0], [PICK + .06, 1, 1.55, .82], [HOME + .06, 0, 1.55, .82]], t), back_ = k => clamp(k), beat = (t, T) => { const w = t - T; return w < 0 || w > .8 ? 0 : Math.exp(-7 * w) * Math.sin(17 * w); };
  // between its place in the list and the stage, on an arc: k 0 in the list, 1 on the stage
  const fly = (i, k, up) => { const x0 = cmx, y0 = cmy(i), b = Math.sin(Math.PI * clamp(k)) * up; return [lerp(x0, SMX, k), lerp(y0, SMY, k) + b, lerp(S1, S[i], k)]; };
  const HAND = [[ONE, SMX + 128, SMY + 120], [2.5, SX_ + SW - 96, SY + 610, .9, -.14], [TWO - .08, SMX + 128, SMY + 136, .62, -.16], [5.2, SMX - 330, SMY + 236, 1, .1], [PICK, cmx + 56, cmy(1) + 34, .85, -.1], [RIDE - .06, SMX - 120, SMY + 130, .72, -.12], [9.3, SMX - 330, SMY + 230, .9, .1], [HOME, cmx + 56, cmy(0) + 44, .9, .1], [ONE + D, SMX + 128, SMY + 120, 1.5, -.1]], hand_ = q => path2(HAND, ((q - ONE - .2) % D + D) % D + ONE + .2);
  const over = q => { const [x, y] = hand_(q); if (x > SX_ && y > SY && y < SY + SH_) return 3; if (x > LX_ && x < LX_ + LW_) for (let i = 0; i < 3; i++) if (y > cy(i) && y < cy(i) + CH_) return i; return -1; };
  const EV = [over(0)], lights = [0, 1, 2, 3].map(i => { const l = [[-9, +(over(0) === i)]]; for (let f = 1; f < D * 60; f++) { const v = +(over(f / 60) === i); if (v !== l[l.length - 1][1]) l.push([f / 60, v, 4.6, 1]); } return t => clamp(chase(l, t)); });
  film({ title: "The window of awards. The pointer comes to the large magnet: a cube jumps from one arm to the other and rolls in it. It comes once more: now the poles change, and the cubes hang in the air and cannot land. The planet is picked in the list and flies to the large place: its moon rides the ring like a roller coaster.",
    w: FW, h: H, dur: D, calm: 4.75, rest: true, tol: .3, ptol: 3, mtol: .5, draw(g, t) { ground(g, H, () => {
      shade(g, 40, 36, 1360, 888, 34, "40,43,0", .42, 12, 5, 2.6); rr(g, 40, 36, 1360, 888, 34, C.win); rr(g, 41, 37, 1358, 886, 33, null, { line: C.edge, lw: 2 });
      const k = swap(t), pk = clamp(k), p = [presses([HOME], t), presses([PICK], t), 0];
      // the list: what is picked lies on a lighter plate, which walks from one to the other
      LIST.forEach(([key, n], i) => { const z = 1 - .04 * p[i]; g.save(); g.translate(cmx, cy(i) + CH_ / 2); g.scale(z, z); g.translate(-cmx, -cy(i) - CH_ / 2); rr(g, LX_, cy(i), LW_, CH_, 26, mix(C.card, "#2c2d32", lights[i](t))); rr(g, LX_ + 1, cy(i) + 1, LW_ - 2, CH_ - 2, 25, null, { line: C.line, lw: 2 }); g.restore(); });
      rr(g, LX_ + 8, lerp(cy(0), cy(1), k) + 8, LW_ - 16, CH_ - 16, 20, "#3c3d43");
      const HERE = 1.05, own = i => i === 2 ? 1 : (T => t < T || t > T + HERE ? 1 : 1 - io(t, T, T + .16))(i ? HOME : PICK); LIST.forEach(([key, n], i) => { const z = (1 - .04 * p[i]) * (1 + .05 * (i ? 0 : beat(t, PICK + .42)) + .05 * (i === 1 ? beat(t, HOME + .42) : 0)); g.save(); g.translate(cmx, cmy(i)); g.scale(z * own(i), z * own(i)); if (own(i) > .02) tro(g, key, 0, 0, S1); g.restore(); say(g, n, cmx, cy(i) + 234, 32, i === 2 ? C.t2 : C.text, { al: "center", w: 600 }); });
      // the stage
      rr(g, SX_, SY, SW, SH_, 30, mix(C.card, "#28292e", lights[3](t))); rr(g, SX_ + 1, SY + 1, SW - 2, SH_ - 2, 29, null, { line: C.line, lw: 2 });
      const at_ = t < PICK ? 0 : t < HOME ? 1 : 2, NM = j => [[WORDS[0][j]], [PICK + .2 + .05 * j, WORDS[1][j]], [HOME + .2 + .05 * j, WORDS[0][j]]], big = (l, y, s, c, o) => inZ(g, SMX, y, 2, () => fig(g, l, t, 0, 0, s / 2, c, { al: "center", ...o }));
      big(NM(0), 768, 60, C.text, { w: 600, fam: "InterDisplay", track: -.012 }); big(NM(1), 816, 33, C.t2, { w: 400 }); big(NM(2), 864, 33, C.text, { w: 500 });
      // the two that change places; the one that comes is above
      const [mx, my, ms] = fly(0, t > PICK && t < HOME ? 1 - back_(k) : 1 - k, -70), [px, py, ps] = fly(1, t > HOME ? back_(k) : k, 60), magnet = () => { if (t > PICK + HERE && t < HOME) return; if (t >= ONE && t < ONE + 3) tro(g, "downloads_10_play@" + ONE, SMX, SMY, S[0]); else if (t >= TWO && t < TWO + 3) tro(g, "downloads_10_play2@" + TWO, SMX, SMY, S[0]); else tro(g, "downloads_10", mx, my, ms); }, planet = () => { if (t < PICK || t > HOME + HERE) return; if (t >= RIDE && t < RIDE + 3) tro(g, "up_10t_play2@" + RIDE, SMX, SMY, S[1]); else tro(g, "up_10t", px, py, ps); };
      if (at_ === 1) { magnet(); planet(); } else { planet(); magnet(); }
      ptr(g, t, [], { s: 2.8, at: hand_, press: [PICK, HOME] });
    }); } });
}
