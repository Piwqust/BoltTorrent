// The first start: a flat copy of what each system says, in which the two presses can be practised. A hand does it once and again until somebody else does.
import { $, $$, Hand, OUT, demo, inside, still } from '../demo';

const lit: Record<string, number[]> = { windows: [1, 1, 2, -1], mac: [1, 1, 2], linux: [1, 2, 2] };
export function start() {
  for (const box of $$('.dlg[data-dlg]')) demo(box, (d, card) => {
    const os = card.dataset.dlg!, steps = $$(`.st-steps[data-of=${os}] li`), hand = new Hand(card), buttons = $$('[data-step]', card); let at = -1;
    const go = (n: number) => { const was = at; at = n; card.dataset.now = String(n); $$('[data-at]', card).forEach((e) => { const on = e.dataset.at!.split(' ').includes(String(n)), old = !e.hidden; e.hidden = !on; if (on && !old && was >= 0 && !still.matches) e.animate([{ opacity: 0, translate: '0 10px' }, { opacity: 1, translate: '0 0' }], { duration: 380, easing: OUT }); }); steps.forEach((s, i) => s.classList.toggle('at_', i === lit[os][n])); };
    const find = (n: number) => buttons.find((b) => b.dataset.step === String(n) && b.offsetParent)!, press = (n: number) => { const b = find(n); if (!b) return; hand.tap(); b.classList.add('push'); d.later(.2, () => { b.classList.remove('push'); go(n); }); }, aim = (n: number) => { const b = find(n); if (!b) return; const p = inside(b, card); hand.to(p.x + p.w * .6, p.y + p.h * .6, .9); };
    buttons.forEach((b) => b.addEventListener('click', (e) => { d.taken = true; d.clear(); hand.show(false); go(Number(b.dataset.step)); if (e.detail === 0) buttons.find((x) => x.offsetParent)?.focus({ preventScroll: true }); d.again(25); })); go(0);
    return { auto() { go(0); hand.at = [card.clientWidth * .8, card.clientHeight * .86]; hand.show(true); d.later(.9, () => aim(1)); d.later(2, () => press(1)); d.later(3, () => aim(2)); d.later(4.1, () => press(2)); d.later(4.9, () => hand.show(false)); d.again(9); }, frame(dt) { hand.step(dt); } };
  }, { delay: .6 });
}
