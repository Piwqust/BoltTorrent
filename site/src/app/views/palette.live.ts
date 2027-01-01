// The commands of a window that answers (views/palette.rs). What is typed is looked for as the program looks for it: every word has to be in the name of a line or in what it is also known by, from the start of a word, in either language, in the keys of
// the other layout, and with one wrong letter if nothing else is found (text_match.rs, palette/rank.rs, answers.rs). Only what this window can do is in it. The settings are the rows of the pages that are drawn, read out of them.
import { cx, each, esc, ic, when } from '../kit';
import { speed, type Torrent } from '../demo';
import { bar, type House, type Order } from '../doors';
import { get } from '../lazy';

const russian = document.documentElement.lang === 'ru', L = (en: string, ru: string) => (russian ? ru : en);
interface Line { icon: string; t: string; /** What it is also known by */ words: string; /** What it is about, beside its name */ of?: string; keys?: string; does: Order; cls?: string }
type Group = [name: string, lines: Line[]];
const command = (icon: string, en: string, ru: string, words: string, keys: string, does: Order): Line => ({ icon, t: L(en, ru), words: `${words} ${L(ru, en)}`, keys, does });
/** Those of the window (palette/commands.rs) */
const ADD = command('plus', 'Add torrent or link…', 'Добавить торрент или ссылку…', 'add torrent magnet open file links several paste скачать файл магнет magnet несколько вставить', 'Ctrl+O', { view: 'gate' });
const FIND = command('telescope', 'Find torrents…', 'Найти торрент…', 'search for torrents tracker indexer plugin поиск торрентов трекер плагин индексатор', 'Ctrl+K', { view: 'search' });
const PAUSE = command('pause', 'Pause all', 'Приостановить все', 'pause stop all пауза поставить на паузу всё остановить', 'Ctrl+Alt+P', { act: 'all' }), RESUME = command('play', 'Resume all', 'Продолжить все', 'resume start all продолжить возобновить запустить всё', 'Ctrl+Alt+R', { act: 'resume' });
const SETUP = command('settings', 'Open Settings', 'Открыть настройки', 'settings preferences options настройки параметры', 'Ctrl+,', { view: 'appearance' });
const always: Line[] = [
  command('chart-column', 'Open Stats', 'Открыть: Статистика', 'stats statistics traffic статистика трафик', 'Ctrl+2', { view: 'stats' }), ADD,
  command('file-plus', 'Share a folder or file…', 'Поделиться папкой или файлом…', 'share send friend create make new torrent поделиться отправить другу раздать создать сделать торрент', 'Ctrl+Shift+N', { view: 'create' }),
  command('sun-moon', 'Cycle theme (System / Dark / Light)', 'Сменить тему (Система / Тёмная / Светлая)', 'theme dark light system тема тёмная светлая', 'Ctrl+Shift+T', { theme: true }),
  command('table-2', 'Switch list to Table view', 'Переключить список в таблицу', 'view rows table list вид таблица строки карточки', '', { view: 'table' }), FIND,
  command('rss', 'Open RSS feeds & auto-rules', 'Открыть RSS-ленты и правила', 'rss feed auto rule лента', 'Ctrl+R', { view: 'rss' }),
  command('satellite-dish', 'Remote qBittorrent: a server, NAS or seedbox…', 'Удалённый qBittorrent: сервер, NAS или сидбокс…', 'remote qbittorrent server nas seedbox web ui connect удалённый сервер сидбокс подключиться', '', { view: 'remote' }), SETUP, PAUSE, RESUME,
];
/** Those for the torrent that is picked, as it stands now (palette/chosen.rs) */
const chosen = (t: Torrent): Line[] => [t.state === 'paused' || t.state === 'done' ? command('play', 'Resume', 'Продолжить', 'resume start continue продолжить возобновить запустить старт', 'Space', { act: 'pause' }) : command('pause', 'Pause', 'Пауза', 'pause stop пауза остановить приостановить стоп', 'Space', { act: 'pause' }), command('trash', 'Remove…', 'Убрать…', 'remove delete убрать удалить стереть', 'Del', { act: 'remove' })];
const states: Record<Torrent['state'], string> = { down: 'downloading', queued: 'queued', paused: 'paused', up: 'seeding', done: 'limit reached' };
const torrent = (t: Torrent): Line => ({ icon: t.kind, t: t.name, words: '', of: `${t.size} · ${t.down ? `↓ ${speed(t.down)}` : t.up ? `↑ ${speed(t.up)}` : states[t.state]}`, does: { pick: t.id }, cls: 'pa-torrent' });

/* ---- how well a text answers a word ---- */
const fold = (s: string) => s.toLowerCase().replace(/ё/g, 'е').replace(/[\u00a0\u202f]/g, ' '), split = (s: string): string[] => fold(s).match(/[\p{L}\p{N}]+/gu) ?? [], alike = (a: string, b: string) => { let n = 0; while (n < a.length && a[n] === b[n]) n++; return n; };
const LITTLE = new Set('как где что мне мой моя мои свой бы и а в во на с со по к ко о от до из за для при под про или у сам сама сами само нужно надо можно хочу чтобы чтоб когда после потом пока перед если чем уже это так почему зачем слишком очень был была было были how where what do does can is it the a an my i to of in at for with from when and or after before while if then are be this that so too very why me until once want need'.split(' '));
/** Two forms of one word: what follows the part they share is no longer than an ending */
const stem = (a: string, b: string) => { const n = alike(a, b); return a.length === 4 && b.length === 4 ? n === 3 : n >= 4 && a.length - n <= 4 && b.length - n <= 4 && n * 10 >= Math.min(a.length, b.length) * 6; };
/** One letter is wrong, missing or too many, or two neighbours have changed places. The first letter is seldom the wrong one */
const off = (a: string, b: string) => { if (Math.abs(a.length - b.length) > 1) return false; const n = alike(a, b); if (!n || (n === a.length && n === b.length)) return false; const x = a.slice(n), y = b.slice(n); return a.length < b.length ? x === y.slice(1) : a.length > b.length ? x.slice(1) === y : x.slice(1) === y.slice(1) || (x[0] === y[1] && x[1] === y[0] && x.slice(2) === y.slice(2)); };
const typo = (word: string, q: string) => { const n = q.length; if (n < 4 || word.length + 1 < n) return false; return (n >= 5 && word.length > n + 1 ? [n - 1, n, n + 1] : [word.length]).some((l) => off(word.slice(0, l), q)); };
/** 4: the word itself, 3: the start of one, 2: another ending, 1: a wrong letter. first: it is at the start of the text */
function fit(text: string, q: string, typos: boolean): [how: number, first: boolean] | undefined {
  const t = fold(text), words = split(text), starts = /^[\p{L}\p{N}]/u.test(q) ? [...t.matchAll(/(^|[^\p{L}\p{N}])[\p{L}\p{N}]/gu)].map((m) => m.index + m[1].length).find((i) => t.startsWith(q, i)) ?? -1 : t.indexOf(q);
  if (starts >= 0) { const itself = words.indexOf(q); return !/^[\p{L}\p{N}]/u.test(t.slice(starts + q.length)) ? [4, !starts] : itself >= 0 ? [4, !itself] : [3, !starts]; }
  if (!/^\p{L}+$/u.test(q)) return; const near = words.filter((w) => w[0] === q[0]), s = near.find((w) => stem(w, q)) ?? '', e = !s && typos ? near.find((w) => typo(w, q)) ?? '' : ''; return s ? [2, s === words[0]] : e ? [1, e === words[0]] : undefined;
}
const KEYS = ["qwertyuiop[]asdfghjkl;'zxcvbnm,.`", 'йцукенгшщзхъфывапролджэячсмитьбюё'];
/** What was typed, in one way of reading it: as it stands, as the same keys of the other layout, and both with one wrong letter. The first one that anything answers is the right one */
interface Typed { words: string[]; typos: boolean }
const readings = (q: string): Typed[] => { const s = q.trim().toLowerCase(), latin = /[a-z]/.test(s), other = latin !== /[а-яё]/.test(s) ? [...s].map((c) => KEYS[latin ? 1 : 0][KEYS[latin ? 0 : 1].indexOf(c)] ?? c).join('') : '', all = [s, other].filter(Boolean).map((x) => fold(x).split(/\s+/)); return [false, true].flatMap((typos) => all.map((words) => ({ words, typos }))); };
const word = (q: string, typos: boolean, title: string, known: string) => { const a = fit(title, q, typos), b = fit(known, q, typos), n = Math.max(a ? [0, 45, 70, 90, 100][a[0]] + (a[1] ? 5 : 0) : 0, b ? [0, 20, 40, 52, 60][b[0]] : 0); return n || undefined; };
const mean = (all: (number | undefined)[]) => (all.length && all.every((v) => v !== undefined) ? all.reduce((a: number, v) => a + v!, 0) / all.length : undefined);
/** Every word has to be there; called just so, it comes before the others */
const score = ({ words, typos }: Typed, title: string, known = '') => { const m = mean(words.map((q) => word(q, typos, title, known))); return m === undefined ? undefined : m + (words.join(' ') === fold(title) ? 20 : 0); }, loud = (words: string[]) => { const l = words.filter((w) => !LITTLE.has(w)); return l.length ? l : words; };
/** The same for a command, which does without the little words */
const rank = (q: Typed, l: Line) => score(q, l.t, l.words) ?? ((m) => (m === undefined ? undefined : m - 5))(mean(loud(q.words).map((w) => word(w, q.typos, l.t, l.words))));
/** How many of several words are in it, and how well: when nothing holds them all, what holds the most of them answers */
const part = ({ words, typos }: Typed, l: Line): [n: number, how: number] | undefined => { const all = loud(words), p = all.flatMap((w) => word(w, typos, l.t, l.words) ?? []); return p.length && all.length > 1 ? [p.length, p.reduce((a, v) => a + v, 0) / p.length - 20] : undefined; };

/** The rows of Settings that are drawn, and the pages they stand on, in the language of the page. They are fetched when somebody begins to type */
interface Found { page: Line; label: string; rows: Line[] }
let pages: Found[] = [], asked: Promise<void> | undefined;
const settings = () => (asked ??= Promise.all(['appearance', 'downloads', 'access', 'shortcuts'].map(async (view): Promise<Found> => {
  const of = (await get(view)).querySelector('.sg-pane')!, label = of.querySelector('.sg-head b')!.textContent!, icon = /[if]-([\w-]+)$/.exec(of.querySelector('.sg-head use')!.getAttribute('href')!)![1], place = `${L('Settings', 'Настройки')} → ${label}`;
  const line = (e: Element, t = e.querySelector('.t')!.textContent!): Line => ({ icon, t, words: (e as HTMLElement).dataset.words ?? '', of: place, does: { view, row: t } });
  return { label, page: { icon, t: place, words: '', does: { view } }, rows: view === 'shortcuts' ? [] : [...of.querySelectorAll('.sg-row, .sg-accent')].map((e) => (e.matches('.sg-accent') ? line(e, e.closest('.sg-group')!.querySelector('.sg-gh')!.textContent!) : line(e))) };
})).then((all) => { pages = all; }).catch(() => { asked = undefined; }));

type Scored = [score: number, line: Line]; const down = (a: Scored, b: Scored) => b[0] - a[0], most = (all: Scored[]) => Math.max(0, ...all.map((x) => x[0]));
function answers(q: string, house: House): Group[] {
  const on = house.picked(), all = [...always, ...chosen(on).map((l) => ({ ...l, of: on.name }))], names = house.all().map(torrent), live = (id = '') => +['down', 'up'].includes(house.all().find((t) => t.id === id)!.state), reads = readings(q);
  const find = (lines: Line[], how: (r: Typed, l: Line) => number | undefined, r: Typed) => lines.flatMap((l): Scored[] => { const s = how(r, l); return s === undefined ? [] : [[s, l]]; }), named = (r: Typed, l: Line) => score(r, l.t, l.words);
  let rows: Scored[] = [], commands: Scored[] = [], torrents: Scored[] = [];
  for (const r of reads) { rows = pages.flatMap((p) => find(p.rows, named, r)); if (rows.length) break; }
  for (const r of reads) {
    if (r.typos && rows.length) break; commands = find(all, rank, r); torrents = find(names, named, r);
    // a name is often glued of words: a part of it will do when nothing starts so
    if (!torrents.length && !r.typos) torrents = names.filter((l) => r.words.every((w) => w.length > 2 && l.t.toLowerCase().includes(w))).map((l): Scored => [30, l]);
    if (commands.length || torrents.length) break;
  }
  if (!commands.length && !torrents.length && !rows.length) for (const r of reads) {
    const some = (lines: Line[]) => lines.flatMap((l) => { const p = part(r, l); return p ? [{ n: p[0], s: [p[1], l] as Scored }] : []; }), a = some(all), b = some(names), n = Math.max(0, ...[...a, ...b].map((x) => x.n)); if (!n) continue;
    commands = a.filter((x) => x.n === n).map((x) => x.s); torrents = b.filter((x) => x.n === n).map((x) => x.s); break;
  }
  const best = (t: string) => { const s = reads.map((r) => score(r, t)).find((v) => v !== undefined); return Math.min(100, s ?? 50) - 12; };
  const held = rows.sort(down).slice(0, 5).map(([, l]): Scored => [best(l.t), l]), whole = pages.flatMap((p): Scored[] => { const s = reads.slice(0, reads.length / 2).map((r) => score(r, p.label)).find((v) => v !== undefined); return s === undefined ? [] : [[best(p.label), p.page]]; });
  const groups: [number, Group][] = [[most(commands), [L('Commands', 'Команды'), commands.sort(down).slice(0, 8).map((x) => x[1])]], [most(torrents), [L('Torrents', 'Раздачи'), torrents.sort((a, b) => down(a, b) || live(b[1].does.pick) - live(a[1].does.pick) || a[1].t.localeCompare(b[1].t)).slice(0, 6).map((x) => x[1])]], [most([...whole, ...held]), [L('Settings', 'Настройки'), [...whole, ...held].map((x) => x[1])]]];
  return groups.sort((a, b) => b[0] - a[0]).map((g) => g[1]).filter((g) => g[1].length);
}
/** What it opens with: what fits the torrent that is picked, and what is asked for most */
const likely = (house: House): Group[] => { const t = house.picked(), runs = house.all().some((x) => x.state === 'down' || x.state === 'up' || x.state === 'queued'); return [[t.name, chosen(t)], [L('Common', 'Главное'), [ADD, FIND, runs ? PAUSE : RESUME, SETUP]]]; };

let boxes = 0;
/** Puts a field where the drawn one has its words, and answers it. Returns what makes it new again */
export function commands(box: HTMLElement, house: House, run: (o: Order, keys: boolean) => void) {
  const ask = box.querySelector('.pa-ask > span')!, list = box.querySelector<HTMLElement>('.pa-list')!, field = document.createElement('input'), id = `pa-${++boxes}`; let lines: Line[] = [], at = 0;
  field.type = 'text'; field.placeholder = ask.textContent!; for (const [k, v] of Object.entries({ role: 'combobox', 'aria-label': ask.textContent!, 'aria-expanded': 'true', 'aria-autocomplete': 'list', 'aria-controls': id, autocomplete: 'off', spellcheck: 'false' })) field.setAttribute(k, v); ask.replaceWith(field); list.id = id; list.setAttribute('role', 'listbox');
  const thumb = document.createElement('i'); thumb.className = 'a-thumb'; list.after(thumb); const roll = bar(list, thumb), items = () => [...list.querySelectorAll<HTMLElement>('.pa-item')];
  /** One line is lit, by the keys or by the pointer: it goes from the one to the other at once */
  const light = (to: number, follow = true) => {
    const all = items(); at = to; all.forEach((e, i) => { const on = i === at, use = e.querySelector('use')!; if (e.classList.contains('pa-at') === on) return; e.classList.toggle('pa-at', on); e.setAttribute('aria-selected', String(on)); use.setAttribute('href', use.getAttribute('href')!.replace(/#[if]-/, on ? '#f-' : '#i-')); });
    const e = all[at]; if (!e) return field.removeAttribute('aria-activedescendant'); field.setAttribute('aria-activedescendant', e.id); if (lines[at].does.view) void get(lines[at].does.view!).catch(() => {});
    if (follow) list.scrollTop = at ? Math.min(Math.max(list.scrollTop, e.offsetTop + e.offsetHeight + 8 - list.clientHeight), e.offsetTop - 8) : 0;
  };
  const look = () => {
    const q = field.value.trim(), groups = q ? answers(q, house) : likely(house); lines = groups.flatMap((g) => g[1]); let n = 0;
    list.innerHTML = each(groups, ([name, of]) => `<span class="pa-group">${esc(name)}</span>${each(of, ({ icon, t, of, keys, cls }) => `<div ${cx('pa-item', cls)} id="${id}-${n++}" role="option" aria-selected="false">${ic(icon)}<span>${esc(t)}</span>${when(of && (q || cls), `<small class="pa-of">${esc(of ?? '')}</small>`)}${when(keys, `<small>${keys}</small>`)}</div>`)}`) || `<div class="pa-none">${ic('search', 20)}<span>${L('Nothing found', 'Ничего не нашлось')}</span></div>`; light(0); roll();
  };
  field.addEventListener('input', () => { look(); void settings().then(() => { if (field.value.trim() && box.isConnected) look(); }); });
  field.addEventListener('keydown', (e) => {
    if (e.isComposing) return; const n = lines.length, to = { ArrowDown: (at + 1) % n, ArrowUp: (at + n - 1) % n, PageDown: Math.min(at + 8, n - 1), PageUp: Math.max(0, at - 8) }[e.key];
    if (e.key !== 'Enter' && to === undefined) return; e.preventDefault(); e.stopPropagation(); if (!n) return; if (to !== undefined) light(to); else run(lines[at].does, true);
  });
  const of = (e: Event) => items().indexOf((e.target as Element).closest<HTMLElement>('.pa-item')!);
  // a list that goes by under a pointer that lies still picks nothing
  list.addEventListener('pointermove', (e) => { const i = of(e); if (i >= 0 && i !== at && (e.movementX || e.movementY)) light(i, false); }); list.addEventListener('click', (e) => { const i = of(e); if (i >= 0) run(lines[i].does, false); });
  look(); return () => { field.value = ''; look(); };
}
