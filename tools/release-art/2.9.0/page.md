<!-- of the source: docs/releases/2.9.0.md is written from this by py -3.12 tools/films/release_page.py 2.9.0 -->
# BoltTorrent 2.9.0: a thousand torrents in 44 MB

![BoltTorrent 2.9.0: a thousand torrents in 44 MB](../media/releases/2.9.0/cover.svg)

A long list takes less than half of the memory it took, and reaches its trackers in seconds after a start. The rows are a table with a
picture of what is inside, the VPN has a page with one switch, and trophies no longer do the same thing every time.

<table>
<tr>
<td width="50%" valign="top">{{film rows | Files that say only MKV, FLAC or EXE leap out of the list and open into what is in them: a lighthouse from a film, the cover of an album, a photo of a lake. They go back to their rows, and a press on a heading sorts the table}}<br><b>A list you read at a glance.</b> Every row shows what is in it: the icon of the program, a frame of the film, the cover of the album, taken from the file itself. Downloads are blue, seeds are white and lemon, and the columns have headings. Press one to sort.</td>
<td width="50%" valign="top">{{film light | A thousand lit discs stand for a thousand torrents, 114 MB in 2.8.2. In 2.9 all of them fall asleep but the few that somebody asks for, and it is 44 MB. In the tray it goes down to 4 to 10 MB}}<br><b>Less memory.</b> With a thousand torrents BoltTorrent takes 44 MB. The last version took 114. A torrent that nobody asks for costs next to nothing now, and in the tray a short list needs 4 to 10 MB.</td>
</tr>
<tr>
<td valign="top">{{film vpn | A switch goes over the address 203.0.113.24 and others see 185.65.134.12. When the VPN goes away everything turns amber and three torrents wait. It comes back, and a strip keeps the time it was gone}}<br><b>One switch for the VPN.</b> <b>Settings → VPN</b> says whether your address is hidden and which one others see. When the VPN goes away your torrents wait for it, and a strip shows when that happened in the last 7 days. <a href="../VPN.md">How it works</a></td>
<td valign="top">{{film trackers | Four trackers with a thousand torrents before each. In 2.8.2 every torrent finds out for itself that three are down: two minutes. In 2.9 one torrent knocks, three shutters come down for all, and the rest go to the tracker that works: ten seconds}}<br><b>Trackers in ten seconds.</b> A tracker that is down is found out once for all the torrents that have it. With a thousand torrents and three dead trackers in each, the one that works used to hear of the last torrent after two minutes. Now it takes ten seconds.</td>
</tr>
<tr>
<td valign="top">{{film awards | Point at the magnet trophy and a cube jumps from one arm to the other. Point again: its poles change and the cubes hang in the air. Then the planet comes, and its moon rides the ring}}<br><b>Trophies that surprise.</b> Point at a trophy and you do not know what it will do. Eleven of them have a second play, and the rocket and the planet have new ones. The same one never comes twice in a row.</td>
<td valign="top">{{film search | A list of sources stands beside the categories. Open Films is chosen, Search is pressed, and four answers come, all from Open Films, in a tab of their own}}<br><b>Choose where to search.</b> Beside the categories you pick the source: the ones you enabled, all plugins, the Internet Archive, or a single indexer. The list opens at the one you chose. By <a href="https://github.com/faahiero">@faahiero</a>.</td>
</tr>
</table>

**Three more** in two groups. A click opens a group, and each line in it shows its film.

<details>
<summary><b>The window</b>: a wave of light after an update, and a wind in the trees</summary>
<br>

<div align="right">

{{open update | An update you can see. A wave of light, and the new version is there | Update and restart is pressed. A broad band of lime and lemon light rises from the foot of the window to the top, and behind it stands the new version with the same filter and the same torrent.}}
A wave of lime light rises through the window and leaves the new version behind. On Windows the window also stays where it is while the files change, with the same tab, torrent, filters, search and scroll. The light comes with this update already. The rest you will see from the next one on.

{{shut}}
{{open marks | A light wind in the trees. Point at a sprout or a grove | The pointer goes along a sprout, a tree, a flag and a forest, and they sway one after the other as in a light wind from its side. A leaf falls. In the bar above, the needle of the gauge swings when the pointer stops there.}}
The marks of the milestones sway from the side your pointer came from, and now and then a leaf comes down. The other icons stand still: a few move, softly, when you stop on them.

{{shut}}

</div>

</details>

<details>
<summary><b>The network</b>: trackers behind a proxy program</summary>
<br>

<div align="right">

{{open dns | Trackers behind a proxy in TUN mode. Ask the system for their addresses | The name of a tracker runs against the gate of a proxy program and comes back. A setting is turned on, the name goes to the system and comes out as an address, and the tracker answers through Ethernet.}}
A program such as Mihomo lets no DNS out through your Ethernet, so downloads tied to that adapter never found their trackers. **Settings → Network → Ask the system for tracker addresses** helps. Trackers and peers are still connected to through that adapter only.

{{shut}}

</div>

</details>

**Also:** peers can be selected, several at once, to copy their addresses or ban them, and in Classic the columns of Trackers are dragged like the others. Pause, play and the folder come up under the pointer in a row. Saving a change no longer holds up the window or the Web UI on a slow disk. While a long list loads, no download begins before its turn. Downloads ask their trackers before finished torrents do. On Windows BoltTorrent takes 40 MB less on the disk: the very first window of the program, which nobody opens any more, is gone.

Thank you to **@faahiero**, who made the choice of sources in Search (#84). **@redfieldw** found out why trackers stayed silent behind Mihomo (#83), and **@haasinc42** missed the selection of peers (#92). **@UkrZilla** read our code and wrote down what was weak in it (#85 to #91): that is where the saves off the lock come from.

<!-- only here -->
[Download](https://github.com/Piwqust/BoltTorrent/releases/tag/v2.9.0) · [All changes](../../CHANGELOG.md)
<!-- /only here -->
