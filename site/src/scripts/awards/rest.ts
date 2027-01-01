// The wood that grows with the copies, the line in the status bar that tells of a new award, and the history that is gone through once.
import { paintForest } from '../../draw/forest';
import { num, t, w } from '../../i18n/t';
import { $, $$, Hand, clamp, demo, inside, io, loop, sized, still, swap, demoNow } from '../demo';
import { onScreen } from '../util';
import { Player } from './player';

const RANKS: [string, number][] = [[w('Sprout'), 1], [w('Tree'), 10], [w('Grove'), 100], [w('Forest'), 1000], [w('Taiga'), 10000]];
/** From 1 to 10,000 copies: the slider counts in hundredths of a power of ten */
export function grow(card: HTMLElement) {
  const cv = $<HTMLCanvasElement>('canvas', card), range = $<HTMLInputElement>('input', card), figure = $('.gr-n', card), rank = $('.gr-rank', card), buttons = $$('.gr-ranks button', card); let g: CanvasRenderingContext2D, W = 0, H = 0, v = 0, seen = false, stop: (() => void) | undefined;
  const show = (x: number, whole = true) => { v = clamp(x, 0, 400); const real = 10 ** (v / 100), n = Math.max(1, Math.round(real)), at = RANKS.findLastIndex((r) => n >= r[1]); figure.textContent = num(n); card.classList.toggle('many_', n > 24); swap(rank, t(RANKS[at][0])); buttons.forEach((b, i) => { b.classList.toggle('got_', i <= at); b.setAttribute('aria-pressed', String(i === at)); }); range.value = String(Math.round(v)); card.style.setProperty('--v', String(v / 400)); range.setAttribute('aria-valuetext', `${t('{n} copy | {n} copies', { n })}, ${t(RANKS[at][0])}`); if (seen && W) paintForest(g, whole ? n : real, W, H); };
  const halt = () => { stop?.(); stop = undefined; }, glide = (to: number, s: number) => { halt(); if (still.matches) return show(to); const from = v; let q = 0; stop = loop((dt) => { q = Math.min(1, q + dt / s); show(from + (to - from) * io(q), q === 1); if (q >= 1) halt(); }); };
  const fit = () => { [g, W, H] = sized(cv); show(v); }; fit(); new ResizeObserver(fit).observe(cv); onScreen(cv, (on) => { seen = on; if (on) show(v); else halt(); }, '150px');
  const d = demoNow(card, (d) => ({ rest: 12, auto() { glide(0, .9); [1, 2, 3, 4].forEach((k) => d.later(k * 2.3 - .6, () => glide(k * 100, 1.5))); d.again(15); }, go(k) { glide(Number(k) * 100, .3 + Math.abs(Number(k) * 100 - v) / 220); }, still() { show(300); } }), { delay: .8 })!;
  range.addEventListener('input', () => { halt(); d.taken = true; d.clear(); show(+range.value); d.again(12); });
}

/** A new award is a line for a moment, then a cup that waits until it is looked at */
export function news() {
  demo($('[data-scene="news"]'), (d, card) => {
    const blk = $('.blk', card), hand = new Hand(card), film = new Player(), cup = $('.nw-cup', card), say = $('.say', card); const set = (s: string, words: string) => { blk.dataset.s = s; swap(say, words); if (s === 'open') void film.play($('.nw-card .film', card), 'up_1t', true); else film.stop(); };
    const earn = () => { hand.show(false); d.mark('earn'); set('line', t('Five seconds in the status bar, and nothing over the window.')); d.later(3.4, () => set('cup', t('Then a small cup, until you have looked.'))); };
    const look = () => { d.mark('look'); if (blk.dataset.s !== 'cup') set('cup', t('Then a small cup, until you have looked.')); const p = inside(cup, card); hand.at ??= [card.clientWidth * .5, card.clientHeight * .5]; hand.show(true); hand.to(p.x + p.w * .5, p.y + p.h * .5, .8); d.later(.85, () => set('open', t('Point at it, and the trophy comes to life.'))); };
    set('none', t('Something is being given away.')); cup.addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse' && blk.dataset.s === 'cup') { d.taken = true; d.clear(); hand.show(false); set('open', t('Point at it, and the trophy comes to life.')); d.again(6); } });
    return { rest: 10, auto() { set('none', t('Something is being given away.')); d.later(1, earn); d.later(6.6, look); d.later(11.6, () => hand.show(false)); d.again(12.4); }, go(k) { if (k === 'earn') earn(); else look(); }, frame: (dt) => hand.step(dt), still() { set('open', t('Point at it, and the trophy comes to life.')); } };
  }, { delay: .4 });
}
/** The history that is there already is read from the first day, and what it has earned comes up where it was earned */
export function history_() {
  demo($('[data-scene="past"]'), (d, card) => {
    const blk = $('.blk', card), say = $('.say', card), line = $('.ps-cols', card), cups = $$('.ps-at', card), N = 30; line.innerHTML = Array.from({ length: N }, (_, i) => `<i style="height:${Math.round(24 + 50 * Math.abs(Math.sin(i * .7 + 1)) + 26 * Math.abs(Math.sin(i * 1.9)))}%"></i>`).join(''); const cols = $$('i', line); let x = -1;
    const at = (q: number) => { cols.forEach((c, i) => c.classList.toggle('read', i < q * N)); cups.forEach((c) => c.classList.toggle('up_', q * 100 >= Number(c.dataset.at))); };
    return { auto() { x = 0; at(0); blk.classList.add('runs_'); swap(say, t('Going through the days…')); d.again(9); }, frame(dt) { if (x < 0) return; x = Math.min(1, x + dt / 3.4); at(x); if (x === 1) { x = -1; swap(say, t('Three awards, all told at once.')); } }, still() { at(1); swap(say, t('Three awards, all told at once.')); } };
  }, { delay: .3 });
}
