// The columns behind the words of the first screen: the speed of the program, as wide as the page. They open like a valley. Light goes through them when something happens,
// and those near the pointer stand up a little.
import { clamp, loopSeen, outQ, sized, soft, still } from './demo';

export class Field {
  cv: HTMLCanvasElement; on = false; W = 0; private tall: () => number; private g!: CanvasRenderingContext2D; private H = 0; private P = 22; private t = 0; private grow = 0; private drawn = false; private waves: { x: number; q: number; power: number }[] = []; private px = -999; private near = 0; private over = false;
  constructor(cv: HTMLCanvasElement, tall: () => number) {
    this.cv = cv; this.tall = tall; this.fit(); addEventListener('resize', () => this.fit()); loopSeen(cv, (dt) => this.step(dt));
    if (matchMedia('(hover: hover)').matches) { const box = cv.parentElement!; box.addEventListener('pointermove', (e) => { this.px = e.clientX; this.over = e.clientY - cv.getBoundingClientRect().top < this.H; }, { passive: true }); box.addEventListener('pointerleave', () => { this.over = false; }); }
    // a finger cannot hover: where it touches, a wave starts
    else cv.parentElement!.addEventListener('pointerdown', (e) => { if (e.clientY - cv.getBoundingClientRect().top < this.H) this.wave(e.clientX, .8); }, { passive: true });
  }
  private fit() { this.cv.style.height = `${this.tall()}px`; [this.g, this.W, this.H] = sized(this.cv); this.P = clamp(this.W / 64, 14, 30); this.drawn = false; }
  wave(x = this.W / 2, power = 1) { if (!still.matches) this.waves.push({ x, q: 0, power }); }
  private step(dt: number) {
    const { g, W, H, P } = this; if (!this.on || (still.matches && this.drawn)) return; this.drawn = true; this.t += still.matches ? 0 : dt * .55; this.grow = still.matches ? 2.2 : Math.min(2.2, this.grow + dt * 1.15); this.near += ((this.over ? 1 : 0) - this.near) * (1 - Math.exp(-dt * 7)); g.clearRect(0, 0, W, H); for (const w of this.waves) w.q += dt / 1.5; this.waves = this.waves.filter((w) => w.q < 1);
    const w = P * .62, first = Math.floor(this.t), off = this.t - first, n = Math.ceil(W / P) + 2;
    for (let i = -1; i < n; i++) {
      const k = i + first, x = (i - off) * P + P / 2, d = Math.abs(x - W / 2) / (W / 2), v = .56 + .22 * Math.sin(k * .41) + .14 * Math.sin(k * 1.27 + 1) + .1 * Math.sin(k * 2.9), open = .1 + .9 * soft((d - .34) / .58), up = outQ(this.grow - d * .9), hot = this.near * Math.exp(-(((x - this.px) / (P * 3.4)) ** 2)); let lit = hot * .3;
      for (const o of this.waves) { const f = Math.abs(x - o.x) - o.q * W * .78; lit = Math.max(lit, Math.exp(-((f / (P * 3.2)) ** 2)) * (1 - o.q) ** .8 * o.power); }
      const h = Math.max(w, H * clamp(v, .12, 1) * open * up * (1 + lit * .14) + hot * H * .07); g.fillStyle = lit > .01 ? `rgba(${Math.round(255 - 27 * lit)},${Math.round(255 - 13 * lit)},${Math.round(255 - 229 * lit)},${.05 + lit * .8})` : 'rgba(255,255,255,.05)'; g.beginPath(); g.roundRect(x - w / 2, H - h, w, h + 20, w * .36); g.fill();
    }
  }
}
