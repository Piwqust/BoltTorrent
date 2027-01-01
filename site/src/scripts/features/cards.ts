// What runs by itself on the page Features: a stretch of the speed chart that is measured, a film that is watched while it comes, a week with slower hours, categories that take what is theirs, and a folder that becomes a link.
import { ic } from '../../app/kit';
import { num, t } from '../../i18n/t';
import { $, $$, Hand, LEMON, Spring, clamp, demo, inside, io, lerp, one, put, sized, soft, still, swap, white } from '../demo';

const scene = (name: string) => document.querySelector<HTMLElement>(`[data-scene="${name}"]`);
const clock = (h: number) => `${Math.floor(h + 1e-6)}:${String(Math.round((h % 1) * 60) % 60).padStart(2, '0')}`;

/** A day of 96 columns, a quarter of an hour each. What is between the two handles is added up, and the torrents under it change places */
function span() {
  demo(scene('span'), (d, card) => {
    const N = 96, box = $('.fx-chart', card), cv = $<HTMLCanvasElement>('canvas', box), cut = $('.fx-cut', box), sum = $('.big b', card), when = $('.fx-when', card), who = $('.fx-who', card), [A, B] = $$<HTMLInputElement>('input', box), hand = new Hand(card); let g: CanvasRenderingContext2D, W = 0, H = 0;
    // who moved how much, in megabytes a second, and when
    const T: [name: string, kind: string, from: number, to: number, speed: number][] = [['Ubuntu 26.04', 'ISO', 9, 24, 3.1], ['Blender open movies', 'MKV', 20, 52, 1.9], ['Maps of Europe', 'ZIP', 38, 61, 3.6], ['Debian 13', 'ISO', 57, 80, 2.7], ['Night sky 8K', 'MP4', 70, 93, 4.2]];
    const rate = T.map(([, , a, b, v], k) => Array.from({ length: N }, (_, i) => (i < a || i >= b ? 0 : v * clamp(.72 + .2 * Math.sin(i * .9 + k * 2) + .14 * Math.sin(i * 2.3 + k)) * Math.min(1, (i - a + 1) / 2, (b - i) / 2)))), all = Array.from({ length: N }, (_, i) => .25 + .12 * Math.sin(i * .7) + rate.reduce((s, r) => s + r[i], 0)), most = Math.max(...all);
    who.innerHTML = T.map(([name, kind]) => `<li><i>${kind}</i><b>${name}</b><span class="fx-got"><i></i></span><em class="num"></em></li>`).join(''); const rows = $$('li', who), a = new Spring(0, 260, 1), b = new Spring(0, 260, 1), lit = Array<number>(N).fill(0); let over = false, last = '';
    const fit = () => { [g, W, H] = sized(cv); last = ''; }; fit(); new ResizeObserver(fit).observe(box);
    const say = () => {
      const from = Math.round(a.x), to = Math.round(b.x), sig = `${from}-${to}`; if (sig === last) return; last = sig; const gb = rate.map((r) => r.slice(from, to).reduce((s, v) => s + v * 900, 0) / 1024), whole = gb.reduce((s, v) => s + v, 0), min = (to - from) * 15;
      put(sum, one(whole)); const long = min < 60 ? t('{m} min', { m: min }) : t('{h} h {m} min', { h: Math.floor(min / 60), m: min % 60 }); put(when, ''); when.textContent = to > from ? t('in {long}, from {a} until {b}', { long, a: clock(from / 4), b: clock(to / 4) }) : ''; A.value = String(from); B.value = String(to); A.setAttribute('aria-valuetext', clock(from / 4)); B.setAttribute('aria-valuetext', clock(to / 4));
      const top = Math.max(...gb, .01), list = gb.map((v, i) => [v, i] as const).sort((p, q) => q[0] - p[0] || p[1] - q[1]); list.forEach(([v, i], k) => { const r = rows[i]; r.style.transform = `translateY(${k * 100}%)`; r.classList.toggle('none', v < .01); ($('.fx-got i', r)).style.transform = `scaleX(${(v / top).toFixed(3)})`; put($('em', r), v < .01 ? t('nothing') : t('{n} GB', { n: num(v, 1) })); });
    };
    const go = (x: number, y: number, now = false) => { x = clamp(x, 0, N); y = clamp(y, 0, N); [a, b].forEach((s, i) => { const v = i ? Math.max(x, y) : Math.min(x, y); if (now) s.set(v); else s.to = v; }); };
    // a hand: press and draw a new stretch, or take an edge, or the whole of it
    let hold: { kind: 'new' | 'a' | 'b' | 'all'; x: number; a: number; b: number } | null = null; const at = (e: PointerEvent) => { const r = box.getBoundingClientRect(); return (e.clientX - r.left) / r.width * N; }, mine = () => { d.taken = true; d.clear(); hand.show(false); };
    const near = (x: number) => { const by = 14 / box.clientWidth * N; return Math.abs(x - a.to) < by ? 'a' : Math.abs(x - b.to) < by ? 'b' : x > a.to && x < b.to && b.to - a.to < N - 1 ? 'all' : 'new'; };
    box.addEventListener('pointerdown', (e) => { if (e.button) return; mine(); const x = at(e); hold = { kind: near(x), x, a: a.to, b: b.to }; box.setPointerCapture(e.pointerId); if (hold.kind === 'new') go(Math.floor(x), Math.ceil(x), true); }); box.addEventListener('pointermove', (e) => { const x = at(e); if (!hold) { box.dataset.on = near(x); return; } const q = Math.round(x - hold.x); if (hold.kind === 'new') go(Math.floor(Math.min(hold.x, x)), Math.ceil(Math.max(hold.x, x)), true); else if (hold.kind === 'a') go(Math.min(Math.round(x), hold.b - 1), hold.b, true); else if (hold.kind === 'b') go(hold.a, Math.max(Math.round(x), hold.a + 1), true); else { const s = clamp(q, -hold.a, N - hold.b); go(hold.a + s, hold.b + s, true); } });
    const end = () => { if (!hold) return; hold = null; d.again(14); }; box.addEventListener('pointerup', end); box.addEventListener('pointercancel', end); A.addEventListener('input', () => { mine(); go(Math.min(+A.value, b.to - 1), b.to); d.again(16); }); B.addEventListener('input', () => { mine(); go(a.to, Math.max(+B.value, a.to + 1)); d.again(16); });
    go(9, 24, true);
    const way = (x: number) => { const r = inside(box, card); return [r.x + x / N * r.w, r.y + r.h * .55] as const; }, drag = (from: number, to: number, s: number) => { const [x, y] = way(from), [x1] = way(to); over = true; hand.hold = true; hand.tap(); hand.at = [x, y]; hand.to(x1, y, s); }; let pulls: 'new' | 'all' | '' = '', p0 = 0, wide = 0;
    return {
      auto() {
        const [x, y] = way(36); hand.at ??= [card.clientWidth * .8, card.clientHeight * .9]; hand.show(true); hand.to(x, y, .9); d.later(1.05, () => { pulls = 'new'; p0 = 36; go(36, 36, true); drag(36, 63, 1.5); }); d.later(2.8, () => { pulls = ''; over = hand.hold = false; hand.press.to = 1; });
        d.later(4.6, () => { const [x1, y1] = way(50); hand.to(x1, y1, .6); }); d.later(5.4, () => { pulls = 'all'; p0 = 50; wide = 27; drag(50, 80, 2.2); }); d.later(7.9, () => { pulls = ''; over = hand.hold = false; hand.press.to = 1; }); d.later(8.8, () => hand.show(false)); d.again(13);
      },
      still() { go(36, 63, true); },
      frame(dt) {
        hand.step(dt); if (over && hand.at) { const r = inside(box, card), x = (hand.at[0] - r.x) / r.w * N; if (pulls === 'new') go(p0, x, true); else if (pulls === 'all') { const s = x - p0; go(36 + s, 36 + s + wide, true); } } a.step(dt); b.step(dt); say();
        const l = a.x / N * 100, r = b.x / N * 100; cut.style.left = `${l}%`; cut.style.width = `${Math.max(0, r - l)}%`; g.clearRect(0, 0, W, H); const w = W / N; for (let i = 0; i < N; i++) { const q = clamp(Math.min(b.x - i, i + 1 - a.x)); lit[i] += (q - lit[i]) * (1 - Math.exp(-dt * 22)); const h = Math.max(4, all[i] / most * (H - 10)), e = lit[i]; g.fillStyle = e > .02 ? `rgba(${lerp(255, 228, e)},${lerp(255, 242, e)},${lerp(255, 26, e)},${lerp(.2, 1, e)})` : white(.2); g.beginPath(); g.roundRect(i * w + w * .14, H - h, w * .72, h, Math.min(4, w * .3)); g.fill(); }
      },
    };
  }, { delay: .5 });
}

/** A paper boat on the sea, and under it the pieces of the film. The boat sails as long as the next piece is there */
function watch() {
  demo(scene('watch'), (d, card) => {
    const N = 110, LONG = 5400, film = $<HTMLCanvasElement>('.fx-film', card), strip = $<HTMLCanvasElement>('.fx-bar canvas', card), range = $<HTMLInputElement>('.fx-bar input', card), time = $('.fx-play .num', card), pp = $('.fx-pp', card), say = $('.say', card), blk = $('.blk', card), hand = new Hand(card); let g: CanvasRenderingContext2D, W = 0, H = 0, s: CanvasRenderingContext2D, SW = 0, SH = 0;
    const fit = () => { [g, W, H] = sized(film); [s, SW, SH] = sized(strip); }; fit(); new ResizeObserver(fit).observe(blk); const have = Array<number>(N).fill(0), glow = Array<number>(N).fill(0); let at = 0, next = 0, got = 0, run = true, busy = false, sea = 0, flash = 0;
    const fresh = () => { have.fill(0); glow.fill(0); at = next = got = 0; for (let i = 0; i < 9; i++) have[i] = 1; next = 9; run = true; blk.classList.remove('stop_'); swap(say, t('What is played next comes first.')); }, jump = (u: number) => { at = clamp(u, 0, .985) * N; next = Math.floor(at); flash = 1; run = true; blk.classList.remove('stop_'); swap(say, t('From here on. The rest comes later.')); };
    range.addEventListener('input', () => { d.taken = true; d.clear(); hand.show(false); jump(+range.value / 100); d.again(15); }); pp.addEventListener('click', () => { d.taken = true; d.clear(); hand.show(false); run = !run; blk.classList.toggle('stop_', !run); d.again(15); });
    const wave = (x: number, k: number) => Math.sin(x * .011 + sea * (1 + k * .4) + k * 2) * (5 + k * 2.5) + Math.sin(x * .023 - sea * .7 + k) * 3;
    const draw = () => {
      g.fillStyle = '#1b2430'; g.fillRect(0, 0, W, H); const y0 = H * .6; g.fillStyle = '#f0d9a8'; g.beginPath(); g.arc(W * .74 - at / N * W * .5, H * .3, H * .1, 0, 7); g.fill(); g.fillStyle = '#ffffff10'; for (let i = 0; i < 4; i++) { const x = ((i * 290 - sea * 9 - at * 6) % (W + 260) + W + 260) % (W + 260) - 130; g.beginPath(); g.roundRect(x, H * (.16 + (i % 3) * .09), 110 + i * 14, 12, 6); g.roundRect(x + 24, H * (.16 + (i % 3) * .09) - 12, 60, 14, 7); g.fill(); }
      const sheet = (k: number, c: string, y: number) => { g.fillStyle = c; g.beginPath(); g.moveTo(0, H); for (let x = 0; x <= W + 8; x += 8) g.lineTo(x, y + wave(x + at * 30 * (1 + k * .5), k)); g.lineTo(W, H); g.fill(); }; sheet(0, '#2b4257', y0); sheet(1, '#33536c', y0 + H * .1);
      const bx = W * .42, by = y0 + H * .17 + wave(bx + at * 60, 2) - 6, tilt = (wave(bx + 30 + at * 60, 2) - wave(bx - 30 + at * 60, 2)) / 60, z = H / 250; g.save(); g.translate(bx, by); g.rotate(Math.atan(tilt) * .9); g.scale(z, z); g.fillStyle = '#f4f4f2'; g.beginPath(); g.moveTo(-52, -8); g.lineTo(52, -8); g.lineTo(32, 20); g.lineTo(-32, 20); g.fill(); g.fillStyle = '#d3d5da'; g.beginPath(); g.moveTo(0, -58); g.lineTo(28, -8); g.lineTo(-28, -8); g.fill(); g.fillStyle = '#fff'; g.beginPath(); g.moveTo(0, -58); g.lineTo(0, -8); g.lineTo(-28, -8); g.fill(); g.fillStyle = LEMON; g.beginPath(); g.moveTo(0, -58); g.lineTo(18, -65); g.lineTo(0, -72); g.fill(); g.restore(); sheet(2, '#3d6480', y0 + H * .2);
      s.clearRect(0, 0, SW, SH); const w = SW / N, mid = SH / 2; for (let i = 0; i < N; i++) { const f = have[i], x = i * w, e = glow[i], h = lerp(10, 22, e); s.fillStyle = f >= 1 ? (i < at ? '#ececee' : `rgba(228,242,26,${.55 + .45 * e})`) : white(.1); s.beginPath(); s.roundRect(x + .7, mid - h / 2, Math.max(1, w - 1.4), h, 2); s.fill(); if (f > 0 && f < 1) { s.fillStyle = LEMON; s.fillRect(x + .7, mid + h / 2 - h * f, Math.max(1, w - 1.4), h * f); } } const x = at * w; s.fillStyle = '#fff'; s.beginPath(); s.roundRect(x - 2, mid - 19 - flash * 3, 4, 38 + flash * 6, 2); s.fill();
    }; fresh();
    return {
      auto() { hand.show(false); fresh(); d.later(4.2, () => { const r = inside(strip, card); hand.at = [r.x + r.w * .9, r.y + 90]; hand.show(true); hand.to(r.x + r.w * .62, r.y + r.h / 2, .9); }); d.later(5.3, () => { hand.tap(); jump(.62); }); d.later(6.2, () => hand.show(false)); d.again(14); },
      still() { for (let i = 62; i < 80; i++) have[i] = 1; at = 64; swap(say, t('From here on. The rest comes later.')); draw(); },
      frame(dt) {
        hand.step(dt); flash = Math.max(0, flash - dt * 2.4); let left = dt * 11; while (left > 0 && got < N) { if (have[next] >= 1) { let k = next, n = 0; while (have[k] >= 1 && n++ < N) k = (k + 1) % N; if (n > N) break; next = k; } const q = Math.min(left, 1 - have[next]); have[next] += q; left -= q; if (have[next] >= .999) { have[next] = 1; glow[next] = 1; } } for (let i = 0; i < N; i++) glow[i] *= Math.exp(-dt * 3.4);
        const here = have[Math.min(N - 1, Math.floor(at))] >= 1; if (busy !== !here) { busy = !here; blk.classList.toggle('busy_', busy); } if (run && here) { sea += dt * 1.4; at = Math.min(N - .5, at + dt * .55); } put(time, clock(at / N * LONG / 60)); if (document.activeElement !== range) range.value = String(at / N * 100); range.setAttribute('aria-valuetext', clock(at / N * LONG / 60)); draw();
      },
    };
  });
}

/** Seven days of 24 hours. The day goes by, and in the marked hours the other limit holds */
function hours() {
  demo(scene('hours'), (d, card) => {
    const grid = $('.fx-week', card), speed = $('.big b', card), say = $('.num.sw', card), lang = document.documentElement.lang, name = new Intl.DateTimeFormat(lang, { weekday: 'short', timeZone: 'UTC' }); const P: Record<string, [from: number, to: number, days: number[]]> = { work: [9, 18, [0, 1, 2, 3, 4]], even: [19, 23, [0, 1, 2, 3, 4, 5, 6]], end: [8, 24, [5, 6]] };
    grid.innerHTML = Array.from({ length: 7 }, (_, i) => `<button type="button" aria-pressed="false"><span>${name.format(Date.UTC(2027, 0, 4 + i))}</span>${'<i></i>'.repeat(24)}</button>`).join(''); const days = $$('button', grid), cells = days.map((b) => $$('i', b)), v = new Spring(12, 60, 1); let now: [number, number, number[]] = P.work, T = 6.5, day = 1, run = false, was = -1, n = 0;
    const paint = (from = 0) => days.forEach((b, i) => { const on = now[2].includes(i); b.setAttribute('aria-pressed', String(on)); cells[i].forEach((c, h) => { c.style.transitionDelay = `${Math.abs(h - from) * 9 + i * 22}ms`; c.classList.toggle('on', on && h >= now[0] && h < now[1]); }); }), set = (k: string) => { d.mark(k); now = [P[k][0], P[k][1], [...P[k][2]]]; day = k === 'end' ? 5 : 1; T = Math.max(0, now[0] - 2.6); was = -1; paint(now[0]); run = true; };
    days.forEach((b, i) => b.addEventListener('click', () => { d.taken = true; d.clear(); d.mark(''); now[2] = now[2].includes(i) ? now[2].filter((x) => x !== i) : [...now[2], i]; paint(now[0]); was = -1; day = i; T = Math.max(0, now[0] - 2); d.again(12); })); paint();
    return {
      rest: 11, auto() { set(['work', 'even', 'end'][n++ % 3]); d.again(8.5); }, go(k) { n = ['work', 'even', 'end'].indexOf(k) + 1; set(k); }, still() { set('work'); T = 11; v.set(2); put(speed, one(2)); swap(say, t('until {time}', { time: '18:00' })); },
      frame(dt) { if (!run) { put(speed, one(v.x)); return; } T += dt * 1.9; if (T >= 24) T = 0; const h = Math.floor(T), slow = now[2].includes(day) && T >= now[0] && T < now[1]; v.to = slow ? 2 : 12; put(speed, one(v.step(dt) + .12 * Math.sin(T * 7))); card.classList.toggle('slow_', slow); const key = day * 24 + h; if (key !== was) { $$('.at_', grid).forEach((c) => c.classList.remove('at_')); cells[day][h].classList.add('at_'); was = key; swap(say, slow ? t('until {time}', { time: clock(now[1]) }) : t('full speed')); } },
    };
  }, { delay: .6 });
}

/** What comes in flies to the category whose word its name has */
function sort() {
  demo(scene('sort'), (d, card) => {
    const blk = $('.blk', card), tile = $('.fx-new', card), box = $('.fx-cats', card); const C: [name: string, word: string, folder: string, limit: string, color: string][] = [[t('Series'), 'S??E??', 'D:\\Series', t('ratio {n}', { n: 2 }), '#b79cff'], ['Linux', 'debian', 'D:\\ISO', t('no limits'), '#6cb2ff'], [t('Podcasts'), 'podcast', 'E:\\Audio', t('{n} MB/s', { n: 2 }), '#7fdba0']], F: [name: string, hit: string, size: string][] = [['Paper.Boats.S02E07.mkv', 'S02E07', '1.4 GB'], ['debian-13-amd64.iso', 'debian', '3.7 GB'], ['night-podcast-112.mp3', 'podcast', '96 MB']];
    box.innerHTML = C.map(([name, word, folder, limit, c]) => `<div class="fx-cat" style="--c:${c}"><i>${ic('folder', 22, true)}</i><span><b>${name}</b><small translate="no">${folder}</small></span><em><code translate="no">${word}</code><small>${limit}</small></em></div>`).join(''); const rows = $$('.fx-cat', box); let n = 0, fly: Animation | undefined;
    const come = (k: number) => {
      fly?.cancel(); rows.forEach((r) => r.classList.remove('took_')); const [name, hit, size] = F[k], i = name.indexOf(hit); tile.innerHTML = `${ic(k === 1 ? 'disc' : k ? 'music' : 'film', 22)}<span>${name.slice(0, i)}<mark>${hit}</mark>${name.slice(i + hit.length)}</span><small>${size}</small>`; tile.className = 'fx-new'; if (still.matches) { rows[k].classList.add('took_'); tile.classList.add('read_'); return; }
      tile.animate([{ translate: '0 -130%' }, { translate: '0 0' }], { duration: 620, easing: 'cubic-bezier(.22,1,.3,1)' }); d.later(.75, () => tile.classList.add('read_')); d.later(1.5, () => { const a = inside(tile, blk), b = inside(rows[k], blk); rows[k].classList.add('near_'); fly = tile.animate([{ transform: 'none', opacity: 1 }, { transform: `translate(0,${(b.y - a.y) * .7}px) scale(.94)`, opacity: 1, offset: .7 }, { transform: `translate(${b.x - a.x - a.w * .36}px,${b.y - a.y + (b.h - a.h) / 2}px) scale(.16)`, opacity: 0 }], { duration: 620, easing: 'cubic-bezier(.5,0,.3,1)', fill: 'forwards' }); d.later(.5, () => { rows[k].classList.remove('near_'); rows[k].classList.add('took_'); }); });
    }; tile.innerHTML = '&nbsp;';
    return { rest: 7, auto() { const k = n++ % 3; d.mark(String(k)); come(k); d.again(4.6); }, go(k) { n = Number(k) + 1; come(Number(k)); }, still() { d.mark('0'); come(0); } };
  }, { delay: .8 });
}

/** The folder stays, its link goes, and then the pieces follow it */
function send() {
  demo(scene('send'), (d, card) => {
    const blk = $('.blk', card), wire = $('.fx-wire', card), cv = $<HTMLCanvasElement>('canvas', wire), link = $('.fx-link', card), text = $('span', link), say = $('.say', card), got = $('.far small', card), [me, far] = $$('.fx-fold', card), LINK = 'magnet:?xt=urn:btih:3f9a…c1'; let g: CanvasRenderingContext2D, W = 0, H = 0, go = 0, run = false, T = 0; const fit = () => { [g, W, H] = sized(cv); }; fit(); new ResizeObserver(fit).observe(blk);
    const all = () => { run = false; go = 0; far.style.setProperty('--q', '0'); blk.className = 'blk fx-duo'; put(got, ''); put(text, ''); link.style.transform = ''; swap(say, t('Drop the folder, press Enter.')); if (!still.matches) me.animate([{ translate: '0 -26px', opacity: 0 }, { translate: '0 0', opacity: 1 }], { duration: 520, easing: 'cubic-bezier(.3,1.4,.5,1)' }); d.later(.8, () => { blk.classList.add('made_'); [...LINK].forEach((_, i) => d.later(.1 + i * .022, () => put(text, LINK.slice(0, i + 1)))); swap(say, t('The link is ready.')); }); d.later(2.5, () => { blk.classList.add('sent_'); swap(say, t('Your friend opens it in any torrent client.')); }); d.later(3.3, () => { blk.classList.add('goes_'); run = true; }); };
    const end = () => { blk.classList.add('done_'); swap(say, t('It is there. Your folder has not moved.')); };
    return {
      rest: 11, auto() { d.mark(''); all(); d.again(12); }, go: all, still() { blk.className = 'blk fx-duo made_ sent_ goes_ done_'; put(text, LINK); far.style.setProperty('--q', '1'); put(got, t('{n} GB', { n: num(2.4, 1) })); swap(say, t('It is there. Your folder has not moved.')); },
      frame(dt) {
        T += dt; if (run && go < 1) { go = Math.min(1, go + dt / 4.6); const q = clamp((go - .1) / .9); far.style.setProperty('--q', q.toFixed(3)); put(got, t('{a} of {b} GB', { a: num(2.4 * q, 1), b: num(2.4, 1) })); if (go >= 1) end(); } g.clearRect(0, 0, W, H); const tall = H > W * 1.4, L = tall ? H : W, mid = (tall ? W : H) * .5 + (tall ? 0 : 26); const dot = (u: number, side: number, s: number, c: string) => { g.fillStyle = c; const a = u * L, b = mid + side; g.beginPath(); g.roundRect((tall ? b : a) - s / 2, (tall ? a : b) - s / 2, s, s, s * .3); g.fill(); };
        for (let i = 0; i <= L / 14; i++) dot(i * 14 / L, 0, 3, white(.13)); if (!run || go >= 1) return; for (let i = 0; i < 9; i++) { const u = (T * .42 + i / 9) % 1, ok = go * 4.6 > u * 2.2 && (1 - go) * 4.6 > (1 - u) * .4; if (!ok) continue; g.globalAlpha = clamp(Math.min(u, 1 - u) * 8); dot(io(u) * .5 + u * .5, Math.sin(i * 2.4) * 13 * soft(1 - Math.abs(u * 2 - 1)), 11, LEMON); g.globalAlpha = 1; }
      },
    };
  }, { delay: .7 });
}
export const runs = () => { span(); watch(); hours(); sort(); send(); };
