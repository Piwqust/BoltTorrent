# Changelog

What changes for you in each version. BoltTorrent shows the same list in **Settings → General →
Updates** before you install a version. The list in Russian: [CHANGELOG.ru.md](CHANGELOG.ru.md).

<!-- One "## X.Y.Z — YYYY-MM-DD" per version, newest first, with plain "- " items: one change each,
in the words of the person using BoltTorrent. bolttorrent-sign puts the items of the released version into
the signed update file, and the release page is made from them (.github/workflows/release.yml). -->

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
