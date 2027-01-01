// The wall of awards. One after the other leaves its place, comes to the middle and comes to life there; the one before goes back. The pointer, a finger or the keys choose.
import { awards, SECRET } from '../../data/awards';
import { awardOf, refusals } from '../../data/awards-cabinet';
import { t } from '../../i18n/t';
import { $, $$, OUT, Spring, clamp, loopSeen, put, still, swap } from '../demo';
import { Player } from './player';

export function wall(root: HTMLElement) {
  const cells = $$<HTMLButtonElement>('.aw-cell', root), big = $('.aw-big', root), pic = $<HTMLImageElement>('img', big), name = $('.aw-name', root), how = $('.aw-how', root), group = $('.aw-group', root), lift = $<HTMLButtonElement>('.aw-lift', root), film = new Player(), air = new Map<HTMLElement, HTMLImageElement>();
  let now = cells.find((c) => c.ariaSelected === 'true')!, mine = false, next = 1.1, T = 0, step = 0, lent = 0, tries = 0, address = 0; const covered = () => 'covered' in now.dataset, id = () => now.dataset.id ?? 'hidden';

  /** A trophy flies between its place and the middle; one that is sent back on the way turns round where it is */
  function fly(c: HTMLElement, up: boolean, done: () => void) {
    const img = $<HTMLImageElement>('img', c), b = big.getBoundingClientRect(), a = img.getBoundingClientRect(), o = root.getBoundingClientRect(), home = `translate(${a.left + a.width / 2 - b.left - b.width / 2}px,${a.top + a.height / 2 - b.top - b.height / 2}px) scale(${a.width / b.width})`; let e = air.get(c), from = up ? home : 'none';
    if (e) from = getComputedStyle(e).transform; else { e = img.cloneNode() as HTMLImageElement; e.loading = 'eager'; e.className = 'aw-air'; Object.assign(e.style, { left: `${b.left - o.left - root.clientLeft}px`, top: `${b.top - o.top - root.clientTop}px`, width: `${b.width}px`, height: `${b.height}px` }); root.append(e); air.set(c, e); }
    const el = e; el.getAnimations().forEach((x) => { x.onfinish = null; x.cancel(); }); el.style.zIndex = up ? '7' : '6'; el.animate([{ transform: from }, { transform: up ? 'none' : home }], { duration: up ? 560 : 480, easing: up ? 'cubic-bezier(.3,1.12,.4,1)' : OUT, fill: 'both' }).onfinish = () => { el.remove(); air.delete(c); done(); };
  }
  function words(quick = false) {
    const a = awardOf.get(now.dataset.id ?? ''), set = quick ? (e: HTMLElement, s: string) => put(e, s) : swap; lift.hidden = !!a; big.classList.toggle('covered', !a); set(group, a ? t(a.group) : t('Secret')); set(name, a ? t(a.name) : '???'); how.textContent = a ? t(a.how) : t('Covered. Number {n} of 19.', { n: now.dataset.covered! });
  }
  const land = (c: HTMLElement) => { if (c !== now) return; pic.src = $<HTMLImageElement>('img', c).src; big.classList.add('here'); void film.play(big, id(), true); };
  function show(c: HTMLButtonElement) {
    if (c === now) return; const old = now; now = c; old.ariaSelected = 'false'; old.tabIndex = -1; c.ariaSelected = 'true'; c.tabIndex = 0; film.stop(); big.classList.remove('here'); tug.set(0); lean.set(0); pose(); words();
    if (still.matches) { old.classList.remove('out'); c.classList.add('out'); land(c); return; }
    c.classList.add('out'); fly(old, false, () => { if (old !== now) old.classList.remove('out'); }); fly(c, true, () => land(c));
  }
  /** The visitor has chosen: the address says it, and the wall waits before it goes on */
  const choose = (c: HTMLButtonElement) => { mine = true; next = T + 7; show(c); clearTimeout(address); address = window.setTimeout(() => { try { history.replaceState(history.state, '', c.dataset.id ? `#${c.dataset.id}` : location.pathname); } catch { /* the browser has had enough of it for now */ } }, 350); };

  root.addEventListener('pointerover', (e) => { const c = (e.target as Element).closest<HTMLButtonElement>('.aw-cell'); clearTimeout(lent); if (c && e.pointerType === 'mouse') lent = window.setTimeout(() => choose(c), 110); });
  root.addEventListener('pointerleave', () => { clearTimeout(lent); mine = false; next = T + 3.5; }); root.addEventListener('pointermove', () => { if (mine) next = T + 7; });
  root.addEventListener('focusin', (e) => { const c = e.target as HTMLButtonElement; if (c.matches('.aw-cell:focus-visible')) choose(c); });
  root.addEventListener('click', (e) => { const c = (e.target as Element).closest<HTMLButtonElement>('.aw-cell'); if (!c) return; if (c === now && covered()) pull(); choose(c); });
  root.addEventListener('keydown', (e) => {
    const c = cells.indexOf(e.target as HTMLButtonElement); if (c < 0 || e.ctrlKey || e.metaKey || e.altKey) return; let to: HTMLButtonElement | undefined;
    if (e.key === 'ArrowRight') to = cells[(c + 1) % cells.length]; else if (e.key === 'ArrowLeft') to = cells.at(c - 1); else if (e.key === 'Home') to = cells[0]; else if (e.key === 'End') to = cells.at(-1);
    else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { // the nearest one in the next row, over the middle too
      const mid = (b: Element) => { const r = b.getBoundingClientRect(); return [r.left + r.width / 2, r.top]; }, [x, y] = mid(cells[c]), way = e.key === 'ArrowUp' ? -1 : 1, beyond = cells.map((b) => ({ b, m: mid(b) })).filter((o) => (o.m[1] - y) * way > 4);
      to = beyond.sort((p, q) => Math.abs(p.m[0] - x) * 3 + Math.abs(p.m[1] - y) - Math.abs(q.m[0] - x) * 3 - Math.abs(q.m[1] - y))[0]?.b;
    } else return; e.preventDefault(); to?.focus();
  });

  /* ---- the cloth: it can be pulled, by hand or by the button, and it does not come off ---- */
  const tug = new Spring(0, 320, .38), lean = new Spring(0, 260, .4); let held = false; const pose = () => { big.style.transform = Math.abs(tug.x) + Math.abs(lean.x) > .05 ? `translateY(${(-tug.x * .35).toFixed(1)}px) skewX(${(-lean.x).toFixed(2)}deg) scaleY(${(1 + tug.x * .0016).toFixed(4)})` : ''; };
  const refuse = () => { how.textContent = t(refusals[tries % refusals.length]); tries++; }; function pull() { tug.v = 900; lean.v = tries % 2 ? 70 : -70; refuse(); }
  lift.addEventListener('click', () => { mine = true; next = T + 9; pull(); });
  big.addEventListener('pointerdown', (e) => {
    if (!covered() || e.button) return; e.preventDefault(); big.setPointerCapture(e.pointerId); held = true; let far = 0;
    const go = (v: PointerEvent) => { const dx = v.clientX - e.clientX, dy = e.clientY - v.clientY; far = Math.max(far, Math.hypot(dx, dy)); tug.set(110 * (1 - Math.exp(-Math.max(0, dy) / 170))); lean.set(clamp(dx / 22, -9, 9)); pose(); }, done = () => { held = false; big.removeEventListener('pointermove', go); big.removeEventListener('pointerup', done); big.removeEventListener('pointercancel', done); tug.to = lean.to = 0; if (far < 6) pull(); else refuse(); next = T + 9; };
    big.addEventListener('pointermove', go); big.addEventListener('pointerup', done); big.addEventListener('pointercancel', done);
  });

  const byHash = () => { const c = cells.find((b) => b.dataset.id === location.hash.slice(1)); if (c) { mine = true; next = T + 12; show(c); } }; addEventListener('hashchange', byHash); addEventListener('resize', () => air.forEach((e) => e.getAnimations().forEach((a) => a.finish())));
  now.classList.add('out'); land(now); byHash();
  new IntersectionObserver((r) => film.rest(!r[r.length - 1].isIntersecting)).observe(big);
  loopSeen(root, (dt) => { T += dt; if (!held) { tug.step(dt); lean.step(dt); pose(); } if (still.matches || T < next) return; step++; next = T + 4.4; const l = cells.filter((c) => !c.classList.contains('not_')); const k = (step * 17 + 39) % awards.length, c = cells[step % 9 === 8 ? awards.length + step % SECRET : k]; show(l.includes(c) ? c : l[step % l.length] ?? c); });
  return { /** Shows only what one holds, or everything */ only(has?: Set<string>) { cells.forEach((c) => c.classList.toggle('not_', !!has && !has.has(c.dataset.id ?? ''))); } };
}
