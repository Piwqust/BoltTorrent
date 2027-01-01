// The card of the VPN (components/scenes/Vpn.astro): the block of Settings, VPN with the program's own words goes through its real states. The file can be dragged by hand.
import { t } from '../../i18n/t';
import { $, Hand, Lane, OUT, Spring, clamp, demo, inside, io, lerp, roll, still, swap } from '../demo';

const OLD = '203.0.113.24', NEW = '185.65.134.12';
type State = 'open' | 'conn' | 'hid' | 'lost';
export function vpn(card = document.querySelector<HTMLElement>('[data-scene="vpn"]')) {
  demo(card, (d, card) => {
    const blk = $('.blk', card), file = $('.file', card), hand = new Hand(card), T = $('.lane.t', card), W = $('.lane.w', card), tor = new Lane($<HTMLCanvasElement>('canvas', T), $('.num b', T), 7.5), web = new Lane($<HTMLCanvasElement>('canvas', W), $('.num b', W), 1.4, { rough: .26, seed: 40 });
    const ip = `<em class="ip">${OLD}</em>`, SAY: Record<State, [string, string, string, string]> = {
      open: [t('Your address is not hidden'), t('Torrents go straight, and peers see {ip}', { ip }), t('straight'), t('So works any client without a VPN.')],
      conn: [t('Connecting to {name}…', { name: 'nl-ams' }), t('The torrents wait until it answers'), t('wait'), t('No driver and no administrator rights.')],
      hid: [t('Your address is hidden'), t('Peers see {ip}, not your usual address', { ip }), t('through {name}', { name: 'nl-ams' }), t('The VPN is for torrents only.')],
      lost: [t('The VPN is gone, the torrents wait'), t('Nothing has gone around the VPN'), t('wait'), t('Once the VPN is back, they go on by themselves.')],
    };
    let state: State | '' = ''; const set = (s: State) => {
      if (s === state) return; state = s; const over = blk.classList.contains('over'); blk.className = `blk v ${s}${over ? ' over' : ''}`; const [a, b, c, say] = SAY[s]; swap($('[data-t]', blk), a); swap($('[data-s]', blk), b); swap($('[data-l]', blk), c); swap($('.say', card), say);
      const goes = s === 'open' || s === 'hid'; if (goes) tor.set(7.5, s === 'hid' ? 'k' : 'plain'); else tor.set(0, s === 'conn' ? 'conn' : 'plain'); T.classList.toggle('still', !goes);
      if (s === 'hid') {
        const e = $('[data-s]', blk).lastElementChild!.querySelector<HTMLElement>('.ip'); d.later(.42, () => { if (e?.isConnected) roll(e, NEW); }); if (still.matches) return; const wash = $('.wash', blk), tile = inside($('.tile', blk), blk); wash.style.left = `${tile.x + tile.w / 2}px`; wash.style.top = `${tile.y + tile.h / 2}px`;
        wash.animate([{ scale: .03, opacity: .95 }, { scale: .5, opacity: .42, offset: .5 }, { scale: 1, opacity: 0 }], { duration: 1050, easing: 'cubic-bezier(.3,.5,.4,1)' }); $('.tile', blk).animate([{ scale: .86 }, { scale: 1.07, offset: .45 }, { scale: 1 }], { duration: 520, easing: 'ease-out' });
      }
      if (s === 'lost' && !still.matches) $('.tile', blk).animate([{ translate: '0' }, { translate: '-5px' }, { translate: '4px' }, { translate: '-2px' }, { translate: '0' }], { duration: 380, easing: 'ease-out' });
    };
    /* the file and the hand that carries it */
    const fx = new Spring(0, 1100, .82), fy = new Spring(0, 1100, .82), tilt = new Spring(0, 160, .5), size = new Spring(1, 260, .6); let held = false, mine = false, grab = [0, 0], gone = false, sink: { x: number; y: number; to: number[]; q: number; slow?: boolean } | null = null;
    const over = (x: number, y: number) => { const b = inside(blk, card); return x > b.x && x < b.x + b.w && y > b.y && y < b.y + b.h; }, aim = () => { const s = inside($('.tile', blk), card); return [s.x + 32 - file.offsetLeft - file.offsetWidth / 2, s.y + 32 - file.offsetTop - 38]; };
    const take = () => { held = true; file.classList.add('held'); size.to = 1.06; card.classList.add('taken'); };
    const drop = ([x, y]: number[]) => { held = false; card.classList.remove('taken'); file.classList.remove('held'); blk.classList.remove('over'); size.to = 1; tilt.to = 0; if (over(x, y)) { sink = { x: fx.x, y: fy.x, to: aim(), q: 0 }; d.mark('file'); } else fx.to = fy.to = 0; };
    const reset = () => { sink = null; gone = held = false; for (const s of [fx, fy, tilt]) s.set(0); size.set(1); file.style.opacity = ''; card.classList.remove('taken'); blk.classList.remove('over'); file.classList.remove('held'); file.animate([{ opacity: 0, scale: .8 }, { opacity: 1, scale: 1 }], { duration: 420, easing: OUT }); };
    const connect = () => { set('conn'); d.later(1.25, () => set('hid')); }, at = (e: PointerEvent): [number, number] => { const c = card.getBoundingClientRect(); return [e.clientX - c.left, e.clientY - c.top]; };
    file.addEventListener('pointerdown', (e) => { if (gone || sink) return; d.taken = true; d.clear(); hand.path = null; hand.show(false); mine = true; file.setPointerCapture(e.pointerId); hand.at = at(e); grab = hand.at; set('open'); take(); });
    file.addEventListener('pointermove', (e) => { if (mine && held) hand.at = at(e); }); const free = () => { if (!mine || !held) return; drop(hand.at!); mine = false; d.again(sink ? 16 : 6); }; file.addEventListener('pointerup', free); file.addEventListener('pointercancel', free); set('open');
    return {
      rest: 14, still: () => { gone = true; file.style.opacity = '0'; set('hid'); },
      auto() {
        mine = false; set('open'); d.mark(''); if (gone || sink) reset(); const w = card.clientWidth, b = blk.offsetTop, gx = file.offsetLeft + file.offsetWidth * .56, gy = file.offsetTop + 46; hand.show(false); hand.at = [w * .62, b + 300];
        d.later(.7, () => { hand.show(true); hand.to(gx, gy, .95); }); d.later(1.8, () => { grab = [gx, gy]; hand.hold = true; hand.tap(); take(); }); d.later(1.95, () => hand.go([[0, gx, gy], [.5, w * .6, gy - 6], [1.35, w * .2, b + 112]])); d.later(3.65, () => { hand.hold = false; hand.press.to = 1; drop(hand.at!); }); d.later(4.05, () => hand.to(w * .44, b + 250)); d.later(4.6, () => hand.show(false));
        d.later(9.2, () => { d.mark('cut'); set('lost'); }); d.later(12.4, () => { d.mark('back'); connect(); }); d.again(18);
      },
      go(k) {
        hand.show(false); hand.path = null; hand.hold = false;
        if (k === 'file') { if (gone || sink) reset(); hand.at = null; blk.classList.remove('over'); set('open'); take(); d.later(.12, () => { held = false; card.classList.remove('taken'); file.classList.remove('held'); sink = { x: 0, y: 0, to: aim(), q: 0, slow: true }; }); } else if (!gone) { gone = true; sink = null; held = false; card.classList.remove('taken'); blk.classList.remove('over'); file.style.opacity = '0'; }
        if (k === 'cut') set('lost'); if (k === 'back') connect();
      },
      frame(dt) {
        hand.step(mine ? 0 : dt); if (held && hand.at) { fx.to = hand.at[0] - grab[0]; fy.to = hand.at[1] - grab[1]; blk.classList.toggle('over', over(...hand.at)); tilt.to = clamp(fx.v * .012, -9, 9); }
        if (sink) { sink.q += dt / (sink.slow ? .62 : .36); const q = io(sink.q); fx.set(lerp(sink.x, sink.to[0], q)); fy.set(lerp(sink.y, sink.to[1], q) - (sink.slow ? Math.sin(q * Math.PI) * 40 : 0)); size.set(lerp(1, .9, q)); file.style.opacity = String(sink.q > .8 ? clamp(1 - (sink.q - .8) / .2) : 1); if (sink.q >= 1) { sink = null; gone = true; file.style.opacity = '0'; connect(); } } else { fx.step(dt); fy.step(dt); }
        file.style.transform = `translate(${fx.x.toFixed(2)}px,${fy.x.toFixed(2)}px) rotate(${tilt.step(dt).toFixed(2)}deg) scale(${size.step(dt).toFixed(3)})`; file.style.pointerEvents = gone || sink ? 'none' : ''; tor.step(dt); web.step(dt);
      },
    };
  });
}
