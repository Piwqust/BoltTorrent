// The window whose parts say what they are. The light walks from part to part by itself; whoever points at something takes it over, and the window under it answers as the program does (app/live.ts).
import { fill } from '../../app/lazy';
import { wake } from '../../app/live';
import { boxOf, find, type Box } from '../../app/part';
import { looks, type LookId } from '../../data/features-parts';
import { t } from '../../i18n/t';
import { $, $$, Spring, arrive, clamp, loopSeen, put, still } from '../demo';
import { narrow } from '../util';
import { Beam } from './beam';

export function plate(root = $('#fx-plate')) {
  const stage = $('.fx-stage', root), tell = $('.fx-tell', root), head = $('h2', tell), text = $('p', tell), body = tell.firstElementChild as HTMLElement, beam = new Beam(stage), frames = $$('.fx-win', stage), of = (l: LookId) => $('.win', frames.find((f) => f.dataset.look === l)!), x = new Spring(0, 150, .9), y = new Spring(0, 150, .9);
  let look: LookId = 'tablo', at = -1, wait = 0, began = false, busy = false, mine = false, first = true, high = 120; void wake(root);
  const parts = () => looks.find((l) => l.id === look)!.parts, open = () => !!$('.a-layer, .a-fold, .a-veil', of(look));
  // on a phone the window comes nearer, and the words stand below it
  const closer = ([bx, by, bw, bh]: Box): [number, number, number] => { const tall = stage.clientHeight / stage.clientWidth, w = clamp(Math.max(bw * 1.1, bh * 1.1 / tall), 560, 1054 / tall); return [clamp(bx + bw / 2 - w / 2, 0, 1682 - w), clamp(by + bh / 2 - w * tall / 2, 0, Math.max(0, 1054 - w * tall)), w]; };
  const fit = () => { beam.near = narrow.matches ? closer : undefined; if (!narrow.matches) frames.forEach((f) => { $('.win', f).style.transform = ''; }); }; fit(); narrow.addEventListener('change', fit);
  // the words stand beside the part, where there is room for them, and never over it
  const place = (jump: boolean) => {
    const b = beam.box; if (!b || narrow.matches) return; const k = stage.clientWidth / 1682, [l, tp, w, h] = b.map((v) => v * k), W = stage.clientWidth, H = stage.clientHeight, tw = tell.offsetWidth, th = high, gap = 16, mid = clamp(l + w / 2 - tw / 2, 14, W - tw - 14), side = clamp(tp + Math.min(h / 2, 130) - th / 2, 14, H - th - 14);
    const [px, py] = tp + h + gap + th < H ? [mid, tp + h + gap] : tp - gap - th > 0 ? [mid, tp - gap - th] : l - gap - tw > 0 ? [l - gap - tw, side] : l + w + gap + tw < W ? [l + w + gap, side] : [W - tw - 20, H - th - 20]; if (jump) { x.set(px); y.set(py); } else { x.to = px; y.to = py; }
  };
  const words = (k: number, jump: boolean) => { const p = parts()[k], say = () => { put(head, t(p.t)); put(text, t(p.d)); high = body.offsetHeight; place(jump); }; if (jump || still.matches) return say(); body.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 110, fill: 'forwards' }).onfinish = (e) => { say(); (e.target as Animation).cancel(); body.animate([{ opacity: 0, translate: '0 6px' }, { opacity: 1, translate: '0 0' }], { duration: 320, easing: 'cubic-bezier(.22,1,.3,1)' }); }; };
  const show = (k: number, which = parts()[k].part, fresh = false) => {
    const jump = first || fresh; if (!beam.show(of(look), which, fresh)) return false; const same = k === at; at = k; first = false; $$(`.fx-chips[data-look=${look}] button`, root).forEach((b, i) => { b.setAttribute('aria-pressed', String(i === k)); if (i === k && narrow.matches) b.parentElement!.scrollTo({ left: b.offsetLeft - innerWidth / 2 + b.offsetWidth / 2, behavior: still.matches ? 'instant' : 'smooth' }); }); tell.classList.add('on'); if (same && !jump) place(false); else words(k, jump); return true;
  };
  const hide = () => { beam.show(of(look)); tell.classList.remove('on'); first = true; }, hold = (s: number) => { wait = s; };
  tell.setAttribute('aria-live', 'off');

  /* what the pointer is on */
  let boxes: { k: number; part: string; b: Box }[] = [], age = -1e9, want = ''; const measure = () => { age = performance.now(); boxes = parts().flatMap((p, k) => [p.part, ...(p.more ?? [])].flatMap((part) => { const f = find(of(look), part); return f ? [{ k, part, b: boxOf(f) }] : []; })).sort((a, b) => a.b[2] * a.b[3] - b.b[2] * b.b[3]); };
  stage.addEventListener('pointermove', (e) => {
    if (e.pointerType !== 'mouse' || busy || narrow.matches) return; mine = true; stage.classList.add('mine'); hold(6); if (open()) return; if (performance.now() - age > 900) measure(); const r = stage.getBoundingClientRect(), k = 1682 / r.width, mx = (e.clientX - r.left) * k, my = (e.clientY - r.top) * k, hit = boxes.find(({ b: [l, tp, w, h] }) => mx >= l && mx <= l + w && my >= tp && my <= tp + h);
    if (!hit || hit.part === want) return; want = hit.part; const mark = want; setTimeout(() => { if (want === mark && mine && !open()) show(hit.k, hit.part); }, 70);
  });
  stage.addEventListener('pointerleave', () => { mine = false; want = ''; stage.classList.remove('mine'); hold(4); });
  // after a press inside the window, what was pressed is looked at and not what it is
  stage.addEventListener('click', () => { age = -1e9; hold(8); });
  $$('.fx-chips button', root).forEach((b) => b.addEventListener('click', () => { tell.setAttribute('aria-live', 'polite'); hold(12); show(Number(b.dataset.part)); }));

  /* the other look comes in from where it was asked for */
  $('#fx-look').addEventListener('change', async (e) => {
    const to = (e.target as HTMLInputElement).value as LookId, old = frames.find((f) => f.dataset.look === look)!, next = frames.find((f) => f.dataset.look === to)!; if (to === look) return; busy = true; hide(); look = to; at = -1; age = -1e9; $$('.fx-chips', root).forEach((c) => { c.hidden = c.dataset.look !== to; });
    await fill($('.win', next)).catch(() => {}); if (look !== to) return; frames.forEach((f) => { f.inert = f !== next; f.classList.toggle('on', f === next || f === old); f.style.zIndex = f === next ? '1' : ''; });
    if (!still.matches) await next.animate([{ clipPath: 'circle(0 at 50% 0)' }, { clipPath: 'circle(125% at 50% 0)' }], { duration: 700, easing: 'cubic-bezier(.45,.05,.25,1)' }).finished.catch(() => {}); if (look !== to) return; frames.forEach((f) => f.classList.toggle('on', f === next)); busy = false; hold(4); show(0, undefined, true);
  });

  loopSeen(stage, (dt) => {
    beam.step(dt); if (!narrow.matches) tell.style.transform = `translate(${x.step(dt).toFixed(1)}px,${y.step(dt).toFixed(1)}px)`; else tell.style.transform = ''; if (busy) return;
    if (open()) { if (beam.lit) hide(); hold(1.2); return; }
    if (!began || mine || still.matches || root.contains(document.activeElement) && document.activeElement!.matches(':focus-visible')) return; if ((wait -= dt) <= 0) { hold(3.8); const n = parts().length; for (let i = 1; i <= n; i++) if (show((at + i) % n)) break; }
  });
  arrive(stage, () => { began = true; wait = .5; if (still.matches) void document.fonts.ready.then(() => show(0)); }, .3); addEventListener('resize', () => { if (beam.lit) place(true); });
}
