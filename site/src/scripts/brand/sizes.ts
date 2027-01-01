// The icon pixel by pixel, at every size from 16 to 64: as the script draws it, and as the large drawing would look shrunk.
import { cover, tile } from '../../draw/brand';
import { ink, lemon } from '../../data/brand';
import { num, t } from '../../i18n/t';
import { arrive, still, wait } from '../demo';
import { $, $$ } from '../util';

const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
export function sizes(root: HTMLElement) {
  const input = $<HTMLInputElement>('input[type=range]', root), px = $('.b-px', root), text = $('.b-px-t', root), cursor = $('.b-cursor', root), stops = $$<HTMLButtonElement>('.b-stops button', root), grids = $$('.b-grid', root);
  const L = rgb(lemon), I = rgb(ink), card = '#1f2023';
  function paint(fig: HTMLElement, n: number, shrunk: boolean) {
    const c = $<HTMLCanvasElement>('canvas', fig), box = Math.round(c.clientWidth * Math.min(2, devicePixelRatio)) || 640, g = c.getContext('2d')!;
    if (c.width !== box) c.width = c.height = box;
    const { base, shapes } = tile(n, shrunk), a = cover(n, [base]), s = cover(n, shapes), paper = rgb(card);
    for (let i = 0; i < n * n; i++) {
      const x = i % n, y = Math.floor(i / n), x0 = Math.round((x * box) / n), y0 = Math.round((y * box) / n), v = [0, 1, 2].map((k) => { const m = L[k] + (I[k] - L[k]) * Math.min(1, s[i]); return Math.round(paper[k] + (m - paper[k]) * Math.min(1, a[i])); });
      g.fillStyle = `rgb(${v})`; g.fillRect(x0, y0, Math.round(((x + 1) * box) / n) - x0, Math.round(((y + 1) * box) / n) - y0);
    }
    if (box / n > 7) { g.fillStyle = 'rgba(0,0,0,.14)'; for (let i = 1; i < n; i++) { const p = Math.round((i * box) / n); g.fillRect(p, 0, 1, box); g.fillRect(0, p, box, 1); } }
    // the gap under the head, measured
    const under = Math.max(...shapes[0].map((p) => p[1])), from = Math.min(...shapes[1].map((p) => p[1])), b = $('.b-bracket', fig);
    b.style.top = `${(under / n) * 100}%`; b.style.height = `${((from - under) / n) * 100}%`; $('b', b).textContent = t('{n} px', { n: +(from - under).toFixed(2) });
    return from - under;
  }
  function show(n: number) {
    const own = tile(n).own, gap = paint(grids[0], n, false), thin = paint(grids[1], n, true);
    px.textContent = String(n); cursor.style.left = `${((n - 16) / 48) * 100}%`; stops.forEach((b) => b.setAttribute('aria-pressed', String(+b.dataset.n! === n)));
    root.classList.toggle('same', !own); input.setAttribute('aria-valuetext', own ? t('{n} pixels, drawn for this size', { n }) : t('{n} pixels, no drawing of its own', { n }));
    text.textContent = own ? t('Drawn for this size. The gap is {n} pixel, and its edges are clean. Shrunk, it would be {thin}. | Drawn for this size. The gap is {n} pixels, and its edges are clean. Shrunk, it would be {thin}.', { n: gap, thin: num(thin, 2) })
      : n > 48 ? t('From here on the large drawing is good enough. Its gap is {gap} pixels.', { gap: num(gap, 1) }) : t('Nobody has drawn this size, so it is the large one, shrunk. Its gap is {gap} pixels, and the edges are grey.', { gap: num(gap, 2) });
  }
  const to = (n: number) => { input.value = String(n); show(n); };
  input.addEventListener('input', () => show(+input.value));
  stops.forEach((b) => b.addEventListener('click', () => to(+b.dataset.n!)));
  const again = () => show(+input.value);
  // it goes through the seven sizes once by itself, so that one sees what the ruler does
  let mine = still.matches; root.addEventListener('pointerdown', () => { mine = true; }); root.addEventListener('keydown', () => { mine = true; }); arrive($('.b-grid', root), async () => { for (const n of [20, 24, 32, 48, 22, 16]) { await wait(1500); if (mine) return; const from = +input.value, t0 = performance.now(); await new Promise<void>((ok) => { const step = (now: number) => { const q = Math.min(1, (now - t0) / 420), at = Math.round(from + (n - from) * (1 - (1 - q) ** 3)); if (mine) return ok(); if (at !== +input.value) to(at); if (q < 1) requestAnimationFrame(step); else ok(); }; requestAnimationFrame(step); }); } }, .6);
  addEventListener('resize', again); again();
}
