// A window that answers: pick a torrent, pause it, filter, find, look at its files, its peers, its trackers. The queue keeps the program's rule:
// three downloads at once, and when one stops, the next in line starts. What opens another window of the program opens it (doors.ts). Nothing moves by itself, unless the window is asked to live: then a second passes in it each second (alive.ts).
import { Hand } from '../scripts/time';
import { still as rests } from '../scripts/util';
import { keep, mb, pass, size, type Own } from './alive';
import { classicPane, classicRow, catFilters, statusFilters, type Tab } from './classic';
import { born, halfHour, made, speed, torrents, upHour, type Torrent } from './demo';
import { doors, lay, type Act, type New } from './doors';
import { morph, morphList, parse } from './morph';
import { base } from '../i18n/base';
import { icons } from './kit';
import { filters, hero, row } from './tablo';
import { side, type Held } from './views/side';

const AT_ONCE = 3;
/** What a torrent does once it downloads: the demo has no such numbers for the two that stand still at first */
const run: Record<string, Partial<Torrent>> = {
  fedora: { line: '0 B of 2.4 GB · 18 min left · 12 peers', down: 2200, peers: 12, left: '18 min', swarm: [167, 19], avail: '7.02' },
  freesound: { line: '378 MB of 922 MB · 14 min left · 4 peers', down: 640, up: 12, peers: 4, left: '14 min', avail: '3.41' },
};
const place = (n: number) => `${n}${['st', 'nd', 'rd'][n - 1] ?? 'th'} in line`;
const still = { down: 0, up: 0, peers: 0 };
const minutes = (left: string) => { const [, h = '0', m = '0'] = /^(?:(\d+) h ?)?(?:(\d+) min)?$/.exec(left) ?? []; return +h * 60 + +m; };
/** When the slowest of the running downloads will be done, as the tile of the queue says it */
const last = (list: Torrent[]): [string, string] => { const m = Math.max(0, ...list.filter((t) => t.state === 'down').map((t) => minutes(t.left))); return m < 60 ? [String(m), 'min left'] : [`${Math.floor(m / 60)}:${String(m % 60).padStart(2, '0')}`, 'h left']; };
/** A figure that turns to what it has to say: where it is, what it said, what it says and since when, and what it will say next */
interface Dial { q: string; e: HTMLElement; was: string; to: string; at: number; next: string }
/** How much of its speed a new torrent has at each step, and how long a step is, in seconds */
const UP = [.1, .33, .55, .73, .87, .96, 1], STEP = .18;

export interface Way { onPick?: (id: string) => void; alive?: boolean; /** What it says in the language of the page */ say?: (t: string) => string | undefined }
export function start(box: HTMLElement, { onPick, alive = false, say = () => undefined }: Way = {}) {
  const app = box.matches('.app') ? box : box.querySelector<HTMLElement>('.app'); if (!app || app.dataset.on) return; app.dataset.on = '';
  const classic = app.classList.contains('classic'), $ = <E extends Element = HTMLElement>(q: string) => app.querySelector<E>(q);
  const rows = $(classic ? '.c-table' : '.a-list'), field = $<HTMLInputElement>('input'); if (!rows) return;
  let list: Torrent[] = torrents.map((t) => ({ ...t })), on = 'arch', filter = 'all', text = '', tab = 'General', laid = tab;
  /** What came since midnight and in this session, in megabytes, and the half hour of the large chart: it moves on by a column every 33 seconds */
  const day = { today: 18.7 * 1024, down: 9.8 * 1024, up: 6.2 * 1024, half: [...halfHour], moved: 0, peak: 8500, seconds: 0 };
  /** A new torrent gets up to its speed in a second, and whatever says that speed turns with it */
  let climb: { id: string; k: number } | undefined, dials: Dial[] = [], frame = 0;
  // The same torrent in another state
  const as = (t: Torrent, state: Torrent['state']): Torrent => {
    const was = born(t.id);
    if (state === 'paused') return { ...t, ...still, state, left: t.part === 1 ? '—' : '∞', line: t.part === 1 ? t.line.replace(/ · \d+ peers?$/, '') : t.part ? `${t.have} of ${t.size}` : `${t.size}, not started yet` };
    if (state === 'queued') return { ...t, ...still, state, left: '∞', line: t.part ? `${t.have} of ${t.size}` : `${t.size}, not started yet` };
    return keep(t, { ...was, ...(state === 'down' ? run[t.id] : {}), state });
  };
  const queue = () => {
    let free = AT_ONCE - list.filter((t) => t.state === 'down').length;
    list = list.map((t) => (t.state === 'queued' && free > 0 ? (free--, as(t, 'down')) : t));
    let n = 0; list = list.map((t) => (t.state === 'queued' ? { ...t, place: place(++n) } : t));
  };
  const is = () => (classic ? (statusFilters.find((f) => f[0] === filter)?.[4] ?? catFilters.find((f) => f[0] === filter)?.[3]) : filters.find((f) => f[0] === filter)?.[2]) ?? (() => true), fits = (t: Torrent) => is()(t) && t.name.toLowerCase().includes(text.trim().toLowerCase());
  /** The torrents as they are shown: the one that climbs has not got all of its speed yet */
  const shows = () => (climb ? list.map((t) => (t.id === climb!.id && t.state === 'down' ? { ...t, down: Math.max(100, Math.round((t.down * climb!.k) / 100) * 100) } : t)) : list);

  /** What a dial turns is not written over: the new state of a part gets it as it stands, and the dial is told where to go */
  const turned = (old: Element, next: Element) => { for (const d of dials) { const n = old.contains(d.e) && next.querySelector(d.q); if (n) { d.next = say(n.textContent!) ?? n.textContent!; n.replaceWith(d.e.cloneNode(true)); } } };
  /** wait: after how many ms another torrent is laid over the one in the details */
  const draw = (wait = 0) => {
    const was = document.activeElement as HTMLElement | null, key = was && app.contains(was) ? (['id', 'act', 'tab', 't'] as const).flatMap((k) => (was.dataset[k] ? [`[data-${k}="${was.dataset[k]}"]`] : []))[0] ?? '' : '';
    const all = shows(), see = all.filter(fits), now = all.find((t) => t.id === on)!, sum = (f: (t: Torrent) => number) => all.reduce((a, t) => a + f(t), 0), down = sum((t) => t.down) - (climb && !climb.k ? 100 : 0), up = sum((t) => t.up), peers = sum((t) => t.peers); day.peak = Math.max(day.peak, down);
    const lines = see.map((t) => { const html = classic ? classicRow(t, all.indexOf(t), t.id === on, true) : row(t, t.id === on, true); if (t.id !== climb?.id) return html; const next = parse(html)[0]; turned(rows, next); return next.outerHTML; }).join('') || `<div class="a-none">Nothing in the list matches</div>`;
    /** Another torrent in the details is another panel, and another tab another page in it: each is laid over the one before. The same one only says what is new */
    const panel = (q: string, html: string, page: string) => {
      const old = $(q)!, next = parse(html)[0] as HTMLElement, open = next.dataset.on ?? tab; if (old.dataset.of !== next.dataset.of) { dials = dials.filter((d) => !old.contains(d.e)); laid = open; return lay(old, next, { wait, ms: 240 }); }
      turned(old, next); const gone = [...old.children].filter((c) => c.matches('.was')); gone.forEach((c) => c.remove());
      if (laid !== open) { const a = old.querySelector<HTMLElement>(page)!, b = next.querySelector<HTMLElement>(page)!; b.replaceWith(a.cloneNode(true)); morph(old, next); lay(a, b, { ms: 200 }); laid = open; } else morph(old, next);
      old.append(...gone);
    };
    morphList(rows, lines, '.c-head, .a-th');
    if (classic) panel('.c-pane', classicPane(now, tab as Tab, true), ':scope > :nth-child(2)');
    else {
      panel('.a-details', side(now, tab), ':scope > .body');
      const [d, u] = speed(down).split(' '), [a, b] = speed(up).split(' ');
      const rest = all.filter((t) => t.state === 'down' || t.state === 'queued'), whole = rest.reduce((a, t) => a + mb(t.size), 0), k = 8500 / day.peak, tiles = $('.a-hero')!;
      const next = parse(hero({ down: d, unit: u, up: a, upUnit: b, seeding: all.filter((t) => t.state === 'up').length, waiting: all.filter((t) => t.state === 'queued').length, active: all.filter((t) => t.state === 'down').length, last: down / day.peak, left: last(all), part: whole ? rest.reduce((a, t) => a + mb(t.size) * t.part, 0) / whole : 1, today: (day.today / 1024).toFixed(1), peak: (day.peak / 1000).toFixed(1) }, { v: day.half.map((x) => x * k), up: [...upHour.slice(0, -1), Math.min(1, upHour[21] * up / 1304)], marks: [283, 317].map((x) => x - day.moved * 344 / 54) }))[0];
      turned(tiles, next); morph(tiles, next);
    }
    const sums: Record<string, string> = { down: speed(down), up: speed(Math.round(up)), peers: String(peers), active: String(all.filter((t) => t.state === 'down').length), session: `session ↓ ${size(day.down)} ↑ ${size(day.up)}` };
    app.querySelectorAll<HTMLElement>('[data-sum]').forEach((e) => { const v = sums[e.dataset.sum!], dial = dials.find((d) => d.e === e); if (v === undefined || e.dataset.said === v) return; e.dataset.said = v; if (dial) dial.next = say(v) ?? v; else e.textContent = v; });
    app.querySelectorAll<HTMLElement>('[data-filter]').forEach((b) => {
      const f = b.dataset.filter!, test = (classic ? [...statusFilters.map((x) => [x[0], x[4]] as const), ...catFilters.map((x) => [x[0], x[3]] as const)] : filters.map((x) => [x[0], x[2]] as const)).find((x) => x[0] === f)?.[1];
      b.classList.toggle('on', f === filter); b.setAttribute('aria-pressed', String(f === filter)); const n = b.querySelector('small'); if (n && test) n.textContent = String(list.filter(test).length);
    });
    if (classic) { const stopped = now.state === 'paused' || now.state === 'done'; app.querySelectorAll<HTMLButtonElement>('[data-act="start"], [data-act="stop"]').forEach((b) => { b.disabled = (b.dataset.act === 'start') !== stopped; b.classList.toggle('off', b.disabled); }); }
    tabs(); if (key) (app.querySelector<HTMLElement>(key + ':not(:disabled)') ?? app.querySelector<HTMLElement>('[data-act]:not(:disabled)'))?.focus({ preventScroll: true });
  };
  /** Up to its speed: in steps, so that everything that follows from it is right at each of them, and at each the figures turn digit by digit */
  const rise = (id: string, wait: number) => {
    const hand = new Hand(), from = performance.now() + wait, turn = classic ? ['[data-sum="down"]', `[data-id="${id}"] .dn`] : ['.speed .a-readout b', '.speed > .row > .s', `[data-id="${id}"] .v`, '.state > b + span', '.a-wide small']; let step = -1; cancelAnimationFrame(frame);
    const go = (now: number) => {
      const t = (now - from) / 1000, n = Math.min(UP.length - 1, Math.floor(t / STEP)), end = !app.isConnected || t > UP.length * STEP + .2;
      if (n > step && climb) { if (step < 0) { app.classList.add('climbs'); dials = turn.flatMap((q) => [...app.querySelectorAll<HTMLElement>(q)].filter((e) => !e.closest('.was, .a-layer')).map((e) => { e.classList.add('turns'); const s = e.textContent!; return { q: q.replace(/^\[data-id="[^"]+"\] /, ''), e, was: s, to: s, at: -1, next: s }; })); } climb.k = UP[step = n]; draw(); }
      for (const d of dials) { if (d.next !== d.to && t - d.at > .17) { d.was = d.to; d.to = d.next; d.at = t; } hand.odo(d.e, end ? [d.next] : [d.was, [d.at, d.to]], t, { d: .15, lag: .01 }); }
      if (!end) { frame = requestAnimationFrame(go); return; } dials.forEach((d) => d.e.classList.remove('turns')); app.classList.remove('climbs'); climb = undefined; dials = []; if (app.isConnected) draw();
    };
    frame = requestAnimationFrame(go);
  };
  // One stop of the Tab key for the whole list; arrows walk it
  const lines = () => [...rows.querySelectorAll<HTMLElement>('[data-id]')], tabs = () => { const all = lines(), here = all.find((r) => r.dataset.id === on) ?? all[0]; all.forEach((r) => (r.tabIndex = r === here ? 0 : -1)); };
  const pick = (id: string) => { on = id; draw(); onPick?.(id); };
  /** What would not be seen otherwise takes the filter off */
  const every = () => { filter = 'all'; text = ''; if (field) field.value = ''; };
  /** The lines from here on make room, or close up. They add to what still moves, so it can be done again at any moment */
  const shift = (from: number, by: number) => { if (!rests.matches) lines().slice(from).forEach((r, i) => r.animate({ transform: [`translateY(${by}px)`, 'translateY(0px)'] }, { duration: 260, delay: Math.min(i, 8) * 9, easing: 'cubic-bezier(.2,.9,.25,1.06)', fill: 'backwards', composite: 'add' })); };

  app.addEventListener('click', (e) => {
    const b = (e.target as Element).closest<HTMLElement>('button'); if (!b) return;
    if (b.dataset.id) return pick(b.dataset.id);
    if (b.dataset.tab) { tab = b.dataset.tab; return draw(); }
    if (b.dataset.t) { tab = b.dataset.t[0].toUpperCase() + b.dataset.t.slice(1); return draw(); }
    if (b.dataset.filter) { filter = b.dataset.filter; return draw(); }
    if (b.dataset.act) {
      const t = list.find((x) => x.id === on)!, stopped = t.state === 'paused' || t.state === 'done', next: Torrent['state'] = stopped ? (t.part === 1 ? 'up' : 'queued') : 'paused';
      list = list.map((x) => (x.id === on ? as(x, next) : x)); if (t.id === 'bunny' && next === 'up') list = list.map((x) => (x.id === on ? { ...x, line: 'downloaded · sent 1.7 GB · 1 peer', up: 96, peers: 1 } : x));
      queue(); draw();
    }
  });
  rows.addEventListener('keydown', (e) => {
    const step = { ArrowDown: 1, ArrowUp: -1, Home: -99, End: 99 }[e.key]; if (!step) return; e.preventDefault();
    const all = list.filter(fits), i = all.findIndex((t) => t.id === on), to = all[Math.max(0, Math.min(all.length - 1, i + step))]; if (to) { pick(to.id); app.querySelector<HTMLElement>(`[data-id="${to.id}"]`)?.focus({ preventScroll: true }); }
  });
  field?.addEventListener('input', () => { text = field.value; draw(); });
  field?.addEventListener('keydown', (e) => { if (e.key === 'Escape' && field.value) { e.stopPropagation(); field.value = text = ''; draw(); } });
  // The label stands on the whole field, so a press beside the words also reaches it
  field?.parentElement?.addEventListener('click', () => field.focus({ preventScroll: true }));
  tabs();
  /** A new one comes in on top: the others make room first, then it is there, and after that its speed and its details */
  const add = ({ name, size: much, files }: New, lands = 0) => {
    const of: Partial<Own> & Held = { got: 0, gave: 0, pace: [9600, 0], since: 0, list: files }, t: Torrent = Object.assign(made(name, much, mb(much)), of, { past: [[], 'Nothing received in the last half hour'] }, files && files.length > 1 ? { files: files.length, file: undefined } : {});
    if (!fits(t)) every();
    list = [t, ...list]; on = t.id; climb = rests.matches ? undefined : { id: t.id, k: 0 }; draw(lands || 140); const line = lines()[0]; if (!line || rests.matches) return line;
    shift(1, -line.offsetHeight); if (!lands) line.animate({ clipPath: ['inset(0 0 100% 0)', 'inset(0 0 0 0)'] }, { duration: 200, delay: 120, easing: 'ease-out', fill: 'backwards' }); rise(t.id, lands || 200); return line;
  };
  const turn = (t: Torrent, what: Act): Torrent => { const stands = t.state === 'paused' || t.state === 'done', goes = t.part === 1 ? 'up' : 'queued'; return what === 'all' ? (t.state === 'done' ? t : as(t, 'paused')) : what === 'resume' ? (t.state === 'paused' ? as(t, goes) : t) : t.id === on ? as(t, stands ? goes : 'paused') : t; };
  doors(app, { add, all: () => list, picked: () => list.find((t) => t.id === on)!, pick(id) { if (!list.filter(fits).some((t) => t.id === id)) every(); pick(id); }, act(what) {
    if (what === 'remove') { if (list.length < 2) return; const at = list.filter(fits).findIndex((t) => t.id === on), i = list.findIndex((t) => t.id === on), high = lines()[0]?.offsetHeight ?? 0; list = list.filter((t) => t.id !== on); on = list[Math.min(i, list.length - 1)].id; queue(); draw(); if (at >= 0) shift(at, high); return; }
    list = list.map((t) => turn(t, what)); if (what !== 'all') queue(); draw();
  } });
  if (!alive) return;
  app.classList.add('alive');
  const second = () => {
    const was = list, n = ++day.seconds; list = list.map((t) => pass(t, n)); if (list.some((t, i) => t.state !== was[i].state)) queue();
    const down = list.reduce((a, t) => a + t.down, 0), up = list.reduce((a, t) => a + t.up, 0); day.today += down / 1000; day.down += down / 1000; day.up += up / 1000;
    if (n % 33 === 0) { day.half = [...day.half.slice(1), 1]; day.half[52] = down / 8500; day.moved++; }
    draw();
  };
  return second;
}
/** Takes the icons into the page: one that is drawn again from the file would blink */
let taken: Promise<void> | undefined;
export const takeIcons = () => (taken ??= fetch(`${base}/window/icons.svg`).then((r) => r.text()).then((t) => {
  const box = document.createElement('div'); box.hidden = true; box.innerHTML = t.slice(t.indexOf('<svg')); document.body.append(box); const from = icons.at; icons.at = '';
  document.querySelectorAll(`use[href^="${from}#"]`).forEach((u) => u.setAttribute('href', u.getAttribute('href')!.slice(from.length)));
}).catch(() => { taken = undefined; }));
/** Answers with what lets a second pass, one for each window, where they were asked to live */
export async function wake(root: ParentNode = document, way: Way = {}) {
  const russian = document.documentElement.lang === 'ru' ? await import('./russian') : undefined;
  return [...root.querySelectorAll<HTMLElement>('.app.live')].map((a) => { russian?.keep(a); const second = start(a, { ...way, say: russian?.say }); void takeIcons(); return second; });
}
