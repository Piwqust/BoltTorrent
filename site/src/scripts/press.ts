// What answers the pointer on every page: light spreads in a button from where the pointer came in, runs to the choice that is taken, and lies on the edge of a card.
import { $, $$, still } from './util';

const hover = matchMedia('(hover: hover)');

/** The mark of a row of choices: it stands under the chosen one and runs ahead to the one that is pointed at. `peek`: only the head does that */
export function slide(row: HTMLElement, { on = '[aria-pressed="true"], [aria-selected="true"], [aria-current="page"], :has(:checked)', peek = false } = {}) {
  let mark = $(':scope > .mark', row); if (!mark) { mark = document.createElement('i'); mark.className = 'mark'; mark.setAttribute('aria-hidden', 'true'); row.prepend(mark); }
  const items = () => $$(':scope > :is(a, button, label)', row), chosen = () => items().find((e) => e.matches(on)); let at: DOMRect | undefined, now: HTMLElement | undefined;
  const go = (e?: HTMLElement, quick = false) => {
    now = e; const o = row.getBoundingClientRect(), r = e?.getBoundingClientRect(); if (!r || !r.width) { mark.style.opacity = '0'; at = undefined; return; }
    const was = at; at = r; Object.assign(mark.style, { width: `${r.width}px`, transform: `translateX(${r.left - o.left}px)`, opacity: '1' });
    if (quick || still.matches) return; if (!was) { mark.animate([{ opacity: 0 }, { opacity: 1 }], 160); return; }
    // it stretches to the new place first and then lets go of the old one, like something soft
    const x = (q: DOMRect) => q.left - o.left, a = Math.min(x(was), x(r)), b = Math.max(x(was) + was.width, x(r) + r.width);
    mark.animate([{ width: `${was.width}px`, transform: `translateX(${x(was)}px)` }, { width: `${b - a}px`, transform: `translateX(${a}px)`, offset: .32 }, { width: `${r.width}px`, transform: `translateX(${x(r)}px)` }], { duration: 420, easing: 'cubic-bezier(.3,.1,.2,1)' });
  };
  go(chosen(), true); document.fonts.ready.then(() => go(chosen(), true)); addEventListener('resize', () => go(now ?? chosen(), true));
  const watch = new MutationObserver(() => { const c = chosen(); if (c !== now) go(c); }); watch.observe(row, { subtree: true, attributes: true, attributeFilter: ['aria-pressed', 'aria-selected', 'aria-current'] }); row.addEventListener('change', () => go(chosen()));
  if (peek) { items().forEach((e) => e.addEventListener('pointerenter', () => go(e))); row.addEventListener('pointerleave', () => go(chosen())); }
}

export function press(root: ParentNode = document) {
  // a finger has no way to hover: the light spreads from where it comes down, and goes out again
  root.addEventListener('pointerdown', (e) => {
    const p = e as PointerEvent, b = p.pointerType === 'touch' ? (p.target as Element).closest?.<HTMLElement>('.btn') : null; if (!b) return; const r = b.getBoundingClientRect(), x = p.clientX - r.left, y = p.clientY - r.top;
    b.style.setProperty('--x', `${x}px`); b.style.setProperty('--y', `${y}px`); b.style.setProperty('--far', String(Math.ceil(Math.hypot(Math.max(x, r.width - x), Math.max(y, r.height - y)) + 2))); b.classList.add('tap_'); setTimeout(() => b.classList.remove('tap_'), 460);
  }, { passive: true });
  if (hover.matches) {
    const from = (b: HTMLElement, e: PointerEvent) => { const r = b.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top; b.style.setProperty('--x', `${x}px`); b.style.setProperty('--y', `${y}px`); b.style.setProperty('--far', String(Math.ceil(Math.hypot(Math.max(x, r.width - x), Math.max(y, r.height - y)) + 2))); };
    root.addEventListener('pointerover', (e) => { const b = (e.target as Element).closest?.<HTMLElement>('.btn'); if (b && !b.contains((e as PointerEvent).relatedTarget as Node)) from(b, e as PointerEvent); }, { passive: true });
    root.addEventListener('pointerout', (e) => { const b = (e.target as Element).closest?.<HTMLElement>('.btn'); if (b && !b.contains((e as PointerEvent).relatedTarget as Node)) from(b, e as PointerEvent); }, { passive: true });
    // the edges of all cards of a row know where the pointer is, so the light goes over from one to the next
    root.addEventListener('pointermove', (e) => { const c = (e.target as Element).closest?.<HTMLElement>('.fc, .lit-edge'); if (!c) return; const r = c.getBoundingClientRect(); c.style.setProperty('--mx', `${(e as PointerEvent).clientX - r.left}px`); c.style.setProperty('--my', `${(e as PointerEvent).clientY - r.top}px`); }, { passive: true });
  }
  $$('.seg', root).forEach((s) => slide(s)); const nav = $('.bar nav', root); if (nav) slide(nav, { peek: true });
}
