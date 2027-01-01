// The light that goes over a drawn window: one part is bright, the rest is dimmed, and the edge runs from part to part like something soft, the side it goes to first.
// The window itself may move under it: on a phone, and in the small figure beside the list, it comes so near that the part can be read.
import { boxOf, find, reach, type Box } from '../../app/part';
import { Spring } from '../demo';

const W = 1682;
export class Beam {
  private e: HTMLElement; private stage: HTMLElement; private win?: HTMLElement; private part = ''; private at?: Box; private s: Spring[]; private cam = [new Spring(0, 110, 1), new Spring(0, 110, 1), new Spring(W, 110, 1)]; private a = new Spring(0, 90, 1); private age = 0; private sig = '';
  /** near: what is seen of the window when a part of it is lit; without it the window stands still */
  near?: (b: Box) => [x: number, y: number, w: number];
  constructor(stage: HTMLElement) { this.stage = stage; this.e = stage.querySelector<HTMLElement>(':scope > .fx-beam')!; this.s = [0, 0, W, 600, 20].map((v) => new Spring(v, 200, .9)); }
  get lit() { return !!this.at && this.a.to > 0; } get box() { return this.at; }
  /** Lights a part of a window that is drawn; without a part the window is whole again. jump: it is another window, so the light does not run over from the old one */
  show(win: HTMLElement, part?: string, jump = false) {
    const found = part ? find(win, part) : null; if (part) reach(win, part); this.win = win; this.part = found ? part! : ''; if (!found) { this.a.to = 0; if (this.near) this.look([0, 0, W]); return false; }
    const b = boxOf(found), dark = this.a.x < .05 || jump; this.aim(b, found.r * W / 1345.6, dark); if (this.near) this.look(this.near(b), jump); this.a.to = 1; return true;
  }
  private look(v: number[], jump = false) { v.forEach((x, i) => { if (jump) this.cam[i].set(x); else this.cam[i].to = x; }); }
  private aim(b: Box, r = this.s[4].to, jump = false) {
    this.at = b; const to = [b[0], b[1], b[0] + b[2], b[1] + b[3], r], dx = to[0] + to[2] - this.s[0].to - this.s[2].to, dy = to[1] + to[3] - this.s[1].to - this.s[3].to;
    this.s.forEach((s, i) => { s.k = i === 4 ? 200 : (i % 2 ? dy : dx) * (i < 2 ? -1 : 1) > 0 ? 260 : 130; if (jump) s.set(to[i]); else s.to = to[i]; });
  }
  step(dt: number) {
    // the window answers and may have changed: the part is looked for again now and then
    if (this.win && this.part && (this.age += dt) > .4) { this.age = 0; const f = find(this.win, this.part); if (!f) this.a.to = 0; else { const b = boxOf(f); if (b.some((v, i) => Math.abs(v - this.at![i]) > 1)) this.aim(b); } }
    const [l, t, r, b, c] = this.s.map((s) => s.step(dt)), [x, y, w] = this.cam.map((s) => s.step(dt)), a = this.a.step(dt), wide = this.stage.clientWidth, k = wide / w, n = (v: number) => v.toFixed(2);
    const sig = [l, t, r, b, c, x, y, w, a, wide].map(n).join(); if (sig === this.sig) return; this.sig = sig;
    if (this.near && this.win) { this.win.style.transform = `scale(${(W / w).toFixed(4)}) translate(${(-x / W * 100).toFixed(3)}%,${(-y / 1054 * 100).toFixed(3)}%)`; }
    const pad = 3; this.e.style.cssText = `left:${n((l - x) * k - pad)}px;top:${n((t - y) * k - pad)}px;width:${n((r - l) * k + 2 * pad)}px;height:${n((b - t) * k + 2 * pad)}px;border-radius:${n(Math.max(6, c * k) + pad)}px;--a:${Math.max(0, a).toFixed(3)}`;
  }
}
