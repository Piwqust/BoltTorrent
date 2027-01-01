// The page "VPN": the list of VPNs, the check of the address, the second in which a VPN drops, the week, and the ways that everything on a computer takes.
import { ic } from '../../app/kit';
import { showSeen } from '../../app/part';
import { LONG, lanes, moments } from '../../data/vpn';
import { num, t } from '../../i18n/t';
import { $, $$, Hand, LEMON, Spring, arrive, clamp, demo, inside, lerp, loop, loopSeen, outQ, put, roll, sized, soft, still, swap, white } from '../demo';
import { wipe } from '../util';

const scene = (name: string) => document.querySelector<HTMLElement>(`[data-scene="${name}"]`), AMBER = '#ffbd59';

/** The list "Your VPNs" of the settings. One is pressed, it is looked at, and then it is in use */
export function have() {
  demo(scene('have'), (d, card) => {
    const V: [icon: string, name: string, how: string, ms: number][] = [['app-window', 'Proton VPN', t('adapter {place}', { place: 'ProtonVPN' }), 31], ['network', 'Hiddify', t('proxy {place}', { place: '127.0.0.1:12334' }), 64], ['file-lock', 'nl-ams.conf', t('WireGuard file'), 27]];
    const list = $('.list', card), say = $('.head .sw', card), hand = new Hand(card); let now = -1, n = 0;
    list.innerHTML = V.map(([i, name, how]) => `<div class="vpr"><i class="ti">${ic(i, 22)}<b>${ic('check', 22)}</b><svg class="rg" viewBox="0 0 56 56" fill="none"><rect x="1.5" y="1.5" width="53" height="53" rx="16" pathLength="1" stroke="${LEMON}" stroke-width="3" stroke-linecap="round"/></svg></i><span><b>${name}</b><small class="sw"></small></span><button type="button">${t('Use')}</button></div>`).join(''); const R = $$('.vpr', list), B = R.map((r) => $('button', r)), how = (i: number, s: string) => swap($('small', R[i]), s);
    V.forEach((v, i) => how(i, v[2])); swap(say, t('{n} found', { n: V.length }));
    const use = (i: number) => { if (now >= 0 && now !== i) { const was = now; R[was].className = 'vpr'; how(was, V[was][2]); put(B[was], t('Use')); } now = i; n = i + 1; d.mark(String(i)); R[i].className = 'vpr looks'; put(B[i], t('Looking…')); how(i, t('Does anything come through?')); d.later(1.15, () => { R[i].className = 'vpr used'; put(B[i], t('In use')); how(i, t('The torrents go through it, {ms} ms', { ms: V[i][3] })); }); };
    const push = (i: number) => { B[i].classList.add('push'); d.later(.14, () => { B[i].classList.remove('push'); use(i); }); };
    B.forEach((b, i) => b.addEventListener('click', () => { d.taken = true; d.clear(); hand.show(false); use(i); d.again(10); }));
    return {
      rest: 9, still: () => { R[0].className = 'vpr used'; put(B[0], t('In use')); how(0, t('The torrents go through it, {ms} ms', { ms: 31 })); d.mark('0'); },
      auto() { const i = n % 3, p = inside(B[i], card); hand.at ??= [card.clientWidth * .55, card.clientHeight - 60]; hand.show(true); hand.to(p.x + p.w * .55, p.y + p.h * .6, .9); d.later(1, () => { hand.tap(); push(i); }); d.later(1.7, () => { hand.to(p.x - 70, card.clientHeight - 50, 1); }); d.later(2.3, () => hand.show(false)); d.again(5.4); },
      go(k) { hand.show(false); use(Number(k)); }, frame(dt) { hand.step(dt); },
    };
  }, { delay: .6 });
}

/** Two addresses are laid side by side. The same one twice is no good */
export function same() {
  demo(scene('same'), (d, card) => {
    const blk = $('.blk', card), seen = $('.seen', card), say = $('.verdict .sw', card), OLD = '203.0.113.24', NEW = '185.65.134.12'; let good = false;
    const set = (k: 'ask' | 'good' | 'bad') => { blk.dataset.now = k; swap(say, k === 'ask' ? t('Asking which address peers see…') : k === 'good' ? t('Your address is hidden') : t('The VPN doesn’t hide your address')); }, run = (ok: boolean) => { good = ok; d.mark(ok ? 'good' : 'bad'); set('ask'); d.later(.75, () => roll(seen, ok ? NEW : OLD)); d.later(1.35, () => set(ok ? 'good' : 'bad')); }; set('ask');
    return { rest: 9, auto() { run(!good); d.again(6); }, go(k) { run(k === 'good'); }, still() { put(seen, NEW); set('good'); d.mark('good'); } };
  }, { delay: .9 });
}

/** Eight seconds of a VPN that goes and comes back: a line to drag, four moments to press, and it runs by itself when it is got to */
export function second(root = $('#second')) {
  const range = $<HTMLInputElement>('input[type=range]', root), chart = $('.sec', root), says = $$('.says_', root), list = $$('.moments button', root), calls = $$('.call', root); let stop: (() => void) | undefined, at = 3;
  const show = (s: number) => {
    at = s; chart.style.setProperty('--at', String(s / LONG)); range.value = String(s); lanes.forEach((l, k) => swap(says[k], t(l.say(s)))); calls.forEach((c) => c.classList.toggle('rung', s >= Number(c.dataset.s)));
    let m = -1; moments.forEach((x, k) => { if (s >= x.at - 1e-6) m = k; }); list.forEach((b, k) => b.setAttribute('aria-pressed', String(k === m))); chart.classList.toggle('gone_', m >= 0 && m < 3); range.setAttribute('aria-valuetext', [t('{s} seconds', { s: num(s, 1) }), ...lanes.map((l) => `${t(l.t)}: ${t(l.say(s))}`)].join('. '));
  }, halt = () => { stop?.(); stop = undefined; };
  range.addEventListener('input', () => { halt(); show(+range.value); });
  list.forEach((b, k) => b.addEventListener('click', () => { halt(); const from = at, to = moments[k].at; if (still.matches) return show(to); let q = 0; stop = loop((dt) => { q = Math.min(1, q + dt / .5); show(lerp(from, to, outQ(q))); if (q >= 1) halt(); }); }));
  show(still.matches ? 4.3 : 0); arrive(chart, () => { if (still.matches) return; let s = 0; stop = loop((dt) => { s += dt * (s > 2.2 && s < 3.4 ? .7 : 1.15); show(Math.min(LONG, s)); if (s >= LONG) halt(); }); }, .6);
}

/** The strip of the last seven days, as the program keeps it: there, gone, and nothing where the program was closed */
export function week() {
  demo(scene('week'), (d, card) => {
    const strip = $('.strip', card), tip = $('.tip_', card), days = $('.days', card), lang = document.documentElement.lang, name = new Intl.DateTimeFormat(lang, { weekday: 'short', timeZone: 'UTC' }), long = new Intl.DateTimeFormat(lang, { weekday: 'long', timeZone: 'UTC' }), hm = (h: number) => `${Math.floor(h % 24)}:${String(Math.round((h % 1) * 60)).padStart(2, '0')}`, day = (h: number, f = long) => f.format(Date.UTC(2027, 0, 4) + h * 36e5);
    const P: [from: number, to: number, kind: '' | 'gone' | 'shut'][] = [[0, 2.5, ''], [2.5, 8, 'shut'], [8, 37.2, ''], [37.2, 37.9, 'gone'], [37.9, 74, ''], [74, 81, 'shut'], [81, 99.05, ''], [99.05, 101.6, 'gone'], [101.6, 141.3, ''], [141.3, 141.35, 'gone'], [141.35, 168, '']];
    strip.innerHTML = P.map(([a, b, k], i) => `<i class="${k}" data-i="${i}" style="left:${a / 1.68}%;width:${(b - a) / 1.68}%"></i>`).join(''); days.innerHTML = Array.from({ length: 7 }, (_, i) => `<span>${day(i * 24 + 1, name)}</span>`).join('');
    const E = $$('i', strip), at = (i: number, x?: number) => { E.forEach((e, k) => e.classList.toggle('hot', k === i)); tip.classList.toggle('on', i >= 0); if (i < 0) return; const [a, b, k] = P[i], min = Math.round((b - a) * 60), span = min < 60 ? t('{m} min', { m: min }) : t('{h} h {m} min', { h: Math.floor(min / 60), m: min % 60 });
      tip.innerHTML = `<b>${k === 'gone' ? t('The torrents waited, {span}', { span }) : k ? t('BoltTorrent was closed') : t('The VPN was there')}</b><span>${day(a)}, ${hm(a)}</span>`; const s = inside(strip, $('.blk', card)), w = tip.offsetWidth; tip.style.transform = `translateX(${clamp(s.x + (x ?? (a + b) / 336 * s.w) - w / 2, 12, s.x * 2 + s.w - w - 12)}px)`; };
    strip.addEventListener('pointermove', (e) => { d.taken = true; d.clear(); const b = strip.getBoundingClientRect(), x = e.clientX - b.left, h = x / b.width * 168; let i = P.findIndex(([a, z, k]) => k === 'gone' && h > a - 1.3 && h < z + 1.3); if (i < 0) i = P.findIndex(([a, z]) => h >= a && h <= z); at(i, P[i]?.[2] === 'gone' ? undefined : x); }); strip.addEventListener('pointerleave', () => { at(-1); d.again(3); });
    return { auto() { card.classList.add('grown'); d.later(1.2, () => at(3)); d.later(4, () => at(7)); d.later(6.8, () => at(9)); d.later(9.6, () => at(-1)); d.again(11); }, still() { card.classList.add('grown'); at(7); } };
  }, { delay: .2 });
}

export function tells() {
  demo(scene('tells'), (d, card) => {
    const blk = $('.blk', card), title = $('.tt_ .sw', card), row = $('.tr_ .sw', card); const set = (on: boolean) => { blk.classList.toggle('lost_', !on); swap(title, on ? t('Through {name}', { name: 'Proton VPN' }) : t('Waits for {name}', { name: 'Proton VPN' })); d.later(on ? 0 : .25, () => swap(row, on ? t('{n} MB/s', { n: num(7.5, 1) }) : t('Waits for VPN'))); }; set(true);
    return { auto() { set(false); d.later(4.4, () => set(true)); d.again(7.4); }, still() { set(false); } };
  }, { delay: 1 });
}

/** Where everything on the computer goes. A dot is a packet: lemon ones go through the VPN, and stand before it when it is cut off */
export function ways() {
  demo(scene('ways'), (d, card) => {
    const box = $('.map_', card), cv = $<HTMLCanvasElement>('canvas', box), tun = $('.tun', box), say = $('.say', card), from = $$('.from li', box), KEYS = ['dl', 'sd', 'web', 'rss'] as const; let g: CanvasRenderingContext2D, W = 0, H = 0, T = 0, seeds = false, cut = false, narrow = false;
    type P = [number, number]; interface Line { p: P[]; l: number } const q = { dl: new Spring(1, 70, 1), flow: new Spring(1, 40, 1), out: new Spring(1, 60, 1) }; let L: Record<string, Line> = {}, ends: Record<string, P> = {};
    // a way with two turns is an S between its ends; its length is what the packets need to keep apart
    const way = (a: P, b: P): Line => { const p: P[] = [], n = 60; for (let i = 0; i <= n; i++) { const u = i / n, e = soft(u), x = narrow ? lerp(a[0], b[0], e) : lerp(a[0], b[0], u), y = narrow ? lerp(a[1], b[1], u) : lerp(a[1], b[1], e); p.push([x, y]); } let l = 0; for (let i = 1; i <= n; i++) l += Math.hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]); return { p, l }; };
    const fit = () => { [g, W, H] = sized(cv); narrow = W < 760; const edge = (e: Element, side: 'l' | 'r', k = .5): P => { const b = inside(e, box); return narrow ? [b.x + b.w * k, side === 'r' ? b.y + b.h : b.y] : [side === 'r' ? b.x + b.w : b.x, b.y + b.h * k]; }; const net = $$('.net > div', box); L = {}; from.forEach((e, i) => { const k = KEYS[i]; L[`${k}:vpn`] = way(edge(e, 'r'), edge(tun, 'l', .34 + i * .32)); L[`${k}:own`] = way(edge(e, 'r'), edge(net[1], 'l', .24 + i * .18)); }); L.out1 = way(edge(tun, 'r', .36), edge(net[0], 'l', .36)); L.out2 = way(edge(tun, 'r', .64), edge(net[0], 'l', .64)); ends = { tun: edge(tun, 'l') }; };
    const along = (l: Line, u: number): P => { const k = clamp(u) * 60, i = Math.min(59, Math.floor(k)), e = k - i; return [lerp(l.p[i][0], l.p[i + 1][0], e), lerp(l.p[i][1], l.p[i + 1][1], e)]; };
    const draw = (l: Line, a: number, kind: 'k' | 'plain' | 'wait', shift: number, lag = 0) => { if (a < .02) return; g.globalAlpha = a; g.beginPath(); l.p.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y))); g.lineWidth = 2; g.strokeStyle = kind === 'k' ? '#e4f21a3d' : kind === 'wait' ? '#ffbd593d' : white(.13); g.stroke(); g.fillStyle = kind === 'k' ? LEMON : kind === 'wait' ? AMBER : '#b9bac1'; const gap = 34, off = (shift + lag) % gap; for (let s = off; s < l.l - 4; s += gap) { const [x, y] = along(l, s / l.l), e = clamp(Math.min(s, l.l - s) / 16); g.globalAlpha = a * e; g.beginPath(); g.arc(x, y, 3.6, 0, 7); g.fill(); } g.globalAlpha = 1; };
    const SAY = { all: t('All that a torrent needs goes through the VPN, names of trackers too.'), seeds: t('Downloads go straight, and what you publish goes through the VPN.'), cut: t('Nothing goes around it. The browser has not noticed.') }; let run = 0, run2 = 0;
    const set = (k: string) => { d.mark(k); cut = k === 'cut'; if (k !== 'cut') seeds = k === 'seeds'; q.dl.to = seeds ? 0 : 1; q.flow.to = q.out.to = cut ? 0 : 1; card.classList.toggle('cut_', cut); card.classList.toggle('seeds_', seeds); swap(say, k === 'seeds' ? SAY.seeds : cut ? SAY.cut : SAY.all); swap($('.sw', tun), cut ? t('gone') : t('inside BoltTorrent')); };
    fit(); new ResizeObserver(fit).observe(box); set('all');
    return {
      rest: 14, auto() { set('all'); d.later(4.5, () => set('cut')); d.later(9, () => set('all')); d.later(12.5, () => set('seeds')); d.again(17); }, go: set,
      frame(dt) {
        T += dt; const a = q.dl.step(dt), f = q.flow.step(dt), o = q.out.step(dt); run += dt * 120 * Math.max(0, f); run2 += dt * 120; g.clearRect(0, 0, W, H); const kind = cut ? 'wait' : 'k';
        draw(L['dl:vpn'], a, kind, run); draw(L['dl:own'], 1 - a, 'plain', run2); draw(L['sd:vpn'], 1, kind, run, 15); draw(L['web:own'], 1, 'plain', run2, 8); draw(L['rss:own'], 1, 'plain', run2 * .7, 22); draw(L.out1, clamp(o) * Math.max(.0, a), 'k', run); draw(L.out2, clamp(o), 'k', run, 15);
      },
    };
  }, { delay: .2 });
}

/** The two networks as what they are: one that talks to everybody, and one that has a single way out */
export function nets() {
  for (const cv of $$<HTMLCanvasElement>('[data-net]')) { const own = cv.dataset.net === 'vpn'; let g: CanvasRenderingContext2D, W = 0, H = 0, T = 0; const fit = () => { [g, W, H] = sized(cv); }; fit(); addEventListener('resize', fit); const sq = (x: number, y: number, s: number, c: string) => { g.fillStyle = c; g.beginPath(); g.roundRect(x - s / 2, y - s / 2, s, s, s * .28); g.fill(); };
    loopSeen(cv, (dt) => { T += still.matches ? 0 : dt; g.clearRect(0, 0, W, H); const y0 = H / 2, x0 = 32, n = 7, gate = W * .36; g.lineWidth = 2;
      for (let i = 0; i < n; i++) { const y = H * (i + .7) / (n + .4), x1 = W - 20 - Math.abs(Math.sin(i * 2.3)) * 46, at = (u: number): [number, number] => { if (!own) return [lerp(x0, x1, u), lerp(y0, y, soft(u))]; const k = (gate - x0) / (x1 - x0); return u < k ? [lerp(x0, x1, u), y0] : [lerp(x0, x1, u), lerp(y0, y, soft((u - k) / (1 - k)))]; }; g.beginPath(); for (let k = 0; k <= 40; k++) g.lineTo(...at(k / 40)); g.strokeStyle = own ? '#e4f21a30' : white(.12); g.stroke(); for (let k = 0; k < 2; k++) { const u = (T * .24 + i * .37 + k * .5) % 1, back = !own && (i + k) % 3 === 0; const [x, yy] = at(back ? 1 - u : u); g.globalAlpha = clamp(Math.min(u, 1 - u) * 9); g.fillStyle = own ? LEMON : back ? '#fff' : '#b9bac1'; g.beginPath(); g.arc(x, yy, 3.4, 0, 7); g.fill(); g.globalAlpha = 1; } sq(x1, y, 15, '#55565e'); }
      sq(x0, y0, 34, own ? LEMON : '#d5d6db'); if (own) { g.fillStyle = '#2b2d16'; g.strokeStyle = LEMON; g.beginPath(); g.roundRect(gate - 9, y0 - 26, 18, 52, 9); g.fill(); g.stroke(); } });
  }
}

/** The add dialog with the extra and without: the new one is laid over the old one, which stays until it is covered */
export function adds(fig = $('.up-fig')) {
  for (const i of $$<HTMLInputElement>('[name=up]', fig)) i.addEventListener('change', () => { const to = $(`.up-${i.value}`, fig), old = $(`.up-${i.value === 'on' ? 'off' : 'on'}`, fig); fig.dataset.on = i.value; to.classList.remove('under'); old.classList.add('under'); void wipe(to, { ms: 320, tight: true }).then(() => old.classList.remove('under')); });
  showSeen($('.up-on', fig), '.gt-ways > :nth-child(2)', '0px 0px -35% 0px');
}
