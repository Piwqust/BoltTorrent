// The page "From qBittorrent": two lists with rows that can be pulled from one to the other, one torrent taken apart, the four steps, the Classic window and a program that asks.
import { show as lift } from '../../app/part';
import { rows as ROWS, same, things } from '../../data/from-qbittorrent';
import { num, t } from '../../i18n/t';
import { $, $$, Hand, OUT, Spring, clamp, demo, inside, lerp, loopSeen, outQ, put, still, swap } from '../demo';
import { onScreen } from '../util';

const scene = (name: string) => document.querySelector<HTMLElement>(`[data-scene="${name}"]`);

/** What is copied flies over, and the old list does not notice. A row can be pulled across by hand */
export function lists() {
  demo(scene('lists'), (d, card) => {
    const [Q, B] = $$('.li-rows', card), state = $('.b .li-h .sw', card), say = $('.foot .say', card), hand = new Hand(card), N = ROWS.length, go = (k: string) => $<HTMLButtonElement>(`.go [data-go=${k}]`, card), sent = ROWS.map((r) => r.sent); let thing: (typeof things)[number]['id'] = 'sent', stopped = false, T = 0;
    const what = (i: number, mine = false): string => { const r = ROWS[i]; return { sent: () => { const s = mine ? sent[i] : r.sent; return `${t('{n} GB', { n: num(s, 2) })}<em>${num(s / r.size, 2)}</em>`; }, folder: () => r.folder, trackers: () => t('{n} tracker | {n} trackers', { n: r.trackers }), category: () => t(r.category), tags: () => r.tags, limits: () => t(r.limits) }[thing](); };
    const row = (i: number) => `<div class="lr" data-i="${i}"><i>${ROWS[i].kind}</i><b>${ROWS[i].name}</b><span class="sw"></span></div>`; Q.innerHTML = ROWS.map((_, i) => row(i)).join(''); B.innerHTML = ROWS.map((_, i) => `<div class="slot">${row(i)}</div>`).join(''); const L = $$('.lr', Q), S = $$('.slot', B), R = $$('.lr', B), val = (e: HTMLElement) => $('.sw', e);
    const here = () => S.filter((s) => s.classList.contains('in')).length, draw = () => ROWS.forEach((_, i) => { swap(val(L[i]), what(i)); swap(val(R[i]), what(i, true)); });
    const look = () => { const n = here(), full = n === N, coming = $$('.fly_', card).length; go('over').hidden = go('stopped').hidden = full; go('start').hidden = !full || !stopped; go('fresh').hidden = !full || stopped; B.classList.toggle('still_', stopped); swap(state, full ? (stopped ? t('everything is here, stopped') : t('everything is here')) : n ? t('{n} of {all}', { n, all: N }) : t('empty')); swap(say, !full ? (coming ? t('Bringing over…') : n ? t('“Bring over” takes only what is not here yet.') : t('Pull a row across, or bring the whole list.')) : stopped ? t('They are here and stopped, so you can look first.') : t('They go on from where they stood. The old list has not noticed.')); };
    const pick = (id: typeof thing) => { thing = id; $$('[data-thing]', card).forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.thing === id))); draw(); };
    const fresh = () => { $$('.fly_', card).forEach((e) => e.remove()); S.forEach((s) => s.classList.remove('in')); L.forEach((l) => l.classList.remove('sent_')); sent.forEach((_, i) => { sent[i] = ROWS[i].sent; }); stopped = false; look(); };
    /* a row in the air: it hangs on the pointer or flies to its place by itself */
    interface Fly { e: HTMLElement; i: number; x: Spring; y: Spring; r: Spring; held: boolean; to?: { x: number; y: number; q: number; x0: number; y0: number; home: boolean } } const air: Fly[] = [];
    const take = (i: number): Fly => { const a = inside(L[i], card), e = L[i].cloneNode(true) as HTMLElement; e.classList.add('fly_'); e.style.width = `${a.w}px`; card.append(e); const f = { e, i, x: new Spring(a.x, 900, .8), y: new Spring(a.y, 900, .8), r: new Spring(0, 150, .5), held: true }; air.push(f); L[i].classList.add('sent_'); return f; };
    const fly = (f: Fly, home = false) => { f.held = false; const z = inside(home ? L[f.i] : S[f.i], card); f.to = { x: z.x, y: z.y, q: 0, x0: f.x.x, y0: f.y.x, home }; };
    const land = (f: Fly) => { f.e.remove(); air.splice(air.indexOf(f), 1); L[f.i].classList.remove('sent_'); if (f.to!.home) return look(); S[f.i].classList.add('in'); swap(val(R[f.i]), what(f.i, true)); if (!still.matches) S[f.i].animate([{ scale: .985 }, { scale: 1 }], { duration: 380, easing: OUT }); look(); };
    const all = (stop: boolean) => { stopped = stop; L.forEach((_, i) => { if (!S[i].classList.contains('in') && !air.some((f) => f.i === i)) d.later(.05 + i * .11, () => fly(take(i))); }); d.later(.3, look); };
    let mine: Fly | null = null, grab = [0, 0]; const at = (e: PointerEvent): [number, number] => { const c = card.getBoundingClientRect(); return [e.clientX - c.left, e.clientY - c.top]; }, over = (x: number) => x > inside(B, card).x - 30;
    L.forEach((l, i) => { l.addEventListener('pointerdown', (e) => { if (e.button || S[i].classList.contains('in') || air.length || innerWidth < 861) return; d.taken = true; d.clear(); hand.show(false); const [x, y] = at(e), a = inside(l, card); mine = take(i); grab = [x - a.x, y - a.y]; l.setPointerCapture(e.pointerId); card.classList.add('drag_'); });
      l.addEventListener('pointermove', (e) => { if (!mine || mine.i !== i) return; const [x, y] = at(e); mine.x.to = x - grab[0]; mine.y.to = y - grab[1]; B.classList.toggle('over_', over(x)); });
      const end = (e: PointerEvent) => { if (!mine || mine.i !== i) return; const [x] = at(e); fly(mine, !over(x)); mine = null; B.classList.remove('over_'); card.classList.remove('drag_'); d.again(12); }; l.addEventListener('pointerup', end); l.addEventListener('pointercancel', end); });
    $$('[data-thing]', card).forEach((b) => b.addEventListener('click', () => { d.taken = true; d.clear(); pick(b.dataset.thing as typeof thing); if (air.length || (here() && here() < N && !mine)) all(stopped); d.again(14); })); fresh(); pick('sent');
    const act = (k: string) => { if (k === 'over') all(false); if (k === 'stopped') all(true); if (k === 'start') { stopped = false; look(); } if (k === 'fresh') fresh(); };
    return {
      rest: 15, still() { S.forEach((s) => s.classList.add('in')); look(); },
      auto() {
        fresh(); pick('sent'); const a = inside(L[2], card), b = inside(S[2], card), wide = innerWidth > 860; hand.at = [a.x + a.w * .7, card.clientHeight - 60]; const x = a.x + a.w * .62, y = a.y + a.h * .6;
        if (wide) { d.later(.6, () => { hand.show(true); hand.to(x, y, .8); }); d.later(1.5, () => { hand.hold = true; hand.tap(); mine = take(2); grab = [x - a.x, y - a.y]; }); d.later(1.62, () => hand.go([[0, x, y], [.5, (x + b.x + 150) / 2, y - 60], [1.05, b.x + 150, b.y + b.h * .6]])); d.later(2.15, () => B.classList.add('over_')); d.later(2.72, () => { hand.hold = false; hand.press.to = 1; B.classList.remove('over_'); if (mine) fly(mine); mine = null; }); }
        const press = (k: string, s: number) => { d.later(s, () => { const p = inside(go(k), card); hand.to(p.x + p.w * .55, p.y + p.h * .6, .85); }); d.later(s + .92, () => { hand.tap(); go(k).animate([{ scale: 1 }, { scale: .95 }, { scale: 1 }], 260); act(k); }); }; press('over', wide ? 3.3 : .8); d.later(wide ? 5.1 : 2.6, () => hand.show(false));
        things.slice(1).forEach((x, i) => d.later(7.2 + i * 1.7, () => pick(x.id))); d.later(7.2 + 5 * 1.7, () => pick('sent')); d.again(20);
      },
      go(k) { hand.show(false); mine = null; B.classList.remove('over_'); act(k); d.mark(''); },
      frame(dt) {
        hand.step(dt); if (mine && hand.hold && hand.at) { mine.x.to = hand.at[0] - grab[0]; mine.y.to = hand.at[1] - grab[1]; }
        for (const f of [...air]) { if (f.to) { f.to.q += dt / .62; const q = clamp(f.to.q), e = q < .5 ? 2 * q * q : 1 - (-2 * q + 2) ** 2 / 2, up = Math.min(34, Math.abs(f.to.x - f.to.x0) * .07); f.x.set(lerp(f.to.x0, f.to.x, e)); f.y.set(lerp(f.to.y0, f.to.y, e) - Math.sin(q * Math.PI) * up); f.r.to = 0; f.r.step(dt); } else { f.x.step(dt); f.y.step(dt); f.r.to = clamp(f.x.v * .004, -4, 4); f.r.step(dt); } f.e.style.transform = `translate(${f.x.x.toFixed(1)}px,${f.y.x.toFixed(1)}px) rotate(${f.r.x.toFixed(2)}deg)`; if (f.to && f.to.q >= 1) land(f); }
        T += dt; if (T < 1) return; T = 0; if (stopped || thing !== 'sent') { if (!stopped) ROWS.forEach((r, i) => { if (S[i].classList.contains('in')) sent[i] += r.rate; }); return; } ROWS.forEach((r, i) => { if (!r.rate || !S[i].classList.contains('in')) return; sent[i] += r.rate; const e = val(R[i]), s = e.lastElementChild as HTMLElement | null; if (s && !s.classList.contains('old')) { s.innerHTML = what(i, true); e.dataset.now = s.innerHTML; } });
      },
    };
  }, { delay: .3 });
}

/** One torrent, taken apart: a line of the list lights its part, and the lines take turns until somebody points at one */
export function comes() {
  const box = $('.one_'), bits = $$('.bits > span', box), lines = $$('.comes > div'); let at = -1, mine = false, T = 9;
  const on = (i: number) => { at = i; bits.forEach((b, k) => b.classList.toggle('on', k === i)); lines.forEach((l, k) => l.classList.toggle('on', k === i)); }; // the parts stand in the order of the lines
  lines.forEach((l, i) => { const take = () => { mine = true; on(i); }; l.addEventListener('pointerenter', take); l.addEventListener('focus', take); l.addEventListener('pointerdown', take); }); bits.forEach((b, i) => b.addEventListener('pointerenter', () => { mine = true; on(i); }));
  if (still.matches) return on(0); loopSeen(box, (dt) => { if (mine || (T += dt) < 1.9) return; T = 0; on((at + 1) % lines.length); }, '-120px');
}

export function steps() {
  demo(scene('how'), (d, card) => {
    const st = $('.stage_', card), show = (i: number) => { d.mark(String(i)); st.dataset.at = String(i); if (i === 3) $$('.res b', st).forEach((b, k) => { const n = Number(b.dataset.n); if (still.matches) return put(b, String(n)); put(b, '0'); for (let s = 1; s <= 12; s++) d.later(.25 + k * .2 + s * .045, () => put(b, String(Math.round(n * outQ(s / 12))))); }); };
    return { rest: 9, auto() { [0, 1, 2, 3].forEach((i) => d.later(i * 3.2, () => show(i))); d.again(14); }, go(k) { show(Number(k)); }, still() { show(2); } };
  }, { delay: .1 });
}

/** The Classic window: what is chosen above is lifted out of it */
export function way() {
  const keys = $$('.where_ button'), win = $('#classic .win'), at_ = $('.at_'); let at = 1; const show = (i: number) => { at = i; keys.forEach((b, k) => b.setAttribute('aria-pressed', String(k === i))); swap(at_, t(same[i].d)); void lift(win, same[i].part, { most: 1.2, veil: .5 }, () => at === i); };
  swap(at_, t(same[1].d)); const first = onScreen(win, (on) => { if (on) { first.disconnect(); setTimeout(() => show(at), 300); } }, '0px 0px -30% 0px'); keys.forEach((b, i) => b.addEventListener('click', () => show(i)));
}

/** A program asks as it would ask qBittorrent, and hears what it knows */
export function talk() {
  const SAID: [string, string][] = [['POST /api/v2/auth/login', 'Ok.'], ['GET /api/v2/app/version', 'v5.3.1'], ['GET /api/v2/app/webapiVersion', '2.16.2']], WHO = ['Sonarr', 'Radarr', 'Prowlarr', 'VueTorrent'], HUE = ['#3aa4d8', '#e6b74b', '#e66b3a', '#5f9f6e'];
  demo(scene('talk'), (d, card) => {
    const msgs = $('.msgs', card), who = $('.who', card), name = $('.ends .sw', card), ends = $('.ends', card); let n = 0; msgs.innerHTML = SAID.map(([q, a]) => `<div><code>${q}</code><b>${a}</b></div>`).join('') + `<p class="sw"></p>`; const M = $$('div', msgs), end = $('p', msgs);
    const run = (i: number, quick = false) => { n = i + 1; d.mark(String(i)); ends.classList.remove('met_'); who.textContent = WHO[i][0]; who.style.setProperty('--h', HUE[i]); swap(name, WHO[i]); M.forEach((m) => { m.className = ''; }); swap(end, ''); M.forEach((m, k) => { d.later(quick ? 0 : .5 + k * 1.1, () => m.classList.add('q_')); d.later(quick ? 0 : 1 + k * 1.1, () => m.classList.add('a_')); }); d.later(quick ? 0 : 3.9, () => { ends.classList.add('met_'); swap(end, t('{name} is connected', { name: WHO[i] })); }); };
    return { rest: 9, auto() { run(n % WHO.length); d.again(7.4); }, go(k) { run(Number(k)); }, still() { n = 1; d.mark('0'); who.textContent = 'S'; swap(name, WHO[0]); M.forEach((m) => m.classList.add('q_', 'a_')); ends.classList.add('met_'); swap(end, t('{name} is connected', { name: WHO[0] })); } };
  }, { delay: .5 });
}

/** What to type there depends on where the other program runs */
export function form() {
  const host = $('#fq-host'), note = $('#fq-note'), where = () => { const here = $<HTMLInputElement>('[name=where]:checked').value === 'here'; put(host, here ? '127.0.0.1' : '192.168.1.20'); note.innerHTML = here ? t('For this alone you can set <b>Who can connect</b> to Only this computer.') : t('The address of the computer on which BoltTorrent runs. Without <b>Use HTTPS</b> the password crosses your network in plain text, so keep it to a network you trust.'); };
  $$('[name=where]').forEach((i) => i.addEventListener('change', where)); where();
}
