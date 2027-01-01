// The first screen: the words come up, the window rises, and a small torrent is dropped on it and really goes through: forty megabytes at six a second.
import { Puppet } from '../../app/puppet';
import { num } from '../../i18n/t';
import { $, $$, POINTER, Spring, arrive, clamp, inside, io, loopSeen, outQ, own, still, wait } from '../demo';
import { Field } from '../field';

/** Gives back a second window, as it was before the first one began to live */
export function hero(): HTMLElement {
  const box = $('.hero'), first = $('#first'), app = $('.app', first), twin = app.cloneNode(true) as HTMLElement, win = new Puppet(app), field = new Field($<HTMLCanvasElement>('.valley', box), () => first.offsetTop + Math.min(120, first.offsetHeight * .2)); loopSeen(box, (dt) => win.step(dt));
  $$('[data-num]').forEach((e) => { const n = Number(e.dataset.num); e.textContent = num(n, Number.isInteger(n) ? 0 : 1); });
  arrive($('.nums'), () => { if (still.matches) return; $$('.nums [data-num]').forEach((e, i) => { const n = Number(e.dataset.num), digits = Number.isInteger(n) ? 0 : 1; if (!n) return; const t0 = performance.now() + i * 90, run = (now: number) => { const q = (now - t0) / 1300; e.textContent = num(n * outQ(q), digits); if (q < 1) requestAnimationFrame(run); }; requestAnimationFrame(run); }); });
  const end = new Field($<HTMLCanvasElement>('#get .valley'), () => $('#get').offsetHeight - 40); arrive($('#get h2'), () => { end.on = true; setTimeout(() => end.wave(end.W / 2, .9), 900); }, .6);
  void (async () => {
    await Promise.race([document.fonts.ready, wait(1500)]); field.on = true; box.classList.add('lit'); if (still.matches) return; await wait(1500); const fly = $('.fly'), pan = $('.pan', first); if (first.scrollWidth > first.clientWidth + 40 && !first.scrollLeft) pan.animate([{ translate: '0 0' }, { translate: '-2.25rem 0', offset: .38 }, { translate: '0 0' }], { duration: 1500, easing: 'cubic-bezier(.5,0,.2,1)' }); if (innerWidth < 1000 || scrollY > innerHeight * .7 || document.hidden) return; fly.insertAdjacentHTML('beforeend', POINTER);
    const s = inside(first, box), a = [s.x + s.w * .9, s.y - 190], m = [s.x + s.w * .84, s.y + 30], z = [s.x + s.w * .5 - 65, Math.min(s.y + s.h * .3, innerHeight + scrollY - 190)], tilt = new Spring(0, 160, .5), t0 = performance.now(); let was = a, over = false;
    await new Promise<void>((done) => { const go = (now: number) => { const q = io((now - t0) / 1700), p = 1 - q, x = p * p * a[0] + 2 * p * q * m[0] + q * q * z[0], y = p * p * a[1] + 2 * p * q * m[1] + q * q * z[1]; tilt.to = clamp((x - was[0]) * .9, -11, 11); was = [x, y]; fly.style.opacity = String(clamp((now - t0) / 250)); fly.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px) rotate(${tilt.step(1 / 60).toFixed(2)}deg)`; if (!over && y + 40 > s.y) { over = true; first.classList.add('over'); } if (now - t0 < 2150) requestAnimationFrame(go); else done(); }; requestAnimationFrame(go); });
    first.classList.remove('over'); fly.animate([{ scale: 1, opacity: 1 }, { scale: .5, opacity: 0 }], { duration: 260, easing: 'ease-in', fill: 'forwards' }); field.wave(z[0] + 65); const left = (n: number) => own(`${n} s left`, `ещё ${n} с`);
    win.take('trailer', 'arch', { face: 'MP4', name: own('Sintel, the trailer', 'Sintel, трейлер'), size: own('42 MB', '42 МБ'), cat: own('Video', 'Видео'), pill: own('↓ 6.1 MB/s', '↓ 6,1 МБ/с'), left: left(7) }); win.goal = 13600;
    const t1 = performance.now(), run = (now: number) => { const q = clamp((now - t1) / 7000); win.pct('trailer', q * 100, q < 1 ? left(Math.ceil((1 - q) * 7)) : ''); if (q < 1) { requestAnimationFrame(run); return; } win.goal = 7500; win.done('trailer', own('↑ 420 KB/s', '↑ 420 КБ/с')); field.wave(box.clientWidth / 2, .7); }; requestAnimationFrame(run);
  })();
  return twin;
}
