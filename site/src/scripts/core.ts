// On every page: the page that is pointed at is drawn ahead, the finder, and what answers the pointer (press.ts, sign.ts).
import type { Entry } from '../data/find';
import { base } from '../i18n/base';
import { more, t } from '../i18n/t';
import { here } from './here';
import { menu } from './menu';
import { press } from './press';
import { begins, fold, known, opens, split } from './search';
import { send } from './send';
import { sign } from './sign';
import { $, $$, latin, onMac } from './util';

const root = document.documentElement;
const typing = (e: KeyboardEvent) => (e.target as Element)?.closest?.('input, textarea, select, [contenteditable]') || e.ctrlKey || e.metaKey || e.altKey;
const tool = (name: string) => $<HTMLButtonElement>(`[data-tool="${name}"]`);

/* The page a visitor is about to open is drawn before the press, scripts and all, where the browser can do that. A phone starts at the touch. */
if (HTMLScriptElement.supports?.('speculationrules')) {
  const ahead = document.createElement('script'); ahead.type = 'speculationrules';
  ahead.textContent = JSON.stringify({ prerender: [{ where: { and: [{ href_matches: `${base}/*` }, { not: { href_matches: `${base}/*.*` } }] }, eagerness: matchMedia('(hover: hover)').matches ? 'moderate' : 'conservative' }] });
  document.head.append(ahead);
}

/* The scroll bar takes a little of the page's width */
const bar = () => root.style.setProperty('--bar', innerWidth - root.clientWidth + 'px');
bar(); addEventListener('resize', bar);
/* The head gets its glass as soon as something goes under it. On a small screen it leaves while one reads on, and the first move upwards brings it back */
const top = $('.bar'); let was = scrollY, turn = scrollY;
const ground = () => { const y = scrollY; if (y > 4) root.classList.add('deep'); top.classList.toggle('on', y > 16); if ((y > was) !== (was > turn)) turn = was; if (y < 120) top.classList.remove('away'); else if (y - turn > 24) top.classList.add('away'); else if (turn - y > 12) top.classList.remove('away'); was = y; }; ground(); addEventListener('scroll', ground, { passive: true });
/* An older browser (Safari before 17.5 and its like) may not know how to work out how wide a drawn window is, so a script tells it */
if (!CSS.supports('text-wrap: balance')) { const fit = new ResizeObserver((r) => r.forEach((e) => (e.target as HTMLElement).style.setProperty('--fit', String(e.contentRect.width / 1345.6)))), see = () => $$('.win').forEach((w) => fit.observe(w)); see(); new MutationObserver(see).observe(document.body, { childList: true, subtree: true }); }
press(); menu(); send(); here(); sign($('#sign'));

/* The finder */
const find = $<HTMLDialogElement>('#find'), ask = $<HTMLInputElement>('input', find), list = $('#find-list');
const mark = document.createElement('i'); mark.className = 'find-mark'; mark.setAttribute('aria-hidden', 'true');
let all: Entry[] | null = null, folded: { name: string; more: string }[] | null = null, shown: HTMLElement[] = [], at = 0;
async function openFind(words = '') {
  if (!all) { const [finder] = await Promise.all([import('../data/find'), more()]); all ??= finder.entries(onMac); }
  ask.value = words; look();
  if (!find.open) find.showModal();
  ask.focus();
}
function look() {
  folded ??= all!.map((e) => ({ name: fold(e.t), more: fold(`${e.note ?? ''} ${e.more ?? ''}`) }));
  const words = split(ask.value).map((w) => known(w, (x, cut) => folded!.some((f) => [f.name, f.more].some((text) => (cut ? opens(text, x) : text.includes(x))))));
  const score = (k: number) => {
    const { name, more } = folded![k];
    let s = 0;
    for (const w of words) { const i = name.indexOf(w); if (i === 0) s += 5; else if (i > 0) s += begins(name, i) ? 3 : 1; else if (more.includes(w)) s += 0.5; else return 0; }
    return s;
  };
  const hits = words.length ? all!.map((e, i) => ({ e, i, s: score(i) })).filter((h) => h.s > 0).sort((p, q) => q.s - p.s || p.i - q.i).slice(0, 40).map((h) => h.e) : all!.filter((e) => e.group === 'Pages');
  const by = new Map<string, Entry[]>();
  for (const h of hits) by.set(h.group, [...(by.get(h.group) ?? []), h]);
  list.replaceChildren(mark); shown = [];
  for (const [group, es] of by) {
    const h = document.createElement('h3'); h.textContent = t(group); list.append(h);
    for (const e of es.slice(0, words.length ? 7 : 20)) {
      const row = document.createElement(e.href ? 'a' : 'button'); row.setAttribute('role', 'option'); row.tabIndex = -1; row.id = `find-${shown.length}`;
      if (e.href) (row as HTMLAnchorElement).href = e.href; else (row as HTMLButtonElement).type = 'button';
      const name = document.createElement('span'); name.textContent = e.t; row.append(name);
      if (e.note) { const n = document.createElement('small'); n.textContent = e.note; row.append(n); }
      const k = shown.length;
      row.addEventListener('pointermove', () => point(k, false));
      row.addEventListener('click', () => find.close());
      list.append(row); shown.push(row);
    }
  }
  if (!hits.length) { const p = document.createElement('p'); p.className = 'find-none'; p.textContent = t('Nothing on this site has these words. Try fewer of them, or ask on GitHub.'); list.append(p); }
  mark.style.opacity = shown.length ? '1' : '0'; at = -1; point(0); list.scrollTop = 0;
}
function point(k: number, scroll = true) {
  if (!shown.length || k === at) return;
  shown[at]?.classList.remove('at'); shown[at]?.setAttribute('aria-selected', 'false');
  at = (k + shown.length) % shown.length;
  shown[at].classList.add('at'); shown[at].setAttribute('aria-selected', 'true'); ask.setAttribute('aria-activedescendant', shown[at].id);
  mark.style.height = `${shown[at].offsetHeight}px`; mark.style.transform = `translateY(${shown[at].offsetTop}px)`;
  if (scroll) shown[at].scrollIntoView({ block: 'nearest', behavior: 'instant' });
}
ask.addEventListener('input', look);
find.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowDown') point(at + 1); else if (e.key === 'ArrowUp') point(at - 1); else if (e.key === 'Enter') shown[at]?.click(); else return;
  e.preventDefault();
});
find.addEventListener('click', (e) => { if (e.target === find) find.close(); });
tool('find').addEventListener('click', () => openFind());

addEventListener('keydown', (e) => {
  if (document.body.dataset.keys === 'taken' || e.defaultPrevented) return;
  if ((e.ctrlKey || e.metaKey) && latin(e) === 'k') { e.preventDefault(); openFind(); return; }
  if (typing(e) || document.querySelector('dialog[open]')) return;
  if (e.key === '/') { e.preventDefault(); openFind(); }
});

/* The rest of the letters comes while nobody waits for it. A browser fetches a cut of the font when it first meets one of its letters, in the middle of scrolling, and then sets the whole page anew */
addEventListener('load', () => { if ((navigator as Navigator & { connection?: { saveData?: boolean } }).connection?.saveData) return; setTimeout(() => { for (const w of [400, 500, 600, 700]) void document.fonts.load(`${w} 1em "Inter app"`, root.lang === 'ru' ? 'aü→я' : 'aü→').catch(() => {}); }, 600); });

/* The stars are counted anew once in a visit: GitHub, where this site lives, is asked and nobody else */
(async () => {
  const at = $$('[data-stars]'), show = (n: number) => at.forEach((e) => { e.textContent = n.toLocaleString(root.lang); });
  try {
    let n = Number(sessionStorage.getItem('stars')); if (!n) { const a = await fetch('https://api.github.com/repos/Piwqust/BoltTorrent'); if (!a.ok) return; n = (await a.json()).stargazers_count; sessionStorage.setItem('stars', String(n)); }
    if (n) show(n);
  } catch { /* the number the page was built with stays */ }
})();
