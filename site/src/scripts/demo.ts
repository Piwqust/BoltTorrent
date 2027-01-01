// The living cards. A card is a block of the program that works by itself: it goes through its real states with the program's own words, and the buttons under it
// let the visitor do the same. Here is what all of them share: springs, a line that gives way to the next, the columns of a speed, a hand that shows how it is done,
// and a clock for each card that stands while the card is not seen.
import { lang, num } from '../i18n/t';
import { $, $$, clamp, still } from './util';

export const OUT = 'cubic-bezier(.22,1,.3,1)', LEMON = '#e4f21a', white = (a: number) => `rgba(255,255,255,${a})`;
export const lerp = (a: number, b: number, q: number) => a + (b - a) * q;
export const io = (q: number) => { q = clamp(q); return q < .5 ? 4 * q ** 3 : 1 - (-2 * q + 2) ** 3 / 2; }, outQ = (q: number) => 1 - (1 - clamp(q)) ** 4, soft = (q: number) => { q = clamp(q); return q * q * (3 - 2 * q); };
export const wait = (ms: number) => new Promise<void>((ok) => setTimeout(ok, ms));
export const put = (e: Element, s: string) => { if (e.textContent !== s) e.textContent = s; };
/** A speed or a size with one digit after the point */
export const one = (n: number) => num(Math.max(0, n), 1);

export class Spring {
  x: number; to: number; v = 0; k: number; z: number;
  constructor(x: number, k = 220, z = .7) { this.x = this.to = x; this.k = k; this.z = z; }
  step(dt: number) { if (still.matches) return (this.x = this.to); for (let left = Math.min(dt, .05); left > 1e-5; left -= .004) { const h = Math.min(.004, left); this.v += ((this.to - this.x) * this.k - 2 * this.z * Math.sqrt(this.k) * this.v) * h; this.x += this.v * h; } return this.x; }
  set(x: number) { this.x = this.to = x; this.v = 0; }
}

/* One loop for everything that moves by the clock. A mover hears the seconds since the last frame */
const movers = new Set<(dt: number) => void>(); let last = 0, asked = 0;
const tick = (now: number) => { const dt = clamp((now - last) / 1000, 0, .05); last = now; for (const m of movers) m(dt); asked = movers.size ? requestAnimationFrame(tick) : 0; };
export function loop(fn: (dt: number) => void) { movers.add(fn); if (!asked) { last = performance.now(); asked = requestAnimationFrame(tick); } return () => movers.delete(fn); }
/** The same, only while the element is on the screen */
export function loopSeen(e: Element, fn: (dt: number) => void, margin = '80px') { let stop: (() => void) | undefined; new IntersectionObserver((r) => { const on = r[r.length - 1].isIntersecting; if (on && !stop) stop = loop(fn); else if (!on && stop) { stop(); stop = undefined; } }, { rootMargin: margin }).observe(e); }
/** Runs fn once, when `part` of the element, or more than half a screen of it, is seen */
export function arrive(e: Element, fn: () => void, part = .5) { const o = new IntersectionObserver((r) => { if (!r.some((x) => x.isIntersecting && (x.intersectionRatio >= part || x.intersectionRect.height > innerHeight * .55))) return; o.disconnect(); fn(); }, { threshold: [0, .1, .2, .3, .4, .5, .6, .7, .8, .9, 1] }); o.observe(e); }

/** One line gives way to the next: the old goes up and out, the new comes from below. The element has the class "sw" */
export function swap(e: HTMLElement, html: string) {
  if (e.dataset.now === html) return; e.dataset.now = html; const was = e.lastElementChild, now = document.createElement('span'); now.innerHTML = html; $$(':scope > .old', e).forEach((o) => o.remove()); e.append(now);
  // where the line has no room, it breaks; and the place keeps the height of the longest one, so that nothing below it jumps
  if (now.scrollWidth > e.clientWidth + 1 || now.offsetWidth > e.clientWidth + 1) e.classList.add('wrap_'); if (e.classList.contains('wrap_')) { const h = now.offsetHeight; if (h > (parseFloat(e.style.minHeight) || 0)) e.style.minHeight = `${h}px`; }
  if (!was || still.matches) { was?.remove(); return; } was.className = 'old';
  was.animate([{ translate: '0 0', opacity: 1 }, { translate: '0 -70%', opacity: 0 }], { duration: 220, easing: 'cubic-bezier(.4,0,1,1)', fill: 'forwards' }).onfinish = () => was.remove();
  now.animate([{ translate: '0 80%', opacity: 0 }, { translate: '0 0', opacity: 1 }], { duration: 440, delay: 170, easing: OUT, fill: 'backwards' });
}
/** An address or a number rolls over to another one, sign by sign */
export function roll(e: HTMLElement, to: string) {
  const from = e.textContent!.padEnd(to.length), n = Math.max(from.length, to.length); if (still.matches) { e.textContent = to; return; } e.innerHTML = Array.from({ length: n }, (_, i) => `<i>${from[i] ?? ''}</i>`).join('');
  [...e.children].forEach((c, i) => { const s = to[i] ?? ''; if (c.textContent === s) return; const a = c.animate([{ translate: '0 0', opacity: 1 }, { translate: '0 -55%', opacity: 0 }], { duration: 130, delay: i * 32, easing: 'ease-in', fill: 'both' }); a.onfinish = () => { c.textContent = s; a.cancel(); c.animate([{ translate: '0 60%', opacity: 0 }, { translate: '0 0', opacity: 1 }], { duration: 320, easing: OUT }); }; });
}
/** Where an element is inside another one, in pixels */
export const inside = (e: Element, of: Element) => { const a = e.getBoundingClientRect(), b = of.getBoundingClientRect(); return { x: a.left - b.left, y: a.top - b.top, w: a.width, h: a.height }; };
/** Makes the picture of a canvas as fine as the screen and gives what one draws with, in CSS pixels */
export function sized(cv: HTMLCanvasElement): [CanvasRenderingContext2D, number, number] { const r = Math.min(devicePixelRatio, 2), W = cv.clientWidth, H = cv.clientHeight; cv.width = Math.round(W * r); cv.height = Math.round(H * r); const g = cv.getContext('2d')!; g.setTransform(r, 0, 0, r, 0, 0); return [g, W, H]; }

/** The columns of a speed, as the program draws them, the newest on the right */
type Kind = 'plain' | 'k' | 'idle' | 'wait' | 'conn';
const COLOUR: Record<Kind, string> = { plain: '#c9cad0', k: LEMON, wait: '#ffbd59', idle: '#6f7078', conn: '#6f7078' };
export class Lane {
  cv: HTMLCanvasElement; said: Element | null; mean: number; full: number; rough: number; pace: number; kind: Kind; on = true; aim?: number;
  private k: number; private acc = 0; private now: Spring; private g!: CanvasRenderingContext2D; private W = 0; private H = 0; private n = 0; private l: { v: number; c: Kind; q: number }[];
  constructor(cv: HTMLCanvasElement, said: Element | null, mean: number, { rough = .1, seed = 3, kind = 'plain' as Kind, full = mean, pace = .15 } = {}) { this.cv = cv; this.said = said; this.mean = mean; this.full = full; this.rough = rough; this.pace = pace; this.kind = kind; this.k = seed; this.now = new Spring(mean, 60, 1); this.fit(); this.l = Array.from({ length: this.n + 2 }, () => this.born(1)); addEventListener('resize', () => this.fit()); }
  private fit() { [this.g, this.W, this.H] = sized(this.cv); this.n = Math.floor(this.W / 8); }
  private born(q = 0) { const k = this.k++, v = clamp(.62 + .2 * Math.sin(k * .37) + .12 * Math.sin(k * 1.13 + 1) + this.rough * Math.sin(k * 2.7), .1, 1); return { v: this.on ? Math.max(.07, v * this.mean / this.full) : 0, c: this.on ? this.kind : this.kind === 'conn' ? 'idle' as Kind : 'wait' as Kind, q }; }
  /** Sets what it does from now on. Without a speed it stands: grey stubs while it connects, amber ones while it waits */
  set(mean: number, kind: Kind) { this.on = mean > 0; if (this.on) this.mean = mean; this.kind = kind; this.aim = mean; }
  step(dt: number) {
    this.acc += dt / this.pace; while (this.acc >= 1) { this.acc -= 1; this.l.push(this.born()); this.l.shift(); while (this.l.length < this.n + 2) this.l.unshift({ v: 0, c: 'idle', q: 1 }); this.aim = this.on ? this.mean * (.9 + .2 * Math.abs(Math.sin(this.k * 2.1))) : 0; }
    this.now.to = this.aim ?? this.mean; const s = this.now.step(dt); if (this.said) put(this.said, one(s)); const { g, W, H } = this; g.clearRect(0, 0, W, H);
    this.l.forEach((b, i) => { b.q += (1 - b.q) * (1 - Math.exp(-dt * 13)); const x = W - (this.l.length - 1 - i + this.acc) * 8 - 1, h = b.v ? Math.max(4, b.v * H * b.q) : 4 * b.q, edge = clamp(x / 46); if (x < -6) return; g.globalAlpha = .07 * edge; g.fillStyle = '#fff'; g.beginPath(); g.roundRect(x - 5.4, 0, 5.4, H, 2.4); g.fill(); g.globalAlpha = (b.v ? (b.c === 'k' ? .96 : .62) : .85) * edge; g.fillStyle = COLOUR[b.c]; g.beginPath(); g.roundRect(x - 5.4, H - h, 5.4, h, 2.4); g.fill(); }); g.globalAlpha = 1;
  }
}

/* What is further down is got ready one thing at a time, when the browser has nothing else to do, or as soon as it comes near. So a page with ten living cards opens as fast as one with none */
const queue: (() => void)[] = []; let working = false; const idle = (fn: () => void) => { if ('requestIdleCallback' in window) requestIdleCallback(fn, { timeout: 700 }); else setTimeout(fn, 40); };
export function calm(near: Element | null, fn: () => void) {
  if (!near) return; if (near.getBoundingClientRect().top < innerHeight * 1.1) return fn(); let did = false; const go = () => { if (did) return; did = true; o.disconnect(); fn(); };
  const o = new IntersectionObserver((r) => { if (r.some((x) => x.isIntersecting)) go(); }, { rootMargin: '700px 0px' }); o.observe(near); queue.push(go); if (working) return; working = true;
  const next = () => { const f = queue.shift(); if (!f) { working = false; return; } f(); idle(next); }; idle(next);
}
/** A card never becomes lower than it has been, so that nothing below it jumps while its story goes on. Another width begins anew */
const steady = (e: HTMLElement) => { let w = 0, h = 0, n = 0; const o = new ResizeObserver(() => requestAnimationFrame(() => { if (e.offsetWidth !== w) { w = e.offsetWidth; h = n = 0; e.style.minHeight = ''; } const now = e.offsetHeight; if (now > h + .5) { if (++n > 8) { e.style.minHeight = ''; o.disconnect(); return; } h = now; e.style.minHeight = `${now}px`; } })); o.observe(e); }; // a card that only ever grows feeds on itself: it is left alone

export interface Demo { card: HTMLElement; seen: boolean; /** Does it in so many seconds of the card's own clock */ later(s: number, fn: () => void): void; clear(): void; /** Lights the button of what is going on */ mark(k: string): void; again(after?: number): void; taken: boolean }
interface Play { /** The whole story, again and again: it ends with d.later(…, () => d.again(0)) */ auto(): void; /** What a button [data-go] does */ go?(k: string, b: HTMLElement): void; frame?(dt: number): void; /** How it stands when nothing may move */ still?(): void; /** Seconds until it goes on by itself after a press */ rest?: number }
/** Brings a card to life. It starts when half of it is seen, a press takes it over, and after a while it goes on by itself */
export function demo(card: HTMLElement | null, make: (d: Demo, card: HTMLElement) => Play, { delay = .35 } = {}) { calm(card, () => demoNow(card!, make, { delay })); }
/** The same at once, for a script that goes on to use what it gives back */
export function demoNow(card: HTMLElement, make: (d: Demo, card: HTMLElement) => Play, { delay = .35 } = {}): Demo {
  let T = 0, jobs: [number, () => void][] = [], began = false;
  const d: Demo = { card, seen: false, taken: false, later: (s, fn) => { jobs.push([T + s, fn]); }, clear: () => { jobs = []; }, mark: (k) => $$('[data-go]', card).forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.go === k))), again: (after = p.rest ?? 11) => { if (!still.matches) d.later(after, () => { d.clear(); p.auto(); }); } };
  const p = make(d, card); d.mark(''); steady(card);
  $$('[data-go]', card).forEach((b) => b.addEventListener('click', () => { began = d.taken = true; d.clear(); d.mark(b.dataset.go!); p.go?.(b.dataset.go!, b); d.again(); }));
  const step = (dt: number) => { T += dt; for (const j of jobs.filter((x) => x[0] <= T)) { const i = jobs.indexOf(j); if (i >= 0) { jobs.splice(i, 1); j[1](); } } p.frame?.(dt); }; let stop: (() => void) | undefined;
  new IntersectionObserver((r) => {
    const x = r[r.length - 1]; d.seen = x.isIntersecting; card.classList.toggle('off', !d.seen); if (d.seen && !stop) stop = loop(step); else if (!d.seen && stop) { stop(); stop = undefined; }
    if (!began && (x.intersectionRatio > .5 || x.intersectionRect.height > innerHeight * .5)) { began = true; if (still.matches) p.still?.(); else d.later(delay, () => p.auto()); }
  }, { threshold: [0, .05, .25, .5, .55, .75, 1] }).observe(card); return d;
}

/** The pointer that shows how it is done; its places are in pixels of the card. go(): two places are a line, three a curve */
export const POINTER = '<svg class="ptr" viewBox="0 0 40 44" aria-hidden="true"><path d="M5.2 3.4c-1.3-.7-2.8.5-2.4 1.9l8.6 31c.5 1.8 3 2 3.8.3l5.2-10.4c.3-.6.8-1 1.4-1.2l11.3-3c1.8-.5 2-2.9.4-3.8z" fill="#fff" stroke="#131215" stroke-width="2.6" stroke-linejoin="round"/></svg>';
export class Hand {
  el: SVGElement; at: [number, number] | null = null; path: { p: [number, number, number][]; t: number } | null = null; hold = false; press = new Spring(1, 420, .6); private down = 0;
  constructor(card: HTMLElement) { card.insertAdjacentHTML('beforeend', POINTER); this.el = card.lastElementChild as SVGElement; }
  show(on: boolean) { this.el.style.opacity = on ? '1' : '0'; }
  go(p: [number, number, number][]) { this.path = { p, t: 0 }; }
  to(x: number, y: number, s = .9) { const [a, b] = this.at ?? [x, y]; this.go([[0, a, b], [s, x, y]]); }
  tap() { this.press.to = .78; this.down = .13; }
  step(dt: number) {
    if (this.path) { this.path.t += dt; const { p, t } = this.path, end = p[p.length - 1][0], q = io(t / end), a = 1 - q; this.at = p.length === 2 ? [lerp(p[0][1], p[1][1], q), lerp(p[0][2], p[1][2], q) - Math.sin(q * Math.PI) * 14] : [a * a * p[0][1] + 2 * a * q * p[1][1] + q * q * p[2][1], a * a * p[0][2] + 2 * a * q * p[1][2] + q * q * p[2][2]]; if (t >= end) this.path = null; }
    if (this.down > 0 && (this.down -= dt) <= 0 && !this.hold) this.press.to = 1; const s = this.press.step(dt); if (this.at) this.el.style.transform = `translate(${this.at[0].toFixed(1)}px,${this.at[1].toFixed(1)}px) scale(${s.toFixed(3)})`;
  }
}
/** What a drawn window says: it is in Russian on a Russian page and in English on all others */
export const own = (en: string, ru: string) => (lang === 'ru' ? ru : en);
export { $, $$, clamp, still };
