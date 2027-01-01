// Windows that are drawn only when they are about to be seen: <Window view="…" lazy /> leaves an empty frame, and this puts the window into it.
// It comes from the view's own page, /window/<view>/, once for each view. The program speaks English and Russian, so /ru/window/<view>/ is the only other one.
import { base } from '../i18n/base';
import { icons } from './kit';

const pages = new Map<string, Promise<HTMLElement>>();
export const get = (view: string) => {
  let page = pages.get(view);
  if (!page) {
    page = fetch(`${base}${document.documentElement.lang === 'ru' ? '/ru' : ''}/window/${view}/`).then((r) => { if (!r.ok) throw new Error(`${r.status} ${view}`); return r.text(); }).then((t) => new DOMParser().parseFromString(t, 'text/html').querySelector<HTMLElement>('.app')!);
    pages.set(view, page);
  }
  return page;
};
/** Draws the window of an empty frame. Calling it again does nothing. alive: it answers with what lets a second pass in a window that answers (live.ts) */
export async function fill(win: HTMLElement, alive = false): Promise<(() => void) | undefined> {
  if (!win.hasAttribute('data-lazy')) return;
  const page = await get(win.dataset.view!); if (!alive && 'requestIdleCallback' in window) await new Promise((ok) => requestIdleCallback(ok, { timeout: 900 }));
  const app = document.importNode(page, true); if (!win.hasAttribute('data-lazy')) return;
  const live = win.getAttribute('role') === 'group'; // a window that answers, drawn late
  app.classList.toggle('live', live); app.inert = !live; if (win.dataset.side) app.dataset.side = win.dataset.side; if (win.dataset.tone) app.dataset.tone = win.dataset.tone; else delete app.dataset.tone;
  if (!icons.at) app.querySelectorAll('use').forEach((u) => u.setAttribute('href', u.getAttribute('href')!.replace(/^[^#]+/, '')));
  // it is laid out now, while nobody looks, and not at the moment when it comes into sight
  win.style.contentVisibility = 'visible'; win.removeAttribute('data-lazy'); win.append(app); if (live) return (await (await import('./live')).wake(win, { alive }))[0];
}
const near = new IntersectionObserver((seen) => { for (const e of seen) if (e.isIntersecting) { near.unobserve(e.target); void fill(e.target as HTMLElement).catch(() => {}); } }, { rootMargin: '160% 20%' });
/** Fills each frame under root when it comes near the screen. Those marked data-lazy="wait" are filled by hand. */
export const watch = (root: ParentNode = document) => root.querySelectorAll<HTMLElement>('.win[data-lazy=""]').forEach((w) => near.observe(w));
