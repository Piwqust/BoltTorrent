// Which system is meant: one answer for the whole page. And what happens after a file was pressed: the card says what to do with it.
import { t, to } from '../../i18n/t';
import { $, $$, OUT, still } from '../demo';
import { copy } from '../util';

const html = document.documentElement, OS = ['windows', 'mac', 'linux', 'server'];
export function system(os: string) {
  if (!OS.includes(os)) os = 'windows'; html.dataset.sys = os; if (os !== 'server') html.dataset.os = os; $$<HTMLInputElement>('input[name^=sys]').forEach((r) => { r.checked = r.value === os; }); $$('.dl-seg').forEach((s) => s.dispatchEvent(new Event('change'))); $('#dl-next').hidden = true;
}
export function page() {
  const next = $('#dl-next'); system(html.dataset.sys ?? 'windows');
  $$('.dl-seg').forEach((s) => s.addEventListener('change', (e) => { const i = e.target as HTMLInputElement; if (!i.matches?.('input')) return; const y = s.getBoundingClientRect().top; system(i.value); scrollBy({ top: s.getBoundingClientRect().top - y, behavior: 'instant' }); const card = $(`.dl-card.on-${i.value}`); if (!still.matches && s.closest('#take')) card.animate([{ opacity: 0, translate: '0 14px' }, { opacity: 1, translate: '0 0' }], { duration: 420, easing: OUT }); }));

  /* A Mac with Chrome knows which chip it has. Safari and Firefox do not tell; there the two names in About This Mac do */
  type Data = { getHighEntropyValues?: (k: string[]) => Promise<{ architecture?: string }>; platform?: string }; const data = (navigator as Navigator & { userAgentData?: Data }).userAgentData;
  if (data?.platform === 'macOS') data.getHighEntropyValues?.(['architecture']).then(({ architecture: a }) => { if (a !== 'arm' && a !== 'x86') return; $('#dl-chip').textContent = a === 'arm' ? t('Your browser says it is Apple silicon.') : t('Your browser says it is an Intel.'); if (a === 'x86') $$('.dl-card.on-mac .dl-big').forEach((b) => b.classList.toggle('k', b.dataset.place === 'second')); }).catch(() => {});

  $$<HTMLAnchorElement>('a[data-after]').forEach((a) => a.addEventListener('click', (e) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.button) return; const { after = '', name = '' } = a.dataset; $('[data-file]', next).textContent = name; $<HTMLAnchorElement>('[data-again]', next).href = a.href; $$('[data-steps]', next).forEach((o) => { o.hidden = o.dataset.steps !== after; }); $$('[data-cmd]', next).forEach((c) => { c.textContent = c.dataset.cmd!.replace('{file}', name); }); next.hidden = false;
    if (!still.matches) { next.animate([{ opacity: 0, translate: '0 -18px' }, { opacity: 1, translate: '0 0' }], { duration: 520, easing: OUT }); $$(`[data-steps="${after}"] li`, next).forEach((li, i) => li.animate([{ opacity: 0, translate: '0 16px' }, { opacity: 1, translate: '0 0' }], { duration: 460, delay: 160 + i * 110, easing: OUT, fill: 'backwards' })); $('.dl-ok path', next).animate([{ translate: '0 -26px', opacity: 0 }, { translate: '0 3px', opacity: 1, offset: .6 }, { translate: '0 0' }], { duration: 620, easing: OUT }); }
    if (e.detail === 0) next.focus({ preventScroll: true }); next.scrollIntoView({ block: 'nearest' });
  }));

  /* On a phone: hand the link on, with the phone's own sheet where it has one */
  const share = $('#dl-share'), word = $('span', share), here = new URL(to('/download/'), location.href).href, can = 'share' in navigator; if (can) word.textContent = t('Share the link');
  share.addEventListener('click', async () => { if (can) { try { await navigator.share({ title: 'BoltTorrent', url: here }); return; } catch (e) { if ((e as Error).name === 'AbortError') return; } } await copy(here); word.textContent = t('Copied'); });
  $$('button[data-copy]').forEach((b) => { const was = b.textContent; let wait = 0; b.addEventListener('click', () => { void copy(b.dataset.copy!); b.textContent = t('Copied'); b.setAttribute('data-done', ''); clearTimeout(wait); wait = window.setTimeout(() => { b.textContent = was; b.removeAttribute('data-done'); }, 1600); }); });
}
