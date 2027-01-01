// Every version is a column of squares, each square a change. They fall into place, the newest version last; then one after the other tells what it is, until the visitor points at one.
import { $, $$, clamp, lerp, loopSeen, sized, still } from '../demo';

export interface Change { li: HTMLElement; fixed: boolean; group: string; text: string }
interface Square { i: number; k: number; x: number; y: number; born: number; fall: number; lit: number; up: number; c: Change }
const LINE = 4;
/** `say` hears which change is pointed at, `open` which is pressed */
export function rain(sky: HTMLElement, cols: Change[][], { say, open }: { say: (i: number, k: number) => void; open: (i: number, k: number) => void }) {
  const cv = $<HTMLCanvasElement>('canvas', sky), labels = $$('.rl-axis a', sky), last = cols.length - 1, rows = Math.ceil(Math.max(...cols.map((c) => c.length)) / LINE), stone = matchMedia('(hover: hover)');
  let g: CanvasRenderingContext2D, W = 0, H = 0, P = 16, T = still.matches ? 99 : 0, began = still.matches, at: Square | null = null, taken = false, next = 0, turn = 0, from = last;
  const S: Square[] = cols.flatMap((col, i) => [...col.filter((c) => c.fixed), ...col.filter((c) => !c.fixed)].map((c, n) => ({ i, k: col.indexOf(c), x: 0, y: 0, born: i < last ? i * .06 + n / Math.max(24, col.length) * .6 : last * .06 + .55 + n * .045, fall: 0, lit: 0, up: 0, c })));
  const end = Math.max(...S.map((s) => s.born)) + .75;
  const fit = () => {
    W = cv.clientWidth; const pitch = W / cols.length; P = Math.min(pitch / (LINE + .55), 21); cv.style.height = `${Math.ceil(rows * P + P * 2.4)}px`; [g, W, H] = sized(cv); const n = cols.map(() => 0);
    for (const s of S) { const q = n[s.i]++; s.x = (s.i + .5) * pitch + (q % LINE - (LINE - 1) / 2) * P; s.y = H - P / 2 - 1 - Math.floor(q / LINE) * P; }
  };
  const label = (i: number) => labels.forEach((l, n) => l.classList.toggle('at_', n === i));
  const point = (s: Square | null, mine = false) => { if (s === at) return; at = s; taken = mine; if (s) { label(s.i); say(s.i, s.k); } else label(-1); };
  /* by itself it goes back and forth between the newest version and those before it, and takes what can be said in a line */
  const short = S.filter((s) => !s.c.fixed && s.c.text.length < 150), fresh = short.filter((s) => s.i === last), older = short.filter((s) => s.i < last);
  const walk = () => { const l = turn % 3 === 0 && fresh.length ? fresh : older.length ? older : fresh; if (l.length) point(l[(turn * 37 + 5) % l.length]); turn++; };
  const hit = (e: PointerEvent | MouseEvent) => { const r = cv.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top; let best: Square | null = null, d = (P * 1.5) ** 2; for (const s of S) { const q = (s.x - x) ** 2 + (s.y - y) ** 2; if (q < d) { d = q; best = s; } } return best; };
  cv.addEventListener('pointermove', (e) => { if (T < end || !stone.matches) return; const s = hit(e); cv.style.cursor = s ? 'pointer' : ''; if (s) { point(s, true); next = T + 9; } }); cv.addEventListener('pointerleave', () => { if (taken) next = T + 2.5; });
  // a finger first asks what a square is, and opens it with a second touch
  cv.addEventListener('click', (e) => { const s = hit(e); if (!s) return; if (stone.matches || (s === at && taken)) open(s.i, s.k); else { point(s, true); next = T + 12; } });
  fit(); new ResizeObserver(fit).observe(sky); document.fonts.ready.then(fit);
  const mix = (a: number, b: number, q: number) => Math.round(lerp(a, b, q)), box = (x: number, y: number, s: number) => { g.beginPath(); g.roundRect(x - s / 2, y - s / 2, s, s, s * .27); };
  const paint = (s: Square, size: number, y = s.y + s.fall) => { const q = s.lit, a = s.c.fixed ? lerp(.15, .5, q) : lerp(.4, 1, q); g.fillStyle = `rgba(${mix(226, 228, q)},${mix(228, 242, q)},${mix(236, 26, q)},${a})`; box(s.x, y, size); g.fill(); };
  loopSeen(sky, (dt) => {
    if (!began) return; if (!still.matches) T += dt; if (!still.matches && T > end && T > next) { walk(); next = T + (turn === 1 ? 4.5 : 3.8); } else if (still.matches && !at) point(fresh[0] ?? S[S.length - 1]);
    g.clearRect(0, 0, W, H); const e = 1 - Math.exp(-dt * 9), cool = 1 - Math.exp(-dt * 2.6);
    for (const s of S) {
      const age = T - s.born; if (age < 0) continue; const far = s.y + P, d = .26 + .3 * far / H, here = age >= d, own = s.i >= from;
      // it falls like a thing, and springs back a little when it lands
      s.fall = here ? -Math.abs(Math.sin((age - d) * 17)) * 5 * Math.exp(-(age - d) * 8) : -far * (1 - (age / d) ** 2);
      if (!here) s.lit = 1; else s.lit += ((own ? 1 : 0) - s.lit) * (still.matches ? 1 : cool); s.up += ((s === at ? 1 : 0) - s.up) * (still.matches ? 1 : e); if (s.up < .02) paint(s, P - 2.6);
    }
    for (const s of S) if (s.up >= .02 && T > s.born) { const size = P * (.84 + .95 * s.up), y = Math.min(s.y + s.fall, H - size / 2 - 1); g.fillStyle = '#17181b'; box(s.x, y, size + 7 * s.up); g.fill(); paint(s, size, y); if (s === at) { g.fillStyle = `rgba(255,255,255,${s.up})`; box(s.x, y, size); g.fill(); } }
  });
  const gone = new IntersectionObserver((r) => { if (r.some((x) => x.isIntersecting)) { gone.disconnect(); setTimeout(() => { began = true; }, 250); } }, { threshold: .15 }); gone.observe(sky);
  return { /** Lights everything from this version on */ light(i: number) { from = clamp(i, 0, last + 1); }, hold(i: number) { if (T < end) return; const s = S.filter((x) => x.i === i && !x.c.fixed)[0] ?? S.find((x) => x.i === i); if (s) { point(s, true); next = T + 9; } } };
}
