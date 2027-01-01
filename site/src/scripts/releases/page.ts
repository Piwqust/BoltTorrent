// The page Releases: the columns on top, the films of the newest version, and the list of all changes that one can search.
import { esc } from '../../app/kit';
import { dot, t } from '../../i18n/t';
import { $, $$, demo, roll, still, swap } from '../demo';
import { copy, unfold } from '../util';
import { rain, type Change } from './rain';
import { reels } from './reel';

export function releases() {
  const list = $('#versions'), rows = $$<HTMLDetailsElement>('.rl-v', list).reverse(), names = rows.map((r) => r.dataset.v!), last = names.length - 1, scene = $('.rl-scene');
  const cols: Change[][] = rows.map((r) => $$('.rl-body li[data-c]', r).map((li) => ({ li, fixed: li.dataset.c === 'fixed', group: li.closest('section')?.querySelector('h3')?.textContent ?? '', text: $('b', li).textContent!.replace(/[:;：；.。]$/, '') })));
  const where = $('.rl-where', scene), what = $('.rl-what', scene), see = $<HTMLButtonElement>('.rl-see', scene); let pointed: [number, number] = [last, 0];

  /** Goes to a change in the list and lets it light up */
  const open = (i: number, k: number) => { clear(); const { li } = cols[i][k]; if (!rows[i].open) unfold(rows[i]); li.scrollIntoView({ block: 'center', behavior: still.matches ? 'instant' : 'smooth' }); $$('.found_', list).forEach((x) => x.classList.remove('found_')); setTimeout(() => li.classList.add('found_'), still.matches ? 0 : 450); };
  const sky = rain($('.rl-sky', scene), cols, {
    say(i, k) { pointed = [i, k]; const c = cols[i][k]; swap(where, `<b translate="no">${names[i]}</b> ${esc(c.group)}`); what.textContent = dot(c.text); if (!still.matches) what.animate([{ opacity: 0, translate: '0 10px' }, { opacity: 1, translate: '0 0' }], { duration: 420, easing: 'cubic-bezier(.22,1,.3,1)' }); see.hidden = false; },
    open,
  });
  const box = $('.rl-scroll', scene); box.scrollLeft = box.scrollWidth; see.addEventListener('click', () => open(...pointed));
  $$('.rl-axis a', scene).forEach((a, i) => { a.addEventListener('pointerenter', () => sky.hold(i)); a.addEventListener('focus', () => sky.hold(i)); });

  /* ---- which version have you got ---- */
  const have = $<HTMLSelectElement>('#rl-own'), says = $('#rl-own-says'), only = $<HTMLButtonElement>('.rl-only', scene); let own = -1, after = false;
  const mine = () => {
    own = have.value ? names.indexOf(have.value) : -1; const n = cols.slice(own + 1).reduce((a, c) => a + c.length, 0); sky.light(own < 0 ? last : own + 1); only.hidden = own < 0 || own === last; if (after && only.hidden) { after = false; look(); }
    says.textContent = own < 0 ? t('Settings, General, Updates says it.') : own === last ? t('That is the newest one. You have missed nothing.') : t('{n} change has come since. | {n} changes have come since.', { n });
  };
  have.addEventListener('change', mine); only.addEventListener('click', () => { after = true; field.value = ''; look(); list.scrollIntoView({ behavior: still.matches ? 'instant' : 'smooth' }); });

  /* ---- the field over the list ---- */
  const field = $<HTMLInputElement>('#rl-find'), kinds = $$('[data-kind]', list), status = $('.rl-said', list), none = $('.rl-none', list), since = $<HTMLButtonElement>('.rl-since', list), minis = rows.map((r) => $$('.rl-mini i', r)), first = rows.map((r) => r.open); let kind = 'all', was = false;
  function look() {
    const q = field.value.trim().toLowerCase(), words = q.split(/\s+/).filter(Boolean), on = !!q || kind !== 'all' || after, seek = q.length > 1, ranges: Range[] = []; let n = 0; list.classList.toggle('seeks', on);
    rows.forEach((r, i) => {
      let here = 0; cols[i].forEach((c, k) => { const text = c.li.textContent!.toLowerCase(), ok = (kind === 'all' || (kind === 'fixed') === c.fixed) && words.every((x) => text.includes(x)) && (!after || i > own); c.li.hidden = !ok; minis[i][k]?.classList.toggle('hit', on && ok); if (!ok) return; here++;
        if (seek) { const walk = document.createTreeWalker(c.li, NodeFilter.SHOW_TEXT); for (let x = walk.nextNode(); x; x = walk.nextNode()) for (const word of words) { const s = x.nodeValue!.toLowerCase(); for (let p = s.indexOf(word); p >= 0 && ranges.length < 900; p = s.indexOf(word, p + word.length)) { const a = new Range(); a.setStart(x, p); a.setEnd(x, p + word.length); ranges.push(a); } } } });
      n += here; r.hidden = !here; $$('.rl-body section', r).forEach((s) => { s.hidden = !$('li:not([hidden])', s); }); if (on) { if (!was) first[i] = r.open; unfold(r, here > 0 && (seek || after || kind === 'fixed')); } else if (was) unfold(r, first[i]);
    });
    was = on; since.hidden = !after; if (after) $('span', since).textContent = t('After {v}', { v: names[own] }); none.hidden = n > 0; status.textContent = !on ? '' : n ? t('{n} change | {n} changes', { n }) : ''; if (kind === 'fixed' && n) status.textContent += `. ${t('Since 2.9.0 a fix stands with what it belongs to.')}`;
    if ('highlights' in CSS) { CSS.highlights.delete('found'); if (ranges.length) CSS.highlights.set('found', new Highlight(...ranges)); }
  }
  function clear() { if (!was) return; field.value = ''; kind = 'all'; after = false; kinds.forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.kind === 'all'))); look(); }
  let soon = 0; field.addEventListener('input', () => { clearTimeout(soon); soon = window.setTimeout(look, 90); }); field.addEventListener('keydown', (e) => { if (e.key === 'Escape' && field.value) { field.value = ''; look(); } });
  kinds.forEach((b) => b.addEventListener('click', () => { kind = b.dataset.kind!; kinds.forEach((x) => x.setAttribute('aria-pressed', String(x === b))); look(); })); since.addEventListener('click', () => { after = false; look(); field.focus(); }); $('.rl-clear', list).addEventListener('click', () => { clear(); field.focus(); });
  // a press on a square of a row goes to that change, without closing the row
  rows.forEach((r, i) => $('.rl-mini', r).addEventListener('click', (e) => { const k = minis[i].indexOf(e.target as HTMLElement); if (k >= 0) { e.preventDefault(); open(i, k); } }));

  /* ---- addresses such as #2.9.4 ---- */
  const go = (smooth = true) => { const h = decodeURIComponent(location.hash.slice(1)), i = names.indexOf(h); if (i < 0 && h !== `all-${names[last]}`) return; clear(); if (i < last) unfold(rows[i < 0 ? last : i]); requestAnimationFrame(() => document.getElementById(h)!.scrollIntoView({ behavior: smooth && !still.matches ? 'smooth' : 'instant' })); };
  addEventListener('hashchange', () => go()); document.addEventListener('click', (e) => { const a = (e.target as Element).closest('a'); if (a?.hash && a.hash === location.hash && a.pathname === location.pathname) { e.preventDefault(); go(); } });
  reels(document); if (location.hash) go(false); if (have.value) mine();
  next(names); feed();
}

/** How the next version comes: it is found, fetched, checked and put in, and nobody has to press anything */
function next(names: string[]) {
  demo($('[data-scene="next"]'), (d, card) => {
    const blk = $('.blk', card), v = $('.nx-v', card), now = $('.nx-now', card), say = $('.say', card), [old, fresh] = names.slice(-2), bar = $('.nx-fill', card);
    const set = (s: string, a: string, b: string) => { blk.dataset.s = s; swap(now, a); swap(say, b); };
    const run = () => {
      blk.classList.remove('in_'); if (v.textContent !== old) v.textContent = old; bar.style.scale = '0 1'; set('look', t('Is there a new one?'), t('It asks twice a day.'));
      d.later(1.9, () => { set('fetch', t('Fetching {v}', { v: fresh }), t('In the background, while you go on.')); bar.style.scale = '1 1'; }); d.later(4.4, () => set('check', t('Is it ours?'), t('The signature has to match. A file without it is never run.')));
      d.later(6.9, () => set('wait', t('Waiting for a quiet moment'), t('You quit, you start, or the window has been hidden for ten minutes.'))); d.later(9.6, () => { set('done', t('It is new'), t('Your list and your settings are as they were.')); blk.classList.add('in_'); roll(v, fresh); });
    }; v.textContent = old;
    return { rest: 15, auto() { run(); d.again(14); }, go: run, still() { v.textContent = fresh; bar.style.scale = '1 1'; blk.classList.add('in_'); set('done', t('It is new'), t('Your list and your settings are as they were.')); } };
  });
}
/** The feed of versions: a new one comes in on top */
function feed() {
  demo($('[data-scene="feed"]'), (d, card) => {
    const ul = $('.fd', card), all = $$('li', ul), H = 76; let k = 0;
    const lay = (n: number, quick = false) => all.forEach((li, i) => { const y = i - (all.length - n); li.style.transition = quick ? 'none' : ''; li.style.transform = `translateY(${Math.max(-1, y) * H}px)`; li.style.opacity = y < 0 || y > 2 ? '0' : '1'; li.classList.toggle('new_', y === 0 && !quick); });
    lay(still.matches ? all.length : 3, true); const b = $<HTMLButtonElement>('[data-copy]', card); b.addEventListener('click', async () => { await copy(b.dataset.copy!); swap($('.sw', b), t('Copied. Now RSS, Add feed')); d.taken = true; });
    return { auto() { k = 0; lay(3); const more = () => { k++; lay(3 + k); if (3 + k < all.length) d.later(2.6, more); else d.again(5); }; d.later(1, more); }, still() {} };
  });
}
