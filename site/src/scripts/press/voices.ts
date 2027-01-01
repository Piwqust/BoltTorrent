// One voice after the other in large words. A word that the next one says too does not go: it turns lemon and glides to its new place.
import { lang } from '../../i18n/t';
import { $, $$, OUT, loopSeen, still } from '../demo';

interface Word { key: string; e: HTMLElement }
/** Cut where a line may break; Chinese has no spaces, so the browser says where its words end */
const cut = (s: string): string[] => (lang === 'zh' && 'Segmenter' in Intl ? [...new Intl.Segmenter('zh', { granularity: 'word' }).segment(s)].reduce<string[]>((a, x) => { if (x.isWordLike || !a.length) a.push(x.segment); else a[a.length - 1] += x.segment; return a; }, []) : s.split(/\s+/)), key = (w: string) => w.toLowerCase().replace(/[^\p{L}\p{N}&]/gu, '');

export function voices() {
  const root = $('.pr-stage'), box = $('.pr-words', root), items = $$('.pr-all li', root), picks = $$<HTMLButtonElement>('.pr-pick button', root), texts = items.map((i) => $('blockquote', i).textContent!.trim()), STAY = 6.4; let at = -1, words: Word[] = [], q = 0, held = false, over = false;
  root.classList.add('lives');
  const lay = (k: number) => { const l = document.createElement('p'), sep = lang === 'zh' ? '' : ' ', out: Word[] = []; cut(texts[k]).forEach((w, i) => { if (i && sep) l.append(sep); const e = document.createElement('span'); e.textContent = w; l.append(e); out.push({ key: key(w), e }); }); return { l, out }; };
  // all quotes get the room of the longest, so that nothing below moves
  const fit = () => { let h = 0; texts.forEach((_, k) => { const { l } = lay(k); l.style.visibility = 'hidden'; box.append(l); h = Math.max(h, l.offsetHeight); l.remove(); }); box.style.minHeight = `${h}px`; };
  function show(k: number) {
    if (k === at) return; const first = at < 0; at = k; q = 0; items.forEach((i, n) => i.classList.toggle('on', n === k)); picks.forEach((b, n) => b.setAttribute('aria-pressed', String(n === k)));
    const row = picks[k].parentElement!; if (row.scrollWidth > row.clientWidth) row.scrollTo({ left: picks[k].offsetLeft - 40, behavior: still.matches ? 'instant' : 'smooth' });
    const old = words, was = old.map((w) => w.e.getBoundingClientRect()), { l, out } = lay(k), gone = $('p', box) as HTMLElement | null; $$('.going', box).forEach((e) => e.remove()); if (gone) { gone.classList.add('going'); } box.prepend(l); words = out; if (still.matches) { gone?.remove(); return; }
    const now = out.map((w) => w.e.getBoundingClientRect()), free = new Set(old.keys()); let fresh = 0;
    out.forEach((w, i) => {
      // the nearest of the same words goes there
      let best = -1, d = 1e9; if (w.key.length > 1) for (const j of free) if (old[j].key === w.key) { const f = Math.hypot(was[j].left - now[i].left, was[j].top - now[i].top); if (f < d) { d = f; best = j; } }
      if (best >= 0) { free.delete(best); old[best].e.style.visibility = 'hidden'; const dx = was[best].left - now[i].left, dy = was[best].top - now[i].top; w.e.classList.add('same'); w.e.animate([{ transform: `translate(${dx}px,${dy}px)`, color: '#ececee' }, { transform: `translate(${dx}px,${dy}px)`, color: '#e4f21a', offset: .22 }, { transform: 'none', color: '#e4f21a' }], { duration: 1150, easing: 'cubic-bezier(.45,0,.1,1)', fill: 'backwards' }); setTimeout(() => w.e.classList.remove('same'), 3000); }
      else w.e.animate([{ opacity: 0, translate: '0 .45em' }, { opacity: 1, translate: '0 0' }], { duration: 560, delay: (first ? 120 : 620) + fresh++ * 38, easing: OUT, fill: 'backwards' });
    });
    if (gone) { [...free].forEach((j, n) => old[j].e.animate([{ opacity: 1, translate: '0 0' }, { opacity: 0, translate: '0 -.35em' }], { duration: 260, delay: n * 12, easing: 'ease-in', fill: 'forwards' })); setTimeout(() => gone.remove(), 260 + free.size * 12 + 40); }
  }
  picks.forEach((b, k) => b.addEventListener('click', () => { held = true; show(k); root.classList.add('held_'); }));
  // who reads or has chosen a voice is not hurried
  root.addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse') over = true; }, true); root.addEventListener('pointerleave', () => { over = false; }); root.addEventListener('focusin', (e) => { if ((e.target as Element).matches(':focus-visible')) over = true; }); root.addEventListener('focusout', () => { over = false; });
  fit(); show(0); let wide = innerWidth; addEventListener('resize', () => { if (innerWidth !== wide) { wide = innerWidth; fit(); } }); void document.fonts.ready.then(fit);
  loopSeen(root, (dt) => { if (still.matches) return; if (!over) q += dt / (held ? STAY * 2.5 : STAY); picks[at].style.setProperty('--q', String(Math.min(1, q))); if (q >= 1) { held = false; root.classList.remove('held_'); show((at + 1) % items.length); } }, '-10% 0px');
}
