// The name at the foot. When it is got to, the bolt goes up and strikes into its place, and the letters are thrown aside and come back. A press strikes it again.
import { $, $$, still } from './util';

export function sign(box: HTMLElement) {
  const svg = $<SVGSVGElement>('svg', box), pull = $<SVGGElement>('.pull', box), bolt = $<SVGPathElement>('path', pull), letters = $$<SVGPathElement>('.letter', box); let busy = false;
  const strike = async () => {
    if (busy || still.matches) return; busy = true;
    await pull.animate([{ transform: 'none', easing: 'cubic-bezier(.2,.8,.3,1)' }, { transform: 'translateY(-96px) rotate(-6deg)', offset: .68, easing: 'cubic-bezier(.6,0,1,.7)' }, { transform: 'none' }], 430).finished;
    letters.forEach((l, i) => {
      const near = Math.abs(i - 3.5), way = i < 4 ? -1 : 1, push = Math.max(1.5, 17 - near * 3.1), up = push * (i % 2 ? .75 : .45), put = (k: number, h: number, r: number) => `translate(${(way * push * k).toFixed(1)}px, ${(-up * h).toFixed(1)}px) rotate(${(way * push * r).toFixed(2)}deg)`;
      l.animate([{ transform: 'none', fill: '#4a4b52', easing: 'cubic-bezier(.05,.8,.3,1)' }, { transform: put(1, 1, .55), fill: '#8f9a1e', offset: .2, easing: 'cubic-bezier(.5,0,.8,.6)' }, { transform: put(-.12, 0, -.1), offset: .5, easing: 'ease-out' }, { transform: put(.05, .16, .05), offset: .7, easing: 'ease-in-out' }, { transform: 'none' }], { duration: 760, delay: near * 24 });
    });
    svg.animate([{ translate: '0 0' }, { translate: '0 9px' }, { translate: '0 -4px' }, { translate: '0 2px' }, { translate: '0 0' }], { duration: 300, easing: 'ease-out' });
    bolt.animate([{ fill: '#fff' }, { fill: '#fff', offset: .2 }, { fill: '#8d970a', offset: .24 }, { fill: '#8d970a', offset: .4 }, { fill: '#fff', offset: .44 }, { fill: '#e4f21a' }], 420); setTimeout(() => { busy = false; }, 700);
  };
  pull.addEventListener('click', strike); pull.addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse') strike(); }); pull.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); strike(); } });
  const o = new IntersectionObserver((r) => { if (r.some((x) => x.isIntersecting)) { o.disconnect(); setTimeout(strike, 150); } }, { threshold: .7 }); o.observe(svg);
}
