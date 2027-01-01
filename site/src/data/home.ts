// The facts of the first page, each with its day. What GitHub knows (requests, versions, stars) comes from pulse.json, written by scripts/pulse.mjs.
import pulse from './pulse.json';

const hours = (a: string, b: string) => (Date.parse(b) - Date.parse(a)) / 36e5, out = new Map(pulse.versions.map((v) => [v.v, v.at]));
/** Every request and bug report that is in a version now: its number, how many hours that took, the version, its title; the quickest first */
export const answered = pulse.asks.map((a): [number, number, string, string] => [a.n, Math.round(hours(a.asked, out.get(a.v)!) * 10) / 10, a.v, a.t]).sort((a, b) => a[1] - b[1]);
export const half = answered[Math.floor(answered.length / 2)][1], inDay = answered.filter((a) => a[1] <= 24).length;

/* ---- what qBittorrent is asked for ---- */
/** The open requests of qBittorrent with the most votes, looked up on 1 January 2027: 20 of them, 10 are here; of the first 50 it is 17. [number, votes, since, what, how it is here] */
export const ofFifty = 17;
export const wishes: [n: number, votes: number, since: number, what: string, how: string][] = [
  [10645, 112, 2019, 'Don’t download when the disk has no room', 'You see before the start how much room is missing. When a disk has 2 GB left, downloads stop, and they go on by themselves once there is room.'],
  [9063, 98, 2018, 'Seed the rare ones first', 'When more torrents are done than may seed at once, the places go to those with the fewest seeds.'],
  [439, 86, 2013, 'Say where the files have gone', 'Show a folder, and the torrent finds its files in it, under any names. It only reads them and touches nothing.'],
  [6236, 83, 2017, 'Save all settings to one file', 'Settings, categories, tags, RSS and the schedule go into one file. Before it is loaded you see what will change.'],
  [5191, 68, 2016, 'Open the client on another computer', 'A qBittorrent on a server, a NAS or a seedbox opens right in this window, on a page of its own.'],
  [9746, 62, 2018, 'First and last pieces first, always', 'One switch for all new downloads.'],
  [13789, 55, 2020, 'Take everything to a new computer', 'The file with the settings can hold the whole list of torrents too. That makes a full copy.'],
  [164, 55, 2012, 'Download in order by default', 'For one torrent, in the add window, or for all new downloads.'],
  [7486, 49, 2017, 'A speed limit for a category', 'A category has limits of its own for speed and ratio, a folder of its own and tags.'],
  [72, 47, 2012, 'A blocklist from a link', 'Give it the link, and the list is brought up to date once a day.'],
];

/* ---- memory ---- */
/** MB with so many torrents, measured on 26 December 2026 on Windows 11, the window open, five minutes after a start: BoltTorrent 2.9.0, Transmission 4.1.4, qBittorrent 5.3.0 */
export const memory: Record<string, [us: number, transmission: number, qbittorrent: number]> = { 8: [21, 13, 17], 100: [31, 29, 35], 1000: [56, 86, 101] };

/* ---- beside the others ---- */
/** Looked up in December 2026 in the documentation and the source of each, as they come, without plugins. A word in the place of a tick says how far it goes. The last row is one that we lose. Never write that nobody else has something */
type Cell = boolean | string | [half: true, words: string] | [whole: false, words: string];
export const clients = ['BoltTorrent', 'qBittorrent', 'Transmission', 'BiglyBT', 'µTorrent'];
export const table: [what: string, ...cells: Cell[]][] = [
  ['Connects your VPN from its file', true, false, false, false, 'not found'],
  ['Waits when the disk is nearly full', true, false, false, true, true],
  ['Brings back a removed torrent', [false, 'for 10 minutes'], false, false, [true, 'from the archive'], 'not found'],
  ['Installs new versions by itself', true, [true, 'opens the website'], [true, 'on a Mac'], true, true],
  ['No ads', true, true, true, true, false],
  ['Open source', true, true, true, true, false],
  ['Memory with 1,000 torrents', '56 MB', '101 MB', '86 MB', 'not checked', 'not checked'],
  ['Seeds to browsers over WebTorrent', false, true, false, 'not checked', 'not checked'],
];

/* ---- all the rest ---- */
/** The picture of each is drawn and moved by components/home/Sign.astro */
export const more: [sign: string, t: string, d: string][] = [
  ['folder', 'Categories', 'Each with a folder, speed limits and tags of its own'],
  ['search', 'Search', 'Right in the window, with the plugins of qBittorrent'],
  ['quiet', 'Quiet mode', 'One switch, so that games and calls keep the network'],
  ['clock', 'Schedule', 'Another speed by the hour and the day of the week'],
  ['link', 'Share with a friend', 'Drop a folder on the window and send the link'],
  ['play', 'Watch at once', 'A film opens in your player before all of it is here'],
  ['file', 'Ordinary files', 'A link to an archive or an installer downloads too'],
  ['update', 'Updates itself', 'A new version goes in with one press'],
  ['chart', 'Statistics', 'What came and what went, by day, month and torrent'],
  ['lock', 'A lock on the window', 'It opens with your password'],
  ['tongue', 'Eight languages', 'New ones are sent in by the people who use it'],
  ['broom', 'Room on the disk', 'Shows what is old and takes the most space'],
];

/** The answers that are asked for before a download. They live in faq.ts */
export const asked = ['smartscreen', 'need-vpn', 'cost', 'fork', 'legal'];
