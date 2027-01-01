// A hundred swarms of each kind, run here and now with the same simulation as the one on top of the page. The line is dragged along two histograms, which are counted beforehand.
import { FINISH, LEAVES } from '../../data/how-it-works';
import { num, t } from '../../i18n/t';
import { $, $$, arrive, clamp, io, lerp, loop, put, still } from '../demo';
import { PIECES, trial, type Order } from './sim';

export function hundred(root = $('#hundred')) {
  const range = $<HTMLInputElement>('input[type=range]', root), chart = $('.hh-chart', root), n_ = $('.hh-n', root), said = $('.hh-said', root), lanes = (['rare', 'row'] as Order[]).map((k) => { const e = $(`[data-lane=${k}]`, root); return { k, cells: $$('.hh-cells i', e), count: $('.hh-count', e) }; }); let id = 0, round = 0, was = LEAVES;
  const go = () => {
    cancelAnimationFrame(id); const v = Number(range.value), sum = [0, 0]; let n = 0; was = v; chart.style.setProperty('--at', String((v - 60) / 240)); chart.classList.toggle('near_end', v > 275); put(n_, String(v)); put(said, t('The seed leaves after {n} pieces. That is {c} copies of the file.', { n: v, c: num(+(v / PIECES).toFixed(2)) })); range.setAttribute('aria-valuetext', t('The seed leaves after {n} pieces', { n: v }));
    if (!round) lanes.forEach((l) => put(l.count, String(FINISH[l.k][(v - 60) / 5])));
    // as many as fit into one picture; each of them is a whole swarm
    const step = () => { const t0 = performance.now(); while (n < 100 && performance.now() - t0 < 10) { lanes.forEach((l, j) => { const w = trial(1 + n + round * 100, l.k, v).whole; l.cells[n].className = w ? 'whole' : ''; if (w) sum[j]++; }); n++; } if (n < 100) id = requestAnimationFrame(step); else lanes.forEach((l, j) => put(l.count, String(sum[j]))); }; step();
  };
  let stop: (() => void) | undefined; const halt = () => { stop?.(); stop = undefined; };
  range.addEventListener('input', () => { halt(); go(); }); $('.hh-again', root).addEventListener('click', () => { halt(); round++; lanes.forEach((l) => l.cells.forEach((c, i) => { if (!still.matches) c.animate([{ scale: .2, opacity: 0 }, { scale: 1, opacity: 1 }], { duration: 380, delay: (i % 10 + Math.floor(i / 10)) * 16, easing: 'cubic-bezier(.22,1,.3,1)', fill: 'backwards' }); })); go(); });
  go();
  // once, when it is got to, the line goes to where the second kind begins to finish, and back
  arrive(chart, () => { if (still.matches) return; let q = 0; stop = loop((dt) => { q += dt; const v = Math.round((q < 2.6 ? lerp(LEAVES, 285, io(clamp(q / 2.4))) : lerp(285, LEAVES, io(clamp((q - 3.7) / 1.8)))) / 5) * 5; if (v !== was) { range.value = String(v); go(); } if (q > 5.6) halt(); }); }, .8);
}
