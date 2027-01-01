// What BoltTorrent does with a torrent: one picture stands while the steps go by, and the same twenty-four pieces make each of its scenes. They come out of a magnet link, wait in the middle
// of the peers, line up in the order they are asked for, one of them is checked by its fingerprint, and then they go out to others.
import { t } from '../../i18n/t';
import { $, $$, LEMON, Spring, clamp, io, lerp, loopSeen, put, sized, soft, still, swap } from '../demo';
import { dice } from './sim';

const N = 24, FILES = [14, 10], W = 600, H = 560, PEERS = 7, RED = '#ff7a70';
interface Place { x: number; y: number; w: number; h: number; a: number; /** how lemon it is */ k: number }
type P = [number, number];
const starts = [0, FILES[0]], ends = starts.flatMap((f, k) => [f, f + FILES[k] - 1]), all = Array.from({ length: N }, (_, i) => i), rest = (l: number[]) => [...l, ...all.filter((i) => !l.includes(i))];
/** In which order the pieces of two files are asked for */
const ORDERS: Record<string, number[]> = { own: starts.flatMap((f, k) => [f, f + FILES[k] - 1, ...Array.from({ length: FILES[k] - 2 }, (_, i) => f + 1 + i)]), ends: rest(ends), row: all };

export function story(root = $('.ht')) {
  const box = $('.ht-box', root), cv = $<HTMLCanvasElement>('canvas', box), items = $$('.ht-list > li', root), field = $<HTMLInputElement>('.field input', box), sum = $('.ht-sum', box), says = (k: number) => $(`[data-for="${k}"] .ht-say`, box);
  let g: CanvasRenderingContext2D, S = 1, step = 0, T = 0, order = 'own', typed = false, turn = 0, slots: number[] = [0, 2, 4, 5], round = 0; const r = dice(5), line = field.value;
  const keys = ['x', 'y', 'w', 'h', 'a', 'k'] as const, pieces = all.map((i) => Object.fromEntries(keys.map((k) => [k, new Spring(0, 150 - i * 2.5, .86)])) as Record<keyof Place, Spring>);
  const peers = Array.from({ length: PEERS }, () => ({ x: new Spring(300, 130, .8), y: new Spring(280, 130, .8), a: new Spring(0, 130, 1), lit: new Spring(0, 130, 1) })), door = new Spring(0, 160, .7), hex = [Array<number>(64).fill(0), Array<number>(64).fill(0)], shown = [Array<number>(64).fill(0), Array<number>(64).fill(0)], first: string[] = []; let same = true, fly: { from: P; peer: number; i: number; t: number }[] = [], next = 0;

  /* ---- where the pieces stand in each scene, so many seconds after it began ---- */
  const grid = (i: number, cx: number, cy: number, pitch: number, a: number, k: number): Place => ({ x: cx + (i % 6 - 2.5) * pitch, y: cy + (Math.floor(i / 6) - 1.5) * pitch, w: pitch * .8, h: pitch * .8, a, k });
  const scenes: ((i: number, t: number) => Place)[] = [
    (i, t) => { if (t < 1.3) return { x: 92 + i * 18.1, y: 112, w: 5, h: 5, a: 1, k: 1 }; const two = i >= 14, n = two ? i - 14 : i; return { x: 89 + n * 32.4, y: two ? 424 : 284, w: 25, h: 25, a: t > 3.4 ? (two ? .1 : .96) : .22, k: t > 3.4 && !two ? 1 : 0 }; },
    (i) => grid(i, 300, 446, 21, .2, 0),
    (i, t) => grid(i, 134, 270, 27, t > 3 && i < (t - 3) * 3.2 ? .95 : .17, t > 3 && i < (t - 3) * 3.2 ? 1 : 0),
    (i, t) => { const n = ORDERS[order].indexOf(i), h = 232 - n * 8.2, here = n < (t - .5) * 5; return { x: 51 + i * 21 + (i >= 14 ? 16 : 0), y: 306 - h / 2, w: 15, h, a: here ? .96 : .2, k: here ? 1 : 0 }; },
    (i) => ({ x: 64 + i * 20.5, y: 44, w: i === 9 ? 27 : 13, h: i === 9 ? 27 : 13, a: i < 9 ? .5 : i === 9 ? 1 : .12, k: i === 9 ? 1 : 0 }),
    (i) => grid(i, 300, 250, 32, .96, 1),
  ];
  const around: ((j: number, t: number) => [x: number, y: number, a: number])[] = [
    (j) => [300 + (j - 3) * 90, 620, 0], (j, t) => [66 + j * 78, 250, t > [.7, 1.1, 2.2, 2.6, 3.7, 4, 4.3][j] ? 1 : 0], (j) => [[440, 540, 452, 548, 440, 540, 490][j], [92, 130, 206, 246, 322, 366, 436][j], 1],
    (j) => [300 + (j - 3) * 90, 620, 0], (j) => [300 + (j - 3) * 90, 620, 0], (j) => [[72, 96, 72, 528, 504, 528, 300][j], [110, 250, 390, 110, 250, 390, 450][j], 1],
  ];
  const LONG = [7.5, 9, 9, 8, 8.5, 1e9];

  /* ---- a fingerprint: the sixty-four digits of SHA-256 as squares, the larger the digit the lighter ---- */
  async function count(k: number, s: string) { if (!crypto?.subtle) return; const mine = ++turn, d = [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(s)))].map((b) => b.toString(16).padStart(2, '0')).join(''); if (k && mine !== turn) return; hex[k] = [...d].map((c) => parseInt(c, 16)); if (!k) { hex[1] = [...hex[0]]; first[0] = d; } const other = hex[0].filter((v, i) => v !== hex[1][i]).length; same = !other; box.classList.toggle('wrong_', !same); put(sum, same ? t('It matches, and the piece stays.') : t('{n} of the 64 digits are different. The piece is thrown away.', { n: other })); }
  void count(0, line); field.addEventListener('input', () => { typed = true; void count(1, field.value); }); field.addEventListener('focus', () => { typed = true; });
  const type = (s: string) => { if (typed || field.value === s) return; field.value = s; void count(1, s); };
  $$('[data-o]', box).forEach((b) => b.addEventListener('click', () => { order = b.dataset.o!; $$('[data-o]', box).forEach((x) => x.setAttribute('aria-pressed', String(x === b))); T = 0; }));

  /* ---- drawing ---- */
  const sq = (x: number, y: number, w: number, h: number, c: string, a: number, rad = Math.min(w, h) * .26) => { if (a < .01 || w <= 0 || h <= 0) return; g.globalAlpha = a; g.fillStyle = c; g.beginPath(); g.roundRect(x - w / 2, y - h / 2, w, h, rad); g.fill(); };
  const bend = (a: P, b: P, u: number): P => [lerp(a[0], b[0], soft(u)), lerp(a[1], b[1], u)], flat = (a: P, b: P, u: number): P => [lerp(a[0], b[0], u), lerp(a[1], b[1], soft(u))];
  const way = (a: P, b: P, colour: string, alpha: number, how = bend, until = 1) => { if (alpha < .01) return; g.globalAlpha = alpha; g.strokeStyle = colour; g.lineWidth = 2; g.beginPath(); for (let k = 0; k <= 30; k++) { const p = how(a, b, k / 30 * until); if (k) g.lineTo(...p); else g.moveTo(...p); } g.stroke(); };
  const dot = (p: P, c: string, a: number, z = 9) => sq(p[0], p[1], z, z, c, a);
  const node = (j: number) => { const p = peers[j], a = p.a.x; if (a < .01) return; const z = 46 * (.6 + .4 * a); g.globalAlpha = a; g.fillStyle = '#303136'; g.strokeStyle = p.lit.x > .5 ? LEMON : '#ffffff30'; g.lineWidth = p.lit.x > .5 ? 2 : 1; g.beginPath(); g.roundRect(p.x.x - z / 2, p.y.x - z / 2, z, z, 13); g.fill(); g.stroke(); for (let k = 0; k < 9; k++) sq(p.x.x + (k % 3 - 1) * 10, p.y.x + (Math.floor(k / 3) - 1) * 10, 7.5, 7.5, '#fff', a * ((k * 7 + j * 5) % 9 < 5 ? .75 : .14)); };
  const SRC: P[] = [[108, 74], [300, 74], [492, 74]];
  function back() { // what lies behind the pieces
    if (step === 1) { const from = [.25, 1.8, 3.3], who = [[0, 1], [2, 3], [4, 5, 6]]; from.forEach((s0, k) => { const on = clamp((T - s0) * 2.4), ask = (T - s0) / .7; way([300, 404], SRC[k], LEMON, 0, bend); if (on > 0) { const a: P = [SRC[k][0], 96]; who[k].forEach((j) => { way(a, [peers[j].x.x, 226], '#fff', .16 * on, bend, on); const q = clamp((T - s0 - .9) / .8); way([peers[j].x.x, 274], [300 + (j - 3) * 16, 398], LEMON, .34 * clamp(q * 2), bend, soft(q)); if (q >= 1) { const u = (T * .55 + j * .31) % 1; dot(bend([peers[j].x.x, 274], [300 + (j - 3) * 16, 398], u), LEMON, clamp(Math.min(u, 1 - u) * 8), 9); } }); if (ask > 0 && ask < 1) dot(bend([300, 100], SRC[k], 1), LEMON, 0); } $(`.s${k + 1}`, box).classList.toggle('on', on > 0); }); }
    if (step === 2) { const gap = door.x * 42; g.globalAlpha = 1; for (const [y, h] of [[70, 200 - gap], [270 + gap, 200 - gap]]) { g.globalAlpha = .9; g.fillStyle = '#43444b'; g.beginPath(); g.roundRect(312, y, 16, Math.max(0, h), 8); g.fill(); } if (door.x > .5) { g.globalAlpha = clamp(door.x * 2 - 1) * .9; g.fillStyle = LEMON; for (const y of [270 - gap, 270 + gap]) { g.beginPath(); g.roundRect(309, y - 3, 22, 6, 3); g.fill(); } }
      for (let j = 0; j < PEERS; j++) { const a: P = [peers[j].x.x - 24, peers[j].y.x], m: P = [336, 270 + (j - 3) * 7], z: P = [222, 270 + (j - 3) * 9]; if (T < 2.6) { const u = clamp(((T + 9 - j * .23) % 1.5) / 1.1), e = u < .8 ? u / .8 : 1 - (u - .8) * .9; way(a, m, '#fff', .12, flat); dot(flat(a, m, soft(e)), '#b9bac1', clamp(Math.min(u, 1 - u) * 7)); } else { const on = clamp((T - 2.6) * 1.6); way(a, m, LEMON, .28 * on, flat); way(m, z, LEMON, .28 * on, flat); const u = (T * .7 + j * .37) % 1; dot(u < .5 ? flat(a, m, u * 2) : flat(m, z, u * 2 - 1), LEMON, on * clamp(Math.min(u, 1 - u) * 8)); } } }
    if (step === 5) for (let j = 0; j < PEERS; j++) { const p = peers[j], a: P = [300 + clamp(p.x.x - 300, -96, 96), 250 + clamp(p.y.x - 250, -66, 66)]; way(a, [p.x.x, p.y.x], p.lit.x > .5 ? LEMON : '#fff', lerp(.07, .32, p.lit.x), flat); }
  }
  function front(dt: number) {
    if (step === 4) for (const k of [0, 1]) for (let i = 0; i < 64; i++) { shown[k][i] += (hex[k][i] - shown[k][i]) * (1 - Math.exp(-dt * (14 - (i % 8) * .9))); if (still.matches) shown[k][i] = hex[k][i]; const bad = k === 1 && hex[0][i] !== hex[1][i], v = shown[k][i] / 15, q = clamp((T - .1 - (i % 8 + Math.floor(i / 8)) * .03) * 5); sq((k ? 450 : 150) + (i % 8 - 3.5) * 25, 226 + (Math.floor(i / 8) - 3.5) * 25, 20 * q, 20 * q, bad ? RED : k && same ? LEMON : '#fff', .1 + .86 * v, 5); }
    if (step !== 5 || still.matches) return;
    next -= dt; if (next <= 0) { next = .26; const peer = slots[round % 4], i = Math.floor(r() * N); round++; if (peers[peer].lit.x > .6) fly.push({ from: [pieces[i].x.x, pieces[i].y.x], peer, i, t: 0 }); if (round % 14 === 0) { const wait = [...Array(PEERS).keys()].filter((j) => !slots.includes(j)); slots = [...slots.slice(1), wait[Math.floor(r() * wait.length)]]; } }
    for (const f of [...fly]) { f.t += dt / .95; if (f.t >= 1) { fly.splice(fly.indexOf(f), 1); continue; } const e = io(f.t) * .5 + f.t * .5, p = flat(f.from, [peers[f.peer].x.x, peers[f.peer].y.x], e), z = lerp(25, 9, e); sq(p[0], p[1], z + 5, z + 5, '#1f2023', clamp((1 - f.t) * 8)); sq(p[0], p[1], z, z, LEMON, clamp((1 - f.t) * 8)); }
  }
  const go = (k: number) => { step = k; T = 0; fly = []; next = .9; box.dataset.step = String(k); items.forEach((e, i) => e.classList.toggle('on', i === k)); if (k === 4) { $('.ht-sum', box); type(line); } };
  const fit = () => { const [c, w] = sized(cv); g = c; S = w / W; }; fit(); new ResizeObserver(fit).observe(cv);
  loopSeen(box, (dt) => {
    T = still.matches ? 6.4 : T + dt; if (T > LONG[step]) T = 0; const d = Math.min(devicePixelRatio, 2) * S; g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, W, H);
    door.to = T > 2.5 ? 1 : 0; door.step(dt); if (step === 2) swap(says(2), T > 2.6 ? t('The port is open: others can call you') : t('Peers knock, and the router lets nobody in')); if (step === 5) swap(says(5), t('Four upload slots, and they change hands')); if (step === 0) box.classList.toggle('open_', T > 1.4); if (step === 4 && !still.matches) type(T > 2.2 && T < 5.6 ? line.slice(0, -2) + 'x' + line.slice(-1) : line);
    peers.forEach((p, j) => { const [x, y, a] = around[step](j, T); p.x.to = x; p.y.to = y; p.a.to = a; p.lit.to = step === 5 && slots.includes(j) ? 1 : 0; p.x.step(dt); p.y.step(dt); p.a.step(dt); p.lit.step(dt); });
    back(); for (let j = 0; j < PEERS; j++) node(j);
    pieces.forEach((p, i) => { const to = scenes[step](i, T); for (const k of keys) { p[k].to = to[k]; p[k].step(dt); } const k = clamp(p.k.x), a = clamp(p.a.x); sq(p.x.x, p.y.x, p.w.x, p.h.x, '#fff', a * (1 - k)); sq(p.x.x, p.y.x, p.w.x, p.h.x, LEMON, a * k); });
    front(dt); g.globalAlpha = 1;
  }, '0px');
  pieces.forEach((p, i) => { const to = scenes[0](i, 0); for (const k of keys) p[k].set(to[k]); });
  // the step that stands nearest to the line on which one reads is the one the picture shows
  const near = () => { const o = root.getBoundingClientRect(); if (o.bottom < 0 || o.top > innerHeight) return; const at = innerWidth <= 1000 ? box.getBoundingClientRect().bottom + 110 : innerHeight * .5; let k = 0; items.forEach((e, i) => { if (e.getBoundingClientRect().top < at) k = i; }); if (k !== step) go(k); }; addEventListener('scroll', near, { passive: true }); addEventListener('resize', near); near();
}
