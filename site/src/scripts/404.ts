// The field of the missing page. The piece is carried to its place by hand, or a press sends it there; then light goes through the field from where it went in.
import { sheets } from '../data/site';
import { base } from '../i18n/base';
import { lang, t, to } from '../i18n/t';
import { $, LEMON, Spring, clamp, loopSeen, sized, still } from './demo';

const box = $('.mp-field'), cv = $<HTMLCanvasElement>('canvas', box), piece = $('.mp-piece', box), said = $('#m-said'), ROWS = 9, DIGITS = ['10010 10010 10010 11111 00010 00010 00010', '01110 10001 10001 10001 10001 10001 01110', '10010 10010 10010 11111 00010 00010 00010'].map((d) => d.split(' '));
let g: CanvasRenderingContext2D, W = 0, H = 0, cols = 27, c = 40, hole: [number, number] = [0, 0], T = 0, lit = -1, out = -1, placed = false, held = false, px = -999, py = -999, near = 0, over = false;
const x = new Spring(0, 190, .68), y = new Spring(0, 190, .68), tilt = new Spring(0, 160, .5);
const digit = (i: number, j: number) => { const a = i - (cols - 19) / 2, k = Math.floor(a / 7), q = a - k * 7; return k >= 0 && k < 3 && q < 5 && j > 0 && j < 8 && DIGITS[k][j - 1][q] === '1'; };
const at = (i: number, j: number): [number, number] => [(i + .5) * c, (j + .5) * c], lie = (): [number, number] => [hole[0] * c + c * 2.5, H + Math.max(38, c * .9)];
const rest = (quick = false) => { const [a, b] = placed ? at(...hole) : lie(); x.to = a; y.to = b; tilt.to = placed ? 0 : 11; if (quick) { x.set(a); y.set(b); tilt.set(tilt.to); } };
function fit() { [g, W, H] = sized(cv); cols = innerWidth <= 860 ? 21 : 27; c = W / cols; hole = [(cols - 19) / 2 + 9, 1]; box.style.setProperty('--c', `${c}px`); rest(true); }
function put(on: boolean) { if (on !== placed) { placed = on; piece.setAttribute('aria-pressed', String(on)); piece.setAttribute('aria-label', on ? t('Take the piece out again') : t('Put the missing piece in')); if (on) { lit = T + (still.matches ? -9 : .28); out = -1; } else out = T; said.textContent = on ? t('The field is whole. The page is still missing.') : t('This one fits.'); } rest(); }

piece.addEventListener('click', (e) => { if (!e.detail || still.matches) put(!placed); }); // the keyboard; the pointer is heard below
piece.addEventListener('pointerdown', (e) => {
  if (e.button || still.matches) return; piece.setPointerCapture(e.pointerId); const x0 = e.clientX, y0 = e.clientY, a = x.x, b = y.x; let far = 0; held = true; piece.classList.add('held');
  const go = (v: PointerEvent) => { const p = v.clientX - x0, q = v.clientY - y0; far = Math.max(far, Math.hypot(p, q)); if (far < 5) return; tilt.to = clamp(v.movementX * 1.6, -18, 18); x.set(a + p); y.set(b + q); };
  const end = (v: PointerEvent) => { piece.removeEventListener('pointermove', go); piece.removeEventListener('pointerup', end); piece.removeEventListener('pointercancel', end); held = false; piece.classList.remove('held'); if (v.type === 'pointercancel') return rest(); if (far < 5) return put(!placed); const [hx, hy] = at(...hole); put(Math.hypot(x.x - hx, y.x - hy) < Math.max(c * 1.5, 34)); };
  piece.addEventListener('pointermove', go); piece.addEventListener('pointerup', end); piece.addEventListener('pointercancel', end);
});
box.addEventListener('pointermove', (e) => { const b = cv.getBoundingClientRect(); px = e.clientX - b.left; py = e.clientY - b.top; over = e.pointerType === 'mouse'; }, { passive: true }); box.addEventListener('pointerleave', () => { over = false; });

fit(); new ResizeObserver(fit).observe(cv); piece.style.visibility = 'visible';
loopSeen(box, (dt) => {
  T += dt; x.step(dt); y.step(dt); tilt.step(dt); near += ((over ? 1 : 0) - near) * (1 - Math.exp(-dt * 8)); g.clearRect(0, 0, W, H); const [hx, hy] = at(...hole), pull = placed ? 0 : clamp(1 - Math.hypot(x.x - hx, y.x - hy) / (c * 4)), up = placed || held || still.matches ? 0 : Math.sin(T * 2.2) * 4, w = piece.offsetWidth / 2;
  piece.style.transform = `translate(${(x.x - w).toFixed(1)}px,${(y.x - w + up).toFixed(1)}px) rotate(${tilt.x.toFixed(2)}deg) scale(${held ? 1.12 : 1})`;
  for (let j = 0; j < ROWS; j++) for (let i = 0; i < cols; i++) {
    const [a, b] = at(i, j), d = Math.hypot(i - hole[0], j - hole[1]), mine = digit(i, j), born = still.matches ? 1 : clamp((T - .1 - (i + j) * .018) * 4);
    if (i === hole[0] && j === hole[1]) { if (placed && Math.abs(x.x - a) + Math.abs(y.x - b) < 3) continue; g.globalAlpha = .55 + .45 * pull; g.strokeStyle = LEMON; g.lineWidth = 2; g.setLineDash([c * .14, c * .1]); g.lineDashOffset = still.matches ? 0 : -T * 7; const s = c * (.8 + pull * .1); g.beginPath(); g.roundRect(a - s / 2, b - s / 2, s, s, s * .24); g.stroke(); g.setLineDash([]); continue; }
    // the light is a ring that runs outwards, and the figures stay lit behind it
    const front = (T - lit) * 19 - d, ring = placed ? Math.exp(-((front / 2.1) ** 2)) : 0, on = placed ? clamp(front / 2) : out > 0 ? 1 - clamp(((T - out) * 26 - d) / 2) : 0, hot = near * Math.exp(-(((a - px) ** 2 + (b - py) ** 2) / (c * 1.7) ** 2)), s = c * .84 * born * (1 + ring * .16 + hot * .07), k = clamp(ring * .95 + (mine ? on : 0));
    g.beginPath(); g.roundRect(a - s / 2, b - s / 2, s, s, s * .24); g.globalAlpha = (mine ? .34 : .06) + hot * .16; g.fillStyle = '#fff'; if (k < 1) g.fill(); if (k > .01) { g.globalAlpha = k; g.fillStyle = LEMON; g.fill(); }
  }
  g.globalAlpha = 1;
}, '0px');

/* What was asked for, and the page that sounds most like it */
const from = new URLSearchParams(location.search).get('at'); // the page in English sent the reader here
if (from?.startsWith(`${base}/${lang}/`)) history.replaceState(history.state, '', from);
const read = () => { try { return decodeURI(location.pathname); } catch { return location.pathname; } };
const path = read().slice(0, 80), pairs = (words: string) => { const s = words.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ''); return new Set(Array.from({ length: Math.max(0, s.length - 1) }, (_, i) => s.slice(i, i + 2))); };
const inside = path.slice(base.length), bare = lang !== 'en' && inside.startsWith(`/${lang}/`) ? inside.slice(lang.length + 1) : inside; // /ru/hepl/ asks for /hepl/
if (!/^\/404(\.html)?\/?$/.test(bare)) {
  $('#m-path').textContent = path; $('#m-asked').hidden = false;
  const asked = pairs(bare), score = (words: string) => { const p = pairs(words); let n = 0; for (const x of p) if (asked.has(x)) n++; return (2 * n) / (p.size + asked.size || 1); };
  const best = sheets.filter((s) => s.href !== '/').map((s) => ({ s, n: Math.max(score(s.href), score(t(s.t))) })).sort((p, q) => q.n - p.n)[0];
  if (best.n > 0.5) { const a = $<HTMLAnchorElement>('#m-near a'); a.href = to(best.s.href); a.textContent = t(best.s.t); $('#m-near').hidden = false; }
}
$('#m-find').addEventListener('click', () => $('[data-tool="find"]').click());
