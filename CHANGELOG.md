# Changelog

What changes for you in each version. BoltTorrent shows the same list in **Settings → General →
Updates** before you install a version. The list in Russian: [CHANGELOG.ru.md](CHANGELOG.ru.md).

<!-- One "## X.Y.Z — YYYY-MM-DD" per version, newest first, with plain "- " items: one change each,
in the words of the person using BoltTorrent. bolttorrent-sign puts the items of the released version into
the signed update file, and the release page is made from them (.github/workflows/release.yml). -->

## 2.2.0 — 2026-12-17

Please update from 2.1.0: its updater could leave the program folder to be deleted at the next sign-in.

- Updates are safe: they never delete the installed program, wait until files are moved, and start
  BoltTorrent again if something goes wrong.
- A tracker can no longer learn, through its certificate, the address that Air or a proxy hides. A
  tracker whose certificate chain is incomplete is refused.
- Torrents come over from qBittorrent with their folders, trackers, categories, limits and counters
  (**Settings → Downloads**, or the line over an empty Intake).
- Air's VPN adapter is picked from a list in **Settings → Network** and changes without a restart.
- Files you deleted or moved by hand are not downloaded again by themselves; the torrent says what is
  missing.
- Skipped files take no disk space, and finished files open in other programs while they seed.
- Finished downloads reach their folder even after a restart or a missing drive. While files are moved,
  the download says so, shows how far it is, and the computer does not go to sleep.
- Removing with files tells what could not be deleted, and never deletes for good without asking.
- Before a seeding limit deletes downloads that have already reached it, BoltTorrent asks, and can apply
  it only from now on. "Resume all" leaves finished downloads and their limits alone.
- A download no longer stays at 99% after a pause, connections hold longer, slow web seeds work, and a
  crafted magnet link or .torrent cannot take the program down.
- Several magnet links are looked up at once, so a dead one no longer holds up the rest.
- The blocklist loads even if the network comes up late, is refreshed daily and reads eMule lists.
- After sleep, torrents find their peers again at once.
- The time the computer was asleep no longer counts toward seeding limits.
- Windows warns a minute before sleep or shutdown after downloads, with a Cancel button.
- Lists with thousands of torrents, files, peers and articles stay quick, and long lists start several
  times faster. In the add dialog the wheel over a long file list moves only the list.
- The lock covers every window and stays after a restart. Panel windows go to the tray and come back
  with the main one.
- RSS rules without feeds take nothing, failed downloads are tried again, and the same torrent is never
  taken twice.
- Web UI: works behind an HTTPS proxy, uses far less traffic, survives a wrong port or certificate, and
  saving one setting in a qBittorrent client no longer changes others.
- Settings say "Saved" only once it is saved, quick changes do not undo each other, and a damaged
  settings file no longer resets everything.
- Categories can be renamed. Adding several torrents shows "1 of 20" and offers "Cancel all".
- Removing a tracker or a category can be undone. Errors from the engine are explained in Russian too.
- One broken search plugin no longer stops the others, and Python from the Microsoft Store is found.

## 2.1.0 — 2026-12-16

The first release on GitHub.

- Two networks in one client: Air seeds your own files only through the adapter you choose, with a
  kill switch, and Intake downloads on your regular connection.
- Automatic updates: BoltTorrent finds new versions on GitHub, checks their signature and installs them
  when you quit or while it sits in the tray. You can have it only tell you, or never check.
- Two looks, Tablo and Classic, each light and dark, in English and Russian.
- What qBittorrent 5.3.1 can do, including its Web UI and WebAPI: VueTorrent, Sonarr, Radarr and phone
  apps connect as they would to qBittorrent.
- Search across Torznab indexers and search plugins, RSS with download rules, watch folders, speed
  limits on a schedule.
- Statistics, awards, the Air health window and the What to fix list with a button for each problem.
- An installer for your user only, without administrator rights, and a portable zip.
