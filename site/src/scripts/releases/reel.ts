// The films of a version, one after the other, each once. They play only while they are seen, and only one on the whole page.
import { t } from '../../i18n/t';
import { $, $$, onScreen, still } from '../util';

// who asks for less motion or for less data presses the button
const quiet = () => still.matches || !!(navigator as Navigator & { connection?: { saveData?: boolean } }).connection?.saveData;
let now: (() => void) | undefined;

export function reels(root: ParentNode) {
  for (const box of $$('[data-reel]', root)) {
    const pics = $$('.reel-one', box), items = $$('.reel-list li', box), names = items.map((i) => $<HTMLButtonElement>('button', i)), go = $(':scope .reel-go', box) as HTMLButtonElement | null, files: Promise<Blob>[] = [];
    let at = 0, turn = 0, timer = 0, url = '', playing = false, halted = false, seen = false;
    const clear = () => { turn++; clearTimeout(timer); $$('.moving', box).forEach((m) => m.remove()); box.classList.remove('runs'); if (url) { URL.revokeObjectURL(url); url = ''; } };
    const said = (on: boolean) => { playing = on; go?.setAttribute('aria-pressed', String(on)); go?.setAttribute('aria-label', on ? t('Stop the films') : t('Play the films')); };
    const stop = () => { clear(); said(false); if (now === stop) now = undefined; };
    const show = (k: number) => {
      if (k === at) return; const was = pics[at], next = pics[k]; at = k;
      pics.forEach((p) => p.classList.remove('under')); was.classList.add('under'); was.classList.remove('on'); next.classList.add('on'); items.forEach((i, n) => i.classList.toggle('on', n === k)); names.forEach((b, n) => b.setAttribute('aria-pressed', String(n === k)));
      if (still.matches) was.classList.remove('under'); else next.animate([{ clipPath: 'inset(0 0 0 100%)' }, { clipPath: 'inset(0)' }], { duration: 480, easing: 'cubic-bezier(.3,0,.1,1)' }).onfinish = () => was.classList.remove('under');
    };
    const play = async (k = at) => {
      if (now && now !== stop) now(); now = stop; clear(); said(true); show(k); const mine = turn, pic = pics[k], film = pic.dataset.film, ms = film ? Number(pic.dataset.ms) : 5200;
      if (film) {
        files[k] ??= fetch(film).then((r) => r.blob()); const blob = await files[k].catch(() => undefined); if (mine !== turn) return; if (!blob) { delete files[k]; stop(); return; }
        // an address of its own for each showing: a film the browser knows would go on from where it was
        const img = new Image(); img.className = 'moving'; img.alt = ''; img.src = url = URL.createObjectURL(blob); await img.decode().catch(() => {}); if (mine !== turn) return; pic.append(img);
      }
      box.style.setProperty('--ms', `${ms}ms`); void box.offsetWidth; box.classList.add('runs'); timer = window.setTimeout(() => { if (quiet()) stop(); else void play((k + 1) % pics.length); }, ms);
    };
    names.forEach((b, k) => b.addEventListener('click', () => { halted = false; if (quiet() && !pics[k].dataset.film) { stop(); show(k); } else void play(k); }));
    go?.addEventListener('click', () => { halted = playing; if (playing) stop(); else void play(); });
    onScreen($('.reel-pic', box), (on) => { seen = on; if (!on) { if (playing) stop(); } else if (!halted && !quiet() && !document.hidden) void play(); }, '-30% 0px');
    document.addEventListener('visibilitychange', () => { if (document.hidden) { if (playing) stop(); } else if (seen && !halted && !quiet() && !now) void play(); });
  }
}
