# Web UI, API and a remote qBittorrent

[Back to the README](../README.md)

- **Control BoltTorrent from a phone, a browser or another program:** [switch on the Web UI](#switch-on-the-web-ui),
  [connect Sonarr, Radarr, VueTorrent or a phone](#connect-sonarr-radarr-vuetorrent-or-a-phone)
- **Write a script:** [the WebAPI of qBittorrent](#the-webapi-of-qbittorrent) and
  [what BoltTorrent adds to it](#what-bolttorrent-adds-to-the-webapi), or [the local HTTP API](#the-local-http-api)
- **See a qBittorrent on another computer** in BoltTorrent's window: [a remote qBittorrent](#a-remote-qbittorrent)

For a computer without a screen there is [the server](SERVER.md): the same Web UI, and no window behind it.

Both the Web UI and the local API are off until you switch them on, in **Settings → Remote access**.

## Switch on the Web UI

1. In **Settings → Remote access** switch on **Turn on the Web UI**.
2. Set a **Password** of at least 6 characters. Nobody can sign in until there is one. The user name is `admin` unless you
   change it.
3. Open `http://<address of this computer>:8080/`, or press **Open Web UI**.

- **Who can connect** says from where: any device, only this computer, or one network
- The port is 8080, as in qBittorrent. If another program has it, choose the next one
- With **HTTPS** give a certificate and its key in PEM files. Without it the password travels unprotected: fine at home, but
  do not open the port to the internet that way
- After 5 wrong passwords in a row an address is banned for an hour. Both numbers are settings
- **Stay signed in** on the sign-in page keeps you signed in after the browser is closed, for as long as the session timeout in the settings
  says, counted from your last visit (with a timeout of 0, a year). Leave it off on a computer that others use. After a restart of
  BoltTorrent everybody signs in again. Other programs can ask for it with `bolt_stay_signed_in=true` in `auth/login`
- The page has the two looks of the program's window: **Classic**, a table as in qBittorrent, opens first, **Tablo** is one
  button away. The browser remembers which. Light or dark follows the device, the colours are the themes chosen in the window,
  until you choose others under **Appearance** in the page's **Settings**. The size of the text (90 to 130 %) and its font are chosen
  there too: BoltTorrent's own, the device's, or any other that is installed on the device, by its name. All of it is kept in the
  browser: a phone and a computer can look different. On a phone the main buttons are at the bottom, and holding a torrent begins to select several
- In a torrent's details, **Trackers** adds trackers, changes an address and removes one. To give trackers to several torrents, select
  them and choose **Add trackers…** in the menu. An address is shown without your personal key until you change it. For new downloads the page's **Settings** have a list of
  their own, **Add these trackers to new downloads**
- Files from ordinary links stand in the page's list among the torrents, with the site they come from. **Add** takes such a link as well, on a server too, and a file that is
  stopped or failing has **Use a new link…** in its details and its menu
- The page of its own can be replaced by another web UI for qBittorrent, such as VueTorrent (**Alternative Web UI**)
- There are also: no sign-in for this computer or for chosen subnets, a reverse proxy, CSRF and `Host` checks, extra HTTP
  headers, forwarding the port on the router, a dynamic DNS name

The Web UI belongs to the regular network. Torrents seeded through the VPN are listed too, and their rules still apply.
What it does on the VPN's adapter: [What is guaranteed](VPN.md#what-is-guaranteed).

## Connect Sonarr, Radarr, VueTorrent or a phone

Add BoltTorrent in the other program as a **qBittorrent**: the address of this computer, the port, the user name and the
password from the Web UI. VueTorrent, Sonarr, Radarr, Prowlarr and phone apps connect as they would to qBittorrent 5.3.1.

A category that such a program asks for is made if it is not there.

## The WebAPI of qBittorrent

BoltTorrent speaks qBittorrent's WebAPI v2 (it answers as qBittorrent 5.3.1, WebAPI 2.16.2) under `/api/v2/`, with the same
sign-in. What is different:

- `torrents/add` always adds to the regular network. A torrent for seeding through the VPN is added in the window
- `torrents/setDownloadPath` is refused: unfinished downloads have one folder for all, or one for a category
- Files downloaded by an ordinary link are not torrents and are not in the lists. They have [calls of their own](#files-from-links). A link in
  `torrents/add` that gives such a file is one that failed, unless `bolttorrent_files=true` is sent with it
- With removed files set to go to the Recycle Bin, a file that does not fit there stays: nobody may be at the computer to
  answer Windows

`torrents/trackers` returns full tracker URLs with personal keys, as qBittorrent does, so a client can send them back. The
window, the logs and the built-in page show them masked (`bolttorrent_masked_url`). Send the full address in `origUrl` (or
`url`) for `torrents/editTracker` and in `urls` for `torrents/removeTrackers`. A masked address works only if it identifies
one tracker on each matching torrent. An ambiguous address returns HTTP 409. Use a full URL for `newUrl`. An address with a
`|` in it can be sent to `torrents/removeTrackers` percent-encoded, as qBittorrent 5 wants it, or as it is.

`torrents/start` never asks a question. A torrent named in `hashes` that stopped at its limit seeds on without limits, unless
the same call also starts a paused one. `hashes=all` leaves torrents at their limits stopped.

## What BoltTorrent adds to the WebAPI

[Fields of a torrent](#fields-of-a-torrent) · [Fields of a file](#fields-of-a-file) · [Files](#files) ·
[Files from links](#files-from-links) · [Folders and checks](#folders-and-checks) · [Trackers](#trackers) · [Peers from the DHT](#peers-from-the-dht) ·
[Peers added by hand](#peers-added-by-hand) ·
[Peers that are called back](#peers-that-are-called-back) ·
[Logs](#logs) · [Settings](#settings) · [The state of the program](#the-state-of-the-program)

qBittorrent's clients skip the fields they do not know.

### Fields of a torrent

In `torrents/info` and `sync/maindata`, beside qBittorrent's own:

| Field | Meaning |
| --- | --- |
| `stop_reason` | why the torrent is stopped, see below |
| `tracker_status` | `working`, `updating`, `not_working`, `not_contacted` or `disabled`. One working tracker is enough for `working` |
| `trackers_working` | how many trackers work |
| `tracker_msg` | a warning from a working tracker or, if all failed, the first error |
| `bolttorrent_kind` | `air` for a torrent seeded through the VPN, `intake` for any other |
| `bolttorrent_waits` | what a torrent in the state `checkingResumeData` waits for: `load` (the list is being opened) or `check` |
| `bolttorrent_asked` | what was asked of it and has not begun yet: `stop`, `start` or `recheck`, otherwise null |
| `bolttorrent_check_paused` | its check was paused midway and starts over when it is resumed |
| `bolttorrent_unchecked` | bytes of a running download that are on the disk and not checked yet |
| `bolttorrent_unchecked_progress` | how far that check is, from 0 to 1; null while it waits |
| `bolttorrent_reserved` | in the state `allocating` (room for whole files is being taken on the disk): how much of it is taken, from 0 to 1; otherwise null |

`torrents/stop`, `start`, `recheck`, `setForceStart` and `setComplete` answer within a second, also while the engine is busy with a long
check or a big list. What it has not come to yet stands in `bolttorrent_asked`; `state` stays the true one. A refusal that comes
later goes to the log.

`stop_reason` is one word, and empty for a torrent that is not stopped:

| `stop_reason` | The torrent |
| --- | --- |
| `limit` | reached its share limit (`max_ratio`, `max_seeding_time` or `max_inactive_seeding_time`) |
| `user` | was paused by hand |
| `pause_all` | was paused together with all the others |
| `session` | waits for the paused session |
| `low_disk` | has too little free space on its disk |
| `partial_files` | has only part of its files in the folder chosen for it |
| `no_files` | has no file chosen, added so or with `torrents/filePrio` 0 for every file, and does not run before some are. One that ran before goes on by itself then |
| `queue` | waits its turn in the queue |

### Fields of a file

In `torrents/files`:

| Field | Meaning |
| --- | --- |
| `bolttorrent_check` | while the files are checked: `waiting`, `checking`, `checked` or `unreadable` |
| `bolttorrent_checked` | what a check of chosen files found, see [Files](#files) |
| `bolttorrent_deleted` | `true` for a file deleted from the disk while the rest is seeded |
| `bolttorrent_apart` | `true` for a file left out of which only the parts its neighbours need are kept, in a folder of their own. `progress` counts them |

### Files

`POST torrents/deleteFiles` with `hash` and `id` (file ids joined with `|`, as in `torrents/filePrio`) deletes these files from
the disk and keeps seeding the rest. They go to the Recycle Bin or are deleted for good, as the setting for removed files says.
The answer has the number of `deleted` files, of those that `were_gone` from the disk already and are only noted as deleted, and
lists those `kept` on the disk, with the reason. A request for a file another torrent uses, a file seeded through the VPN
or one that may not have come from this torrent in full (it may be your own under that name) returns HTTP 409 and deletes nothing.
So does one for files that are not there while none of the torrent's files is in its folder: their drive may only be away. With `mayBeAway=true` you say that they are gone: they are noted
as deleted, and removing the torrent with its files leaves them where they are if they turn up. When no chosen file is left, the torrent stays in the list, stopped, with no files chosen.
`torrents/filePrio` with a priority above 0 downloads a deleted file again.

`POST torrents/recheckFiles` with `hash` and `id` checks these files and no others: only the pieces that touch them are read,
ahead of the checks that run in the background. A paused torrent stays paused. When it is done, the file's
`bolttorrent_checked` has the `result` (`whole`, `longer`, `unsure`, `damaged`, `partial`, `missing` or `unreadable`), the bytes
found `good`, the `extra` bytes after its end, and, for bytes that cannot be confirmed (`unsure`), the neighbouring files they
depend on (`hangs_on`). With `cutExtra=true` a file that is good and longer than it should be loses the extra bytes; without it
nothing on the disk changes. `POST torrents/stopRecheckFiles` with `hash` stops the check.

### Files from links

A link to a file that is no torrent downloads too. Programs such as Sonarr take every row they are given for a torrent, so these files are never in
`torrents/info` or `sync/maindata`, and no call under `torrents/` is for them, except that stopping or starting `all` holds for them as well.

`GET direct/list` returns them in the order of the list. Of a link only the host is told: the rest can hold a key.

| Field | Meaning |
| --- | --- |
| `id`, `name`, `host`, `folder`, `category`, `tags` | `id` looks like an info hash and is the download's in all these calls |
| `state` | `downloading`, `retrying` (it failed and is asked for again by itself), `queued`, `paused`, `waiting_network`, `error` or `done` |
| `stop_reason` | as [for a torrent](#fields-of-a-torrent): `user`, `pause_all`, `session`, `low_disk` or `queue` |
| `error`, `retry` | why it stopped; or `in` how many seconds it is asked for again, after how many `tries`, and the `reason` |
| `size`, `progress`, `eta` | null while the server does not say how large the file is; `progress` is from 0 to 1, `eta` in seconds |
| `downloaded`, `speed`, `connections` | bytes on the disk, bytes a second, and how many connections bring it |
| `resumes` | false: this server sends a file only whole, so after a pause it starts over |
| `needs_sign_in` | its link came with a sign-in that is gone, as after a restart: give it one with `direct/useLink` |
| `added_on`, `completion_on` | Unix time |

`link` in the calls below is an http(s) link, or a request copied in a browser with **Copy as cURL** (bash or cmd) for a file behind a sign-in. The command is read and never run.
Its cookies, and a name and password in the address of any link, are kept in memory only, go to that site alone and are in no answer. Use HTTPS for the Web UI when you send one over a network.

| Call (all `POST`) | What it does |
| --- | --- |
| `direct/add` with `link` | opens the http(s) link, adds what it gives and returns its `id`. A `.torrent` or a magnet link behind it is added as a torrent, and `torrent` is true. `savepath` (a full path), `category`, `tags`, `stopped` and `autoTMM` are as in `torrents/add`. A link that gives nothing is refused with the reason (409) |
| `direct/pause`, `direct/resume` with `ids` (or `all`) | `resume` also asks again for one that stopped with an error |
| `direct/remove` with `ids` (or `all`) | takes them off the list, with `deleteFiles=true` the files too |
| `direct/checkLink` with `id`, `link` | what another link would give for a file that is not whole yet, for one that expired. Changes nothing. `fits` is `fresh`, `same`, `unknown`, `other_date`, `other_version`, `other_size` or `only_whole`; `sure` says that nothing can be lost, `goes_on` that what is on the disk can stay |
| `direct/useLink` with `id`, `link`, `seen` | goes on from that link. `seen` is the `fits` that was agreed to: when it is worse by now, nothing changes (409). `startOver=true` begins the file anew and throws away what is there |

### Folders and checks

| Call | What it does |
| --- | --- |
| `POST torrents/setContentPath` with `hash`, `path` | points a torrent at a folder that already holds its files, maybe under another name. The files are checked there by reading only, and nothing is moved (`torrents/setLocation` moves). The answer says what was found: `files`, `found`, `verified`, `missing` and more, with a `summary` in words. If nothing is found, the torrent stays where it was (HTTP 409) |
| `POST torrents/downloadRest` with `hash` | downloads what was missing there |
| `POST torrents/checkFirst` with `hashes` | moves torrents to the front of the line of checks |
| `GET torrents/completionReport` with `hashes` | what marking downloads as complete would claim, by the names and sizes of their files. Changes nothing |
| `POST torrents/setComplete` with `hashes`, `confirm=true` | takes downloads as complete without reading their files. Each piece is checked before it is first sent. If a chosen file is missing or has another size, none of them is marked (HTTP 409). `hashes=all` is refused |

### Trackers

`POST torrents/replaceTrackers` with `hashes` (or `all`), `from` and `to` replaces the start of tracker URLs in many torrents at
once and keeps the rest of each URL with its key, for example `from=http://tracker.example` and `to=https://tracker.example`. The
list is saved once. The answer counts the changed `torrents` and `trackers` and lists in `failed` the torrents that kept theirs,
with the reason.

In `torrents/trackers`, `min_announce` is how many seconds it takes until the tracker allows an announce (0: now), and `next_announce` how
many until the next one is made. `torrents/reannounce` during that time is not refused: the announce waits until it is allowed, and
`next_announce` becomes that time.

### Peers from the DHT

`POST torrents/searchDht` with `hashes` (or `all`) looks for peers in the DHT at once, without announcing to trackers. For each
torrent the `result` is `started`, `running`, `too_soon` (with `wait_secs`; one search every 20 seconds), `too_many`, `no_nodes`,
`not_searching` or `refused` with a `reason`. Private torrents and those in Air are always refused. When a search ends, its entry
in `log/main?hash=` has `bolt_found` and `bolt_new`: how many peers it found and how many of them the torrent did not know.

### Peers added by hand

`POST torrents/addPeers` answers as qBittorrent does, with `added` and `failed` for each torrent. One that takes no peers says why
in `bolttorrent_error`, and the others of the request get theirs. A private torrent always refuses: its peers come only from its
trackers.

### Peers that are called back

`sync/torrentPeers` has `bolttorrent_reconnecting` beside `peers`: the addresses of useful peers that dropped off, each with
the seconds until the torrent connects to it again by itself. They are not in `peers`, which holds the connected ones only.
Each of `peers` has `bolttorrent_provider`, whom its address belongs to, or an empty string while `bolttorrent_resolve_peer_providers` is off.

### Logs

`log/main` with `hash` (a torrent's info hash), `peer` (`ip:port`, or an address alone for all its ports), or both returns that
torrent's or peer's log instead of the application log. The entries keep qBittorrent's fields and add `bolt_topic` (`tracker`,
`dht`, `peer`, `ban`, `piece` or `torrent`), `bolt_peer` and `bolt_hash`. They hold tracker names only, never keys. The log is kept
in memory: up to 900 entries per torrent and 50,000 in all.

### Settings

`app/exportSettings` returns the file of **Settings → General → Export settings…**, without passwords. `parts` takes any of
`settings`, `categories`, `tags`, `rss`, `schedule`, `webui`, `remotes` and `torrents`, separated by commas; all but the torrents
when it is missing.

`POST app/importSettings` takes such a file as multipart form data (up to 64 MB) with the same `parts`, `secrets=true` for the
passwords in it and `folders`, a JSON object of folders in the file and the ones here. `preview=true` returns what would change
and changes nothing.

`use_unwanted_folder` is always false: BoltTorrent makes no `.unwanted`. The parts of files that are not chosen lie where
**Settings → Downloads → Parts of unchosen files** says, which the Web API does not change.

`app/preferences` and `app/setPreferences` have these besides qBittorrent's:

| Key | Setting |
| --- | --- |
| `bolttorrent_incomplete_files_ext` | the ending of unfinished files, such as `.part`; `incomplete_files_ext` turns it on and off |
| `bolttorrent_sequential_download` | new downloads take their pieces in order; `sequentialDownload` of `torrents/add` wins over it |
| `bolttorrent_write_over_other_files` | a new download writes over a longer file with other contents that lies in the place of one of its own. Off: it stops and asks |
| `bolttorrent_first_last_piece_prio` | new downloads take the first and last pieces of each file first; `firstLastPiecePrio` wins over it |
| `proxy_rss` (qBittorrent's) | feeds go through the SOCKS5 proxy, here with the indexers and the search of archive.org |
| `bolttorrent_resolve_peer_providers` | show whom the addresses of peers belong to |
| `bolttorrent_use_system_proxy` | use the proxy of `HTTP_PROXY` and `HTTPS_PROXY` |
| `bolttorrent_use_system_dns` | downloads tied to a network adapter ask the system for the addresses of trackers |
| `bolttorrent_verify_on_upload` | seed at once and check each piece on its first upload |
| `bolttorrent_trust_after_sample` | with it, check only a few pieces of each torrent; when they are right, the rest are sent without being read whole first |
| `bolttorrent_read_mode` | the read cache: `off`, `asked`, `ahead` or `whole`. qBittorrent's `disk_cache` turns it on and sets its memory, 0 turns it off |
| `bolttorrent_read_cache_mib` | its memory, 1 to 4096 MiB |
| `bolttorrent_longest_read_kib` | the longest single read, 64 to 8192 KiB |
| `bolttorrent_remembered_peers` | how many useful peers a torrent remembers, to connect to them again by itself: 0 to 500, 0 turns it off |
| `bolttorrent_search_when_slow` | a download slower than its share of the channel looks for more peers |
| `bolttorrent_ban_hidden_progress` | ban a peer that takes much and reports less than half of it, until the program is closed. `banned_IPs` has such addresses too, and one left out of it is let in again |
| `bolttorrent_seed_rotation` | “Rarest downloads first” |
| `bolttorrent_seed_rotation_interval` | minutes between two comparisons |
| `bolttorrent_seed_rotation_min_active` | minutes each torrent seeds at least |

qBittorrent's `max_active_checking_torrents` is 1 to 4 here.

### The tracker list from the web

`add_trackers_from_url_enabled` and `add_trackers_url` are qBittorrent's, and `add_trackers_url_list` is the list as it came last. `app/trackerList` tells
how that went: the number of `trackers`, the `age` in seconds (null before the first answer) and the `error` of the last try, or null.
`app/loadTrackerList` (`POST`) fetches it now, waits for it and returns the number of `trackers`, or says why it failed (409).

### The VPN

`app/vpn` returns what **Settings → VPN** shows: `ways`, those in use first, and whether the VPN can be turned off (`can_leave`) and
whether that would show other people your usual address (`exposes`). A way has an `id`, a `name`, its `kind` (`adapter`, `proxy`,
`wireguard` or `amneziawg`), a `state` (`off`, `ready`, `on`, `connecting`, `lost` with a `why`, or `gone`), the address others see
(`seen`) and what it does to yours (`hides`: `yes`, `no`, `past` or `unknown`). Keys and passwords are never in it.

| Call (all `POST`) | What it does |
| --- | --- |
| `app/vpnUse` with `way` | the downloads go through it, once it answers. If it does not, the answer says why and nothing changes |
| `app/vpnOff` | back to what was chosen before. It does not ask: look at `exposes` first |
| `app/vpnUndo` | takes back the last use, turning off or removal, for a minute |
| `app/vpnAdd` with `file` (the text of a `.conf`) and `name`, or with `proxy` (`127.0.0.1:1080`) | keeps it and returns its `way` |
| `app/vpnRemove` with `way` | forgets one that is not in use |

### The state of the program

`transfer/info` and the `server_state` of `sync/maindata` have a few more objects:

| Object | What is in it |
| --- | --- |
| `bolt_startup` | how far a long start is: the `step` (`opening`, `loading` or `checking`), `done` of `total`, `progress`, `eta`, and how many torrents wait, are checked and seed. Null once it is over |
| `bolt_dht` | the DHT's nodes, buckets, searches and traffic, for downloads (`intake`) and Air (`air`) apart |
| `bolt_read_cache` | what the read cache saved. `read_to_check` is the bytes read to check pieces before their first upload; they are not in `wasted`, the bytes read in vain |
| `bolt_failed_links` | the last ten links that `torrents/add` answered with `pending_count` and that could not be added after all, the newest first: `id` (it only grows), `time`, `name`, the `hash` of a magnet and the `reason`. They are also in the journal |

`GET transfer/diskJobs` returns what the program does with the disk now and what waits for it: how many jobs are `running`, `queued` and
`waiting`, how many of those need you (`needs_user`), and the `jobs`, running ones first. It changes nothing. A job has:

| Field | Meaning |
| --- | --- |
| `id` | the same for as long as the job is there |
| `kind` | `reserving`, `moving`, `moving_back` (a move that was cut off), `deleting` (a removed torrent), `deleting_files`, `deleting_originals` (left behind by a move), `checking`, `checking_files`, `checking_folder`, `renaming`, `moving_parts` or `creating` |
| `state` | `running`, `queued` with its `place` in the line, or `waiting` |
| `waits_for` | `drive`, `user`, `other_job` (of the same torrent), `list_opening` or `next_try`, with the seconds until then in `next_try` when they are known |
| `hash`, `name`, `folder`, `to`, `file` | the torrent, where its files are, where they go and the file under way. A torrent that is not in the list any more (`listed` is false) has only its `hash` |
| `files` | how many of the torrent's files it is about; null for all of them |
| `done`, `total`, `unit` | how far it is, in `bytes` or `files`; `total` is 0 while that is not known |
| `since`, `last_progress` | seconds since it began and since something of it was last done |
| `at_once` | the system does this step in one piece and reports nothing meanwhile, so a long `last_progress` does not mean that it is stuck |
| `note` | the reason in words, when there is one |

Two calls are for the page itself. `GET transfer/speedHistory` returns the last half hour of the speed chart: `down` and `up`,
oldest first, each number the average of `step` seconds in bytes a second. `GET app/windowLook` returns the themes and the
accents chosen in the program's window (`classic_dark`, `classic_light`, `tablo_dark`, `tablo_light`, `classic_accent`,
`tablo_accent`), only those that were chosen, and with **Classic as before** also `classic_sheets: false` and
`classic_general: "figures"`.

## The local HTTP API

For scripts on this computer. Switch it on in **Settings → Remote access → Programs on this computer**. It listens on
`127.0.0.1:3030` only (the port is a setting) and keeps rqbit's paths:

```text
GET  /torrents                         GET  /stats
GET  /torrents/{hash}                  GET  /metrics            (Prometheus)
GET  /torrents/{hash}/stream/{file}    Range supported, for players and seeking
GET  /torrents/{hash}/playlist         GET  /torrents/playlist
POST /torrents                         body: magnet, http link or path to a .torrent; downloaded on the regular network
POST /torrents/{hash}/pause|start|forget|delete
```

`forget` removes a torrent from the list and keeps its files, `delete` removes a download with its files.

It has no password: every program on this computer can use it. Requests with a foreign `Host` header, or sent by a web page
(`Origin`, `Sec-Fetch-Site`), are refused.

## A remote qBittorrent

BoltTorrent can also be the window of a qBittorrent on another computer (4.1 or later, or another BoltTorrent with its Web UI
on).

1. Turn on the Web UI in that qBittorrent.
2. In BoltTorrent open **File → Remote qBittorrent…** in Classic, **Settings → Remote access**, or “Remote qBittorrent” in the
   command palette (Ctrl+P).
3. Enter the address of its Web UI, such as `http://192.168.1.20:8080` or `https://example.com/qbittorrent/`, then the user name
   and password, or an API key if it is qBittorrent 5.2 or later.

Once a server is saved, Tablo's title bar has a button for it.

- The page shows the server's torrents with their progress, speeds, ratio and time left, its totals, and the files, trackers and
  peers of the selected torrent. Search, sorting and filters work as in the local list
- The buttons and the right-click menu start, stop, force start, check, reannounce and remove torrents, and set their speed
  limits, category, tags and place in the queue. Removing asks first. The files stay on the server unless you tick the box that
  deletes them
- **Add** sends magnet links, http links and `.torrent` files. You can also drop files on the page or paste links with Ctrl+V. The
  save folder is a folder of the server
- Everything on this page happens on the server. **Back to this computer** returns to your own torrents in one click. Requests go
  over the regular network, never through Air's adapter
- HTTPS certificates are always checked. If the server made its own certificate, BoltTorrent shows its SHA-256 fingerprint and
  connects only after you agree to that certificate. If it changes, you are asked again
- Plain `http://` to an address outside this computer and the local network gets a warning, because the password then travels
  unprotected
- **Remember the password** keeps it encrypted in the data folder, with Windows DPAPI or, on a Mac, with a key from the login
  keychain. Untick it and you are asked at every connection
- The page asks the server only while you are looking at it, and only for what changed since the last answer
- A torrent that reached its share limit says so. qBittorrent does not tell why the others stopped; a BoltTorrent there does
