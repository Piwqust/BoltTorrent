// The swarm on top of the page. Everybody is a card with the same eighty places; a piece flies from the place it has in one card to the same place in another.
// Lemon is what you have, and what you have given to others. It works by itself until somebody takes it over: the seed is taken out too early, comes back, and leaves again when it may.
import { join, list, t, w } from '../../i18n/t';
import { $, $$, Hand, LEMON, Spring, clamp, inside, lerp, put, sized, soft, still, swap, demoNow } from '../demo';
import { FIRST, PIECES, Swarm, begun, dice, type News, type Order, type Peer, type Trip } from './sim';

const PACE = { slow: .13, fast: .04 }, SHOW = .095, LEAVES = 100, COLS = 10, ROWS = PIECES / COLS, RED = '#ff7a70'; // seconds of a tick, when the seed leaves in an experiment
type Try = 'rare' | 'row' | 'none';
interface Card { e: HTMLElement; box: HTMLElement; does: HTMLElement; part?: HTMLElement; home: { x: number; y: number; w: number; h: number }; slide: Spring; held: boolean; pop: Float32Array; wave: number; key: string }

export function swarm(root = $('#swarm')) {
  const stage = $('.hs-stage', root), cv = $<HTMLCanvasElement>('.hs-air', stage), you = $('.hs-you', stage), seats = $$('.hs-seat', stage), copies = $<HTMLCanvasElement>('.hs-copies', root);
  const news = $('.hs-news', root), loud = $('.hs-loud', root), can = $('.hs-can', root), verdict = $('.hs-verdict', root), have = $('.hs-have', root), gave = $('.hs-gave', root);
  const act = (k: string) => $<HTMLButtonElement>(`[data-do=${k}]`, root), start = act('start'), seedBtn = act('seed'), spoil = act('spoil'), tries = $$<HTMLButtonElement>('[data-try]', root), mark = (name: string, v: string | number) => $$(`[data-${name}]`, root).forEach((b) => b.setAttribute('aria-pressed', String(b.dataset[name] === String(v))));
  let s = begun(), T = s.t + .4, running = true, pace = SHOW, order: Order = 'rare', give = 2, leaves = 0, trying: Try | null = null, number = FIRST, aimed = -1, mine = false, act_ = 0, rest = 0, slow = 0;
  let g: CanvasRenderingContext2D, W = 0, H = 0, c2: CanvasRenderingContext2D, W2 = 0, H2 = 0; const bars = Array.from({ length: PIECES }, () => new Spring(0, 190, .75)), hand = new Hand(stage), shards: { x: number; y: number; vx: number; vy: number; s: number; r: number; t: number }[] = [];

  /* ---- who sits where ---- */
  const card = (e: HTMLElement): Card => ({ e, box: $('.hs-cells', e), does: $('.hs-does', e), part: $('em', e) ?? undefined, home: { x: 0, y: 0, w: 0, h: 0 }, slide: new Spring(0, 260, .72), held: false, pop: new Float32Array(PIECES), wave: 9, key: '' });
  const cards = new Map<number, Card>([[0, card(you)], ...seats.map((e) => [Number(e.dataset.seat), card($('.hs-peer', e))] as [number, Card])]);
  const of = (p: Peer) => cards.get(p.seat)!, at = (k: number) => s.peers.find((p) => p.seat === k), out = (k: number) => (stage.clientWidth < 760 ? 0 : seats.find((e) => Number(e.dataset.seat) === k)?.parentElement!.classList.contains('right_') ? 1 : -1);
  const fit = () => { for (const c of cards.values()) c.e.style.transform = ''; [g, W, H] = sized(cv); [c2, W2, H2] = sized(copies); for (const c of cards.values()) c.home = inside(c.box, stage); };
  const cell = (c: Card, i: number) => { const { x, y, w, h } = c.home, a = w / COLS, b = h / ROWS; return { x: x + c.slide.x + (i % COLS + .5) * a, y: y + (Math.floor(i / COLS) + .5) * b, s: Math.min(a, b) * .82 }; };

  /* ---- what is said: what matters more waits for nobody, small talk waits until the last thing can have been read ---- */
  let weight = 0, until = 0, line = news.textContent!, mute = 0;
  function say(words: string, heavy = 0, hold = 1700) {
    const now = performance.now(); if (now < until && heavy <= weight && heavy < 4) return; weight = heavy; until = now + (heavy ? hold + 1400 : hold); line = words; if (heavy >= 4) mute = now + 2200;
    if (aimed < 0 || heavy >= 4) put(news, words); if (heavy && mine) put(loud, words);
  }
  function tell(n: News) {
    if (n.k === 'got') {
      const { i, from, to } = n.trip, v = { i: i + 1, name: t(to.name), from: t(from.name) }; of(to).pop[i] = 1;
      if (to.you) say(from.seed ? t('You got piece {i} from the seed. It matches its hash.', v) : t('You got piece {i} from {from}. It matches its hash.', v));
      else if (from.you) say(t('{name} took piece {i} from you.', v));
      else if (from.seed && s.copies[i] === 2) say(t('{name} got piece {i}. Until now only the seed had it.', v));
      else say(from.seed ? t('{name} got piece {i} from the seed.', v) : t('{name} got piece {i} from {from}.', v));
    } else if (n.k === 'bad') {
      const { i, from } = n.trip, v = { i: i + 1, from: t(from.name) }, p = cell(of(s.you), i), r = dice(i + 1); if (!still.matches) for (let k = 0; k < 9; k++) shards.push({ x: p.x + (k % 3 - 1) * p.s / 3, y: p.y + (Math.floor(k / 3) - 1) * p.s / 3, vx: (r() - .5) * 260, vy: -90 - r() * 190, s: p.s * .3, r: (r() - .5) * 9, t: 0 });
      say(from.seed ? t('Piece {i} from the seed does not match its hash. You throw it away and ask again.', v) : t('Piece {i} from {from} does not match its hash. You throw it away and ask again.', v), 3, 2600);
    } else if (n.k === 'whole') { of(n.peer).wave = 0; if (n.peer.you) say(t('You have all 80 pieces. Now you are a seed too.'), 2); else say(t('{name} has all 80 pieces, which makes it a seed.', { name: t(n.peer.name) }), 1); }
    else if (n.k === 'free') say(t('Every piece now has a second home. The swarm can do without the seed.'), 3, 2400);
    else if (n.k === 'done') say(!n.without ? t('Everybody has the whole file. They are all seeds now.') : !s.seed.gave ? t('Everybody has the whole file, and there was never a seed.') : join(t('Everybody has the whole file, though the seed has left.'), trying === 'rare' && t('Now try it from the front.')), 5);
    else if (n.k === 'stuck') { const left = s.peers.some((p) => !p.on && !p.seed && p.has.some((x, i) => x && !s.copies[i])); say(n.why !== 'gone' ? t('The missing pieces are only with you, and you give nothing.') : left ? t('Everybody waits. Only somebody who left can bring the missing pieces back.') : t('Everybody waits. Only the seed can bring the missing pieces back.'), 5); }
  }
  function about(i: number) {
    if (performance.now() < mute) return; const who = s.peers.filter((p) => p.on && p.has[i]).map((p) => t(p.you ? w('you') : p.seed ? w('the seed') : p.name)).reverse(), v = { i: i + 1, who: who.length ? list(who) : '' };
    put(news, !who.length ? t('Piece {i}: nobody has it.', v) : who.length === s.peers.filter((p) => p.on).length ? t('Piece {i}: everybody has it.', v) : who.length === 1 ? t('Piece {i}: only {who}.', v) : t('Piece {i}: {who}.', v));
  }
  const does = (p: Peer) => (!p.on ? t('is away') : p.seed ? t('only gives') : p.n === PIECES ? t('has it all, gives') : s.end === 'stuck' ? t('waits') : p.coming.size ? (p.busy ? t('takes and gives') : t('only takes')) : p.busy ? t('only gives') : t('waits'));

  /** Puts the words where they belong now */
  function show() {
    const gone = s.gone, only = s.onlySeed, all = s.peers.filter((p) => p.on).every((p) => p.n === PIECES); put(have, String(s.you.n)); put(gave, String(s.you.gave));
    for (const e of seats) { const k = Number(e.dataset.seat), p = at(k), c = cards.get(k)!; e.classList.toggle('free', !p); if (!p) { c.key = ''; continue; }
      c.e.classList.toggle('away', !p.on); c.e.classList.toggle('full', p.on && p.n === PIECES && !p.seed); if (!c.held) c.slide.to = p.on ? 0 : out(k) * 34; put(c.part!, p.on ? `${Math.floor(p.n / PIECES * 100)}%` : ''); put(c.does, does(p));
      const key = `${p.on}${Math.floor(p.n / 8)}`; if (key !== c.key) { c.key = key; c.e.setAttribute('aria-pressed', String(!p.on)); c.e.setAttribute('aria-label', `${t(p.name)}. ${p.on ? t('{n} of 80 pieces. Send it away', { n: p.n }) : t('Call it back')}`); } }
    put(cards.get(0)!.does, s.you.n === PIECES ? t('you have it all, and give') : s.end === 'stuck' ? t('waiting') : !s.you.slots ? t('only taking') : t('taking and giving'));
    const is = gone ? 'no' : s.end === 'stuck' ? 'seed' : all ? 'yes' : only && s.seed.on ? 'seed' : 'yes'; verdict.dataset.is = is;
    swap(can, gone ? t('Nobody can finish: {n} piece is gone | Nobody can finish: {n} pieces are gone', { n: gone }) : all ? t('Everybody has the whole file') : s.end === 'stuck' ? t('Nobody can finish: you give nothing') : is === 'seed' ? t('Everybody can finish, as long as the seed stays') : s.seed.on ? t('Everybody can finish, with or without the seed') : t('Everybody can finish without the seed'));
    put(start, s.end ? t('Again') : running ? t('Pause') : t('Go on')); put(seedBtn, s.seed.on ? t('Take the seed out') : t('Bring the seed back')); seedBtn.classList.toggle('want_', !s.seed.on && gone > 0); spoil.disabled = s.you.n === PIECES; s.copies.forEach((n, i) => { bars[i].to = n; }); if (aimed >= 0) about(aimed);
  }

  /* ---- the clock ---- */
  function ticks(to: number) {
    let some = false; while (s.t < to && !s.end) { s.step(); some = true; if (leaves && s.seed.on && s.seed.gave >= leaves) { leaves = 0; turn(s.seed, false, true); } for (const n of s.news.splice(0)) tell(n); }
    if (s.end) T = s.t; if (some) show();
  }
  function run(on: boolean) { running = on; clearInterval(slow); if (on && still.matches) slow = window.setInterval(() => { if (!d?.seen || !running) return; T = s.t + (pace < .1 ? 16 : 6); ticks(T); draw(0); if (s.end) clearInterval(slow); }, 800); show(); }

  /** Somebody goes or comes back: by a press on the card, by hand, or by the plan of an experiment */
  function turn(p: Peer, on: boolean, planned = false) {
    if (p.on === on) return; const before = s.gone, ended = s.end; s.turn(p, on); s.news.length = 0; const lost = s.gone - before, name = t(p.name); if (on) of(p).wave = 0;
    if (p.seed) say(on ? t('The seed is back, with all 80 pieces.') : join(planned ? t('The seed has given {n} pieces, a copy and a quarter, and leaves.', { n: LEAVES }) : t('The seed has left.'), lost ? t('{n} piece left with it: nobody else has it. | {n} pieces left with it: nobody else has them.', { n: lost }) : t('Between them the others have every piece.')), 4, 2600);
    else say(on ? t('{name} is back.', { name }) : join(t('{name} has left.', { name }), lost > 0 && t('{n} piece left with it. | {n} pieces left with it.', { n: lost })), 4);
    if (p.seed && on) leaves = 0; if (ended && !s.end) run(true); else show();
  }
  function fresh(k = number) { s = new Swarm(k, 5); s.order = order; s.you.slots = give; T = 0; leaves = 0; weight = until = 0; for (const c of cards.values()) { c.pop.fill(0); c.wave = 9; } }
  const plan = (k: Try | null) => { trying = k; tries.forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.try === k))); };
  const setPace = (k: 'slow' | 'fast') => { pace = PACE[k]; mark('pace', k); }, setOrder = (k: Order) => { order = s.order = k; mark('order', k); }, setGive = (n: number) => { give = s.you.slots = n; mark('give', n); };
  function experiment(what: Try) {
    setPace('fast'); setOrder(what === 'row' ? 'row' : 'rare'); if (!give) setGive(2); number = FIRST; fresh(); plan(what);
    if (what === 'none') { const r = dice(number + 40), peers = s.peers.filter((p) => !p.you && !p.seed); s.turn(s.seed, false); s.news.length = 0; for (let i = 0; i < PIECES; i++) { const a = Math.floor(r() * 5); s.give(peers[a], [i]); if (r() < .5) s.give(peers[(a + 1 + Math.floor(r() * 4)) % 5], [i]); } say(t('There is no seed. Each of the five has a part, and together they have it all.'), 4, 2600); }
    else { leaves = LEAVES; say(what === 'rare' ? t('Everybody asks for the rarest piece. The seed will leave after 100 pieces.') : t('The same swarm, but everybody asks from the front. The seed will leave after 100 pieces.'), 4, 2600); }
    run(true);
  }
  /** From the first press on it belongs to the visitor and never goes its own way again */
  const take = () => { if (mine) return; mine = true; hand.show(false); setPace('slow'); };

  tries.forEach((b) => b.addEventListener('click', () => { take(); experiment(b.dataset.try as Try); if (stage.getBoundingClientRect().top < 0 || stage.getBoundingClientRect().bottom > innerHeight + 200) root.scrollIntoView({ block: 'start' }); }));
  start.addEventListener('click', () => { take(); if (s.end) { if (trying) return experiment(trying); fresh(); say(t('Everybody starts with nothing. Only the seed has the file.'), 4); run(true); } else run(!running); });
  act('new').addEventListener('click', () => { take(); number++; plan(null); fresh(); say(t('Swarm number {n}. Everybody starts with nothing.', { n: number }), 4); run(true); root.scrollIntoView({ block: 'start' }); });
  seedBtn.addEventListener('click', () => { take(); plan(null); leaves = 0; turn(s.seed, !s.seed.on); });
  spoil.addEventListener('click', () => { take(); const hurt = s.damage(); say(hurt ? t('Piece {i} was damaged on its way to you.', { i: hurt.i + 1 }) : t('The next piece you get will be damaged on its way.'), 2); if (!running) run(true); });
  $$('[data-order]', root).forEach((b) => b.addEventListener('click', () => { take(); plan(null); setOrder(b.dataset.order as Order); s.wake(); say(order === 'rare' ? t('From now on everybody asks for the piece that the fewest have.') : t('From now on everybody asks for the next piece from the front, as for a film.'), 4); show(); }));
  $$('[data-pace]', root).forEach((b) => b.addEventListener('click', () => { take(); setPace(b.dataset.pace as 'slow'); }));
  $$('[data-give]', root).forEach((b) => b.addEventListener('click', () => { take(); setGive(Number(b.dataset.give)); const was = s.end; s.wake(); say(!give ? t('You take, and give nothing back.') : give === 1 ? t('You give one piece at a time.') : t('You give two pieces at a time.'), 4); if (was === 'stuck' && give) run(true); else show(); }));

  /* ---- a card is pressed, or pulled out by hand ---- */
  for (const e of seats) {
    const k = Number(e.dataset.seat), c = cards.get(k)!; let moved = false;
    $('.hs-join', e).addEventListener('click', () => { take(); const was = s.end, p = s.join(k); if (!p) return; c.slide.set(out(k) * 70); c.slide.to = 0; show(); c.e.focus({ preventScroll: true }); say(t('{name} has come, with nothing yet.', { name: t(p.name) }), 4); if (was) run(true); });
    c.e.addEventListener('click', () => { if (moved) { moved = false; return; } take(); plan(null); leaves = 0; const p = at(k); if (p) turn(p, !p.on); });
    c.e.addEventListener('pointerdown', (v) => { if (v.button || v.pointerType === 'touch' || still.matches || !out(k)) return; const x0 = v.clientX, from = c.slide.x, side = out(k); moved = false;
      const go = (m: PointerEvent) => { const q = m.clientX - x0; if (!moved && Math.abs(q) < 6) return; if (!moved) { moved = c.held = true; take(); c.e.setPointerCapture(v.pointerId); c.e.classList.add('held'); } const far = (from + q) * side; c.slide.set(side * (far < 0 ? far * .25 : far > 60 ? 60 + (far - 60) * .3 : far)); };
      const end = () => { removeEventListener('pointermove', go); removeEventListener('pointerup', end); removeEventListener('pointercancel', end); if (!moved) return; c.held = false; c.e.classList.remove('held'); const p = at(k); setTimeout(() => { moved = false; }, 0); if (!p) return; const on = Math.abs(c.slide.x) < 24; plan(null); leaves = 0; if (p.on === on) show(); else turn(p, on); };
      addEventListener('pointermove', go); addEventListener('pointerup', end); addEventListener('pointercancel', end); });
  }
  stage.addEventListener('pointermove', (v) => { if (v.pointerType === 'touch') return; const o = stage.getBoundingClientRect(), x = v.clientX - o.left, y = v.clientY - o.top; let i = -1; for (const [k, c] of cards) { const b = c.home, a = x - b.x - c.slide.x, z = y - b.y; if ((!k || at(k)) && a >= 0 && z >= 0 && a < b.w && z < b.h) i = Math.floor(z / b.h * ROWS) * COLS + Math.floor(a / b.w * COLS); } if (i === aimed) return; aimed = i; if (i < 0) put(news, line); else about(i); });
  stage.addEventListener('pointerleave', () => { aimed = -1; put(news, line); });

  /* ---- the picture ---- */
  const sq = (x: number, y: number, z: number, colour: string, a: number, r = .26) => { if (a <= 0 || z <= 0) return; g.globalAlpha = a; g.fillStyle = colour; g.beginPath(); g.roundRect(x - z / 2, y - z / 2, z, z, z * r); g.fill(); };
  function grid(p: Peer, c: Card, dt: number) {
    const off = p.on ? 1 : .4, lone = p.seed && s.onlySeed > 0; if (c.wave < 3) c.wave += dt * 1.5;
    for (let i = 0; i < PIECES; i++) {
      const q = cell(c, i), has = p.has[i], pop = c.pop[i]; if (pop > 0) c.pop[i] = Math.max(0, pop - dt * 2.4); const wave = Math.max(0, 1 - Math.abs(c.wave * 20 - (i % COLS + Math.floor(i / COLS))) / 2.5), up = 1 + .55 * pop * pop + .3 * wave, gone = !s.copies[i];
      if (!has) { if (gone) { g.globalAlpha = (p.you ? .95 : .5) * off; g.strokeStyle = RED; g.lineWidth = p.you ? 2 : 1; g.beginPath(); g.roundRect(q.x - q.s / 2 + 1, q.y - q.s / 2 + 1, q.s - 2, q.s - 2, q.s * .26); g.stroke(); } else sq(q.x, q.y, q.s, '#fff', .07 * off); }
      else sq(q.x, q.y, q.s * up, p.you || has === 2 ? LEMON : '#fff', off * (p.you || has === 2 ? .96 : p.seed ? (lone && s.copies[i] > 1 ? .3 : .92) : .55 + .45 * pop));
      if (i === aimed) { g.globalAlpha = 1; g.strokeStyle = '#fff'; g.lineWidth = 2; g.beginPath(); g.roundRect(q.x - q.s / 2 - 2, q.y - q.s / 2 - 2, q.s + 4, q.s + 4, q.s * .3 + 2); g.stroke(); }
    }
  }
  function fly(x: Trip) {
    const a = cell(of(x.from), x.i), b = cell(of(x.to), x.i), u = clamp((T - x.t0) / x.dur), far = Math.hypot(b.x - a.x, b.y - a.y), side = x.i % 2 ? 1 : -1, mx = (a.x + b.x) / 2 - (b.y - a.y) * .16 * side, my = (a.y + b.y) / 2 + (b.x - a.x) * .16 * side - far * .05, lemon = x.from.you || x.to.you;
    const on = (q: number) => { const r = 1 - q; return [r * r * a.x + 2 * r * q * mx + q * q * b.x, r * r * a.y + 2 * r * q * my + q * q * b.y] as const; }, e = soft(u), big = Math.max(11, lerp(a.s, b.s, e)) * (1 + .18 * Math.sin(Math.PI * u)), colour = x.bad ? RED : lemon ? LEMON : '#d5d6db';
    g.globalAlpha = (lemon ? .2 : .1) * Math.min(1, u * 6, (1 - u) * 6); g.strokeStyle = colour; g.lineWidth = 1.5; g.beginPath(); g.moveTo(a.x, a.y); g.quadraticCurveTo(mx, my, b.x, b.y); g.stroke();
    for (let k = 4; k > 0; k--) { const [px, py] = on(soft(clamp(u - k * .035))); sq(px, py, big * (1 - k * .13), colour, .2 - k * .035); } const [px, py] = on(e); sq(px, py, lerp(a.s, big, clamp(u * 7)), colour, 1);
  }
  function draw(dt: number) {
    g.clearRect(0, 0, W, H); for (const [k, c] of cards) { const p = at(k); if (!p) continue; if (!c.held) c.slide.step(dt); if (k) c.e.style.transform = Math.abs(c.slide.x) > .05 ? `translateX(${c.slide.x.toFixed(2)}px)` : ''; grid(p, c, dt); }
    if (!still.matches) s.trips.forEach(fly);
    for (const p of [...shards]) { p.t += dt; if (p.t > .9) { shards.splice(shards.indexOf(p), 1); continue; } g.save(); g.translate(p.x + p.vx * p.t, p.y + p.vy * p.t + 520 * p.t * p.t); g.rotate(p.r * p.t); sq(0, 0, p.s, RED, 1 - p.t / .9); g.restore(); } g.globalAlpha = 1;
    const a = W2 / PIECES, n = Math.max(6, s.peers.length); c2.clearRect(0, 0, W2, H2); bars.forEach((b, i) => { const v = b.step(dt), h = Math.max(3, v / n * H2), lone = s.copies[i] === 1 && s.seed.on; c2.fillStyle = !s.copies[i] ? RED : i === aimed ? '#fff' : lone ? '#ffbd59' : '#8e8f97'; c2.beginPath(); c2.roundRect(i * a + a * .14, H2 - h, a * .72, h, a * .25); c2.fill(); });
  }

  const d = demoNow(root, () => ({ auto() {}, rest: 1e9,
    frame(dt) { if (running && !s.end && !still.matches) { T += dt / pace; ticks(Math.floor(T)); } if (!mine && !still.matches) lead(dt); hand.step(dt); draw(dt); },
  }));
  /* ---- what it shows by itself: the seed goes too early, it comes back, and when every piece has a second home it goes again ---- */
  const tap = (then: () => void) => { const c = of(s.seed), b = inside(c.e, stage); hand.at ??= [W * .62, H * .9]; hand.show(true); hand.to(b.x + b.w * .62, b.y + b.h * .62, .8); d!.later(.95, () => { if (mine) return; hand.tap(); then(); d!.later(.9, () => hand.show(false)); }); };
  function lead(dt: number) {
    rest -= dt; if (rest > 0) return;
    if (act_ === 0) { act_ = 1; rest = 1.1; }
    else if (act_ === 1) { act_ = 2; rest = 4.6; tap(() => turn(s.seed, false)); }
    else if (act_ === 2) { act_ = 3; rest = 2.4; tap(() => turn(s.seed, true)); }
    else if (act_ === 3) { if (!s.onlySeed) { act_ = 4; rest = 1.2; } }
    else if (act_ === 4) { act_ = 5; rest = 2; tap(() => turn(s.seed, false)); }
    else if (act_ === 5) { if (s.end) { act_ = 6; rest = 5.5; } }
    else { s = begun(); s.order = order; s.you.slots = give; T = s.t; for (const c of cards.values()) c.wave = 0; weight = until = 0; show(); act_ = 1; rest = .9; }
  }
  fit(); new ResizeObserver(() => { fit(); draw(0); }).observe(stage); document.fonts.ready.then(fit); if (still.matches) { running = false; pace = PACE.slow; } bars.forEach((b, i) => b.set(s.copies[i])); setGive(2); setPace('slow'); pace = still.matches ? pace : SHOW; show(); draw(0);
}
