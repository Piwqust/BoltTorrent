// The field over the answers. It looks through them, and through the lines and the other parts of the page too. An address such as #firewall opens what it names.
import { num, t, w } from '../../i18n/t';
import { lang } from '../../i18n/t';
import { begins, fold, known, letter, split } from '../search';
import { $, $$, still, unfold } from '../util';

// words people use for a thing its text calls by another name
const also: Record<string, string> = {
  smartscreen: w('virus defender antivirus unknown publisher unsafe warning blocked install'), gatekeeper: w('damaged macos warning blocked unidentified developer'), 'which-mac': w('m1 m2 m3 m4 arm macos'), firewall: w('port incoming block'),
  admin: w('permission root'), where: w('path location appdata uninstall remove'), backup: w('transfer copy'), recover: w('lost missing empty'), 'remove-files': w('space unwanted'), seedless: w('stuck stalled error red'),
  'how-updates': w('upgrade automatic'), signed: w('safe security hacked virus'), 'portable-updates': w('zip usb'), 'need-vpn': w('proxy'), 'my-vpn': w('mullvad proton'), tools: w('prowlarr arr api'), cost: w('price money license'), legal: w('law piracy'), linux: w('ubuntu debian'), 'found-a-bug': w('report crash problem error support'),
  report: w('bug crash support error log'), folder: w('path uninstall delete location'), talks: w('privacy tracking spy connections internet'), 'no-way-in': w('closed upnp nat'), slow: w('throttle'), 'wont-start': w('open launch crash'), 'wont-download': w('stuck stalled zero metadata'), 'list-gone': w('lost empty disappeared'),
};
const further = { fixes: w('What to fix'), talks: w('Everything it talks to'), folder: w('Where your list lives'), report: w('How to report a problem') };
interface Item { id: string; t: string; body: string; also: string; d?: HTMLDetailsElement }

export function answers(line: { panels: HTMLElement[]; open(id: string): boolean }, root = $('#answers')) {
  const page = $('#main'), details = $$<HTMLDetailsElement>('details', root), chapters = $$('.ha-chapter', root), links = $$<HTMLAnchorElement>('.ha-chapters a', root), every = $<HTMLButtonElement>('[data-every]', root), said = $('.ha-said', root), none = $('.ha-none', root), more = $('.ha-more', root), field = $<HTMLInputElement>('input', root), plain = (e: Element) => e.textContent!.replace(/\s+/g, ' ').trim(), others = (id: string) => (also[id] ? fold(t(also[id])) : ''), calm = still.matches ? 'instant' as const : 'smooth' as const;
  const items: Item[] = [
    ...details.map((d) => ({ id: d.id, t: plain($('summary', d)), body: fold(plain($('.text', d))), also: others(d.id), d })),
    ...line.panels.map((p) => ({ id: p.id, t: p.dataset.t!, body: fold($$('.hc-q, .hc-cure', p).map(plain).join(' ')), also: others(p.id) })),
    ...Object.entries(further).map(([id, name]) => ({ id, t: t(name), body: fold(plain($(`#${id}`))), also: others(id) })),
  ];
  const seen = () => details.filter((d) => !d.hidden), label = () => { every.textContent = seen().every((d) => d.open) ? t('Close all') : t('Open all'); };
  every.addEventListener('click', () => { const open = !seen().every((d) => d.open); seen().forEach((d) => unfold(d, open)); }); details.forEach((d) => d.addEventListener('toggle', label));
  /** Every place where a word of the text begins with this */
  const places = (hay: string, word: string) => { const out: number[] = []; for (let i = hay.indexOf(word); i >= 0; i = hay.indexOf(word, i + 1)) if (begins(hay, i)) out.push(i); return out; };
  /** 2 when the text has the word itself, 1 when one of its words begins with it */
  const fits = (hay: string, word: string) => { const at = places(hay, word); return at.some((i) => lang === 'zh' || !letter.test(hay[i + word.length] ?? '')) ? 2 : at.length ? 1 : 0; }, weight = (e: Item, x: string) => Math.max(4 * fits(fold(e.t), x), 2.5 * fits(e.also, x), (e.d ? 1.5 : 1) * fits(e.body, x));
  const small = new Set(fold(t(w('a an and are be but can do does for from has have how i if in is it its me my not of on or that the this to was what when where which why will with you your don\'t doesn\'t can\'t won\'t isn\'t'))).split(' '));
  function paint(words: string[]) {
    if (!('highlights' in CSS) || typeof Highlight !== 'function') return; const ranges: Range[] = []; if (words.length) for (const d of seen()) { const walk = document.createTreeWalker(d, NodeFilter.SHOW_TEXT); while (walk.nextNode()) { const n = walk.currentNode, s = fold(n.textContent!); for (const x of words) for (const i of places(s, x)) { const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + x.length); ranges.push(r); } } }
    if (ranges.length) CSS.highlights.set('found', new Highlight(...ranges)); else CSS.highlights.delete('found');
  }
  let timer = 0, best = '';
  function look() {
    const typed = split(field.value, /[^\p{L}\p{N}\p{M}.%'-]+/u).filter((x) => letter.test(x)), sense = typed.filter((x) => !small.has(x)), asked = (sense.length ? sense : typed).map((x) => known(x, (y) => items.some((e) => weight(e, y))));
    // a word that stands nowhere is left out, and the field says so
    const there = asked.filter((x) => items.some((e) => weight(e, x))), odd = asked.filter((x) => !there.includes(x)), words = there, sumOf = (e: Item) => { let s = 0; for (const x of words) { const k = weight(e, x); if (!k) return 0; s += k; } return s; };
    const on = asked.length > 0, hits = !words.length ? [] : items.map((e, i) => ({ e, i, s: sumOf(e) })).filter((h) => h.s).sort((p, q) => q.s - p.s || p.i - q.i).map((h) => h.e), kept = new Set(hits.map((h) => h.d)); best = hits[0]?.id ?? '';
    details.forEach((d) => { d.hidden = on && !kept.has(d); }); chapters.forEach((c, i) => { const n = $$<HTMLDetailsElement>('details', c).filter((d) => !d.hidden).length; c.hidden = !n; links[i].classList.toggle('none_', !n); $('small', links[i]).textContent = String(n); });
    const n = seen().length; none.hidden = n > 0; every.hidden = !n; label(); said.textContent = !on ? t('{n} answer | {n} answers', { n: details.length }) : odd.length && n ? t('{n} of {all}, without “{odd}”', { n: num(n), all: details.length, odd: odd.join(' ') }) : t('{n} of {all}', { n: num(n), all: details.length });
    const rest = hits.filter((h) => !h.d).slice(0, 4); more.hidden = !rest.length; more.replaceChildren(...rest.map((h) => { const li = document.createElement('li'), a = document.createElement('a'); a.href = `#${h.id}`; a.textContent = h.t; a.className = 'tagb'; li.append(a); return li; })); paint(words);
  }
  field.addEventListener('input', () => { clearTimeout(timer); timer = window.setTimeout(look, 60); });
  field.addEventListener('keydown', (e) => { if (e.key === 'Escape' && field.value) { field.value = ''; look(); e.preventDefault(); } if (e.key === 'Enter' && field.value) { e.preventDefault(); clearTimeout(timer); look(); if (best) to(best); } });

  function open(id: string) {
    const e = document.getElementById(id); if (!e || !page.contains(e) || line.open(id)) return; if (!(e instanceof HTMLDetailsElement)) { if (e.hidden) { field.value = ''; look(); } e.scrollIntoView({ behavior: calm }); return; }
    if (e.hidden) { field.value = ''; look(); } unfold(e); $('summary', e).focus({ preventScroll: true }); e.scrollIntoView({ behavior: calm });
  }
  const to = (id: string) => { if (location.hash !== `#${id}`) history.pushState(null, '', `#${id}`); open(id); }, named = () => { const id = decodeURIComponent(location.hash.slice(1)); if (id) open(id); };
  addEventListener('popstate', named); page.addEventListener('click', (e) => { const a = (e.target as Element).closest<HTMLAnchorElement>('a[href^="#"]:not([role=tab])'); if (!a || e.ctrlKey || e.metaKey || e.shiftKey) return; e.preventDefault(); to(a.hash.slice(1)); });
  // the chapter that is being read is the one that is lit
  const o = new IntersectionObserver((r) => r.forEach((x) => { if (x.isIntersecting) links.forEach((a) => a.classList.toggle('at_', a.hash === `#${x.target.id}`)); }), { rootMargin: '-25% 0px -65% 0px' }); chapters.forEach((c) => o.observe(c)); if (location.hash) named();
}
