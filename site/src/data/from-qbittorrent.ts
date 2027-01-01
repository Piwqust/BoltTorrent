// The sheet /from-qbittorrent/. What comes over, what changes on the way and what stays is stated in the README, the CHANGELOG
// and the import itself (crates/bolttorrent_core, qb_import); names of buttons are the program's own.

import { w } from '../i18n/t';

/** The list of the scene, an example. rate: what it sends in a second, in GB; 0 stands at its limit */
export type Row = { kind: string; name: string; size: number; sent: number; rate: number; folder: string; trackers: number; category: string; tags: string; limits: string };
export const rows: Row[] = [
  { kind: 'ISO', name: 'Arch Linux', size: 1.3, sent: 14.6, rate: 0.02, folder: 'D:\\Linux', trackers: 3, category: w('Linux'), tags: 'iso', limits: w('ratio 20') },
  { kind: 'ISO', name: 'Fedora 43', size: 2.4, sent: 9.84, rate: 0.01, folder: 'D:\\Linux', trackers: 2, category: w('Linux'), tags: 'iso', limits: w('30 days') },
  { kind: 'MKV', name: 'Sintel 4K', size: 4.4, sent: 3.12, rate: 0.03, folder: 'E:\\Films', trackers: 3, category: w('Video'), tags: 'film', limits: w('2 MB/s') },
  { kind: 'MKV', name: 'Big Buck Bunny', size: 0.87, sent: 1.74, rate: 0, folder: 'E:\\Films', trackers: 3, category: w('Video'), tags: 'film', limits: w('ratio 2') },
  { kind: 'MKV', name: 'Kdenlive lessons', size: 6.2, sent: 0.31, rate: 0.01, folder: 'E:\\Lessons', trackers: 1, category: w('Video'), tags: 'course', limits: w('no limit') },
  { kind: 'ZIP', name: 'Godot demos', size: 1.7, sent: 0.14, rate: 0.02, folder: 'D:\\Code', trackers: 2, category: w('none'), tags: 'code', limits: w('no limit') },
];
export const things = [
  { id: 'sent', t: 'Sent and ratio' }, { id: 'folder', t: 'Folder' }, { id: 'trackers', t: 'Trackers' },
  { id: 'category', t: 'Category' }, { id: 'tags', t: 'Tags' }, { id: 'limits', t: 'Limits' },
] as const;

export const comes = [
  { i: 'folder', t: 'Folders and files', d: 'The same folder, the names you gave to files, the files you skipped and the ones you put first.' },
  { i: 'layers', t: 'Unfinished downloads', d: 'The pieces they have. BoltTorrent checks a sample first, and the whole torrent if something does not match.' },
  { i: 'radio-tower', t: 'Trackers', d: 'All of them, and the web seeds.' },
  { i: 'tag', t: 'Categories and tags', d: 'With each category’s folder and share limits. A category that is here already keeps what it has.' },
  { i: 'gauge', t: 'Limits', d: 'Ratio, seeding time, time without upload and speed, as you set them for each torrent.' },
  { i: 'chart-column', t: 'Counters', d: 'Sent and received, seeding time, the day it was added and the day it was finished.' },
  { i: 'list', t: 'Its state', d: 'Stopped, forced or super seeding, sequential order, first and last pieces first, and the place in the queue.' },
];
export const changes = [
  { t: 'Removing at a limit', d: 'If a category or torrent was set to be removed at its share limit, it stops there instead.' },
  { t: 'Automatic management', d: 'It stays on only where it leaves your files where they are.' },
  { t: 'Files that are not on the disk', d: 'The torrent comes over stopped. <b>Use existing folder…</b> points it at the right place.' },
];
export const stays = [
  { t: 'The program’s settings', d: 'Its options, RSS feeds, search plugins and the password of its Web UI. RSS rules have an import of their own: export them there, then choose <b>Import qBittorrent’s rules…</b> in the menu over the rules.' },
  { t: 'Links without a file list', d: 'A magnet link that has not found its files yet, and a torrent with no file chosen.' },
  { t: 'The list itself', d: 'Complete, as it was. BoltTorrent writes nothing there.' },
];

/** The four steps. Each has a picture of its own in the scene beside them */
export const how = [
  { t: 'Quit qBittorrent', d: 'Use <b>Exit</b> in the menu of its tray icon. It saves its list when it quits.' },
  { t: 'Open BoltTorrent', d: 'It finds the list by itself and says so. The same place is in Settings, General, <b>Moving and backup</b>.' },
  { t: 'Press Bring over', d: 'Or <b>Bring over stopped</b>, to look at everything before it starts. Press it again some day, and it takes only what is new.' },
  { t: 'Read what it says', d: 'How many came, which have no files on the disk, and what was left out. The reasons are in the log.' },
];

/** What the program can say on the way, and what to do about it. */
export const says = [
  { q: 'Close qBittorrent first (its tray icon → Exit): it saves its list when it quits.', a: 'It is still running. Closing its window can leave it in the tray, so choose Exit there. On a Mac press ⌘Q.' },
  { q: 'Its list is in a database, which BoltTorrent can’t read.', a: 'In qBittorrent open Options, Advanced and set <b>Resume data storage type</b> to <b>Fastresume files</b>. Restart it, then close it.' },
  { q: 'qBittorrent worked only through …, and BoltTorrent goes through your ordinary network.', a: 'You had tied qBittorrent to an adapter, for example a VPN. Choose the adapter in Settings, Network first, or press <b>Bring over stopped</b>.' },
  { q: 'The group is not in Settings at all', a: 'There is no qBittorrent list in your user’s own folders. A portable qBittorrent keeps its list beside itself, and BoltTorrent does not look there.' },
];

export const same = [
  { t: 'The menus', d: w('File, Edit, Torrent, View, Tools and Help.'), part: '.menus' },
  { t: 'The filters on the left', d: w('By status, category and tracker, with their counts.'), part: '.c-side > :not(.c-pace)' },
  { t: 'The table', d: w('Sort it, group it, choose its columns.'), part: '.c-head, .c-row' },
  { t: 'The tabs below', d: w('General, Trackers, Peers, HTTP sources, Files, Speed.'), part: '.c-strip' },
];
