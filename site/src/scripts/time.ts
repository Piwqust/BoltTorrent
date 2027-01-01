// What the scenes of the first page are made of: moments, springs, figures whose digits turn, and a hand that puts things and takes them back.
// A scene is a function of time, like the films of the README (tools/films): draw(t) puts everything where it is at that moment.
import { clamp } from './util';

export const lerp = (a: number, b: number, k: number) => a + (b - a) * k;
export const smooth = (x: number) => { x = clamp(x); return x * x * x * (x * (6 * x - 15) + 10); };
/** 0 until a, 1 from b on, and an even way between them */
export const io = (t: number, a: number, b: number) => smooth((t - a) / (b - a));
/** The same for what arrives, quick at first, and for what leaves, slow at first */
export const out = (t: number, a: number, b: number) => 1 - (1 - clamp((t - a) / (b - a))) ** 3.4;
export const into = (t: number, a: number, b: number) => clamp((t - a) / (b - a)) ** 2.6;
/** From 0 to 1, let go at 0: f swings a second, z how soon it is quiet */
export function spring(t: number, f = 1.8, z = .8) {
  if (t <= 0) return 0;
  const w = Math.PI * 2 * f; if (z >= 1) return 1 - Math.exp(-w * t) * (1 + w * t);
  const d = w * Math.sqrt(1 - z * z); return 1 - Math.exp(-z * w * t) * (Math.cos(d * t) + ((z * w) / d) * Math.sin(d * t));
}
/** Rows make room for what comes at T, the near one first (i rows away) */
export const give = (t: number, T: number, i = 0, f = 2.1, z = .84) => spring(t - T - i * .034, f, z);
/** Something landed at T: the push its neighbours feel, in pixels */
export const thud = (t: number, T: number, i = 0, amp = 2.4) => { const q = t - T - i * .03; return q <= 0 ? 0 : (amp / (1 + i * .8)) * Math.exp(-11 * q) * Math.sin(27 * q) * 1.5; };
/** A press at T */
export const tap = (t: number, T: number) => io(t, T - .09, T) * (1 - io(t, T + .07, T + .3));
/** 1 while the pointer rests on what is pressed at T */
export const hover = (t: number, T: number, lead = .32) => io(t, T - lead, T - lead + .14) * (1 - io(t, T + .3, T + .5));

export type Steps = [string, ...[number, string][]];
interface Look { x?: number; y?: number; s?: number; sx?: number; sy?: number; r?: number; o?: number; clip?: string }
const n3 = (v: number) => +v.toFixed(3);

/** Puts places, styles and words on the parts of a window, and takes all of it off again: at rest the window is exactly as it was drawn. */
export class Hand {
  private styles = new Map<HTMLElement | SVGElement, Map<string, string>>(); private words = new Map<Element, string>(); private classes = new Map<Element, string>(); private added: Element[] = []; private figures = new Map<Element, string>();
  style(e: HTMLElement | SVGElement, name: string, v: string) {
    let had = this.styles.get(e); if (!had) this.styles.set(e, (had = new Map()));
    if (had.get(name) === v) return; had.set(name, v); e.style.setProperty(name, v);
  }
  /** x and y in the pixels of whatever e stands in, r in degrees */
  put(e: HTMLElement | SVGElement, { x = 0, y = 0, s = 1, sx = s, sy = s, r = 0, o, clip }: Look) {
    this.style(e, 'transform', `translate(${n3(x)}px, ${n3(y)}px)${r ? ` rotate(${n3(r)}deg)` : ''}${sx !== 1 || sy !== 1 ? ` scale(${n3(sx)}, ${n3(sy)})` : ''}`);
    if (o !== undefined) this.style(e, 'opacity', String(n3(clamp(o))));
    if (clip !== undefined) this.style(e, 'clip-path', clip);
  }
  text(e: Element, s: string) { if (!this.words.has(e)) this.words.set(e, e.innerHTML); if (e.textContent !== s || this.figures.delete(e)) e.textContent = s; }
  cls(e: Element, name: string, on: boolean) { if (!this.classes.has(e)) this.classes.set(e, e.getAttribute('class') ?? ''); e.classList.toggle(name, on); }
  /** Something that is there for this round only */
  add<T extends Element>(to: Element, e: T) { to.append(e); this.added.push(e); return e; }
  /** …of a kind of its own, so that no rule of the window means it */
  make(to: Element, cls: string, html = '') { const e = document.createElement('sc-part'); e.className = cls; e.innerHTML = html; e.setAttribute('aria-hidden', 'true'); return this.add(to, e); }
  /** Words that change at given moments: in figures only the digits that differ turn, the last one first; other words change one after the other behind an edge */
  odo(e: HTMLElement, steps: Steps, t: number, { d = .34, lag = .035 } = {}) {
    let i = 0; while (i + 1 < steps.length && t >= (steps[i + 1] as [number, string])[0]) i++;
    const at = (n: number) => (n ? (steps[n] as [number, string])[1] : steps[0]), now = at(i), was = i ? at(i - 1) : now, q = i ? t - (steps[i] as [number, string])[0] : 9;
    if (was === now || q > d + 6 * lag + .05) return this.text(e, now);
    if (!this.words.has(e)) this.words.set(e, e.innerHTML);
    const key = `${was}→${now}`; if (this.figures.get(e) !== key) { this.figures.set(e, key); e.replaceChildren(...wheels(was, now)); room(e); }
    turn(e, q, d, lag);
  }
  back() {
    this.styles.forEach((had, e) => had.forEach((_, name) => e.style.removeProperty(name))); this.words.forEach((html, e) => { e.innerHTML = html; }); this.classes.forEach((c, e) => e.setAttribute('class', c)); this.added.forEach((e) => e.remove());
    this.styles.clear(); this.words.clear(); this.classes.clear(); this.figures.clear(); this.added = [];
  }
}

/** A figure that is told what it is now and turns to it by itself. t: any clock that goes on; still: it is that at once */
export function figure(e: HTMLElement) {
  const hand = new Hand(); let steps: Steps = [e.textContent!];
  return (now: string, t: number, still = false) => { if (still) steps = [now]; const last = steps[steps.length - 1], was = typeof last === 'string' ? last : last[1]; if (now !== was) steps = [was, [t, now]]; hand.odo(e, steps, t); };
}

/* A changing line as columns: what stays is plain text, what changes is a wheel with the old and the new sign on it */
const NONE = '\u200b'; // it takes no room, but a line with it is as high as the others
const cut = (s: string) => s.split(/(\d+(?:[.,:]\d+)*)/), wheel = (a: string, b: string, i: number, up: boolean, line = false) => {
  const w = document.createElement('sc-part'); w.className = line ? 'od od-line' : 'od'; w.dataset.i = String(i); w.dataset.up = up ? '1' : '-1';
  for (const [c, s] of [['od-a', a], ['od-b', b]]) { const x = document.createElement('sc-part'); x.className = c; x.textContent = s || NONE; w.append(x); } return w;
};
function wheels(was: string, now: string): Node[] {
  const a = cut(was), b = cut(now), up = parseFloat((b[1] ?? '0').replace(/[,:]/, '.')) >= parseFloat((a[1] ?? '0').replace(/[,:]/, '.'));
  // other words altogether: one wheel with both lines
  if (a.length !== b.length || a.some((x, i) => i % 2 === 0 && x !== b[i])) return [wheel(was, now, 0, true, true)];
  const all: Node[] = []; let n = 0;
  for (let k = b.length - 1; k >= 0; k--) {
    if (k % 2 === 0) { if (b[k]) all.unshift(document.createTextNode(b[k])); continue; }
    const [ai, af = ''] = a[k].split(/(?=[.,:])/), [bi, bf = ''] = b[k].split(/(?=[.,:])/), L = Math.max(ai.length, bi.length), R = Math.max(af.length, bf.length), x = ai.padStart(L) + af.padEnd(R), y = bi.padStart(L) + bf.padEnd(R);
    for (let j = x.length - 1; j >= 0; j--) all.unshift(x[j] === y[j] ? document.createTextNode(y[j]) : wheel(x[j].trim(), y[j].trim(), n++, up));
  }
  return all;
}
/** How wide the old and the new sign are, in the window's own pixels: a wheel goes from the one to the other, so nothing behind it jumps */
function room(e: HTMLElement) {
  const k = e.offsetWidth ? e.getBoundingClientRect().width / e.offsetWidth : 1, r = document.createRange();
  e.querySelectorAll<HTMLElement>('.od:not(.od-line)').forEach((w) => { const [a, b] = [...w.children].map((x) => { if (x.textContent === NONE) return 0; r.selectNodeContents(x); return r.getBoundingClientRect().width / k; }); w.dataset.a = String(a); w.dataset.b = String(b); });
}
function turn(e: Element, q: number, d: number, lag: number) {
  e.querySelectorAll<HTMLElement>('.od').forEach((w) => {
    const k = smooth((q - +w.dataset.i! * lag) / d), up = +w.dataset.up!, [a, b] = w.children as unknown as HTMLElement[];
    a.style.transform = `translateY(${n3(-up * k * 100)}%)`; b.style.transform = `translateY(${n3(up * (1 - k) * 100)}%)`; a.style.opacity = String(n3(1 - .85 * k)); b.style.opacity = String(n3(.15 + .85 * k));
    if (w.dataset.a) w.style.width = `${n3(lerp(+w.dataset.a, +w.dataset.b!, k))}px`;
  });
}
