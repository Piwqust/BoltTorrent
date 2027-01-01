// Plays the small pictures (components/Sign.astro): once when they are got to, one after the other, and again when what they belong to is pointed at.
import { $$, still } from './util';

export function signs(root: ParentNode = document) {
  if (still.matches) return; const play = (s: HTMLElement) => { if (s.classList.contains('play')) return; s.classList.add('play'); setTimeout(() => s.classList.remove('play'), 2150); };
  const o = new IntersectionObserver((r) => r.filter((x) => x.isIntersecting).forEach((x, i) => { o.unobserve(x.target); setTimeout(() => play(x.target as HTMLElement), 120 + i * 110); }), { threshold: .8 });
  $$('.sgn', root).forEach((s) => { o.observe(s); (s.closest<HTMLElement>('.it, a, .fc') ?? s).addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse') play(s); }); });
}
