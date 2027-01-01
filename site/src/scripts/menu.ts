// The menu of a small screen. The glass spreads from the button that was pressed, the names come up one after the other, and it goes back into the button.
import { $, $$, still } from './util';

const OUT = 'cubic-bezier(.22,1,.3,1)';
export function menu() {
  const box = $<HTMLDialogElement>('#menu'), from = $('[data-tool="menu"]'); let busy = false;
  const circle = (open: boolean) => { const r = from.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2, R = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y)), way = [`circle(0px at ${x}px ${y}px)`, `circle(${R}px at ${x}px ${y}px)`]; return box.animate({ clipPath: open ? way : way.reverse() }, { duration: open ? 560 : 320, easing: open ? 'cubic-bezier(.4,0,.1,1)' : 'cubic-bezier(.5,0,.3,1)', fill: 'forwards' }); };
  const open = () => {
    box.showModal(); document.documentElement.classList.add('held'); if (still.matches) return; circle(true).finished.then((a) => a.cancel(), () => {});
    $$('nav a', box).forEach((a, i) => a.animate([{ opacity: 0, translate: '0 1.5rem' }, { opacity: 1, translate: '0 0' }], { duration: 620, delay: 90 + i * 26, easing: OUT, fill: 'backwards' })); $('.mn-end', box).animate([{ opacity: 0, translate: '0 2rem' }, { opacity: 1, translate: '0 0' }], { duration: 620, delay: 240, easing: OUT, fill: 'backwards' });
    $('.mn-x svg', box).animate([{ rotate: '-90deg', scale: .5 }, { rotate: '0deg', scale: 1 }], { duration: 480, delay: 60, easing: OUT, fill: 'backwards' });
  };
  const close = async () => { if (busy || !box.open) return; busy = true; if (!still.matches) { const a = circle(false); await a.finished; box.close(); a.cancel(); } else box.close(); busy = false; };
  box.addEventListener('close', () => document.documentElement.classList.remove('held')); box.addEventListener('cancel', (e) => { e.preventDefault(); void close(); });
  from.addEventListener('click', open); $('.mn-x', box).addEventListener('click', close); addEventListener('pagehide', () => box.close());
  // it belongs to a small screen: one that has become wide has all of it in the head
  matchMedia('(min-width: 1241px)').addEventListener('change', (e) => { if (e.matches) box.close(); });
}
