// The cards of "It sorts itself out". Each has one thing to show and one gesture for it.
import { ic } from '../../app/kit';
import { lang, t } from '../../i18n/t';
import { $, $$, Hand, Lane, clamp, demo, inside, one, put, still, swap } from '../demo';

const scene = (name: string) => document.querySelector<HTMLElement>(`[data-scene="${name}"]`);

/** Each square is a gigabyte. The downloads fill them, stand at the last two, and go on when something is thrown out */
function disk() {
  demo(scene('disk'), (d, card) => {
    const SIZES = [13, 10, 11, 7, 12, 7], TONE = [.2, .12, .26, .15, .22, .13], N = 72, MANY = 19, map = $('.map', card), state = $('.state', card), free = $('.top .num b', card); let c: number[] = [], q = 0, run = false, thrown = false, came = 0; // c: 0 free, 1 a file, 2 downloaded
    map.innerHTML = '<i><b></b></i>'.repeat(N); const el = $$('i', map), from = SIZES[0] + SIZES[1], till = from + SIZES[2], words = { run: t('{n} download | {n} downloads', { n: 3 }), low: t('Low disk space, the downloads wait'), done: t('All of it is here') };
    const say = (k: keyof typeof words) => { card.dataset.now = k; swap(state, words[k]); }, left = () => c.filter((x) => !x).length - q;
    const fresh = () => { c = SIZES.flatMap((n) => Array<number>(n).fill(1)); c = [...c, ...Array<number>(N - c.length).fill(0)]; q = came = 0; thrown = false; let g = 0, k = 0; el.forEach((e, i) => { if (i >= k + SIZES[g]) k += SIZES[g++]; e.className = c[i] ? 'f' : ''; e.style.setProperty('--t', String(c[i] ? TONE[g] : 0)); e.style.transitionDelay = `${(i % 12) * 16}ms`; (e.firstElementChild as HTMLElement).style.transform = ''; }); run = true; say('run'); };
    const clear = () => { if (thrown) return; thrown = true; for (let k = from; k < till; k++) d.later((k - from) * .045, () => { const e = el[k]; e.style.transitionDelay = '0ms'; e.animate([{ scale: 1 }, { scale: 1.18, offset: .3 }, { scale: .2, opacity: 0 }], { duration: still.matches ? 1 : 340, easing: 'ease-in' }).onfinish = () => { e.className = ''; c[k] = 0; }; }); d.later(.95, () => { run = true; say('run'); }); };
    fresh(); run = false;
    return {
      rest: 13, auto() { d.mark('fill'); fresh(); d.later(7.4, () => { d.mark('free'); clear(); }); d.again(15); },
      go(k) { if (k === 'fill') return fresh(); if (left() > 2.05 && !thrown) { run = false; q = 0; for (let i = c.indexOf(0); i >= 0 && left() > 2; i = c.indexOf(0)) { c[i] = 2; el[i].className = 'd'; } say('low'); } clear(); },
      frame(dt) {
        if (run) { const k = c.indexOf(0), full = came >= MANY; if (full || left() <= 2.0001) { run = false; q = 0; say(full ? 'done' : 'low'); } else { const e = el[k], b = e.firstElementChild as HTMLElement; q += dt / .42; e.className = 'd cur_'; e.style.transitionDelay = '0ms'; b.style.transform = `scaleY(${clamp(q).toFixed(3)})`; if (q >= 1) { q = 0; c[k] = 2; came++; e.className = 'd'; b.style.transform = ''; } } }
        put(free, one(left()));
      },
    };
  });
}

function slow() {
  demo(scene('slow'), (d, card) => {
    const time = (h: number, m: number) => t('{time} left', { time: h ? t('{h} h {m} min', { h, m }) : t('{m} min', { m }) });
    const WHY: Record<string, [icon: string, why: string, act: string, speed: number, left: string]> = { quiet: ['feather', t('Quiet mode is on: {k} for all downloads together.', { k: t('{n} MB/s', { n: 1 }) }), t('Full speed'), 1, time(1, 13)], queue: ['hourglass', t('Waiting in the queue, {n} before it.', { n: 2 }), t('Force start'), 0, t('waits')], limit: ['gauge', t('Held by its own limit: {k}.', { k: t('{n} MB/s', { n: 2 }) }), t('Change'), 2, time(0, 37)] };
    const KEYS = Object.keys(WHY), why = $('.why', card), btn = $('button', why), lane = new Lane($<HTMLCanvasElement>('canvas', card), $('.big b', card), 1, { full: 13, rough: .12, pace: .11 }), left = $('.left', card); let n = 0;
    const show = (k: string) => { const [icon, s, b, v, l] = WHY[k]; $('.i', why).outerHTML = ic(icon, 20); put($('span', why), s); put(btn, b); why.classList.add('on'); btn.tabIndex = 0; lane.set(v, v ? 'plain' : 'conn'); put(left, l); };
    const fix = () => { why.classList.remove('on'); btn.tabIndex = -1; lane.set(11.8, 'k'); put(left, time(0, 6)); }, push = () => { btn.classList.add('push'); d.later(.17, () => { btn.classList.remove('push'); fix(); }); };
    btn.addEventListener('click', () => { d.taken = true; d.clear(); push(); d.again(9); }); show('quiet');
    return { auto() { const k = KEYS[n++ % 3]; d.mark(k); show(k); d.later(3.1, push); d.again(7.6); }, go(k) { n = KEYS.indexOf(k) + 1; show(k); }, frame(dt) { lane.step(dt); } };
  }, { delay: 1.4 });
}

/** One name is corrected by hand, and the others change the same way: what is taken out closes up, piece by piece */
function names() {
  demo(scene('names'), (d, card) => {
    const list = $('.list', card), say = $('.say', card), hand = new Hand(card), dot = '<i class="sep"><b>.</b></i>', cutOut = ['.1080p', '.WEB', '.x264-GRP'].map((x) => `<i class="x">${x}</i>`).join('');
    list.innerHTML = ['06', '07', '08', '09', '09'].map((e, i) => `<div class="row">${ic(i === 4 ? 'type' : 'film', 20)}<span class="nm_"><span>Paper</span>${dot}<span>Boats</span>${dot}<span>S02E${e}</span>${cutOut}<span>${i === 4 ? '.en.srt' : '.mkv'}</span></span><i class="ok_">${ic('check', 20)}</i></div>`).join('');
    const R = $$('.row', list), cut = (r: HTMLElement) => $$('.x', r), size = () => R.forEach((r) => cut(r).forEach((x) => { x.style.transition = 'none'; x.style.width = 'auto'; x.dataset.w = String(x.getBoundingClientRect().width); x.style.width = r.classList.contains('done') ? '0' : `${x.dataset.w}px`; void x.offsetWidth; x.style.transition = ''; }));
    size(); void document.fonts.ready.then(size); addEventListener('resize', size); let fixed = false, sweep = false; const said = [t('This is what the files are called in the torrent.'), t('Correct this name, and the others change the same way.'), t('Done: five files, subtitles too.')];
    const clean = (r: HTMLElement, lag = 0) => { r.classList.add('done'); const xs = cut(r); xs.forEach((x, i) => { x.style.transitionDelay = `${lag + (xs.length - 1 - i) * 70}ms`; x.style.width = '0'; }); $$('.sep', r).forEach((s, i) => { s.style.transitionDelay = `${lag + 160 + i * 60}ms`; }); }, back = (r: HTMLElement, lag = 0) => { r.classList.remove('done'); cut(r).forEach((x, i) => { x.classList.remove('sel'); x.style.transitionDelay = `${lag + i * 50}ms`; x.style.width = `${x.dataset.w}px`; }); $$('.sep', r).forEach((s) => { s.style.transitionDelay = `${lag}ms`; }); };
    const rest = () => R.slice(1).forEach((r, i) => clean(r, i * 130)), undo = () => { fixed = false; list.classList.remove('edit'); R.forEach((r, i) => back(r, i * 70)); swap(say, said[0]); }, first = () => { cut(R[0]).forEach((x) => x.classList.add('sel')); list.classList.add('edit'); swap(say, said[1]); }, fix = () => { fixed = true; clean(R[0]); }; undo();
    return {
      rest: 12,
      auto() {
        d.mark(''); undo(); hand.show(false); const home = inside(list, card); hand.at = [card.clientWidth * .74, home.y + 190]; const at = () => { const a = inside(cut(R[0])[0], card), b = inside(cut(R[0])[2], card); return [a.x + 2, b.x + b.w, a.y + a.h * .5]; };
        d.later(.8, () => { const [x, , y] = at(); hand.show(true); hand.to(x, y, .9); }); d.later(1.85, () => { const [, x, y] = at(); list.classList.add('edit'); swap(say, said[1]); hand.hold = true; hand.tap(); hand.to(x, y, .8); sweep = true; }); d.later(2.75, () => { hand.hold = false; hand.press.to = 1; sweep = false; });
        d.later(3.15, () => { d.mark('fix'); fix(); hand.to(card.clientWidth * .74, home.y + 250, 1); }); d.later(3.9, () => hand.show(false)); d.later(4.35, () => { list.classList.remove('edit'); rest(); }); d.later(5.3, () => swap(say, said[2])); d.later(10.2, () => { d.mark('undo'); undo(); }); d.again(13.4);
      },
      go(k) { hand.show(false); sweep = false; if (k === 'undo') return undo(); const was = fixed; if (was) undo(); d.later(was ? .5 : .1, () => { first(); d.later(.55, fix); d.later(1.5, () => { list.classList.remove('edit'); rest(); }); d.later(2.4, () => swap(say, said[2])); }); },
      still() { fix(); rest(); swap(say, said[2]); },
      frame(dt) { hand.step(dt); if (sweep && hand.at) for (const x of cut(R[0])) { const b = inside(x, card); if (hand.at[0] > b.x + b.w * .45) x.classList.add('sel'); } },
    };
  }, { delay: .9 });
}

/** What was removed comes back, also by the real Ctrl+Z */
function undo() {
  demo(scene('undo'), (d, card) => {
    const list = $('.list', card), rows: [string, string, string][] = [['ISO', 'Ubuntu 26.04', '5.9 GB'], ['MP4', t('Holiday film'), '18 GB'], ['ZIP', t('Maps of Europe'), '3.9 GB']]; let out = false, left = 600;
    list.innerHTML = `${rows.map(([kind, n, s], i) => `<div class="tr" style="--y:${i}"><i>${kind}</i><span><b>${n}</b><small>${s.replace(/([\d.]+) GB/, (_, v) => t('{n} GB', { n: Number(v) }))}</small></span></div>`).join('')}<div class="note_"><svg width="34" height="34" viewBox="0 0 34 34" fill="none"><circle cx="17" cy="17" r="14.5"/><circle class="go_" cx="17" cy="17" r="14.5" pathLength="1" transform="rotate(-90 17 17)"/></svg><span><b>${t('Removed')}</b><small></small></span><button type="button" tabindex="-1">${t('Bring back')}</button></div>`;
    const it = $$('.tr', list), note = $('.note_ button', list), say = $('.note_ small', list), ring = $<SVGElement>('.go_', list), press = (k: string) => $$(`[data-go=${k}]`, card).forEach((b) => { b.classList.add('push'); d.later(.2, () => b.classList.remove('push')); });
    const cut = () => { if (out) return; press('cut'); it[1].classList.add('pick'); d.later(.3, () => { out = true; left = 600; note.tabIndex = 0; list.classList.add('out'); it[2].style.setProperty('--y', '1'); }); }, back = () => { if (!out) return; press('back'); d.later(.14, () => { out = false; note.tabIndex = -1; list.classList.remove('out'); it[2].style.setProperty('--y', '2'); d.later(.6, () => it[1].classList.remove('pick')); }); };
    const mine = () => { d.taken = true; d.clear(); back(); d.again(9); }; note.addEventListener('click', mine); addEventListener('keydown', (e) => { if (!out || !d.seen || !(e.ctrlKey || e.metaKey) || e.code !== 'KeyZ' || (e.target as Element).closest('input, textarea')) return; e.preventDefault(); mine(); });
    return { auto() { d.mark(''); cut(); d.later(3.6, back); d.again(7.4); }, go(k) { d.mark(''); if (k !== 'cut') return back(); if (out) { list.classList.remove('out'); out = false; it[2].style.setProperty('--y', '2'); } d.later(.05, cut); }, frame(dt) { if (!out) return; left = Math.max(0, left - dt); put(say, t('{time} left', { time: `${Math.floor(left / 60)}:${String(Math.floor(left % 60)).padStart(2, '0')}` })); ring.style.strokeDashoffset = (1 - left / 600).toFixed(4); } };
  }, { delay: .5 });
}

/** The days go by, and each Friday the next episode is there */
function rss() {
  demo(scene('rss'), (d, card) => {
    const eps = $('.eps', card), week = $('.week', card), date = $('.date', card), HAVE = 5, ALL = 10, tag = document.documentElement.lang, name = new Intl.DateTimeFormat(tag, { weekday: 'short', timeZone: 'UTC' }), day_ = new Intl.DateTimeFormat(tag === 'en' ? 'en-GB' : tag, { day: 'numeric', month: 'long', timeZone: 'UTC' }); let day = 4, got = HAVE, more = 0, fast = .2;
    eps.innerHTML = Array.from({ length: ALL }, (_, i) => `<i><b></b><span>${i + 1}</span>${ic('check', 20)}</i>`).join(''); week.insertAdjacentHTML('beforeend', Array.from({ length: 7 }, (_, i) => `<span>${name.format(Date.UTC(2027, 0, 4 + i))}</span>`).join(''));
    const draw = () => { $$('i', eps).forEach((e, i) => { e.className = i < got ? 'got' : i === got ? 'next' : ''; }); swap(date, day_.format(Date.UTC(2027, 0, 1 + (got - HAVE) * 7))); }, mark = () => { $(':scope > i', week).style.transform = `translateX(${day * 100}%)`; $$('span', week).forEach((s, i) => s.classList.toggle('on', i === day)); }, fresh = () => { got = HAVE; day = 4; draw(); mark(); }; fresh();
    const step = () => { day = (day + 1) % 7; mark(); if (day !== 4) { d.later(fast, step); return; } got++; draw(); if (got < ALL && more > 1) { more--; d.later(fast * 4.5, step); } }, run = (n: number, f: number) => { if (got >= ALL) fresh(); fast = f; more = Math.min(n, ALL - got); d.later(.3, step); };
    return { auto() { fresh(); d.mark(''); d.later(.6, () => run(5, .2)); d.again(16); }, go(k) { run(k === 'all' ? 9 : 1, k === 'all' ? .07 : .16); }, still() { got = 8; draw(); } };
  }, { delay: 1 });
}

/** The palette of commands, asked in one's own words. What is found is what the program finds (views/palette, settings/sayings.rs) */
function find() {
  demo(scene('find'), (d, card) => {
    const where = (page: string) => `${t('Settings')} → ${page}`, COMMON: [string, string, string][] = [['plus', t('Add torrent or link…'), 'Ctrl+O'], ['telescope', t('Find torrents…'), 'Ctrl+K'], ['feather', t('Turn on Quiet mode'), 'Ctrl+Shift+Q']];
    const ASK: [string, [string, string, string][]][] = [[t('at night'), [['clock', t('Schedule'), where(t('Speed'))]]], [t('pasue'), [['pause', t('Pause'), t('Space')], ['pause', t('Pause all'), 'Ctrl+Alt+P'], ['circle-pause', t('Pause the session'), t('Command')]]], [t('disk space'), [['hard-drive', t('Free up space…'), t('Command')], ['folder', t('Minimum free space'), where(t('Downloads'))]]]];
    const line = $('.ask span', card), ask = $('.ask', card), list = $('.list', card); let n = 0; const show = (l: [string, string, string][]) => { list.innerHTML = l.map(([i, a, b], k) => `<div class="${k ? '' : 'at'}" style="animation-delay:${k * 60}ms">${ic(i, 20)}<span>${a}<small>${b}</small></span></div>`).join(''); }, clear = () => { put(line, ''); ask.classList.add('none'); show(COMMON); };
    $$('[data-go]', card).forEach((b, i) => put(b, ASK[i][0])); const type = (k: number) => { const [s, l] = ASK[k]; clear(); [...s].forEach((_, i) => d.later(.5 + i * (lang === 'zh' ? .2 : .075), () => { ask.classList.remove('none'); put(line, [...s].slice(0, i + 1).join('')); if (i === Math.min([...s].length - 1, 4)) show(l); })); }; clear();
    return { rest: 7, auto() { const k = n++ % 3; d.mark(String(k)); type(k); d.again(5.2); }, go(k) { n = Number(k) + 1; type(Number(k)); }, still() { ask.classList.remove('none'); put(line, ASK[0][0]); show(ASK[0][1]); } };
  }, { delay: 1.5 });
}
export const cards = () => { disk(); slow(); names(); undo(); rss(); find(); };
