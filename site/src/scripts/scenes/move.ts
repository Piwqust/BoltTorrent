// The move from qBittorrent (components/scenes/Move.astro). The numbers are an example.
import { ic } from '../../app/kit';
import { num, t, w } from '../../i18n/t';
import { $, $$, LEMON, OUT, demo, inside, outQ, still, swap } from '../demo';

const KEEP: [icon: string, t: string, n: number, unit?: string][] = [['layers', w('Torrents'), 1204], ['folder', w('Categories'), 18], ['tag', w('Tags'), 31], ['gauge', w('Speed limits'), 12], ['radio-tower', w('Trackers of your own'), 46], ['chart-column', w('Uploaded in all'), 12.4, w('TB')]];
const words = (n: number, unit?: string) => (unit ? `${num(n, 1)} ${t(unit)}` : num(Math.round(n)));
export function move(card = document.querySelector<HTMLElement>('[data-scene="move"]')) {
  demo(card, (d, card) => {
    const q = $('.q', card), b = $('.b', card), btn = $('.gap button', card), state = $('.hd .sw', b), disk = $('.disk .sw', card), wires = $<SVGSVGElement>('.wires', card); $('.rows', q).innerHTML = $('.rows', b).innerHTML = KEEP.map(([icon, name, n, u]) => `<div class="rw">${ic(icon, 20)}<span>${t(name)}</span><b>${words(n, u)}</b></div>`).join(''); const L = $$('.rw', q), R = $$('.rw', b); let done = false;
    const wire = () => { const W = wires.clientWidth, a = inside(q, wires), c = inside(b, wires); wires.setAttribute('viewBox', `0 0 ${W || 1} 64`); wires.innerHTML = [[a.x + a.w / 2, '#ffffff38', 0], [c.x + c.w / 2, LEMON, 1]].map(([x, s, late]) => `<path ${late ? 'class="late"' : ''} pathLength="1" stroke="${s}" d="M${x} 1V63" ${late ? `style="stroke-dasharray:1.02;stroke-dashoffset:${done ? 0 : 1.02};transition:stroke-dashoffset .7s ${OUT}"` : ''}/>`).join(''); }; wire(); addEventListener('resize', wire);
    const line = (on: boolean) => { const l = $<SVGPathElement>('.late', wires); if (l) l.style.strokeDashoffset = on ? '0' : '1.02'; }, say = (s: string) => { btn.textContent = s; };
    const fresh = () => { done = false; card.classList.remove('done'); R.forEach((r) => r.classList.remove('in')); $$('.chip_', card).forEach((c) => c.remove()); swap(state, t('empty')); swap(disk, t('Your files lie here')); line(false); say(t('Bring over')); }; fresh();
    const go = () => {
      if (done || R[0].classList.contains('in')) fresh(); swap(state, t('bringing over…')); say(t('Bringing over…'));
      L.forEach((l, i) => d.later(.15 + i * .2, () => {
        const a = inside(l, card), z = inside(R[i], card), chip = l.cloneNode(true) as HTMLElement; chip.classList.add('chip_'); chip.style.width = `${a.w}px`; card.append(chip); l.animate([{ opacity: .35 }, { opacity: 1 }], { duration: 700, easing: 'ease-out' }); const up = Math.min(46, Math.abs(z.x - a.x) * .1);
        chip.animate([{ transform: `translate(${a.x}px,${a.y}px)` }, { transform: `translate(${a.x + 8}px,${a.y - 6}px) scale(1.02)`, offset: .16, easing: 'cubic-bezier(.55,0,.35,1)' }, { transform: `translate(${(a.x + z.x) / 2}px,${(a.y + z.y) / 2 - up}px) rotate(-1.6deg) scale(1.02)`, offset: .56, easing: 'cubic-bezier(.3,0,.2,1)' }, { transform: `translate(${z.x}px,${z.y}px)` }], { duration: still.matches ? 1 : 900, fill: 'both' }).onfinish = () => {
          if (!chip.isConnected) return; chip.remove(); const r = R[i], [, , n, u] = KEEP[i], e = $('b', r), t0 = performance.now(); r.classList.add('in'); const run = (now: number) => { const k = outQ((now - t0) / 700); if (k < 1 && !still.matches && r.classList.contains('in')) { e.textContent = words(n * k, u); requestAnimationFrame(run); } else e.textContent = words(n, u); }; requestAnimationFrame(run);
        };
      }));
      d.later(2.35, () => { done = true; card.classList.add('done'); swap(state, t('everything is here')); swap(disk, t('They still do, and nothing was copied')); line(true); say(t('Once more')); });
    };
    return { rest: 12, auto() { fresh(); d.later(.9, go); d.again(12.5); }, go, still() { R.forEach((r) => r.classList.add('in')); done = true; card.classList.add('done'); swap(state, t('everything is here')); line(true); } };
  }, { delay: .2 });
}
