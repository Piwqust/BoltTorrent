// The line to the cure. A question is a stop on it, and one of its two answers leads off to a cure. Until somebody takes it over, it shows three ways by itself.
import { macKey } from '../../data/keys';
import { t } from '../../i18n/t';
import { $, $$, Hand, Spring, inside, still, demoNow } from '../demo';
import { latin, narrow, onMac } from '../util';

type Answer = 'yes' | 'no';
const TOUR: [string, Answer[]][] = [['wont-download', ['no', 'no', 'yes']], ['slow', ['no', 'no', 'no', 'no']], ['list-gone', ['yes']]];

export function chart(root = $('#ask')) {
  const card = $('.hc-card', root), tabs = $$<HTMLAnchorElement>('[role=tab]', root), panels = $$('.hc-panel', root), loud = $('[data-loud]', root), back = $<HTMLButtonElement>('[data-back]', root), over = $<HTMLButtonElement>('[data-over]', root), given = new Map<Element, Answer[]>(panels.map((p) => [p, []])), hand = new Hand(card);
  let panel = panels.find((p) => p.classList.contains('on'))!, mine = false; const run = new Spring(0, 70, 1), off = new Spring(0, 90, 1);
  if (onMac) $$('[data-key]', root).forEach((k) => { k.textContent = macKey(k.textContent!); });
  const list = () => given.get(panel)!, asks = () => $$('.hc-q', panel), cures = () => $$('.hc-cure', panel), nodes = () => $$<HTMLButtonElement>('.hc-node', panel);
  /** The stop at which the way leads off: a question with its curing answer, the last stop, or none yet */
  const cured = () => { const a = list(), k = a.length - 1, q = asks(); return k >= 0 && q[k].dataset.out === a[k] ? k : a.length === q.length ? q.length : -1; };

  /* ---- the line: along it goes to the stop, and only from there it leads off ---- */
  let stops: [number, number][] = [], size = '', pw = 0, drawn = '';
  const measure = () => { const map = $('.hc-map', panel), svg = $('svg', map); pw = map.clientWidth; stops = nodes().map((n) => { const b = inside(n, map); return [b.x + b.w / 2, b.y + b.h / 2]; }); size = `0 0 ${pw} ${map.clientHeight}`; svg.setAttribute('viewBox', size); const all = stops.map((_, i) => branch(i, 1)).join(''), [x, y] = stops[stops.length - 1]; $('.hc-rail', map).setAttribute('d', narrow.matches ? `M${stops[0][0]} 0V${y}` : `M0 ${stops[0][1]}H${x}${all}`); drawn = ''; };
  const branch = (i: number, q: number) => { if (narrow.matches || q <= .002) return ''; const [x, y] = stops[i], down = Math.min(1, q / .62) * 62, side = Math.max(0, (q - .62) / .38); return side > 0 ? `M${x} ${y}V${y + 62}q0 ${18 * Math.min(1, side * 2)} ${18 * Math.min(1, side * 2)} ${18 * Math.min(1, side * 2)}${side > .5 ? `h${((side - .5) * 2 * 8).toFixed(1)}` : ''}` : `M${x} ${y}V${(y + down).toFixed(1)}`; };
  const goal = () => { const k = cured(), i = k >= 0 ? k : list().length; return { i, at: stops[i]?.[narrow.matches ? 1 : 0] ?? 0, off: k >= 0 ? 1 : 0 }; };
  let leads = -1;
  const frame = (dt: number) => {
    if (!stops.length) return; const to = goal(); run.to = to.at; if (off.to > to.off || leads !== to.i) off.to = 0; if (off.x < .02) leads = to.i; off.step(dt); run.step(dt); const there = Math.abs(run.x - to.at) < 26; if (there && leads === to.i) off.to = to.off;
    nodes().forEach((n, i) => n.classList.toggle('lit_', run.x >= stops[i][narrow.matches ? 1 : 0] - 20 && i <= Math.max(to.i, leads))); $$('.hc-map li', panel).forEach((e, i) => e.classList.toggle('hit_', i === leads && (narrow.matches ? off.to > 0 && there : off.x > .9)));
    const d = narrow.matches ? `M${stops[0][0]} 0V${run.x.toFixed(1)}` : `M0 ${stops[0][1]}H${run.x.toFixed(1)}${leads >= 0 ? branch(leads, off.x) : ''}`; if (d !== drawn) $('.hc-ink', panel).setAttribute('d', drawn = d);
  };

  /* ---- what is asked now ---- */
  const now = () => { const k = cured(); return k >= 0 ? cures()[k] : asks()[list().length]; };
  function show(from?: HTMLElement) {
    const a = list(), k = cured(), to = now(), box = $('.hc-now', panel), names = [...asks().map((q) => $('h2', q).textContent!), $('.hc-end h2', panel).textContent!]; if (from) { const r = from.getBoundingClientRect(), o = box.getBoundingClientRect(); box.style.setProperty('--cx', `${r.left + r.width / 2 - o.left}px`); box.style.setProperty('--cy', `${r.top + r.height / 2 - o.top}px`); }
    [...asks(), ...cures()].forEach((e) => e.classList.toggle('on', e === to)); box.classList.toggle('cured', k >= 0);
    nodes().forEach((n, i) => { const past = i < a.length; n.disabled = !past; n.classList.toggle('now_', i === a.length && k < 0); $('span', n).textContent = past ? (a[i] === 'yes' ? t('Yes') : t('No')) : String(i + 1); n.setAttribute('aria-label', past ? t('Back to the question: {q}', { q: names[i] }) : t('Question {n}', { n: i + 1 })); });
    back.disabled = over.disabled = !a.length; if (!still.matches) to.animate([{ opacity: 0, translate: '28px 0' }, { opacity: 1, translate: '0 0' }], { duration: 480, easing: 'cubic-bezier(.22,1,.3,1)' });
  }
  /** The keyboard goes on from where the way now stands, and a cure is said aloud */
  const arrive = () => { const e = now(), cure = e.classList.contains('hc-cure'); (cure ? e : $('button', e)).focus({ preventScroll: true }); loud.textContent = cure ? $('h2', e).textContent! : ''; const r = e.getBoundingClientRect(); if (r.bottom > innerHeight || r.top < 80) e.scrollIntoView({ block: 'center', behavior: still.matches ? 'instant' : 'smooth' }); };
  const give = (a: Answer, from?: HTMLElement) => { if (cured() >= 0) return; given.set(panel, [...list(), a]); show(from); }, cut = (n: number) => { given.set(panel, list().slice(0, n)); show(); };
  function pick(p: HTMLElement) { panel = p; given.set(p, []); panels.forEach((x) => x.classList.toggle('on', x === p)); tabs.forEach((e, i) => { const on = panels[i] === p; e.setAttribute('aria-selected', String(on)); e.tabIndex = on ? 0 : -1; }); run.set(0); off.set(0); leads = -1; measure(); show(); }

  const d = demoNow(card, (d) => {
    let n = 0;
    const press = (e: HTMLElement, then: () => void) => { const b = inside(e, card); hand.at ??= [card.clientWidth * .5, card.clientHeight - 40]; hand.show(true); hand.to(b.x + b.w * .6, b.y + b.h * .6, .75); d.later(.85, () => { hand.tap(); then(); }); };
    return { auto() { if (mine) return; const [id, way] = TOUR[n++ % TOUR.length], p = document.getElementById(id)!; if (p !== panel || list().length) pick(p); let at = 1.1; for (const a of way) { d.later(at, () => { const b = $(`[data-a=${a}]`, now()); press(b, () => give(a, b)); }); at += 2.1; } d.later(at - .6, () => hand.show(false)); d.again(at + 4.2); }, frame(dt) { frame(dt); hand.step(dt); } };
  }, { delay: .5 })!;
  const take = () => { if (mine) return; mine = true; d.clear(); hand.show(false); };

  tabs.forEach((e, i) => { e.tabIndex = panels[i] === panel ? 0 : -1; e.addEventListener('click', (v) => { v.preventDefault(); take(); pick(panels[i]); history.replaceState(null, '', e.hash); }); e.addEventListener('keydown', (v) => { const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1, ' ': i }[v.key]; if (to === undefined) return; v.preventDefault(); const n = tabs[(to + tabs.length) % tabs.length]; n.focus(); n.click(); }); });
  panels.forEach((p) => { $$('[data-a]', p).forEach((b) => b.addEventListener('click', () => { take(); give(b.dataset.a as Answer, b); arrive(); })); $$('.hc-node', p).forEach((b, i) => b.addEventListener('click', () => { take(); cut(i); arrive(); })); });
  back.addEventListener('click', () => { take(); cut(list().length - 1); arrive(); }); over.addEventListener('click', () => { take(); cut(0); arrive(); });
  // Y and N answer while the card has the keyboard
  root.addEventListener('keydown', (e) => { if (e.ctrlKey || e.metaKey || e.altKey) return; const k = latin(e); if (k === 'backspace' && list().length) { take(); cut(list().length - 1); arrive(); } else if ((k === 'y' || k === 'n') && cured() < 0) { take(); const a = k === 'y' ? 'yes' : 'no'; give(a, $(`[data-a=${a}]`, now())); arrive(); } else return; e.preventDefault(); });
  measure(); new ResizeObserver(() => { measure(); if (still.matches) frame(0); }).observe(card); document.fonts.ready.then(measure); show();
  return { panels, /** Opens one of the lines from elsewhere on the page */ open(id: string) { const p = panels.find((x) => x.id === id); if (!p) return false; take(); pick(p); root.scrollIntoView({ behavior: still.matches ? 'instant' : 'smooth' }); tabs[panels.indexOf(p)].focus({ preventScroll: true }); return true; } };
}
