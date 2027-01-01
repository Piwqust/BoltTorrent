// A long page on a phone or a tablet: a ring at the edge of the screen fills as one reads, says the name of each part as it is got to, and gives the list of all parts when it is pressed.
import { t } from '../i18n/t';
import { $, $$, clamp, still } from './util';

const OUT = 'cubic-bezier(.22,1,.3,1)';
export function here() {
  if (!matchMedia('(max-width: 1100px)').matches || document.body.dataset.sheet === '/404/') return;
  const parts = $$('main section').map((e) => ({ e, h: $('h1, h2', e) })).filter((p) => p.h && !p.h.closest('dialog, .app') && p.e.parentElement?.closest('section') === null); if (parts.length < 5) return;
  const name = (h: HTMLElement) => (h.innerText || h.textContent!).replace(/\s+/g, ' ').trim();
  const but = document.createElement('button'); but.type = 'button'; but.className = 'whereat'; but.setAttribute('aria-label', t('On this page')); but.setAttribute('aria-haspopup', 'dialog');
  but.innerHTML = '<span aria-hidden="true"><b></b></span><svg viewBox="0 0 52 52" aria-hidden="true"><circle class="all_" cx="26" cy="26" r="18" /><circle class="been_" cx="26" cy="26" r="18" pathLength="1" /><path class="rows_" d="M20.500 21.500h11M20.500 26h11M20.500 30.500h6.500" /></svg>';
  const box = document.createElement('dialog'); box.className = 'sheet_'; box.setAttribute('aria-label', t('On this page')); box.innerHTML = '<div class="grip"><b></b></div><ol></ol>'; $('b', box).textContent = t('On this page');
  document.body.append(but, box); const room = $('span', but), word = $('b', room), list = $('ol', box); let at = -1, hush = 0;
  const rows = parts.map((p, i) => { const li = document.createElement('li'), a = document.createElement('a'); a.href = p.e.id ? `#${p.e.id}` : '#'; a.textContent = name(p.h); a.addEventListener('click', (e) => { e.preventDefault(); box.close(); const go = () => scrollTo({ top: i ? p.h.getBoundingClientRect().top + scrollY - innerHeight * .16 : 0, behavior: 'instant' }); go(); requestAnimationFrame(() => requestAnimationFrame(go)); if (!still.matches) p.h.animate([{ opacity: 0, translate: '0 1.25rem' }, { opacity: 1, translate: '0 0' }], { duration: 520, easing: OUT }); }); li.append(a); list.append(li); return li; });
  const say = (s: string) => { word.textContent = s; room.style.width = `${Math.min(word.offsetWidth, innerWidth - 96)}px`; clearTimeout(hush); hush = window.setTimeout(() => { room.style.width = '0'; }, 1900); };
  // where the parts stand is measured only when the page has become longer or shorter, so that scrolling costs nothing
  let tops: number[] = [], all = 1, last = 0, old = true, ring = ''; new ResizeObserver(() => { old = true; }).observe(document.body); addEventListener('resize', () => { old = true; });
  const look = () => {
    const y = scrollY, h = innerHeight; if (old) { old = false; tops = parts.map((p) => p.h.getBoundingClientRect().top + y); last = parts[parts.length - 1].e.getBoundingClientRect().top + y; all = document.documentElement.scrollHeight - h; }
    const p = clamp(y / all).toFixed(3); if (p !== ring) but.style.setProperty('--p', ring = p); but.classList.toggle('on', y > h * .9 && last - y > h * .55);
    let k = 0; tops.forEach((t, i) => { if (t - y < h * .5) k = i; }); if (k === at) return; const first = at < 0; at = k; rows.forEach((r, i) => { r.classList.toggle('been', i < k); const a = r.firstElementChild!; if (i === k) a.setAttribute('aria-current', 'true'); else a.removeAttribute('aria-current'); }); if (!first && k) say(name(parts[k].h));
  };
  let asked = false; addEventListener('scroll', () => { if (asked) return; asked = true; requestAnimationFrame(() => { asked = false; look(); }); }, { passive: true }); look();

  but.addEventListener('click', () => { box.showModal(); if (!still.matches) box.animate([{ translate: '0 100%' }, { translate: '0 0' }], { duration: 520, easing: OUT }); rows[at]?.scrollIntoView({ block: 'nearest' }); });
  const shut = async (from = 0) => { if (!still.matches) await box.animate([{ translate: `0 ${from}px` }, { translate: '0 100%' }], { duration: 240, easing: 'cubic-bezier(.4,0,1,1)' }).finished; box.close(); box.style.translate = ''; box.style.removeProperty('--dim'); };
  box.addEventListener('click', (e) => { if (e.target === box) void shut(); }); box.addEventListener('cancel', (e) => { e.preventDefault(); void shut(); });
  // it can be thrown down with a finger
  const grip = $('.grip', box); let y0 = 0, y = 0, t0 = 0, held = false; grip.addEventListener('pointerdown', (e) => { held = true; y0 = e.clientY; y = 0; t0 = performance.now(); grip.setPointerCapture(e.pointerId); });
  grip.addEventListener('pointermove', (e) => { if (!held) return; y = Math.max(0, e.clientY - y0); box.style.translate = `0 ${y}px`; box.style.setProperty('--dim', String(1 - clamp(y / box.offsetHeight))); });
  const drop = () => { if (!held) return; held = false; if (y > box.offsetHeight * .35 || y / Math.max(1, performance.now() - t0) > .5) { void shut(y); return; } const was = y; box.style.translate = ''; box.style.removeProperty('--dim'); if (was) box.animate([{ translate: `0 ${was}px` }, { translate: '0 0' }], { duration: 420, easing: OUT }); }; grip.addEventListener('pointerup', drop); grip.addEventListener('pointercancel', drop);
}
