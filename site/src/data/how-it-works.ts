// The sheet "How it works": what BoltTorrent does with a torrent, step by step, and the words of the trade.
// The steps are stated in the README or read in the source of the engine (crates/librqbit, crates/bolttorrent_core).
export type Word = { id: string; t: string; d: string };
export const words: Word[] = [
  { id: 'announce', t: 'Announce', d: 'What a client tells a tracker every now and then: I am here, on this port, and this much is done. The answer is a list of peers.' },
  { id: 'availability', t: 'Availability', d: 'How many whole copies the peers you are connected to hold between them. Below 1, some piece is missing from all of them.' },
  { id: 'dht', t: 'DHT', d: 'Distributed hash table. A phone book of swarms that clients keep among themselves, so that peers find each other without a tracker.' },
  { id: 'hash', t: 'Hash', d: 'A short number worked out from data. Change one bit and it comes out different, so a wrong piece does not pass for a right one.' },
  { id: 'infohash', t: 'Info hash', d: 'The hash of the torrent’s own description. Trackers, the DHT and peers know the torrent by it.' },
  { id: 'magnet', t: 'Magnet link', d: 'A link that carries the info hash in place of a file. The list of files then comes from the peers.' },
  { id: 'peer', t: 'Peer', d: 'Another computer in the same swarm, with the whole torrent or a part of it.' },
  { id: 'pex', t: 'Peer exchange, PEX', d: 'Peers that are connected tell each other about the other peers they know.' },
  { id: 'piece', t: 'Piece', d: 'A torrent is cut into pieces of one size, and each has a hash of its own. That is why they can come from different peers, in any order.' },
  { id: 'port', t: 'Port', d: 'The number of the door at which other peers reach you. With an open one, more of them can connect.' },
  { id: 'private', t: 'Private torrent', d: 'A torrent that takes peers only from its own trackers, never from the DHT or from other peers.' },
  { id: 'rarest', t: 'Rarest first', d: 'Asking for the piece that the fewest peers have. Every piece soon has a second home, and the swarm stops depending on one computer.' },
  { id: 'ratio', t: 'Ratio', d: 'What you have uploaded, divided by the size of the torrent. At 1 you have given back one whole copy.' },
  { id: 'seed', t: 'Seed', d: 'A peer that has the whole torrent and only gives. To seed is to go on doing that.' },
  { id: 'sequential', t: 'Sequential order', d: 'Asking for the pieces from the front to the back.' },
  { id: 'superseed', t: 'Super seeding', d: 'A way to start a new torrent from its only copy: each peer is offered another piece, so that they begin to trade sooner.' },
  { id: 'swarm', t: 'Swarm', d: 'All the computers that have a torrent or are fetching it, seeds and peers together.' },
  { id: 'torrent', t: 'Torrent', d: 'A small file that describes the real ones: their names, their sizes and the hashes of the pieces. People use the word for the real files too.' },
  { id: 'tracker', t: 'Tracker', d: 'A server that knows who is in the swarm and introduces them to each other. The files never go through it.' },
  { id: 'upnp', t: 'UPnP, NAT-PMP', d: 'Two ways to ask the router at home to open a port, without going into its settings.' },
  { id: 'slot', t: 'Upload slot', d: 'A place for one peer that gets data from you at this moment. The others wait for their turn.' },
  { id: 'utp', t: 'uTP', d: 'Torrent connections over UDP. They get in the way of your other programs less.' },
  { id: 'webseed', t: 'Web seed', d: 'An ordinary web server that the torrent names as one more source.' },
];

/** [[seed|seeds]] in a text becomes a word that can be looked up: a link to its place in the list, which the script turns into a small note. */
export const look = (text: string) => text.replace(/\[\[(\w+)\|([^\]]+)\]\]/g, (_, id: string, t: string) => {
  if (!words.some((w) => w.id === id)) throw new Error(`No such word: ${id}`);
  return `<a class="word" href="#word-${id}" data-word="${id}">${t}</a>`;
});

export type Step = { t: string; d: string; more?: string; href: string; link: string };
/** The steps that the picture shows, one after the other (scripts/how-it-works/story.ts) */
export const steps: Step[] = [
  { t: 'You add it', d: 'Drop in a .torrent file or paste a [[magnet|magnet link]]. The link holds only the [[infohash|info hash]], so the list of files comes from the peers first. Then you pick what you want from it.', href: '/features/#adding', link: 'Adding and downloading' },
  { t: 'It finds the others', d: 'It asks the [[tracker|trackers]] named in the torrent and looks in the [[dht|DHT]]. Peers that are connected introduce more of them through [[pex|peer exchange]], and it looks for computers on your home network as well.', href: '/features/#network', link: 'Network and protocol' },
  { t: 'It opens a door', d: 'It asks your router through [[upnp|UPnP or NAT-PMP]] to open a [[port|port]], so that peers can call you too. Encryption can be preferred, required, allowed or off, and [[utp|uTP]] can be switched on beside TCP.', href: '/features/#network', link: 'Network and protocol' },
  { t: 'It asks for pieces', d: 'Files you gave high priority come first, then the others by name. In each file the first and the last piece go before the rest, which follows from front to back. It does not count which piece is the rarest.', more: '[[sequential|Sequential order]] keeps strictly to the order of the torrent. First and last pieces first does the ends of every file before anything else. What a player is waiting for goes ahead of all of it.', href: '/features/#adding', link: 'Watching while it downloads' },
  { t: 'It checks them', d: 'Each [[piece|piece]] is compared with its [[hash|hash]] as soon as it is complete. One that does not match is thrown away and asked for again. An address that sends three bad ones in a row is refused until the next start.', href: '/features/#seeing', link: 'Logs of torrents and peers' },
  { t: 'It gives them back', d: 'What has been checked goes out to others while the rest is still coming. If you limit the [[slot|upload slots]], they change hands every ten seconds: they go to the peers who gave you the most, and now and then to one picked at random.', href: '/features/#seeding', link: 'Seeding and sharing' },
];
/** What comes on top of that; the pictures are in components/Sign.astro */
export const later: { sign: string; t: string; d: string }[] = [
  { sign: 'server', t: 'It also asks the web', d: 'If the torrent names a [[webseed|web seed]], pieces come from that server too. You can add one yourself.' },
  { sign: 'spread', t: 'It can start a swarm', d: 'With [[superseed|super seeding]] on, and all pieces there, each peer is offered the rarest piece it still lacks.' },
  { sign: 'lock', t: 'It keeps private things private', d: 'A [[private|private torrent]] gets no DHT and no peer exchange. Your key to a tracker never shows in the window or the log.' },
  { sign: 'stop', t: 'It stops where you say', d: 'By [[ratio|ratio]], by time or by time without upload, for all torrents or for one. Without a limit it goes on giving.' },
];

/** When the seed leaves at first, in pieces it has given away */
export const LEAVES = 100;
/** How many of a hundred swarms finish when the seed leaves after 60, 65, 70 … 300 pieces: trial(1 … 100, order, pieces) of scripts/how-it-works/sim.ts, counted once because it takes ten seconds */
export const FINISH = {
  rare: [0, 0, 0, 0, 1, 93, ...Array<number>(43).fill(100)],
  row: [...Array<number>(39).fill(0), 3, 6, 38, 53, 78, 90, 100, 100, 100, 100],
};
