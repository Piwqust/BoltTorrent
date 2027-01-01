// The parts of the window on the page Features. `part` is a CSS selector inside the drawn window (app/part.ts), `more` are others of which the same is true: they answer the pointer as well.
import { w } from '../i18n/t';
export interface Part { t: string; d: string; part: string; more?: string[] }
export type LookId = 'tablo' | 'classic';
export const looks: { id: LookId; t: string; alt: string; parts: Part[] }[] = [
  { id: 'tablo', t: 'Tablo', alt: 'The window in the Tablo look. The list, the filters and Pause answer.', parts: [
    { t: w('Download speed'), d: w('The big figure is now, the graph is the last 30 minutes or any span up to a month.'), part: '[data-tile=speed]' },
    { t: w('The queue'), d: w('When everything will be done, and what the computer does then: it can go to sleep or shut down.'), part: '[data-tile=queue]' },
    { t: w('Commands'), d: w('Type what you want: a command, a setting or the name of a torrent. Its key stands beside it.'), part: '.a-commands' },
    { t: w('Details of one torrent'), d: w('What it does now, its log, peers, trackers and options. The arrow at the top makes the panel a window of its own.'), part: '.a-details' },
    { t: w('The filter'), d: w('A name will do. So will size:>1gb, ratio:<1, added:<7d or tag:linux.'), part: '.a-search' },
    { t: w('A download'), d: w('Size, time left and how fast it is. Right-click it for everything else.'), part: '[data-id=arch]', more: ['osm', 'kdenlive', 'fedora', 'freesound'].map((i) => `[data-id=${i}]`) },
    { t: w('A seed'), d: w('It is downloaded, so its bar shows how much it has given back, on the way to the limit or the next milestone.'), part: '[data-id=godot]', more: ['[data-id=sintel]', '[data-id=bunny]'] },
    { t: w('Search'), d: w('It looks in the Internet Archive from the first minute. Jackett, Prowlarr and search plugins can join.'), part: '.a-find' },
    { t: w('RSS'), d: w('Feeds with rules: what fits a rule downloads by itself.'), part: '.a-quiet:has([href$="-rss"])' },
    { t: w('Add'), d: w('A file, a magnet link or a web link. Pick the folder and the files, and press Download once for all of them.'), part: '.a-add' },
    { t: w('Upload'), d: w('What goes out now, and how many torrents are seeding.'), part: '[data-tile=upload]' },
    { t: w('Today'), d: w('What has come since midnight, beside the six days before.'), part: '[data-tile=today]' },
    { t: w('The map of pieces'), d: w('What is filled is here already, in the order of the file. Below it stands how many copies your peers have.'), part: '.a-map' },
    { t: w('The bottom line'), d: w('Peers, what this session has moved so far, how much room is left on the disk, and the log.'), part: '.a-status' },
  ] },
  { id: 'classic', t: 'Classic', alt: 'The window in the Classic look. The table, the filters, Start and Stop answer.', parts: [
    { t: w('Menus'), d: w('Where your hand looks for them. File, Remote qBittorrent opens the one on your server or NAS.'), part: '.menus' },
    { t: w('Speed limits'), d: w('Down and up, two presses away. Quiet mode, which caps upload while you play or call, is there too.'), part: '.c-limits' },
    { t: w('Filters'), d: w('By state, category and tracker. Drag a torrent onto a category to put it there.'), part: '.c-side > :not(.c-pace)' },
    { t: w('The table'), d: w('As dense as you like it. Rows can stand in groups by status, category, tracker, folder or day.'), part: '.c-head, .c-row' },
    { t: w('Tabs of details'), d: w('General, log, trackers, peers, HTTP sources, files, speed, options. The pane goes below, to the right or into its own window.'), part: '.c-strip' },
    { t: w('The map of pieces'), d: w('Blue is done. The green line under it shows how many copies there are among your peers.'), part: '.c-facts > .bar' },
    { t: w('Speed over time'), d: w('Down and up over the last minutes. A press on it opens Statistics.'), part: '.c-pace' },
    { t: w('The status bar'), d: w('The port, DHT nodes, speed both ways with the totals of this session, and the room left on the disk.'), part: '.c-status' },
  ] },
];
