// The page "VPN". Every line is stated in docs/VPN.md or read in the source: crates/bolttorrent_core (engine/supervisor.rs, adapter.rs) and the page VPN of the settings (views/settings/vpn).
import { w } from '../i18n/t';

/* ---- that second: an example of eight seconds ---- */
export const GONE = 2.4, LOOK = 3, BACK = 5.6, AGAIN = 6, LONG = 8;
export const moments: { at: number; t: string; d: string }[] = [
  { at: GONE, t: 'The VPN goes', d: 'All that the torrents send belongs to it. They have no other way out, so nothing gets past from this very moment.' },
  { at: LOOK, t: 'BoltTorrent sees it', d: 'It looks every second. Connections and the port are closed, and a message says which VPN is gone.' },
  { at: 4.3, t: 'The gap', d: 'The torrents wait. The browser and the games go on as if nothing had happened.' },
  { at: AGAIN, t: 'It is back', d: 'The next look finds it, and the list goes on by itself. There is nothing to press.' },
];
export const lanes = [
  { id: 'vpn', t: w('VPN'), say: (s: number) => (s >= GONE && s < BACK ? w('gone') : w('there')) },
  { id: 'torrents', t: w('Torrents'), say: (s: number) => (s < GONE ? w('going on') : s < LOOK ? w('nothing gets out') : s < AGAIN ? w('wait') : s < 6.5 ? w('starting') : w('going on')) },
  { id: 'announces', t: w('Trackers hear'), say: (s: number) => (s < GONE ? w('as usual') : s < AGAIN ? w('nothing') : s < 6.3 ? w('nothing yet') : w('as usual')) },
  { id: 'rest', t: w('Browser and games'), say: () => w('going on') },
];

/* ---- which VPNs ---- */
export const kinds: [sign: string, t: string, d: string][] = [
  ['plug', 'A program of a VPN', 'Proton VPN, NordVPN, Mullvad, Surfshark, Windscribe, WireGuard, OpenVPN, AmneziaVPN and most others. They are found while they are on.'],
  ['link', 'A program with a proxy', 'Hiddify, v2rayN, Throne, NekoBox, Clash, Happ, sing-box and Cloudflare WARP, for VLESS, Trojan, Hysteria and the like.'],
  ['file', 'A file', 'WireGuard or AmneziaWG, from your account or from a server of your own. No other program is needed, and no driver.'],
];
export const facts: { t: string; d: string }[] = [
  { t: 'The port', d: 'Proton VPN opens one when it is asked: with a file made with NAT-PMP BoltTorrent asks by itself and follows when the port changes. AirVPN and others give you one in your account. Without a port you still reach everybody whose own port is open.' },
  { t: 'What goes with a torrent', d: 'Its peers, its trackers and the lookup of their names, DHT, uTP, magnet links and files from links.' },
  { t: 'What stays as it was', d: 'Updates of BoltTorrent, RSS, search and e-mail, the Web UI, and everything else on your computer.' },
  { t: 'The key of the file', d: 'It is kept encrypted for your user. The file itself is not needed any more.' },
  { t: 'On a server', d: 'One variable, <code>BOLTTORRENT_VPN</code>, or <code>--vpn wg0.conf</code>. It holds from before the first connection, and with Docker no second container is needed.' },
  { t: 'What no client can see', d: 'Programs like v2rayN follow rules of their own, and one of them can send BitTorrent past the VPN. When peers tell your usual address, BoltTorrent says so in red. Turn such a rule off in that program.' },
];

/* ---- only what you publish ---- */
export const networks = {
  head: ['Regular network', 'Through the VPN'],
  rows: [
    ['What for', 'Everything a torrent client does: files and links, a queue, seeding up to a ratio.', 'Seeding files of your own, for example a release you published.'],
    ['Which way', 'Your regular connection, with DHT, peer exchange and UPnP.', 'Only the VPN you pick. DHT and uTP stay off until you switch them on.'],
    ['Your files', 'Written to the download folder and nowhere else.', 'Checked before the seeding starts, opened read-only. Nothing is ever downloaded.'],
    ['If the VPN drops', 'Carries on.', 'Stops, tells no tracker, and goes on by itself later.'],
  ],
};
export const kept = [
  { t: 'What goes out', d: 'Connections to trackers, peers and DNS are tied to the adapter: they carry its address, and the system is told to use no other interface for them.' },
  { t: 'What comes in', d: 'The port listens on the adapter’s address only, never on all of them.' },
  { t: 'Names of trackers', d: 'BoltTorrent looks them up itself, through the adapter. The system’s own lookup is not used.' },
  { t: 'Magnet and web links', d: 'Opened through the adapter too. Without it such a link cannot be opened for seeding.' },
  { t: 'Never used there', d: 'Local peer discovery, UPnP, NAT-PMP, I2P, the proxy and web seeds.' },
  { t: 'The Web UI', d: 'Off at first. Once on, it closes any connection that arrives on the VPN’s adapter.' },
];
export const steps = [
  { t: 'Turn your VPN on.', d: 'Or drop its WireGuard file on the window, and BoltTorrent connects it by itself.' },
  { t: 'Open Settings, VPN.', d: 'The VPN is in the list already. Press Use.' },
  { t: 'Choose Only my seeds.', d: 'The add dialog then asks which a torrent is: one to download, or files of yours to seed.' },
];
export const asked = [
  { q: 'Do I need a VPN at all?', a: 'BoltTorrent does not. It works like any other torrent client without one. A VPN hides your address from the peers you exchange pieces with, and some providers slow torrents down that they can see.' },
  { q: 'Which VPN should I take?', a: 'One that allows torrents and gives you a WireGuard file. One that also opens a port lets more people reach you. BoltTorrent sells none and gets nothing for naming any.' },
  { q: 'Everything on my computer goes through the VPN already. Why press Use?', a: 'Without it the torrents go straight as soon as the VPN drops. With it they wait.' },
  { q: 'Does it make me invisible?', a: 'No. Peers and trackers see the address of your VPN and what you share. What your provider sees is the VPN.' },
  { q: 'Are Tailscale, ZeroTier or Hamachi in the list?', a: 'No: they join your own computers and lead to no internet. To go through one all the same, pick its adapter in Settings, Network.' },
  { q: 'Can I use one file on two computers?', a: 'Most providers allow a file on one computer at a time. Make a second one in your account.' },
  { q: 'On Linux tun0 can be another VPN tomorrow. What then?', a: 'BoltTorrent remembers which VPN your seeds went through under that name. When plainly another one has it, the seeding stops and asks before anything is sent. A new address from the same VPN is no question.' },
  { q: 'Where do I see why the seeding stands still?', a: 'In the window this network is called Air. Its page Air health names the reason: the adapter, the port, the peers or the trackers.' },
  { q: 'A private tracker says my torrent is unknown.', a: 'The copy on your upload’s page carries your personal key. After you publish, download the .torrent from there and seed that one.' },
];
