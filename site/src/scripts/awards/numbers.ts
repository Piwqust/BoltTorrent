// "Put in your numbers": nine values, each with a ruler on which its trophies stand, and the shelf of everything one would hold. By itself it goes through an example once.
import { ahead, awardOf, deeds, parse, placeOf, round, rulers, valueAt, words, type Ruler } from '../../data/awards-cabinet';
import { t } from '../../i18n/t';
import { $, $$, Spring, arrive, clamp, loopSeen, outQ, still } from '../demo';
import { Player } from './player';

const KEY = 'awards-numbers'; type State = { v: Record<string, number>; done: string[] };
const snap = (r: Ruler, x: number) => { for (const [, v] of r.at) if (Math.abs(placeOf(r, v) - x) < .009) return v; return round(r, valueAt(r, x)); };
export function numbers(root: HTMLElement, changed: (has: Set<string>, own: boolean) => void) {
  const asks = $$<HTMLButtonElement>('.aw-asks button', root), panels = $$('.aw-panel', root), sum = $('.aw-sum_', root), kept = $('.aw-kept', root), shelf = $$<HTMLButtonElement>('.aw-shelf button', root), ticks = $$<HTMLInputElement>('.aw-deeds input', root), film = new Player(), total = new Spring(0, 130, .8), has = new Set<string>();
  const state: State = { v: Object.fromEntries(rulers.map((r) => [r.id, r.start])), done: ['order'] }; let own = false, at = 0, saving = 0, story: { k: number; q: number } | undefined, last = '';
  try { const old = JSON.parse(localStorage.getItem(KEY) ?? 'null') as State | null; if (old?.v) { own = true; for (const r of rulers) if (Number.isFinite(old.v[r.id])) state.v[r.id] = clamp(old.v[r.id], 0, r.max); state.done = deeds.map((d) => d[0]).filter((d) => old.done?.includes(d)); } } catch { /* a private window keeps nothing */ }

  const judge = () => {
    const was = new Set(has); has.clear(); rulers.forEach((r) => r.at.forEach(([id, v]) => { if (state.v[r.id] >= v * .9995) has.add(id); })); state.done.forEach((d) => has.add(d));
    for (const e of $$('[data-id]', root)) e.classList.toggle('has', has.has(e.dataset.id!)); shelf.forEach((b) => b.setAttribute('aria-pressed', String(has.has(b.dataset.id!)))); total.to = has.size; changed(has, own); if (film.id && !has.has(film.id)) film.stop(); return [...has].filter((h) => !was.has(h)).at(-1);
  };
  /** The one that has just been reached comes to life on its ruler */
  const cheer = (id?: string) => { const box = id && $(`.aw-panel:not([hidden]) [data-id="${id}"] .film, .aw-deeds [data-id="${id}"] .film`, root); if (box) void film.play(box, id); };
  const put = (k: number, v: number, from?: 'range' | 'text') => { const r = rulers[k], p = panels[k], range = $<HTMLInputElement>('input[type=range]', p), text = $<HTMLInputElement>('input[type=text]', p), x = placeOf(r, v), s = words(r, v); state.v[r.id] = v; p.style.setProperty('--x', x.toFixed(4)); range.setAttribute('aria-valuetext', s); $('.aw-ahead', p).textContent = ahead(r, v); $('span', asks[k]).textContent = s; if (from !== 'range') range.value = String(Math.round(x * 1000)); if (from !== 'text') text.value = s; };
  const open = (k: number) => { at = k; film.stop(); asks.forEach((b, i) => b.setAttribute('aria-pressed', String(i === k))); panels.forEach((p, i) => { p.hidden = i !== k; }); if (!still.matches) panels[k].animate([{ opacity: 0, translate: '0 12px' }, { opacity: 1, translate: '0 0' }], { duration: 380, easing: 'cubic-bezier(.22,1,.3,1)' }); const b = asks[k], row = b.parentElement!.parentElement!; if (row.scrollWidth > row.clientWidth) row.scrollTo({ left: b.offsetLeft - 60, behavior: 'smooth' }); };
  /** The visitor takes over: what the example had not got to yet stands at once */
  const take = () => { if (story) { story = undefined; } }, mine = () => { take(); if (!own) own = true; kept.textContent = t('Kept in this browser, nowhere else.'); clearTimeout(saving); saving = window.setTimeout(() => { try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* the same */ } }, 250); };
  const change = (k: number, v: number, from?: 'range' | 'text') => { mine(); put(k, v, from); cheer(judge()); };

  rulers.forEach((r, k) => {
    const p = panels[k], range = $<HTMLInputElement>('input[type=range]', p), text = $<HTMLInputElement>('input[type=text]', p); asks[k].addEventListener('click', () => { take(); open(k); });
    range.addEventListener('input', () => change(k, snap(r, +range.value / 1000), 'range'));
    // one press of an arrow key is one honest step
    range.addEventListener('keydown', (e) => { const way = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 5, PageDown: -5 }[e.key]; if (!way) return; e.preventDefault(); let x = placeOf(r, state.v[r.id]), v = state.v[r.id]; for (let i = 0; i < 60 && v === state.v[r.id]; i++) { x = clamp(x + way * .01); v = snap(r, x); } change(k, v); });
    const typed = () => { const v = parse(r, text.value); if (v === null) text.value = words(r, state.v[r.id]); else change(k, v); }; text.addEventListener('change', typed); text.addEventListener('focus', () => { take(); text.select(); }); text.addEventListener('keydown', (e) => { if (e.key === 'Enter') { typed(); text.select(); } });
    // a press on a trophy moves the mark to where it is given
    $$<HTMLElement>('.aw-on li', p).forEach((li) => $('.film', li).addEventListener('click', () => { change(k, +li.dataset.v!); void film.play($('.film', li), li.dataset.id!); }));
  });
  shelf.forEach((b) => b.addEventListener('click', () => { const id = b.dataset.id!, k = rulers.findIndex((r) => r.at.some((a) => a[0] === id)); if (k < 0) { const i = ticks.find((x) => x.value === id)!; i.checked = !i.checked; i.dispatchEvent(new Event('change')); return; } open(k); change(k, rulers[k].at.find((a) => a[0] === id)![1]); }));
  ticks.forEach((i) => i.addEventListener('change', () => { state.done = ticks.filter((x) => x.checked).map((x) => x.value); mine(); cheer(judge()); }));
  const deedsNow = () => ticks.forEach((i) => { i.checked = state.done.includes(i.value); }), all = () => { rulers.forEach((r, k) => put(k, state.v[r.id])); deedsNow(); judge(); };
  $('.aw-zero', root).addEventListener('click', () => { mine(); film.stop(); for (const r of rulers) state.v[r.id] = 0; state.done = []; all(); });
  if (own) kept.textContent = t('Kept in this browser, nowhere else.'); const goal = { ...state.v }, sample = !own && !still.matches; if (sample) { for (const r of rulers) state.v[r.id] = 0; state.done = []; } all(); if (sample) { state.done = ['order']; arrive($('.aw-put', root), () => { if (!own) story = { k: 0, q: 0 }; }, .4); }
  loopSeen(root, (dt) => {
    if (story) { const { k } = story; if (k !== at) open(k); story.q += dt / 2.1; const r = rulers[k], x = placeOf(r, goal[r.id]) * outQ(story.q / .6); put(k, story.q >= .6 ? goal[r.id] : round(r, valueAt(r, x))); cheer(judge()); if (story.q > 1.25) { if (k + 1 < rulers.length) story = { k: k + 1, q: 0 }; else { story = undefined; deedsNow(); judge(); } } }
    const s = String(Math.round(total.step(dt))); if (s !== last) sum.textContent = last = s;
  });
}
