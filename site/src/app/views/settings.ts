// Settings over the window (views/settings/): the list of sections, the head of the open one, its page and what is on it. In a window that answers, settings.live.ts gives the page Appearance to the visitor.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { accents, forWords } from '../../data/accents';
import { cx, each, ic, meter, name, titleBar, when } from '../kit';
import { torrents } from '../demo';
import { details, frame, list } from '../tablo';
import { wordmark } from '../../data/letters';

const sections: [string, [string, string][]][] = [
  ['App', [['toggle-right', 'General'], ['palette', 'Appearance'], ['layout-dashboard', 'Layout'], ['bell', 'Notifications']]],
  ['Transfers', [['download', 'Downloads'], ['gauge', 'Speed'], ['arrow-up-down', 'Queue and seeding']]],
  ['Internet', [['network', 'Network'], ['spy', 'Privacy'], ['monitor-smartphone', 'Remote access']]],
  ['More', [['telescope', 'Search'], ['rss', 'RSS'], ['wrench', 'Advanced']]],
];
/** The sections that have a page here: a window that answers opens them (doors.ts) */
const drawn: Record<string, string> = { Appearance: 'appearance', Downloads: 'downloads', 'Remote access': 'access', Shortcuts: 'shortcuts' };
interface Page { icon: string; t: string; sub: string; body: string; parts?: string[]; aside?: string; thumb: number }
const settings = ({ icon, t, sub, body, parts = [], aside, thumb }: Page) => {
  const item = ([i, label]: [string, string]) => `<span ${cx('sg-item', label === t && 'sg-on')}${when(drawn[label], ` data-page="${drawn[label]}"`)}>${ic(i, 16, label === t)}<span>${label}</span></span>`;
  return `${frame(list(), details(torrents[0]), titleBar({ gear: true }))}<div class="sg-over"><div class="sg-card"><div class="sg-nav"><div class="sg-top"><span class="sg-h">Settings</span>
<span class="sg-find">${ic('search')}Find a setting</span><span class="sg-item changed">${ic('user-pen')}<span>Changed by you</span><b>24</b></span></div>
<div class="sg-list">${each(sections, ([g, of]) => `<span class="sg-caps">${g.toUpperCase()}</span>${each(of, item)}`)}</div><div class="sg-foot">${item(['keyboard', 'Shortcuts'])}</div></div>
<div class="sg-pane"><div class="sg-head"><i>${ic(icon, 20)}</i><span><b>${t}</b><span>${sub}</span></span><i class="x">${ic('close')}</i></div>
<div ${cx('sg-body', aside && 'wide')}><div class="sg-page">${body}</div><div class="sg-aside">${aside ?? `<span class="sg-toc">On this page</span><div class="sg-parts">${each(parts, (p, i) => `<span ${cx(!i && 'sg-on')}>${p}</span>`)}</div>`}</div><i class="sg-thumb" style="height:${thumb}px"></i></div></div></div></div>`;
};

/** A group of a page: its heading over one card of rows */
const group = (icon: string, t: string, about: string, rows: string[]) => `<div class="sg-group"><span class="sg-gh">${ic(icon)}${t}</span>${when(about, `<span class="sg-about">${about}</span>`)}<div class="sg-rows">${rows.join('')}</div></div>`;
/** A row: `sub` hangs on the switch above it, `off` when that switch is off; `low` puts its choice below where the words are long; `changed` has the dot, `help` the question mark */
interface Row { t: string; s?: string; c?: string; lead?: string; under?: string; sub?: boolean; off?: boolean; slim?: boolean; narrow?: boolean; low?: boolean; changed?: boolean; help?: boolean; /** What it is also found by (the commands) */ words?: string }
const row = (r: Row) => `<div${when(r.words, ` data-words="${r.words}"`)} ${cx('sg-row', r.sub && 'sub', r.off && 'off', r.slim && 'slim', r.narrow && 'narrow', r.low && 'sg-low')}>${when(r.lead, r.lead ?? '')}<span class="tx"><span class="t">${r.t}${when(r.changed, '<i></i>')}${when(r.help, ic('circle-question-mark'))}</span>${when(r.s, `<span class="s">${r.s}</span>`)}${when(r.under, r.under ?? '')}</span>${when(r.c, `<span class="c">${r.c}</span>`)}</div>`;
const sw = (on: boolean) => `<i ${cx('sg-switch', on && 'sg-on')}></i>`;
const button = (t: string, icon = '') => `<span class="sg-btn">${when(icon, ic(icon))}${t}</span>`;
const box = (t: string, { w = 156, unit = '', ph = false } = {}) => `<span ${cx('sg-box', ph && 'ph')} style="width:${w}px"><span>${t}</span>${when(unit, `<small>${unit}</small>`)}</span>`;
const folder = (path: string) => `<span class="sg-path"><span ${cx(!path && 'none')}>${ic('folder')}${path || 'Not chosen'}</span>${button('Choose folder…')}</span>`;

const segs = (names: string[], on: string) => `<span class="sg-seg">${each(names, (t) => `<span ${cx(t === on && 'sg-on')}>${t}</span>`)}</span>`;
const note = (t: string) => `<span class="sg-note">${ic('info')}<span>${t}</span></span>`;
export const access = () => settings({
  icon: 'monitor-smartphone', t: 'Remote access', sub: 'Control BoltTorrent from a phone, a browser or other programs', thumb: 144,
  parts: ['Web UI', 'Sign-in', 'Security', 'Programs on this computer', 'Dynamic DNS', 'qBittorrent on another<br />computer'],
  body: group('globe', 'Web UI', 'Control BoltTorrent from a browser, a phone or programs made for qBittorrent: VueTorrent, Sonarr, Radarr', [
    row({ t: 'Turn on the Web UI', s: "The same page and WebAPI as qBittorrent's", changed: true, help: true, c: sw(true) }),
    row({ t: 'Status', s: 'Running. On this computer: http://127.0.0.1:8080/', c: button('Open Web UI', 'external-link'), under: note('From a phone on the same network: http://192.168.1.20:8080/') + `<span class="sg-copy">${button('Copy the address', 'copy')}</span>` + note("The password goes without encryption. That is fine at home, but don't open this port to the internet without HTTPS.") }),
    row({ t: 'Who can connect', s: 'A phone needs “Any device”. One address: only over that network.', c: `<span class="sg-pick">Any device${ic('chevron-down', 12)}</span>`, narrow: true }),
    row({ t: 'Web UI port', s: 'From 1024 to 65535. qBittorrent usually has 8080', c: box('8080') }),
    row({ t: 'Use HTTPS', s: "A certificate and its key in PEM files (for example from Let's Encrypt)", help: true, c: sw(false) }),
    row({ t: 'Certificate', s: 'Path to the .pem or .crt file', sub: true, off: true, c: box('C:\\certs\\fullchain.pem', { w: 334.4, ph: true }) }),
    row({ t: 'Key', s: 'Path to the private key file', sub: true, off: true, c: box('C:\\certs\\privkey.pem', { w: 334.4, ph: true }) }),
  ]),
});

export const downloads = () => settings({
  icon: 'download', t: 'Downloads', sub: 'Save folders, disk space, adding, categories, watch folders', thumb: 122,
  parts: ['Folders and disk space', 'After downloading', 'When adding', 'Categories', 'Watched folders', 'Layout and skipped files', 'While downloading', 'Copies and checks', 'Removing', 'Torrent management'],
  body: group('hard-drive', 'Folders and disk space', 'Where downloads are kept and what happens when the disk fills up', [
    row({ t: 'Download folder', s: 'New downloads are saved here unless their category has a folder of its own', c: folder('D:\\Downloads') }),
    row({ t: 'Remember folder', s: 'A new torrent is offered the folder you chose last time. Off: the download folder.', c: sw(true) }),
    row({ t: 'Move finished downloads to', s: 'Off: files stay where they were downloaded', c: folder('') }),
    row({ t: 'Low disk space guard', s: 'Pauses downloads when their drive has less free space than the minimum', c: sw(true) }),
    row({ t: 'Minimum free space', s: 'Downloads resume by themselves once 1 GB more than the minimum is free', sub: true, c: box('2', { unit: 'GB' }) }),
  ]) + group('power', 'After downloading', 'What the computer and BoltTorrent do once the whole queue is downloaded', [
    row({ t: 'When downloads finish', s: 'Works once, then goes back to “Do nothing”. You get a minute to cancel. Downloads you paused yourself are not waited for.', c: segs(['Do nothing', 'Sleep', 'Shut down', 'Quit BoltTorrent'], 'Do nothing'), low: true }),
  ]) + group('square-plus', 'When adding', '', []),
});

/** Keys as caps: "Ctrl+O / Ctrl+N" is two chords */
const chord = (keys: string) => `<span class="sg-keys">${keys.split(' / ').map((alt) => alt.split('+').map((k) => `<kbd>${k}</kbd>`).join('<i>+</i>')).join('<b>/</b>')}</span>`;
const keys = (rows: [string, string][]) => rows.map(([k, t]) => row({ t, slim: true, c: chord(k) }));
export const shortcuts = () => settings({
  icon: 'keyboard', t: 'Shortcuts', sub: 'Keyboard shortcuts across navigation, queue, and speed chart', thumb: 204,
  parts: ['Windows and search', 'Adding', 'The list', 'Torrents', 'Download queue', 'View and speed chart'],
  body: group('app-window', 'Windows and search', '', keys([['Ctrl+P', 'Command palette'], ['Ctrl+1 / 2', 'Tabs of the window, in their order'], ['Ctrl+F', 'Filter the list'], ['Ctrl+K', 'Find torrents'], ['Ctrl+R', 'RSS feeds and rules'],
    ['Ctrl+L', 'Technical log'], ['Ctrl+Shift+E', 'Event log'], ['Ctrl+,', 'Settings'], ['Ctrl+Shift+M', 'Mini window'], ['Ctrl+Alt+L', 'Lock the window'], ['F1 / ?', 'The shortcuts that work here'], ['Esc', 'Close a panel or a dialog']]))
    + group('square-plus', 'Adding', '', keys([['Ctrl+O / Ctrl+N', 'Add a torrent or a link'], ['Ctrl+V', 'Paste a magnet or http link'], ['Ctrl+Shift+O', 'Add several links'], ['Ctrl+Shift+N', 'Create a .torrent']])),
});

/* ---- Appearance ---- */
/** The themes as the program has them: they are read out of it while the page is built (theme/presets.rs), and if it calls something otherwise one day, the build stops and says so */
const source = readFileSync(path.resolve('..', 'crates/bolttorrent_desktop/src/theme/presets.rs'), 'utf8');
type Tokens = Record<string, string>;
const colour = (v: string) => `#${v.slice(2).replace(/ff$/, '')}`, shadow = (tight: string, v: string) => { const [c, y, blur] = v.replace(/[()\s]/g, '').split(','); return `${tight}, 0 ${parseFloat(y)}px ${parseFloat(blur)}px ${colour(c)}`; };
const tokens = new Map([...source.matchAll(/const (\w+): Tokens = Tokens \{([^}]*)\}/g)].map(([, id, body]) => [id, Object.fromEntries([...body.matchAll(/^ {4}(\w+): (0x\w{8}|\([^)]*\)),$/gm)].map((m) => [m[1], m[2]])) as Tokens]));
interface Theme { name: string; classic: boolean; dark: boolean; css: string }
const presets: Theme[] = [...source.matchAll(/key: "([\w-]+)",\s+look: Look::(\w+),\s+dark: (\w+),\s+name: \("([^"]+)", "[^"]+"\),\s+tokens: (\w+),/g)].map(([, , look, side, name, id]) => {
  const t = tokens.get(id)!, classic = look === 'Classic', dark = side === 'true', c = (k: string) => { if (!t?.[k]) throw new Error(`theme/presets.rs has no ${k} of ${id} any more: look at app/views/settings.ts`); return colour(t[k]); };
  // the accent of Tablo is its green; Classic paints what comes in with its blue (theme/palette.rs, accent)
  const [k, ink] = classic ? ['blue', 'blue_ink'] : ['green', 'green_ink'], plain = ['bg', 'bg_2', 'raise', 'raise_2', 'raise_3', 'line', 'line_2', 'text', 'text_2', 'text_3', 'faint', 'green', 'blue', 'blue_ink', 'red', 'amber', 'gray', 'surface', 'menu', 'smoke', 'sel', 'hov', 'card'];
  const all: [string, string][] = [...plain.map((n): [string, string] => [n.replace('_', '-'), c(n)]), ['card-2', c('card2')], ['miss', c('piece_miss')], ['k', c(k)], ['k-ink', c(ink)], ['select', c(k)], ['blue-text', forWords(c('blue'), c('text'), ['bg', 'bg_2', 'surface', 'menu', 'card'].map(c))],
    ['shadow', shadow(`0 2px 8px ${dark ? '#00000055' : '#0f17201a'}`, t.shadow)], ['shadow-sm', shadow(`0 1px 3px ${dark ? '#00000044' : '#0f172012'}`, t.shadow_sm)], ['seg-on', dark ? '#ffffff1c' : '#fff']];
  return { name: name === 'High contrast' ? 'Contrast' : name, classic, dark, css: all.map(([n, v]) => `--${n}:${v}`).join(';') };
});
if (presets.length !== 16) throw new Error(`theme/presets.rs has ${presets.length} themes: look at app/views/settings.ts`);
const badge = `<i class="sg-badge">${ic('check', 12)}</i>`;
/** A theme on its tile, in its own colours: a window that answers takes them from here */
const tile = ({ name, dark, css }: Theme, i: number) => `<span ${cx('sg-theme', !i && 'sg-on')} data-theme-of="${dark ? 'dark' : 'light'}"><span class="pic" style="${css}"><span class="in"><i></i><i></i><i><b></b></i></span><b>Aa</b><span class="dots"><i></i><i></i><i></i><i></i></span></span><span class="n"><span>${name}</span>${when(!i, badge)}</span></span>`;
const tiles = (classic: boolean) => `<div class="sg-themes ${classic ? 'by-classic' : 'by-tablo'}">${each([true, false], (dark) => `<div class="h">${dark ? 'Dark' : 'Light'}<span class="${dark ? 'by-dark' : 'by-light'}"><i>on screen</i></span></div><div class="g">${each(presets.filter((p) => p.classic === classic && p.dark === dark), tile)}</div>`)}</div>`;
const look = (t: string, line: string, on: boolean, pic: string) => `<span ${cx('sg-look', on && 'sg-on')}><span ${cx('pic', t === 'Classic' ? 'old' : 'new')}>${pic}</span><span><b>${t}</b><span>${line}</span></span>${when(on, badge)}</span>`;
/** Blocks of a small drawing: left, top, width, height and what each is */
const blocks = (list: string) => each(list.split(';').map((b) => b.trim().split(' ')), ([x, y, w, h, c]) => `<i class="sg-p-${c}" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px"></i>`);
const bySide = (light: string, dark: string) => `<span class="by-light">${light}</span><span class="by-dark">${dark}</span>`;
/** A choice whose places the visitor can take: which row of the page it is, and the word that is on */
const choice = (of: string, names: string[], on: string) => segs(names, on).replace('class="sg-seg"', `class="sg-seg" data-of="${of}"`);
const mode = (on: string) => choice('mode', ['Match Windows', 'Dark', 'Light'], on);
/** The accents (the theme's own, ten more, and one's own) with what they colour (appearance/looks.rs, accent_block) */
const accent = `<div class="sg-accent" data-words="accent colour color hex swatch цвет свой"><div class="sg-dyes"><span class="sg-own sg-on"><i></i>Theme's own</span>${each(accents, (a) => `<span class="sg-dye" style="--c:${a.hex}" title="${a.name}"><i></i></span>`)}</div>
<div class="sg-mix"><span>Your own colour</span><span class="sg-hex"><i></i><span>#RRGGBB</span></span><small><span class="by-tablo">For switches, buttons, bars and what is selected</span><span class="by-classic">For buttons, bars and what is selected. The colours of states stay</span></small></div></div>`;
const font = (t: string, family: string, sample: string, cls: string) => row({ t, words: 'font family typeface шрифт гарнитура', under: `<span class="sg-sample ${cls}">${sample}</span>`, c: `<span class="sg-font">${family}${ic('chevrons-up-down')}</span>` });

type Line = [name: string, line: string, v: string, part: number];
const small: Line[] = [['Arch Linux 2026.12.01', '856 MB of 1.3 GB', '↓ 4.4 MB/s', 64], ['OpenStreetMap, Europe', '880 MB of 3.9 GB', '↓ 1.8 MB/s', 22], ['Kdenlive lessons', '446 MB of 6.2 GB', '↓ 1.3 MB/s', 7], ['Godot 4.5, demo projects', 'downloaded', '↑ 270 KB/s', 100], ['Sintel 4K', 'downloaded', '↑ 802 KB/s', 100], ['Freesound, nature sounds', '378 MB of 922 MB', '', 41]];
/** The small window beside the page: Tablo's, and Classic's (preview.rs) */
const preview = () => `<div class="sg-mini by-tablo"><div class="bar">${name()}<span class="tabs"><span class="sg-on">${ic('arrow-up-down', 12)}Torrents <small>3</small></span><span>${ic('chart-column', 12)}</span></span><i></i></div>
<div class="tiles"><span><b>Download</b><span class="f"><b>7.5</b>MB/s</span><span class="bars">${each([5, 7, 6, 9, 8, 6, 7, 10, 9, 7, 6, 8, 9, 7, 5, 6, 8, 9, 10, 8, 7, 6, 7, 9], (h, i) => `<i ${cx(i === 18 && 'sg-on')} style="height:${h * 2}px"></i>`)}</span></span><span><b>Queue</b><span class="f"><b>28</b>min</span>${meter(.16, 4)}</span></div>
<div class="line"><span class="sg-on">All 7</span><span>Active 5</span><b>${ic('plus', 12)}Add</b></div>
<div class="rows">${each(small, ([n, l, v], i) => `<div ${cx(!i && 'sg-on')}>${v ? ic(`circle-arrow-${v[0] === '↓' ? 'down' : 'up'}`, 12, true) : ic('circle-pause', 12)}<span class="n"><b>${n}</b><span>${l}</span></span><span class="v">${v}</span></div>`)}</div></div>
<div class="sg-mini sg-old by-classic"><div class="bar"><svg class="c-logo" viewBox="0 0 100 100" aria-hidden="true"><rect width="100" height="100" rx="22" fill="#e4f21a"/><path fill="#0a0a0b" transform="translate(20.4 14) scale(.715) translate(-256.95 0)" d="${wordmark.bolt}"/></svg><b>BoltTorrent</b>${each(['File', 'Edit', 'Torrent', 'View'], (m) => `<span>${m}</span>`)}</div>
<div class="tool"><b>${ic('plus', 12)}Add torrent</b><span>${ic('pause', 12)}Pause</span><span class="find">${ic('search', 12)}Filter</span></div>
<div class="two"><div class="side"><small>STATUS</small>${each([['layers', 'All', 7, ''], ['circle-arrow-down', 'Downloading', 3, 'blue'], ['circle-arrow-up', 'Seeding', 2, 'green'], ['circle-check', 'Completed', 2, 'green']] as [string, string, number, string][], ([icon, t, n, tone], i) => `<span ${cx(!i && 'sg-on')}><i class="${tone}">${ic(icon, 12, !i)}</i><span>${t}</span><small>${n}</small></span>`)}</div>
<div class="list"><div class="hd"><span>Name</span><span>Progress</span></div>${each(small, ([n, , v, part], i) => `<div ${cx(!i && 'sg-on')}><span>${n}</span><span class="pr ${part === 100 ? 'green' : v ? 'blue' : 'gray'}"><i><i style="width:${part}%"></i></i>${part}%</span></div>`)}</div></div></div>`;
export const appearance = () => settings({
  icon: 'palette', t: 'Appearance', sub: 'Window look, themes, accent, fonts, text size and density', thumb: 282,
  body: `<div class="sg-often"><span>Often needed:</span>${each([['Text size', 'text'], ['Density', 'density'], ['Font', 'font'], ['Motion', 'motion']], ([t, to]) => `<b data-jump="${to}">${t}</b>`)}</div>
<div class="sg-group"><span class="sg-gh">${ic('layout-list')}Window look</span><div class="sg-looks">${look('Tablo', 'Big figures and tiles', true, blocks('7 7 46 22 tile;12 18 18 6 ink;57 7 21 22 tile;82 7 21 22 tile;7 35 96 7 bar;85 37 14 3 k;7 46 96 7 bar;7 57 96 7 bar'))}${look('Classic', 'A table, as in qBittorrent', false, blocks('0 0 110 9 soft;4 12 40 6 ink;0 21 26 47 soft;30 25 74 6 sel;30 25 2 6 k;30 35 74 6 bar;30 45 74 6 bar;30 55 74 6 bar'))}</div></div>
${group('sun-moon', 'Theme', '', [row({ t: 'Light or dark', words: 'theme dark light system тема тёмная светлая системная', changed: true, c: bySide(mode('Light'), mode('Dark')) }), tiles(false), tiles(true)])}
${group('droplet', 'Accent', '', [accent])}
${group('ruler', 'Size and density', '', [row({ t: 'Text size', words: 'scale zoom масштаб', c: choice('text', ['90\u00a0%', '100\u00a0%', '110\u00a0%', '125\u00a0%'], '110\u00a0%'), changed: true }), row({ t: 'Density', s: 'The height of the rows in the list and the table.', c: choice('density', ['Compact', 'Normal', 'Roomy'], 'Normal') }), row({ t: 'Corners', words: 'radius rounded скругление', c: choice('corners', ['Rounded', 'Soft', 'Square'], 'Rounded') })])}
${group('type', 'Fonts', '', [font('Interface', 'Inter', 'Seeding 4 files to 12 peers', ''), font('Big figures and headings', 'Inter Display', '1.24 GB/s · Settings', 'big'), font('Monospaced', 'Cascadia Mono', 'D:\\Downloads · 25e6438e…3a09', 'mono')])}
${group('sparkles', 'Motion and window', '', [row({ t: 'Motion', words: 'animation animations анимации движение', s: '«As Windows» follows «Show animations». «Less» keeps the fades and drops the movement.', c: choice('motion', ['As Windows', 'All', 'Less'], 'As Windows') }), row({ t: 'Smooth scrolling', words: 'wheel scroll колесо', s: 'The mouse wheel glides to its place instead of jumping a notch at a time.', c: sw(true) }), row({ t: 'Mica backdrop', words: 'transparent backdrop прозрачность фон', s: "Windows 11's backdrop shows a hint of the wallpaper's colour through the window.", help: true, c: sw(true) })])}`,
  aside: `${preview()}<b class="sg-how">How the window looks</b><span class="sg-now">${bySide('Tablo · Paper', 'Tablo · Night')}</span><span class="sg-say">Rest the pointer on a theme or a colour to try it here. A click applies it.</span><span class="sg-do">${button('Export…', 'file-up')}${button('Import…', 'file-down')}</span><u>Reset appearance</u>`,
});
