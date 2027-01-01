// The large scenes of the first page below the cards: the requests of qBittorrent, the phone and the server, the hours until a version, and the torrents that sleep.
import { num, t } from '../../i18n/t';
import { $, $$, LEMON, Lane, arrive, clamp, demo, inside, loopSeen, one, outQ, put, sized, still, swap, wait, white } from '../demo';

/** Each request is ticked when it comes up, and the votes behind them are added up beside */
export function asks() {
  const li = $$('.wish li'), odo = $('.odo'), votes = li.map((x) => Number(x.dataset.votes)), all = String(votes.reduce((a, b) => a + b, 0)); odo.innerHTML = [...all].map(() => `<i>${[...'0123456789'].map((x) => `<b>${x}</b>`).join('')}</i>`).join(''); odo.setAttribute('aria-label', all); let was = -1;
  const look = () => { let sum = 0; li.forEach((x, i) => { const on = still.matches || x.getBoundingClientRect().top < innerHeight * .66; x.classList.toggle('yes_', on); if (on) sum += votes[i]; }); if (sum === was) return; was = sum; [...String(sum).padStart(all.length, '0')].forEach((x, i) => { (odo.children[i] as HTMLElement).style.transform = `translateY(${-Number(x) * 10}%)`; }); };
  addEventListener('scroll', look, { passive: true }); addEventListener('resize', look); look();
}

const CURSOR = '<i class="cur"></i>';
export function away() {
  demo(document.querySelector('[data-scene="phone"]'), (d, card) => {
    const ph = $('.ph', card), pp = $('.pp', card), st = $('.pc .st', card), lane = new Lane($<HTMLCanvasElement>('.pc canvas', card), $('.pc .big b', card), 7.5, { kind: 'k', rough: .14, pace: .12 }), far = $('.pt .num b', card), tap = $('.tap', card), sig = $('.sig', card), use = $<SVGUseElement>('use', pp), icon = use.getAttribute('href')!.split('#')[0]; let on = true;
    $('.scr .rows', card).innerHTML = [['Ubuntu 26.04', 64], [t('Maps of Europe'), 22], [t('Blender lessons'), 7]].map(([n, p]) => `<div class="pr_"><b>${n}</b><i style="--p:${p}%"></i></div>`).join('');
    const say = () => { swap($('.sw', pp), on ? t('Pause') : t('Resume')); use.setAttribute('href', `${icon}#${on ? 'f-pause' : 'f-play'}`); ph.classList.toggle('hush', !on); }, home = () => { lane.set(on ? 7.5 : 0, on ? 'k' : 'conn'); swap(st, on ? t('{n} download | {n} downloads', { n: 3 }) : t('All of it is paused')); }; say(); home();
    // the press goes over to the computer as a dot
    const send = () => { const box = $('.duo', card), a = inside(pp, box), z = inside($('.pc', card), box); if (still.matches || z.y > a.y + a.h) return; sig.animate([{ translate: `${a.x + a.w - 8}px ${a.y + a.h / 2}px`, scale: .4, opacity: 0 }, { scale: 1, opacity: 1, offset: .2 }, { scale: 1, opacity: 1, offset: .8 }, { translate: `${z.x + 14}px ${z.y + z.h - 30}px`, scale: .4, opacity: 0 }], { duration: 420, easing: 'cubic-bezier(.4,0,.3,1)' }); };
    const press = (ghost: boolean) => { if (ghost) tap.animate([{ opacity: 0, scale: 1.3 }, { opacity: .38, scale: .8, offset: .4 }, { opacity: 0, scale: 1.1 }], { duration: 620, easing: 'ease-out' }); d.later(ghost ? .24 : 0, () => { pp.classList.add('push'); d.later(.14, () => pp.classList.remove('push')); on = !on; say(); send(); d.later(.34, home); }); };
    return { rest: 7, auto() { d.mark(''); press(true); d.again(3.9); }, go() { press(false); }, frame(dt) { lane.step(dt); put(far, $('.pc .big b', card).textContent!); } };
  }, { delay: 1.1 });
  // the two commands, and what the server really says (services/server_mode.rs); it says it in English
  demo(document.querySelector('[data-scene="serv"]'), (d, card) => {
    const pre = $('pre', card), LINES: [typed: boolean, s: string, lag?: number][] = [[true, 'docker compose up -d'], [false, '<em>✔</em> Container bolttorrent  Started', .7], [true, 'docker compose logs bolttorrent'], [false, 'here is one for this run:\n  user name  <b>admin</b>\n  password   <b>kx7m-4tqz-9fhw</b>', .5], [false, 'VPN: <em>the torrents go through vpn</em>', .8]];
    const run = () => { pre.innerHTML = `<span></span>${CURSOR}`; const out = $('span', pre); let at = .5, text = ''; for (const [typed, s, lag = 0] of LINES) { if (typed) { const was = text; for (let i = 1; i <= s.length; i++) d.later(at + i * .042, () => { out.innerHTML = `${was}$ <b>${s.slice(0, i)}</b>`; }); text += `$ <b>${s}</b>\n`; at += s.length * .042 + .25; } else { text += `${s}\n\n`; const now = text; at += lag; d.later(at, () => { out.innerHTML = now; }); at += .35; } } return at; };
    return { rest: 16, auto() { d.mark(''); d.again(run() + 7); }, go() { run(); }, still() { pre.innerHTML = LINES.map(([typed, s]) => (typed ? `$ <b>${s}</b>\n` : `${s}\n\n`)).join(''); } };
  }, { delay: .5 });
}

/** Every request that is in a version now is a dot that falls at its hour. Lemon ones came within a day */
export function race() {
  interface Dot { id: number; h: number; v: string; t: string; k: number; i: number; x: number; y: number; at: number | null }
  const box = $('.race'), cv = $<HTMLCanvasElement>('canvas', box), tip = $('.bubble', box), DONE: [number, number, string, string][] = JSON.parse(box.dataset.done!), half = Number(box.dataset.half), LATE = 48, MARKS: [number, string][] = [[0, t('request')], [12, t('{n} hour | {n} hours', { n: 12 })], [24, t('a day')], [36, t('{n} hour | {n} hours', { n: 36 })], [48, t('two days')]], later = t('later'), halfSays = t('Half of them took less than {n} hours', { n: num(Math.ceil(half)) });
  let g: CanvasRenderingContext2D, W = 0, H = 0, dots: Dot[] = [], r = 4, base = 0, s = -1, hot: Dot | null = null, rest = false, ended = 0, T = 0; const px = (h: number) => h / LATE * (W - 132) + 2, font = getComputedStyle(document.body).fontFamily;
  const fit = () => { [g, W, H] = sized(cv); base = H - 46; const step = W < 700 ? 1 : .5, n = LATE / step, bin = (W - 132) / n, top: Record<number, number> = {}; dots = DONE.map(([id, h, v, title], j) => { const k = h >= LATE ? n + 8 : Math.floor(h / step), i = (top[k] = (top[k] ?? -1) + 1); return { id, h, v, t: title, k, i, x: 0, y: 0, at: dots[j]?.at ?? (rest || still.matches ? -9 : null) }; }); r = Math.min(bin * .43, (base - 64) / (Math.max(...Object.values(top)) + 1) / 2.16); dots.forEach((o) => { o.x = o.k * bin + bin / 2 + 2; o.y = base - 8 - r - o.i * r * 2.16; }); };
  const text = (q: string, x: number, y: number, a = .62, al: CanvasTextAlign = 'center', w = 500) => { g.font = `${w} ${W < 700 ? 13 : 15}px ${font}`; g.fillStyle = white(a); g.textAlign = al; g.fillText(q, x, y); }, side = (q: string, x: number) => { const over = x > W - 260; text(q, x + (over ? -12 : 12), 42, 1, over ? 'right' : 'left', 600); };
  const draw = (dt: number) => {
    T += dt; if (s >= 0 && !rest) { s += dt * (s < 7 ? 11 : s < 12 ? 5.5 : 13); if (s > 54) { rest = true; ended = T; } for (const o of dots) if (o.at === null && (o.h <= s || rest)) o.at = T + (o.i % 7) * .012; } g.clearRect(0, 0, W, H); g.fillStyle = white(.1); g.fillRect(0, base, W, 1.5);
    MARKS.forEach(([h, q], i) => { const x = px(h), y = h === 24 ? 30 : 60; g.fillStyle = white(h === 24 ? .2 : .07); g.fillRect(x - .75, y, 1.5, base - y); if (W > 560 || i % 2 === 0) text(q, i ? x : 0, base + 29, .62, i ? 'center' : 'left'); }); if (W > 700) text(later, dots[dots.length - 1].x, base + 29);
    for (const o of dots) { if (o.at === null) continue; const q = still.matches ? 1 : clamp((T - o.at) / .5); if (q <= 0) continue; const y = o.y - (1 - Math.min(1, q * 1.45) ** 2) * (o.y + 20) - (q > .69 ? Math.sin((q - .69) / .31 * Math.PI) * 7 : 0), day = o.h <= 24, me = hot === o; g.globalAlpha = me ? 1 : hot ? .45 : day ? .95 : .5; g.fillStyle = me ? '#fff' : day ? LEMON : '#c9cad0'; g.beginPath(); g.arc(o.x, y, me ? r * 1.5 : r, 0, 7); g.fill(); } g.globalAlpha = 1;
    if (s >= 0 && !rest && s < LATE && !still.matches) { const x = px(s), n = Math.floor(s); g.fillStyle = white(.55); g.fillRect(x - 1, 30, 2, base - 30); side(`${t('{n} hour | {n} hours', { n })}, ${t('{n} out', { n: dots.filter((o) => o.h <= s).length })}`, x); }
    if (rest || still.matches) { const e = still.matches ? 1 : outQ((T - ended) / .8), x = px(half); g.globalAlpha = e; g.fillStyle = '#fff'; g.fillRect(x - 1, base - (base - 30) * e, 2, (base - 30) * e); side(halfSays, x); g.globalAlpha = 1; }
  };
  fit(); addEventListener('resize', fit); void document.fonts.ready.then(fit); loopSeen(box, draw, '60px'); arrive(box, () => { s = 0; }, .5);
  const near = (e: MouseEvent) => { const b = cv.getBoundingClientRect(), x = e.clientX - b.left, y = e.clientY - b.top; let m = 15 ** 2, o: Dot | null = null; for (const k of dots) { if (k.at === null) continue; const q = (k.x - x) ** 2 + (k.y - y) ** 2; if (q < m) { m = q; o = k; } } return o; };
  cv.addEventListener('pointermove', (e) => { if (!rest && !still.matches) return; const o = near(e); if (o === hot) return; hot = o; cv.style.cursor = o ? 'pointer' : ''; tip.style.opacity = o ? '1' : '0'; if (!o) return; tip.innerHTML = '<b lang="en"></b><span></span>'; put(tip.firstElementChild!, o.t); put(tip.lastElementChild!, `#${o.id}, ${t('after {n} hours, version {v}', { n: one(o.h), v: o.v })}`); tip.style.transform = `translate(${clamp(o.x + 16, 0, W - tip.offsetWidth)}px,${Math.max(0, o.y - tip.offsetHeight - 12)}px)`; });
  cv.addEventListener('pointerleave', () => { hot = null; tip.style.opacity = '0'; }); cv.addEventListener('click', (e) => { const o = near(e); if (o) open(`https://github.com/Piwqust/BoltTorrent/issues/${o.id}`, '_blank', 'noopener'); });
}

/** Every square is a torrent. From eight the picture goes back until a thousand can be seen, and nearly all of them sleep */
export function sleep() {
  interface Sq { i: number; x: number; y: number; s: number; a: number; k: number; up: number; tone: number; wait: number; to: { x?: number; y?: number; s: number; a: number } }
  const box = $('[data-mem]'), MEM: Record<string, number[]> = JSON.parse(box.dataset.mem!), most = Math.max(...Object.values(MEM).flat()), cv = $<HTMLCanvasElement>('.sleep canvas', box), sg = $$('.seg button', box), bars = $$('.bars > div', box); let g: CanvasRenderingContext2D, W = 0, lot = 8, T = 0, next = 0, mine = false;
  const sq: Sq[] = Array.from({ length: 1000 }, (_, i) => ({ i, x: 0, y: 0, s: 0, a: 0, k: 0, up: 0, tone: .1 + .08 * Math.abs(Math.sin(i * 12.9)), wait: 0, to: { s: 0, a: 0 } }));
  const place = (n: number, now = false) => { const c = Math.ceil(Math.sqrt(n)), cell = W / c, rows = Math.ceil(n / c); for (const o of sq) { o.wait = T; if (o.i >= n) { o.to = { a: 0, s: 0 }; continue; } const fresh = o.a < .02, x = (o.i % c + .5) * cell, y = (Math.floor(o.i / c) + .5) * cell + (c - rows) * cell / 2; o.to = { x, y, s: cell * (n < 20 ? .9 : .78), a: 1 }; if (fresh) { o.x = x; o.y = y; o.s = 0; o.wait = T + Math.hypot(o.i % c - c / 2, Math.floor(o.i / c) - rows / 2) / c * .55; } if (now) Object.assign(o, o.to); } }, fit = () => { [g, W] = sized(cv); place(lot, true); }; fit(); addEventListener('resize', fit);
  loopSeen(cv, (dt) => {
    T += dt; if (T > next) { next = T + (lot === 8 ? 1.5 : lot === 100 ? .55 : .16); sq[Math.floor(Math.abs(Math.sin(T * 91.7)) * lot) % lot].up = T + 1.6 + Math.abs(Math.sin(T * 7)) * 1.4; } g.clearRect(0, 0, W, W); const e = still.matches ? 1 : 1 - Math.exp(-dt * 7);
    for (const o of sq) { if (T >= o.wait) { o.s += (o.to.s - o.s) * e; o.a += (o.to.a - o.a) * e; if (o.to.x !== undefined) { o.x += (o.to.x - o.x) * e; o.y += (o.to.y! - o.y) * e; } } if (o.a < .01) continue; o.k += ((o.up > T ? 1 : 0) - o.k) * (1 - Math.exp(-dt * (o.up > T ? 9 : 2.4))); const s = o.s * (1 + o.k * .06); g.beginPath(); g.roundRect(o.x - s / 2, o.y - s / 2, s, s, Math.min(26, s * .26)); g.fillStyle = white(o.tone * o.a); g.fill(); if (o.k > .01) { g.globalAlpha = o.k * o.a; g.fillStyle = LEMON; g.fill(); g.globalAlpha = 1; } }
  });
  const pick = (n: number) => { lot = n; sg.forEach((b) => b.setAttribute('aria-pressed', String(Number(b.dataset.n) === n))); bars.forEach((b, i) => { const v = MEM[n][i]; put($('b', b), t('{n} MB', { n: v })); $('i', b).style.setProperty('--p', `${v / most * 100}%`); }); place(n); };
  sg.forEach((b) => b.addEventListener('click', () => { mine = true; pick(Number(b.dataset.n)); })); pick(still.matches ? 1000 : 8); arrive(cv, async () => { if (still.matches) return; await wait(500); if (!mine) pick(100); await wait(1300); if (!mine) pick(1000); });
}

