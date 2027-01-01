// A wood in which every tree is one copy you gave away, from 1 to 10,000. Flat shapes in three greens of the lemon, standing in rows; there are more and more of them in the same place.
type Tree = { x: number; y: number; k: number; i: number; c: number };
/** The first ones stand in a line, then the wood grows around it */
const LINE = 11, ALL = 10000, LOW = .78, SHADES = ['#e4f21a', '#b7c31b', '#848c1c'];
let trees: Tree[] = [], wide = 0;
const dice = (a: number) => () => { a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
/** In the order of planting: from the middle outwards, in a field of the same shape as the picture */
function plant(R: number) {
  const r = dice(9), Y = Math.ceil(Math.sqrt(ALL / 4 / R / LOW) * 1.12) + 2, X = Math.ceil(Y * R) + 2, l: (Tree & { d: number })[] = [];
  for (let y = -Y; y <= Y; y++) for (let x = -X; x <= X; x++) { const px = x + (y & 1) * .5 + (r() - .5) * .34, py = y + (r() - .5) * .2; l.push({ x: px, y: py * LOW, k: .82 + r() * .36, i: 0, c: Math.floor(r() * 3), d: !y && Math.abs(x) <= LINE / 2 ? Math.abs(x) / 100 - 1 : Math.max(Math.abs(px) / R, Math.abs(py) * LOW) + r() * .35 }); }
  l.sort((a, b) => a.d - b.d); l.length = ALL; l.forEach((t, i) => { t.i = i; }); Object.assign(l[0], { x: 0, y: 0, c: 0, k: 1 }); wide = R; trees = l.sort((a, b) => a.y - b.y);
}
/** n: copies, not only whole ones; W and H in CSS pixels */
export function paintForest(g: CanvasRenderingContext2D, n: number, W: number, H: number) {
  const R = W / H; if (Math.abs(R - wide) > .02) plant(R);
  const half = Math.sqrt(n * LOW / 4 / R), step = Math.min(H * .6, W * .5, W * .47 / (Math.max(half * R, Math.min(n, LINE) / 2) + .35), H * .5 / (half + .28)), many = Math.min(1, Math.max(0, (Math.log10(n) - 1.04) / .8)), low = H - 12, ox = W / 2, oy = low + (H * .5 + step * .42 - low) * many * many * (3 - 2 * many); g.clearRect(0, 0, W, H);
  if (many < 1) { g.fillStyle = `rgba(255,255,255,${.16 * (1 - many)})`; g.beginPath(); g.roundRect(0, oy, W, 2, 1); g.fill(); }
  let P = SHADES.map(() => new Path2D()), stems = SHADES.map(() => new Path2D()), row = -1e9; const flush = () => { P.forEach((p, i) => { g.fillStyle = SHADES[i]; g.fill(p); g.fill(stems[i]); }); P = SHADES.map(() => new Path2D()); stems = SHADES.map(() => new Path2D()); }, near = step > 26 ? 0 : .3; g.lineCap = 'round';
  for (const t of trees) {
    if (t.i >= n) continue; const x = ox + t.x * step, y = oy + t.y * step; if (x < -step || x > W + step || y < -step || y > H + step * 1.6) continue; if (t.y - row > near) { flush(); row = t.y; }
    // a tree grows while others are planted after it, and the last one is just coming up
    const age = Math.min(1, Math.log10(Math.max(1, n / (t.i + .6))) / 1.1 + .1), up = Math.min(1, n - t.i), p = P[t.c];
    if (age < .34 && step > 9) { const s = step * (.3 + age) * up; stems[t.c].roundRect(x - s * .032, y - s * .88, s * .064, s * .88, s * .032); for (const [d, a, k] of [[-1, .86, 1], [1, .6, .8]] as const) { const ya = y - s * a; p.moveTo(x, ya); p.bezierCurveTo(x + d * s * .12 * k, ya - s * .5 * k, x + d * s * .5 * k, ya - s * .62 * k, x + d * s * .74 * k, ya - s * .56 * k); p.bezierCurveTo(x + d * s * .74 * k, ya - s * .16 * k, x + d * s * .4 * k, ya + s * .06 * k, x, ya); } continue; }
    const h = step * (.5 + .95 * age) * t.k * up, w = h * .34, cone = (lo: number, hi: number, q: number) => { p.moveTo(x, y - h * hi); p.lineTo(x + w * q, y - h * lo); p.lineTo(x - w * q, y - h * lo); p.closePath(); };
    if (step > 9) { stems[t.c].rect(x - h * .035, y - h * .16, h * .07, h * .16); cone(.14, .62, 1); cone(.36, .82, .8); cone(.6, 1, .56); } else cone(0, 1, .9);
  }
  flush();
}
