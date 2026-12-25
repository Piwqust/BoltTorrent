# VPN

[Back to the README](../README.md)

BoltTorrent needs no VPN. If you have one, **Settings → VPN** lets your torrents through it with one press, and they wait whenever it
is gone. Which protocol it speaks does not matter. This page is there from version 2.8.2 on.

[Your torrents through your VPN](#your-torrents-through-your-vpn) · [What it finds](#what-it-finds) ·
[A WireGuard or AmneziaWG file](#a-wireguard-or-amneziawg-file) · [Another proxy](#another-proxy) ·
[When it is gone](#when-it-is-gone) · [Programs that let torrents past](#programs-that-let-torrents-past) · [The port for incoming peers](#the-port-for-incoming-peers) ·
[What goes through it](#what-goes-through-it) · [On a server](#on-a-server)

And for people who publish torrents of their own, [seeding only through a VPN](#seeding-only-through-a-vpn), beside downloads that go as usual.

## Your torrents through your VPN

1. Turn your VPN on, as you always do.
2. Open **Settings → VPN**. It is in the list. Press **Use**.

BoltTorrent first looks whether anything comes through it. If nothing does, it says so and changes nothing. Once it is used, the top of the
page says whether your address is hidden and which one other people see. It asks for your usual address too and compares them: if they are the
same, the VPN hides nothing, and the page says that, in red. What it could not find out it does not claim. If your downloads and
your [seeds](#seeding-only-through-a-vpn) go through two VPNs, each has a line of its own.

Under that stand the VPN and how fast it answers, whether peers can get in, and what happens when it goes away.

**The switch** beside it turns the VPN off, and what was chosen before is back. If that means that your torrents go straight, it asks first, for
other people see your usual address at once. The next time it turns on the VPN you used last. While that one connects the switch stands
half-way: it is not on until it answers. To change the VPN there is no need to turn the first one off. **Undo** goes back one step: to the VPN you
had a moment before.

There is no switch where only your seeds have a VPN and you gave it to them yourself: they go nowhere without one.

If everything on your computer goes through the VPN anyway, your torrents do too, and the page says that. Pressing **Use** still
changes something: without it they go straight as soon as the VPN drops, with it they wait.

## What it finds

| Your VPN | How it is found |
| --- | --- |
| A program that makes a network adapter: Proton VPN, NordVPN, Mullvad, Surfshark, Windscribe, WireGuard, OpenVPN, AmneziaVPN and most others | By the adapter, while the VPN is on |
| A program for VLESS, VMess, Trojan, Hysteria, Shadowsocks and the like: Hiddify, v2rayN, Throne, NekoBox, Clash, Happ, sing-box, Cloudflare WARP | By the SOCKS5 proxy it opens on this computer. It need not be in its VPN (TUN) mode |
| A `.conf` file of WireGuard or AmneziaWG | You add it, and no program is needed |

BoltTorrent itself speaks WireGuard, AmneziaWG and SOCKS5. The other protocols stay with the programs made for them, which keep up when
they change. A key such as `vless://…` goes into such a program, not here.

Networks that join your own computers, such as Tailscale, ZeroTier, Radmin and Hamachi, are not in the list: they lead to no internet.
To go through one all the same, pick its adapter in **Settings → Network**.

## A WireGuard or AmneziaWG file

Proton, Mullvad, Surfshark, AirVPN, IVPN and others let you download one in your account, and so does a server of your own. Press **Choose
file…**, or drop the file on the window.

The tunnel is inside BoltTorrent. It makes no adapter, needs no driver and no administrator, and nothing else on the computer
goes through it: your browser stays where it was. The key is kept encrypted for your user, and the file itself is not needed any more.

AmneziaWG 1 and 2 work. For AmneziaWG 3 turn the VPN on in the Amnezia app and choose its adapter. Of a file with several servers the first
one is used. Most providers allow a file on one computer at a time: do not use the same one in two programs at once.

## Another proxy

If your program was not found, type the address and the port of its SOCKS5 proxy, for example `127.0.0.1:1080`. With a name and a password:
`name:password@host:1080`. An HTTP proxy will not do. Many programs open both kinds, each on a port of its own.

Peers cannot connect to you through a proxy. Downloading works all the same, seeding reaches fewer people. DHT and uTP work if the
proxy carries UDP; the page says when it does not.

## When it is gone

There is no switch for this, it is always on. Everything your torrents send belongs to the VPN: the adapter, the tunnel or the proxy. When
it is gone they have no other way out. The window names the VPN they wait for, in the title and beside each torrent, a notification tells you when the
window is hidden, and they go on by themselves when it is back.

**The last 7 days** on the page show when the VPN was there and when it was gone and the torrents waited. A loss stands out from the strip, however
short it was. Point at a part to see when it was and for how long. While BoltTorrent is closed or the computer sleeps nothing is known, and that part
of the strip is empty. The times are kept in `vpn-week.json` in the [data folder](INSTALL.md#where-your-list-and-settings-are), without the name or
the address of a VPN and without your torrents. They are sent nowhere, and nothing is written until you use a VPN.

## Programs that let torrents past

v2rayN, Hiddify, Clash and programs like them follow rules of their own, and one of the rules can be “BitTorrent direct”: some ready sets of rules
for v2rayN begin with it. Then the program takes your torrents and sends them past its VPN, and BoltTorrent, on this side of the proxy, cannot see it
or stop it. Turn such a rule off in the routing of the program.

BoltTorrent notices it by the peers, who tell which address they see. When several of them name your usual one, the page, the title of the window
and the list of what to mend say so. By then those peers have seen it, so look at the rules first. An adapter or a file has no such rules.

## The port for incoming peers

- **Proton VPN** opens a port when it is asked. With a file (made with **NAT-PMP** on) BoltTorrent asks by itself, listens there and
  follows when the port changes
- **AirVPN and others** give you one in your account. Enter it in **Settings → Network → Port for incoming peers**
- Without one, peers cannot connect to you. You still reach those whose own port is open

## What goes through it

| Through the VPN | As usual |
| --- | --- |
| Downloads and seeds: peers, trackers and their names, DHT, uTP, magnet links, files from links | Updates of BoltTorrent, RSS, search, e-mail |
| What you seed in [Air](#seeding-only-through-a-vpn), if that is on | The Web UI and the local API |

Web seeds are off meanwhile. So are UPnP, NAT-PMP with your router and local peer discovery, where BoltTorrent itself makes the connection: there is
no router and no neighbour at the other end. **Only my seeds** sends through the VPN what you seed in Air and nothing else.

## On a server

From version 2.8.2 on: `--vpn /path/to/wg0.conf`, the variable `BOLTTORRENT_VPN` or `vpn = "wg0.conf"` in the
[configuration file](INSTALL.md#the-configuration-file). It holds from before the first connection. [With Docker](SERVER.md#all-of-it-behind-a-vpn)
no second container is needed.

---

# Seeding only through a VPN

An extra for people who publish torrents of their own and want them to go out only through a VPN, while downloads go as usual. It is a separate
network, **Air** for short. It is off, and out of sight, until you turn it on.

[Do I need it?](#do-i-need-it) · [Switch it on](#switch-it-on) · [Two networks](#two-networks) ·
[When the VPN drops](#when-the-vpn-drops) · [Which VPNs work](#which-vpns-work) · [On Linux](#on-linux) ·
[Can peers reach you](#can-peers-reach-you) · [A release on a private tracker](#a-release-on-a-private-tracker) ·
[What is guaranteed](#what-is-guaranteed) · [What it does not do](#what-it-does-not-do)

## Do I need it?

Only if you seed files of your own and want nothing of that to leave around the VPN. To download and seed as with any
torrent client you need neither a VPN nor this page.

Most clients let you *prefer* a network interface. BoltTorrent **binds** every socket of Air to one adapter: trackers,
peers, DNS, DHT and uTP all leave from the adapter's own address with `IP_UNICAST_IF` set (`IP_BOUND_IF` on a Mac,
`SO_BINDTOIFINDEX` on Linux), so the system has no other route to pick.

## Switch it on

In **Settings → VPN** press **Use** beside your VPN and choose **Only my seeds**. A program's adapter, a file and a proxy will all do.

Or pick an adapter by its name: in **Settings → Network**, at the end of the page, switch on **Seed through a VPN** and take it from the
list under the switch. No restart is needed. If the one you pick does not look like a VPN, the page says so: peers and trackers would
see your ordinary address.

From then on the add dialog asks whether a torrent is for downloading or for seeding your files through the VPN. For
seeding it asks for the folder with your files and shows at once whether every file is there and has the right size. The
files are checked before seeding starts.

Both kinds stand in one list. If you prefer a tab for each, there is a switch in **Settings → Layout**.

To turn it off again, remove its torrents from the list first. After that the window does not mention it any more.

## Two networks

| | **Regular network** | **Air**, seeding through a VPN |
| --- | --- | --- |
| For | Everything a torrent client does: `.torrent`, magnet or http link, a queue, seeding up to a ratio | Seeding your own files, for example a release you published |
| Network | Your regular connection, with DHT, PEX, UPnP / NAT-PMP, LSD and optional I2P or SOCKS5 | Only the adapter you pick, with a kill switch. DHT and uTP off by default |
| Files | Written only to the download folder; never touches Air's files | Checked before seeding starts and opened read-only; nothing is ever downloaded |
| If the VPN drops | Carries on | Stops at once, no announces, resumes on its own |

The two run in engine sessions of their own. A magnet or http link is looked up in the network it goes to. For seeding
through the VPN that is the adapter, so without the adapter such a link cannot be opened.

## When the VPN drops

- The sockets are tied to the adapter, so nothing can get out another way from the first moment
- Within a second BoltTorrent sees that the adapter is gone or has another address. Air's session stops, its port closes
  and nothing is announced, even while the program is busy with a long command
- Downloads go on over your regular connection
- When the adapter comes back, Air resumes by itself. The gap is hatched on the graph

**Air health** says why seeding runs or stands: the adapter, the port, incoming peers, trackers and the last day by the
hour. Open it from **Tools → Air health…** in Classic or from the command palette (Ctrl+P).

## Which VPNs work

Any adapter that has an address and that Windows lists in Network Connections: WireGuard, OpenVPN (Wintun or TAP),
Tailscale and other VPN or tunnel adapters. On a Mac those are the `utun` interfaces the VPN app makes. On Linux it is
any interface that is up and has an address.

Also a [WireGuard or AmneziaWG file](#a-wireguard-or-amneziawg-file) that BoltTorrent connects by itself, and a
[proxy](#another-proxy). What this part says of adapters is about the first kind.

## On Linux

The list in **Settings → Network** shows each interface under its own name and marks the tunnels as VPN. `ip -br address`
in a terminal shows the same names. A name is taken exactly as it is written: `wg0` and `WG0` are two interfaces.

| VPN | The name to pick |
| --- | --- |
| WireGuard with `wg-quick` | The name of its file: `/etc/wireguard/wg0.conf` makes `wg0` |
| WireGuard in NetworkManager | The interface name of the connection. `nmcli connection import type wireguard file wg0.conf` makes `wg0` |
| OpenVPN | `tun0`, or `tun1` when that is taken. For a name of its own, put `dev vpn0` and `dev-type tun` into the `.ovpn` file |
| A VPN provider's app | What the app makes, for example `proton0` or `wg0-mullvad` |

Names like `tun0`, `tap0` and `ppp0` go to whichever VPN connects first. BoltTorrent remembers which VPN Air went through
under such a name: its network, and the connection's name in NetworkManager. When plainly another VPN has it, Air stops and
asks before anything is sent. A new address from the same VPN, or another server of the same provider, is no question. A
name of its own, as in the table, saves you the question.

Set up in the usual way, a VPN takes everything on the computer, your downloads too. Air needs nothing more.

### Only Air through the VPN

Air does not need the VPN to be the way out for the rest of the computer. With `wg-quick`, take the `DNS` line out of the file and
add three lines to `[Interface]`. `10.2.0.2` stands for the address in your `Address` line:

```ini
Table = 51820
PostUp = ip rule add from 10.2.0.2 table 51820
PreDown = ip rule del from 10.2.0.2 table 51820
```

If the tunnel has an IPv6 address, add the same for it with `ip -6 rule`.

Do not leave the rule out. BoltTorrent ties everything it sends to the interface, but some answers are the system's own: when
a packet comes to a port that nobody has open, Linux turns the sender away by itself. Without the rule that answer goes out
over your ordinary connection, with the tunnel's address and the peer's on it.

While Air runs, BoltTorrent keeps its own port occupied, with DHT and uTP on or off, so that a peer who tries it is not
answered that way. What is left are the moments when Air is stopped, starts or starts again, and packets that come late,
after a connection is over. Only the rule covers those. **Air health** says when it is missing and has the command that adds
it until the VPN connects again.

With OpenVPN, `pull-filter ignore redirect-gateway` in the `.ovpn` file keeps the rest of the computer outside. In
NetworkManager it is "Use this connection only for resources on its network". Both need the rule too, and a route for it to
lead to: `ip route add default dev tun0 table 51820`.

### What it needs

- Linux 5.7 or newer. An older one lets only an administrator tie a connection to an interface. Air does not start then and
  says why
- In a container, the right `NET_RAW`, if the container's settings took it away
- For downloads tied to an adapter, BoltTorrent asks systemd-resolved or NetworkManager for that adapter's DNS servers.
  Without them it takes from `/etc/resolv.conf` what is reached through the adapter, else 1.1.1.1 and 8.8.8.8, through the
  adapter too. Air uses the `dns` line of the [configuration file](INSTALL.md#the-configuration-file). **Ask the system for
  tracker addresses** in **Settings → Network** changes this for downloads on an ordinary adapter, never for a VPN's or for Air

`tools/linux/leak-test.sh` in the source code checks all this with two small networks of its own, one behind a provider and
one behind WireGuard: while the tunnel comes, changes, disappears and returns, the provider's side may see the tunnel's
own packets and nothing else. It also counts what is left without the rule.

## Can peers reach you

**Settings → Network** answers it under **Can peers reach Air?** The answer comes about ten minutes after Air started.

- If your VPN forwards a port to you, enter it as **Port for incoming connections**
- If the port is seen outside under another number, put that number into `announce_port` of the
  [configuration file](INSTALL.md#the-configuration-file)
- If the VPN forwards no port, no peer can connect to you. You still reach the peers whose own port is open

Air never asks the router to open a port: that would not go through the adapter.

## A release on a private tracker

After you publish, download the `.torrent` **from your own upload's page**, because that copy carries your personal key.
Seed that one. BoltTorrent verifies the pieces and reports a complete source (`left=0`) to the tracker.

## What is guaranteed

For **Air**, every byte goes through the adapter:

| What | How |
| --- | --- |
| Outgoing sockets (trackers, peers, DNS) | Bound to the adapter: its IP as the source address plus `IP_UNICAST_IF` (`IP_BOUND_IF` on a Mac, `SO_BINDTOIFINDEX` on Linux), so no other interface can carry them |
| Incoming connections | Listened for on the adapter's address only, never `0.0.0.0` |
| Tracker names | Resolved by BoltTorrent's own DNS client through the adapter; the system resolver is not used |
| Magnet and http links | Only inside Air's live session: trackers, DHT and the http fetch all go through the adapter |
| DHT and uTP | Off by default; when on, bound to the adapter |
| Refusals the system sends by itself | On Linux they need [a rule](#only-air-through-the-vpn) when the VPN is not the way out for the whole computer. Air health says when it is missing |
| LSD, UPnP, NAT-PMP, I2P, the proxy, web seeds | Never used: that traffic would not go through the adapter |
| Adapter lost or its IP changed | Checked every second. Air's session stops, its port closes, no announces; it restarts by itself when the adapter is back |
| Air's files | Read-only storage and no downloading for every Air torrent. A hash mismatch is an error, and nothing is reported to the tracker |

And for both networks:

| What | How |
| --- | --- |
| Downloaded files | Written only to the chosen download folder. Deleting a download with its files never touches Air's files |
| Player and local API | A server on `127.0.0.1` only: a random token in the player's paths; the API is opt-in and checks `Host` |
| Web UI | Off by default. Set to answer any device, it closes connections that arrive on Air's adapter at once; it answers there only if you pick that adapter's address yourself. Its port is forwarded only on the regular network |
| App traffic | Updates, e-mail, RSS, search plugins and DynDNS use the regular network; nothing of them is bound to Air's adapter |
| Restart | BoltTorrent restores the list itself: nothing starts before it has its network, storage and place in the queue |

A way around any of this is a security problem: [SECURITY.md](../SECURITY.md) says how to report it.

## What it does not do

- It does not hide what you share: peers and trackers see the address of your VPN
- It does not open a port at your VPN, unless the VPN gives one [when it is asked](#the-port-for-incoming-peers)
- It does not cover the rest of the program: downloads, updates, RSS, search and e-mail use your regular connection
