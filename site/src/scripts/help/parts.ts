// The smaller parts of the page Help: the list What to fix, the folder that opens level by level, the six things of a good report, and what copies.
import { ic } from '../../app/kit';
import { paths, ways } from '../../data/help';
import { t } from '../../i18n/t';
import { $, $$, Hand, arrive, demo, inside, put, still, swap } from '../demo';
import { copy } from '../util';

/** One trouble after another is ended by its button, the number falls, and with the last one the triangle goes */
export function fixes(root = $('.hx-card')) {
  demo(root, (d, card) => {
    const list = $$('li', card), blk = $('.blk', card), n = $('.hx-tri b', card), head = $('.hx-head .sw', card), hand = new Hand(card); let left = list.length;
    const count = () => { put(n, String(left)); swap(head, left ? t('{n} trouble | {n} troubles', { n: left }) : ''); blk.classList.toggle('none_', !left); };
    const end = (e: HTMLElement) => { if (e.classList.contains('done_')) return; e.classList.add('done_'); left--; put(n, String(left)); swap(head, left ? t('{n} trouble | {n} troubles', { n: left }) : ''); d.later(.75, () => { e.classList.add('gone_'); d.later(.35, count); }); }, reset = () => { list.forEach((e) => e.classList.remove('done_', 'gone_')); left = list.length; count(); };
    list.forEach((e) => $$('button', e).forEach((b) => b.addEventListener('click', () => { d.taken = true; d.clear(); hand.show(false); list.filter((x) => x.classList.contains('done_') && !x.classList.contains('gone_')).forEach((x) => x.classList.add('gone_')); end(e); if (still.matches) { e.classList.add('gone_'); count(); } const back = () => { reset(); d.again(3); }; d.later(left ? 14 : 5, back); }))); count();
    return { auto() { list.forEach((e, i) => d.later(.8 + i * 2.5, () => { const b = $('button', e), p = inside(b, card); hand.at ??= [card.clientWidth * .7, card.clientHeight - 30]; hand.show(true); hand.to(p.x + p.w * .7, p.y + p.h * .65, .8); d.later(.9, () => { hand.tap(); b.classList.add('push_'); d.later(.16, () => b.classList.remove('push_')); end(e); }); })); d.later(8.2, () => hand.show(false)); d.later(11.5, reset); d.again(12.5); }, frame(dt) { hand.step(dt); } };
  }, { delay: .7 });
}

/** The way to the folder unfolds level by level, and then what lies in it */
export function folders(root = $('#folder')) {
  type Os = keyof typeof ways; const way = $('.hf-way', root), files = $$('.hf-files li', root), path = $('.hf-path code', root), but = $('.hf-path button', root), radios = $$<HTMLInputElement>('[name=hf-os]', root); let os: Os = (document.documentElement.dataset.os as Os) ?? 'windows';
  const open = (e: HTMLElement, i: number, ms = 60) => { if (!still.matches) e.animate([{ opacity: 0, translate: '-14px -10px' }, { opacity: 1, translate: '0 0' }], { duration: 440, delay: i * ms, easing: 'cubic-bezier(.22,1,.3,1)', fill: 'backwards' }); };
  const show = (run = true) => { const l = ways[os]; way.innerHTML = l.map((x, i) => `<li style="--i:${i}">${ic('folder-open', 20)}<span>${x}</span></li>`).join(''); $('.hf-files', root).style.setProperty('--i', String(l.length)); put(path, paths[os]); but.dataset.copy = paths[os]; but.setAttribute('aria-label', t('Copy the path')); $$('[data-for-os]', root).forEach((e) => { e.hidden = e.dataset.forOs !== os; }); if (run) { $$('li', way).forEach((e, i) => open(e, i, 90)); files.forEach((e, i) => open(e, i + l.length * 1.6, 55)); } };
  radios.forEach((x) => { x.checked = x.value === os; x.addEventListener('change', () => { os = x.value as Os; show(); }); }); radios.find((x) => x.checked)?.dispatchEvent(new Event('change', { bubbles: true })); arrive($('.hf-tree', root), () => show(), .4);
}

/** What one has for a report is ticked off */
export function ready(root = $('#report')) {
  const boxes = $$<HTMLInputElement>('.hr input', root), said = $('.hr-n', root), h = $('.hr-h', root); arrive(h, () => h.classList.add('struck_'), 1);
  boxes.forEach((b) => b.addEventListener('change', () => { const n = boxes.filter((x) => x.checked).length; said.textContent = !n ? t('Tick what you have.') : n === boxes.length ? t('That is all somebody needs.') : t('{n} of {all}', { n, all: boxes.length }); said.classList.toggle('all_', n === boxes.length); }));
}

export function copies(root = $('#main')) { $$<HTMLButtonElement>('[data-copy]', root).forEach((b) => { const was = b.textContent!; let wait = 0; b.addEventListener('click', async () => { await copy(b.dataset.copy!); b.textContent = t('Copied'); clearTimeout(wait); wait = window.setTimeout(() => { b.textContent = was; }, 1600); }); }); }
