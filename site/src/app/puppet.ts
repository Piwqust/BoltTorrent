// A drawn window as a puppet: the pages let it take in a new torrent and say its speed, and its sums stay right. It is not a window that answers (live.ts).
import { clamp, still } from '../scripts/util';
import { num } from '../i18n/t';

const $ = <T extends Element = HTMLElement>(q: string, e: ParentNode) => e.querySelector<T>(q);
/** 7500 -> ["7.5", "MB/s"] in the language of the window */
const speed = (kb: number, units: [string, string]): [string, string] => (kb >= 1000 ? [num(kb / 1000, 1), units[1]] : [String(Math.round(kb)), units[0]]);
export class Puppet {
  app: HTMLElement; now = 7500; goal = 7500; private top = 8300; private acc = 0; private k = 0; private chart: Element | null; private n: Element | null; private u: Element | null; private units: [string, string];
  private bars = [.12, .14, .13, .16, .14, .12, .11, .13, .18, .55, .62, .6, .63, .55, .5, .46, .44, .52, .58, .66, .74, .78, .76, .8, .74, .72, .78, .82, .8, .84, .9, .96, .94, .86, .9, .92, .84, .76, .7, .74, .82, .8, .72, .66, .6, .66, .74, .82, .88].map((v) => v * 8300);
  constructor(app: HTMLElement) { this.app = app; app.inert = true; this.chart = $('.speed .a-columns', app); this.n = $('.speed .a-readout b', app); this.u = $('.speed .a-readout span', app); this.units = /МБ/.test(this.u?.textContent ?? '') ? ['КБ/с', 'МБ/с'] : ['KB/s', 'MB/s']; this.draw(); }
  row(id: string) { return $(`.a-row[data-id="${id}"]`, this.app); }
  private draw() {
    const [n, u] = speed(this.now, this.units); if (this.n && this.n.textContent !== n) this.n.textContent = n; if (this.u && this.u.textContent !== u) this.u.textContent = u; if (!this.chart) return;
    const W = 344, H = 38, N = this.bars.length, w = W / N; this.chart.innerHTML = this.bars.map((v, i) => { const h = Math.max(1.5, clamp(v / this.top) * H), x = (i * w).toFixed(2), b = (w - 1.8).toFixed(2); return `<rect x="${x}" y="0" width="${b}" height="${H}" rx="1.4" fill="currentColor" opacity=".13"/><rect x="${x}" y="${(H - h).toFixed(2)}" width="${b}" height="${h.toFixed(2)}" rx="1.4" fill="currentColor" opacity="${i === N - 1 ? 1 : .82}"/>`; }).join('');
  }
  step(dt: number) {
    const was = this.now; this.now += (this.goal - this.now) * (still.matches ? 1 : 1 - Math.exp(-dt * 7)); if (Math.abs(this.goal - this.now) < 15) this.now = this.goal; this.acc += dt; this.top += (Math.max(8300, this.goal * 1.1) - this.top) * (1 - Math.exp(-dt * 4));
    if (this.acc > .26 && !still.matches) { this.acc = 0; this.k++; this.bars = [...this.bars.slice(1), Math.max(166, this.now * (.9 + .16 * Math.abs(Math.sin(this.k * 2.4))))]; this.draw(); } else if (was !== this.now) this.draw();
  }
  /** A row of the list made from another one: it stands before the row `before` and opens to its height */
  take(id: string, before: string, { face, name, size, cat, pill, left }: { face: string; name: string; size: string; cat: string; pill: string; left: string }) {
    const at = this.row(before)!, r = this.row('kdenlive')!.cloneNode(true) as HTMLElement, set = (q: string, s: string) => { const e = $(q, r); if (e) e.textContent = s; }; r.dataset.id = id; r.setAttribute('aria-pressed', 'false'); r.classList.remove('on');
    set('.a-face', face); set('.nm', name); const l = $('.l', r); if (l) l.innerHTML = `<span>${size}</span><span class="a-cat is-Video">${cat}</span>`; set('.v', pill); $('.s', r)!.innerHTML = ''; at.before(r); this.pct(id, 0, left);
    const h = r.offsetHeight; r.style.overflow = 'hidden'; r.animate([{ height: 0, minHeight: 0, opacity: 0 }, { height: `${h}px`, minHeight: 0, opacity: 1 }], { duration: 620, easing: 'cubic-bezier(.22,1,.3,1)' }); return r;
  }
  pct(id: string, p: number, left: string) { const r = this.row(id); if (!r) return; $('.p b', r)!.textContent = String(Math.floor(p)); $('.strip i', r)!.style.width = `${p}%`; $('.g', r)!.textContent = left; }
  done(id: string, pill: string) { const r = this.row(id); r?.classList.replace('is-down', 'is-up'); r?.classList.replace('comes', 'gives'); const v = r && $('.v', r); if (v) v.textContent = pill; }
}
