// All lines: a field that leaves what fits and marks the words, and beside them one small window that goes to the place a line speaks of.
import { leftOut } from '../../data/features';
import { answers, cropOf, figures } from '../../data/features-figs';
import { fill } from '../../app/lazy';
import { lang, t } from '../../i18n/t';
import { arrive, loopSeen, swap } from '../demo';
import { fold, known as rooted, split } from '../search';
import { $, $$, narrow, still } from '../util';
import { Beam } from './beam';

export function list(root = $('#all')) {
  const ask = $<HTMLInputElement>('#fx-find', root), count = $('#fx-count', root), wipe = $('#fx-wipe', root), none = $('#fx-none', root), bar = $('.fx-find', root), body = $('.fx-body', root);
  const groups = $$('.fx-group', root).map((e) => ({ e, h: $('h3', e), a: $(`nav [data-g="${e.id}"]`, root), lines: $$('li', e).map((li) => { const own = $('.t', li); return { li, t: own, text: fold(own.textContent!), more: fold(li.dataset.more ?? '') }; }) }));
  const asks = answers.map((a) => ({ words: `${a.words} ${fold(t(a.words))}`.split(' '), a: t(a.a) })), total = groups.reduce((n, g) => n + g.lines.length, 0), canPaint = 'highlights' in CSS && typeof Highlight === 'function';

  /* ---- the small window ---- */
  const fig = $('#fx-fig', root), aside = $('.fx-aside', root), frame = $('.fx-frame', fig), views = $$('.fx-in', fig), cap = $('figcaption', fig), beam = new Beam(frame), refs = $$('button.ref', root); let now = views[0], chosen: HTMLElement | null = null, turn = 0; loopSeen(fig, (dt) => beam.step(dt));
  async function show(ref: HTMLElement) {
    if (ref === chosen) return; const { fig: name, part } = ref.dataset as { fig: string; part: string }, v = views.find((x) => x.dataset.fig === name)!, me = ++turn, win = $('.win', v); chosen?.closest('li')!.classList.remove('on'); chosen = ref; ref.closest('li')!.classList.add('on'); swap(cap, t(figures[name].t));
    beam.near = (b) => { const [x, y, w] = cropOf(name, b); if (!narrow.matches) return [x, y, w]; const wide = Math.min(w, Math.max(600, b[2] * 1.12, b[3] * 1.92)); return [Math.min(Math.max(b[0] + b[2] / 2 - wide / 2, 0), 1682 - wide), Math.min(Math.max(b[1] + b[3] / 2 - wide / 3.2, 0), Math.max(0, 1054 - wide / 1.6)), wide]; };
    await fill(win).catch(() => {}); if (me !== turn) return; if (v === now) { beam.show(win, part); return; }
    const old = now; now = v; views.forEach((x) => { x.classList.toggle('on', x === v || x === old); x.style.zIndex = x === v ? '1' : ''; }); beam.show(win, part, true); beam.step(0); if (!still.matches) await v.animate({ opacity: [0, 1] }, { duration: 260, easing: 'ease-out' }).finished.catch(() => {}); if (now === v) views.forEach((x) => x.classList.toggle('on', x === v));
  }
  // on a phone it opens under its line, elsewhere it has its own place beside the list
  const place = (li: HTMLElement | null) => { if (narrow.matches && li) li.append(fig); else if (fig.parentElement !== aside) aside.prepend(fig); }, quit = () => { place(null); chosen?.closest('li')!.classList.remove('on'); chosen = null; turn++; }; narrow.addEventListener('change', quit); let wait = 0;
  const point = (e: HTMLElement, ref: () => HTMLElement) => { e.addEventListener('pointerenter', (v) => { if (v.pointerType !== 'mouse' || narrow.matches) return; clearTimeout(wait); wait = window.setTimeout(() => void show(ref()), 90); }); };
  for (const li of $$('li.has', root)) { point(li, () => (li.contains(chosen) ? chosen! : $('button.ref', li))); li.addEventListener('pointerleave', () => clearTimeout(wait)); li.addEventListener('click', (e) => { const at = e.target as Element; if (at.closest('a, figure') || !getSelection()?.isCollapsed) return; const ref = at.closest<HTMLElement>('button.ref') ?? $('button.ref', li); if (narrow.matches && fig.parentElement === li && chosen === ref) return quit(); void show(ref); if (narrow.matches) place(li); }); }
  refs.forEach((r) => { point(r, () => r); r.addEventListener('focus', () => { if (!narrow.matches && r.matches(':focus-visible')) void show(r); }); }); arrive(fig, () => { if (!chosen && !narrow.matches) void show(refs[0]); }, .3);

  /* ---- where one is in the list ---- */
  let here = ''; const read = () => { if (narrow.matches) return; const y = bar.getBoundingClientRect().bottom + 90, seen = groups.filter((g) => !g.e.hidden), g = seen.reduce((p, c) => (c.e.getBoundingClientRect().top <= y ? c : p), seen[0]); if (!g || g.e.id === here) return; const was = here; here = g.e.id; groups.forEach((x) => { if (x === g) x.a.setAttribute('aria-current', 'true'); else x.a.removeAttribute('aria-current'); }); const ref = $$('button.ref', g.e).find((r) => !r.closest('[hidden]')); if (was && ref && !g.e.contains(chosen)) void show(ref); };
  let tick = 0; addEventListener('scroll', () => { tick ||= requestAnimationFrame(() => { tick = 0; read(); }); }, { passive: true }); read();

  /* ---- the field ---- */
  const paint = (e: HTMLElement, text: string, w: string, out: Range[]) => { const n = e.firstChild; if (!(n instanceof Text)) return; for (let i = text.indexOf(w); i >= 0; i = text.indexOf(w, i + w.length)) { const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + w.length); out.push(r); } };
  function look() {
    const q = fold(ask.value).trim(), ranges: Range[] = [], known = asks.find((a) => a.words.includes(q)), own = (text: string, w: string) => (known && lang !== 'zh' ? text.split(/[^\p{L}\p{N}_-]+/u).includes(w) : text.includes(w)); // "ads" is not in "downloads"
    const words = split(ask.value).map((w) => rooted(w, (x) => groups.some((g) => own(fold(g.h.textContent!), x) || g.lines.some((l) => own(l.text, x) || own(l.more, x))))); let left = 0; if (narrow.matches) quit();
    for (const g of groups) { const title = fold(g.h.textContent!); let n = 0; for (const l of g.lines) { const hit = words.every((w) => own(l.text, w) || own(l.more, w) || own(title, w)); l.li.hidden = !hit; if (hit) n++; if (hit && canPaint) for (const w of words) paint(l.t, l.text, w, ranges); } if (n && canPaint) for (const w of words) paint(g.h, title, w, ranges); g.e.hidden = !n; left += n; $('small', g.a).textContent = String(n); g.a.classList.toggle('none', !n); }
    if (canPaint) CSS.highlights.set('found', new Highlight(...ranges)); count.textContent = words.length ? t('{n} of {all} lines', { n: left, all: total }) : t('{n} lines', { n: total }); wipe.hidden = !words.length;
    // what is not in the program is said too
    const out = leftOut.find((o) => q.length > (lang === 'zh' ? 1 : 2) && (fold(o.t).includes(q) || fold(t(o.t)).includes(q) || (q === 'dlna' && /DLNA/.test(o.d)) || (/webrtc/.test(q) && /WebRTC/.test(o.d)) || (/^bep ?6$/.test(q) && /BEP 6/.test(o.d)))); none.hidden = !words.length || (!!left && !out && !known);
    if (!none.hidden) $('.lead', none).textContent = known ? known.a : out ? t('Left out: {what}. {why}', { what: t(out.t), why: t(out.d) }) : t('No line has “{ask}”. It is missing, or it goes by another name here.', { ask: ask.value.trim() }); $('.fx-ask', none).hidden = !!left || !!known;
    const top = body.getBoundingClientRect().top, under = bar.getBoundingClientRect().bottom; if (top < under - 4) scrollBy({ top: top - under - 20, behavior: 'instant' }); // the list has become shorter: its start stays under the field
    here = ''; read(); const ref = words.length && !narrow.matches && refs.find((r) => !r.closest('[hidden]')); if (ref) void show(ref);
  }
  ask.addEventListener('input', look); wipe.addEventListener('click', () => { ask.value = ''; look(); ask.focus(); });
  ask.addEventListener('keydown', (e) => { if (e.key === 'Escape' && ask.value) { e.preventDefault(); ask.value = ''; look(); } if (e.key === 'ArrowDown') { const r = refs.find((x) => !x.closest('[hidden]')); if (r) { e.preventDefault(); r.focus(); } } });
  // up and down walk through the lines that have a picture
  $('.fx-list', root).addEventListener('keydown', (e) => { const at = e.target as HTMLElement, d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0; if (!d || !at.matches('button.ref')) return; const all = refs.filter((x) => !x.closest('[hidden]')), k = all.indexOf(at) + d; e.preventDefault(); if (k < 0) ask.focus(); else all[k]?.focus(); });
  addEventListener('hashchange', () => { if (ask.value && groups.some((g) => '#' + g.e.id === location.hash && g.e.hidden)) { ask.value = ''; look(); $(location.hash).scrollIntoView(); } }); if (ask.value) look(); // the browser keeps what was typed when one comes back
}
