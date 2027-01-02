# Changelog

What changes for you in each version. BoltTorrent shows the same list in the window of a newer version,
and at any time in **What's new**. The list in Russian: [CHANGELOG.ru.md](CHANGELOG.ru.md).

<!-- One "## X.Y.Z — YYYY-MM-DD" per version, newest first, with plain "- " items: one change each,
in the words of the person using BoltTorrent. What is not released yet stands under "## Next", written in the
commit that makes the change; tools/release.ps1 gives it the version and the date. A released version starts with
its cover and a link to its story (docs/releases), then the items under "###" headings. bolttorrent-sign puts the
items into the signed update file. -->

## Next

- In a torrent with no files chosen, deleting its files no longer leaves a **Delete unticked** that only answers "Is its drive connected?". When the folder of the
  torrent went with them, nothing more is counted there, and a torrent that got stuck this way mostly gets out of it with one more click
  and a yes. While the files may only be away, nothing is taken for deleted without that
- **Delete unticked** looks at the disk when you click it. When others of the torrent are there and nothing of these, it says so at once and goes. When
  none of its files is found, it asks: they may only be away, on another drive or in a folder you renamed
- On the **Files** tab an unticked file shows how much of it is still on the disk, in a quieter colour than the files you download, so you can see what takes
  room. A folder with nothing ticked shows it for all its files, and sorting by **Done** goes by it. The Web UI shows the same
- A .torrent file whose list of trackers is empty, broken or has only addresses for browsers now gives its main tracker. Until now
  such a torrent came without a working tracker, and only adding the address by hand helped. Torrents already in the list get it at the next start, unless their trackers were changed or added to
- The server and its Docker image can let you in without a password: `BOLTTORRENT_WEBUI_NO_LOGIN: "192.168.1.0/24"`, or `"*"` for everybody.
  It holds as long as the line is there. Whoever is let in can start programs on the server, so use it at home only
- Web API: `torrents/recheckFiles` for a torrent with no files chosen is refused with the reason. Until now it was accepted, and the files waited for
  their check for ever
- **Use a new link…** for a file from a link that is stopped or failing, in its menu and beside the reason in its details. When a link expires half way, paste a
  fresh one: if it is the same file, the download goes on with what is on your disk. If it is another one, BoltTorrent says so and starts over only when you choose that
- A file from a link can come over several connections: **Settings → Queue and seeding → Connections per direct download**, from 1 to 16. It stays at 1 until you
  change it. More of them help with a server that slows down each connection. Where a server allows only one, or doesn't say which version of the
  file it sends, the file comes over one as before
- A qBittorrent on another computer can be your **main server**: BoltTorrent opens on its torrents, and every link and .torrent file you add, paste, drop or open from
  the system goes there. The dialog says which server it is, and **Add to this computer** sends it here for once. If the server does not answer, what you were adding stays in the
  dialog, so you can try again. Off by default: **Settings → Remote access → Main server**, or the server's own menu. Torrents already on this computer stay here, and
  RSS rules and watched folders still add to it
- **Settings → Privacy → IP blocklist** has **Load again**: it reads the file or asks the address once more and says how many ranges it found. When that fails, the
  list from before stays in force. A list in a file on your computer is also read again by itself within ten minutes of a change, no longer once a day
- The peers of a torrent can show whose address each of them has: an internet provider, a data center. Switch on **Settings → Network → Show peer providers**, and
  the **Peers** tab gets a **Provider** column. The search over the peers finds it too. The table comes from DB-IP once a month and is looked up on your computer
- A seed now hears of every piece BoltTorrent takes from it, as from other programs. Until now it heard of none, and tools against leechers such as PeerBanHelper
  could take BoltTorrent for a program that hides its progress, and ban you
- **Settings → Privacy → Banned peers → Ban peers that hide what they took**, off at first: an address that takes much from you (64 MB or more) and reports less
  than half of it is banned until you close BoltTorrent. The torrent's log says how much it took, and you can unban it in the same place
- **Files not in the torrent…** in the menu of a torrent shows what else lies in its folder, such as episodes an update left behind. Tick what you do not need and
  move it into a folder beside the torrent's, with its folders kept, or delete it: to the Recycle Bin, or for good after a question, as you chose for removed torrents.
  After **Check files** of one torrent a note says by itself when there are such files. It is for torrents of many files in a folder of their own; files of
  your other torrents, links and system files are never offered, and nothing is ticked beforehand, because some of the files may be yours.
  The window says how many things it left out. When your torrents are on network shares (on Linux and macOS, on FUSE drives too) and it cannot be told whether two addresses lead to one folder, nothing is offered,
  and it says why
- When BoltTorrent puts a file such as `page.html` into the Recycle Bin, the folder `page_files` beside it stays. Windows takes the two for one saved web page, so until now
  the folder went along without a word. Earlier versions had this fault too, wherever files of a torrent are deleted to the Recycle Bin
  your other torrents, links and system files are never offered, and nothing is ticked beforehand, because some of the files may be yours
- Web API: files from links that are not torrents can be listed, added, paused, resumed and removed, and given a new link, with calls of their own (`direct/list`, `direct/add`
  and others, in docs/WEB-API.md). Sonarr, Radarr and other programs for qBittorrent still see torrents only
- The Web UI shows files from links among the torrents, with pause, resume, remove and **Use a new link…**. **Add torrent** takes a link to any file, so a server or a computer
  you left at home can download it for you
- Files that a site gives only after a sign-in can be downloaded: in the browser where you are signed in, open the developer tools (F12), choose **Copy as cURL** for the file and
  paste it where a link goes, in the window or in the Web UI. Your sign-in goes to that site only and is never saved, so after a restart an unfinished download asks for a fresh copy
- Web API: `torrents/deleteFiles` takes `mayBeAway=true`. With it, files that were not found anywhere in the torrent's folder are marked as deleted; without it the
  request is refused, because their drive may only be away
- A name and password in the address of a link to a file (`https://name:password@site/file`) are no longer saved on your disk, and now they also work when downloads use a chosen
  network adapter. After a restart an unfinished download asks for them again. Files already in your list go on as before
- The video of a web page can be downloaded with yt-dlp, a program you install yourself. Add the link of the page, press **Look for a video on it**, choose the quality or only the sound, and it
  comes as a file in the list, with pause, **Downloads at once** and the download limit. Links to a list of the parts of a video (`.m3u8`, `.mpd`) become one file the same way. With ffmpeg
  installed you get the better qualities, whose picture and sound come apart. BoltTorrent finds both programs by itself or you choose them in **Settings → Downloads → Video pages**; it does not bring or update them.
  Not possible while downloads are tied to an adapter or a VPN, because yt-dlp would go past it
- **Settings → Downloads → When adding → Download over other files of the same name**: a new download no longer stops to ask when a longer file with other contents
  lies where one of its own goes. Off by default, because the other file can't be restored

## 2.9.5 — 2027-01-01

![BoltTorrent 2.9.5: quiet awards](docs/media/releases/2.9.5/cover.png)

**Quiet awards.** [What is new, in films](docs/releases/2.9.5.md)

### Awards without the card

- A new award no longer puts a card over the window. The status bar tells of it in a line for five seconds, and a small cup stays there until you have
  looked, a day at most: point at it, and the trophy comes to life, larger than before. What you earned while the window was in the tray, and what your history
  already shows when you first start, is only the cup with a number
- **Settings → Notifications → Awards** decides the rest: in the status bar, by a card as before, or not at all. Switch awards off, and they are
  gone from Statistics and the menus too. BoltTorrent goes on counting, so nothing is lost when you switch them on again. The note that a torrent
  has grown follows the same choice, no longer **Show notifications**
- What was under the pointer no longer stays lit, and a note no longer stands still, when the pointer leaves the window quickly over its edge

### The files of a torrent

- You can delete the last files of a torrent from the disk, and the torrent stays: stopped, with no files chosen, with its category, tags and history. Tick a
  file later and it downloads again. **Delete from disk…** and **Delete unticked** also work in a torrent with no files chosen.
  A file that may be your own, under the name of one of the torrent's, is named before you say yes
- **Apply and delete…** beside **Apply** unticks files and deletes them from the disk in one step, after one question
- The buttons over the files (**Delete unticked**, **Rename files…**, the tick for all of them, the search) stay in sight while the list scrolls. In a very
  low pane they still scroll away, so that there is room for the files
- Parts of files left out, kept for the files beside them, take less room: an end that was never downloaded takes none on a drive that can do it (NTFS, ext4). Those that are there already stay as they are

### Downloads, folders and the player

- With "Move finished downloads to" on, a finished download goes to the folder of its category when the category has one. Until now all of them went to
  the one folder, whatever their categories said
- A download filed under a category that has a folder of its own says so when its files stay where they are, and moves them there at a press
- **Play in your player** gives a complete file to the player as the file on your disk, no longer as a stream, so jumping to another place depends on
  your player and your disk alone. In the playlist of a whole torrent the complete files stand by their paths, and the others are still streamed
- You can choose the player: **Settings → General → File associations → Player**. **The system's choice** goes back to the program your system uses
- When the power goes, a download no longer risks asking again for pieces it had: the note of those not saved yet was empty for a moment each time
  it was written

### Speed, peers and the server

- A long list opens faster after a start: the folders of its torrents are listed several at once on each drive, and each file
  is asked about once. With "Seed at once, check each piece on its first upload" on, 300 torrents of 400 small files each all seeded after 4 seconds
  in our test, not after 18 to 20
- **Update the torrent…** looks through the files of a large torrent sooner: it lists their folders and no longer asks the disk about each file
- Classic's **Peers** tab: right-click a column heading to hide it or to show others, and drag a heading to move it. The button with three columns
  over the table opens the same menu and says which columns have no room. With **Scroll sideways, hide nothing**, or once you moved or showed a
  column yourself, a narrow table keeps them all and has a scroll bar. **Reset the columns** brings the usual ones back
- **Settings → Privacy → Banned peers** has **Unban all** when there is more than one address. **Undo** bans them all again
- BoltTorrent runs on a router. The server without a window also comes as one file that needs nothing else on the system, for 64-bit ARM and x86-64. Start it
  from a USB drive and manage it in the browser: [how](docs/SERVER.md#on-a-router)
- The page you open in a browser can take trackers for new downloads from a list on the web: **Settings → Network → Add trackers from a list on the
  web**. It says how many came and when, or why it failed, and **Load now** fetches the list again

## 2.9.4 — 2026-12-30

![BoltTorrent 2.9.4: a new Classic](docs/media/releases/2.9.4/cover.png)

**A new Classic.** [What is new, in films](docs/releases/2.9.4.md)

### The new Classic

- **Classic has a new look.** The table and the details lie on a darker ground as sheets of their own, in lemon and blue. A row says only what there is
  to say: no dashes, a longer bar for what still downloads and none for what is complete, speeds in colour. Every column, button and section is where it was
- The **General** tab of Classic's details opens on a summary: the percentage in large figures, a graph of the speed, the peers and the ratio beside it.
  With nothing selected it shows all your torrents together. Two signs at the end of the tabs switch between the summary and all the figures in their old
  order. Where the window is too narrow for them, **Settings → Layout** has the same choice
- Prefer it as it was? **View → Classic as before** brings back the old window, its order and its colours in one press, and the same press returns the new
  one. The blue and green colours are also a theme of their own in **Settings → Appearance**
- The page you open in a browser follows: its Classic has the same sheets, colours and summary, and is as before where your window is

### A new version of a torrent

- A tracker put out a new `.torrent` of a series with one more episode? **Update the torrent…**, in the torrent's menu under **More** (in Classic also in
  the **Torrent** menu), puts it in the place of the old one. Choose the file or paste the link, and BoltTorrent says what stays, what is new, what is no
  longer in it and how much it has to read. The files stay where they are, under the names you gave them, with the category, tags, limits and counters. Only
  what is new is downloaded. Files that left the torrent stay on your disk
- The add dialog says when a torrent looks like an update of one you have, with a button that updates that one. You can still add it separately

### Your files

- Unplug a drive in the middle of a download or of a check, and BoltTorrent no longer takes the files on it for missing. Before, it could forget nearly
  everything it had downloaded and start again from 0 %. It now stops with an error and keeps what it knew. After a crash, a power cut or an unplugged drive
  it reads what it finds on the disk before it asks anybody for it, and downloads the rest meanwhile
- The menu of a file on the Files tab has **Show in folder**: the file manager opens with that file selected, also while it still has the ending of an
  unfinished one. The menu of a folder has **Open folder**. If it is not on the disk, the nearest folder above it opens, and BoltTorrent says so
- The Files tab has a **Check files** button beside **Delete unticked** and **Rename files…**. It checks every file of the torrent. In a narrow pane it is
  a drawing without words
- **Delete unticked** on the Files tab does what its question says when some of the files are gone from the disk already. Those that are there are
  deleted, the others are only marked as deleted, and the files you keep stay complete. Until now nothing was deleted then. If none of them is there,
  BoltTorrent says so and offers to mark them. Files of which only the parts in the hidden folder are kept are no longer counted
- The percentage of a check counts only what is really read. A torrent with one file of many on the disk stood at 1.6% while that file was at 36%,
  and then jumped to the end. The same goes for the check of chosen files, of a folder you point at, and for the list of what the disk does

### Adding, limits and the window

- Press **None** in the add dialog and the button says **Add paused**, whatever **Start now** says: the torrent waits in the list until you tick files on
  its **Files** tab and press **Resume**. Before, the button was grey until you unticked **Start now** as well. **Start now** stays as you had it
- `.torrent` files that some sites write a little wrong open now, those from aidoru-online.me among them. BoltTorrent called them damaged because of
  something it does not need, such as a list of trackers in the wrong form. It passes over that now and takes the main tracker
- A new speed limit works at once, also while BoltTorrent is busy adding a torrent with many files on a slow disk. Before, it could wait for half a
  minute. The same goes for Quiet mode, the limits of a single torrent, the share limits and the rules for peers
- On Windows, the window returns from the tray on the monitor where you left it even when the monitors use different scales.
- Linux: a new installation keeps `config.toml` in `~/.config/bolttorrent` (or `$XDG_CONFIG_HOME`), apart from your list. One you have already
  stays where it is and works as before. Move it to the new folder if you like, or let Home Manager make it

## 2.9.3 — 2026-12-29

![BoltTorrent 2.9.3: every file in its place](docs/media/releases/2.9.3/cover.png)

**Every file in its place.** [What is new, in films](docs/releases/2.9.3.md)

### Your files

- **Rename files…** gives a whole season names that Plex, Jellyfin and your TV understand, all at once. You see one name
  as an example and correct it like any text, and the others follow. BoltTorrent asks only where it is not sure: a file
  without a number, two files that would get one name, a name that is too long. Subtitles go with their video, and the
  torrent goes on seeding. It is in the torrent's menu, on the Files tab and in a folder's menu
- **Undo** in the note after a rename brings back the names from right before it, those you typed yourself too.
  **Put the torrent's own names back**, in the torrent's menu, gives every file its first name at any time
- Take one episode of a season, and the torrent's folder has that episode only. The nearly empty files of its neighbours are gone: what BoltTorrent has to
  keep of them lies in a small hidden folder beside the download, `.bolttorrent-parts`, on the same drive. It moves with the download and goes when nobody
  needs it. This is for new downloads. Those already in your list stay as they are, and so does a folder you chose for such parts. **Settings → Downloads →
  Parts of unchosen files** has all three ways: beside the download, in a folder, or among the torrent's files as before. To tidy up the old downloads too,
  choose another way there and then **Beside the download** again.
- You can untick every file of a torrent that is in the list already, on its **Files** tab or in the Web API. It stops and says **No files chosen**, and what is
  downloaded stays on the disk. Tick some files again and it goes on as before, without downloading or checking again what it had.
- On the **Files** tab, ticks you change while **Apply** is still at work are no longer lost. They stay as you set them and wait for an **Apply** of their own.
- Settings → Downloads → When adding can now delete the original `.torrent` file after you open or drop it and
  a new download is added. This is off by default. Duplicates and files that could not be added stay in place,
  and so does a `.torrent` that is itself a file of a torrent in your list.
- A torrent removed with its files can be added again at once, also when BoltTorrent was busy with the removal for long. Until now it could answer that
  the files were still being deleted.
- A torrent can no longer have a folder or a file called `.bolttorrent` or `.bolttorrent-parts`, where BoltTorrent keeps files of its own. A new download
  gets such a name with `_` in front. Torrents already in your list keep their names and files

### What the disk is doing

- The status bar says what the disk is busy with: a move, a check, a deletion, how far it is and how many wait. A click opens the list, with **Pause**,
  **Check first** and **Check again** where they help. Work that has stood still for a minute or waits for a drive turns amber, and a torrent's row says its place in the queue.
- With **Reserve disk space for whole files** on, a download that is getting its space says so, **Reserving disk space**, and how far it is. Until now it
  said "Checking 100%" for as long as that took. The browser page and the Web API (`allocating`) say it too.
- Pausing or removing a download stops the reserving within moments. What is reserved stays, and resuming goes on from there. A file
  you unselect gets no more space.
- On a Mac, a big download into reserved space no longer stands still after its first pieces while macOS fills the whole file with zeros. That is now done
  as the space is reserved, so the list shows how far it is.
- Web API: `transfer/diskJobs` lists what BoltTorrent is doing with the disk now (checks, moves, deletions, reserved space) and what waits, with the torrent and the folder.

### The window

- **Play in your player** is there for every video or audio torrent, also for one that was added paused: it starts the download, within the
  queue and its limits, and the player gets the beginning first. A file that is complete plays whatever state its torrent is in: paused, right after a
  start, and one you seed through the VPN also while the VPN is off. Nothing is started or sent for that. When something cannot play yet, a message says why.
- The **Peers** tab has a box to find a peer by address, client, country or flag. It is there from ten peers on, in both looks. The order stays, and
  **Ctrl+A**, copying and banning are about the peers it shows. A letter alone is a flag, as the table writes them: `D` finds those we download from.
- In the classic look every column of the **Files** tab can be dragged wider or narrower by its edge: **Done**, **Priority**, **Size** and **Left** too, as on
  Peers and Trackers. A double click puts a width back. Each column is wide enough for its name in your language: the longer ones were cut at the start.
- When a source of **Search** didn't answer, a click on the yellow line at the bottom opens **Where to search** with that source first, marked, and says why. Until now it
  opened the plain list, and only the tooltip gave the names.

### Privacy and safety

- RSS feeds and indexers can go through the SOCKS5 proxy of your downloads: **Settings → Privacy → RSS and indexers through the proxy**, or on the **VPN** page
  when a program's proxy was chosen there. It is off until you turn it on. If the proxy doesn't answer, the feed says so and nothing goes around it. An indexer on this
  computer, such as Jackett or Prowlarr, is still asked directly. Search plugins and updates go as before. In the Web API it is qBittorrent's `proxy_rss`.
- **Run external program**: a torrent can no longer choose which program is started. `%N`, `%F`, `%R` and `%T` are refused in the path of the program itself; in its arguments
  nothing changes. `%D` there is now the folder you chose for the download, without the torrent's own folder, so `"%D\tools\done.exe"` finds your program
  for torrents of several files too. A program that came with a torrent in your list is not started. The journal says the reason once.
- **Run external program**: on a Mac, programs that start others, such as `sudo`, `ssh`, `nice` or `caffeinate`, no longer get a torrent's name or paths in their
  arguments, as on Linux before. On every system the same goes for more shells and interpreters, such as `ksh`, `tcsh`, `nu`, `swift` and `irb`. A name written to do harm
  could have run as a command there. `ssh` belongs to them on Windows too, and so does a line that names a shell further on, such as `docker exec box sh -c "…"`. If your command line is one of these, the journal says so: let your script read `BOLTTORRENT_NAME` and the others instead.
- Installing and updating search plugins never asks a plain `http://` address, also when an `https://` link redirects to one on its way. Until now such a request was sent
  first and refused after, or not noticed when the way ended at `https://` again.

## 2.9.2 — 2026-12-28

![BoltTorrent 2.9.2: a limit is a limit](docs/media/releases/2.9.2/cover.png)

**A limit is a limit.** [What is new, in films](docs/releases/2.9.2.md)

### Speed limits

- BoltTorrent takes in no more than the download limit, whatever the peers do. Until now the limit held back only new requests, and what had
  been asked for before came as fast as the peers could send it: many times the limit for seconds. A limit you set or lower during a download
  holds within a few seconds, for web seeds too. If a limit felt right before, it may feel slower now: raise it.
- With a speed limit, a download or an upload that starts or goes on after a rest no longer takes twice the limit in its first second.

### Your files

- Checking a stopped download no longer changes its files. Until now a check gave each unfinished file the length from the torrent, also when
  the download had never been started, and an unrelated longer file of the same name lost its end. Files get their length when you start the download.
- If a longer file with nothing of the torrent in it lies in the place of a download's file, the download does not start over it. BoltTorrent leaves the
  file as it is, names it in the events and waits: move it away and check again, or choose **Download the rest here** to write over it.
- Removing a download that never finished offers to delete its files as well: when all of them came through BoltTorrent and go
  to the Recycle Bin, **Delete the files too** is ticked already. Take the tick off and they stay. The setting **Where deleted
  files go** now says that it is about that tick.
- Unticked files that are still on the disk can be deleted with a button over the list on the **Files** tab, **Delete unticked**.
  Until now that was only in the menu of a right click.
- If another program holds a file for a moment, or a network share does not answer in time, a download goes on by itself. It tries that file again for
  about a minute. If that does not help, it stops with the error as before and is started again every 5 minutes, without a new message each time.
- On Linux and the Mac, a download whose drive is not mounted no longer makes its folder on the system disk and goes on there. BoltTorrent remembers
  the drive each download is on, and without it a download that has no files yet says **Is its drive connected?**, as one with files does. Connect the drive and resume it.
- **Check every download again when it completes** reads the files a second time only when something of them was downloaded. A torrent whose
  files are all there already is read once.
- With **Check every download again when it completes** on, the program for finished downloads, the notification and the e-mail wait until
  that check is over. If it finds damage, the download goes on, and they come when it is really complete.
- When you change the category of a torrent in automatic mode while its files are being moved, they go on to the folder of the new category
  as soon as that move is over. Until now they stayed in the folder of the old one.
- On Windows, a file that BoltTorrent moves to another folder on the same drive gets the rights of the new folder, as a copied file would: from a private folder for
  unfinished downloads into a shared one everybody there may read it, and the other way round no longer. Until now it kept those of the old folder. A
  file with rights of its own, or with a second name (a hard link), stays as it is, and so do files on a network share.
- On Windows and on a Mac, renaming a folder of a torrent so that only capital and small letters change renames it on the disk too. Until now
  only the list had the new name.
- Spaces at the beginning and the end of a new file or folder name are left out, in the window and in the Web API. Names that a torrent has
  itself stay as they are.
- A torrent made from files that something still writes to, such as a recording that goes on, is refused: BoltTorrent names the file that
  changed and writes no .torrent. Until now it said the torrent was ready, though nobody could ever have downloaded it whole. The
  same goes for torrents made through the Web API.
- On a Mac, a folder on another computer or a NAS works also when that share does not know the Mac's own order to put a
  file safely on the disk. Moving finished files there or downloading a file by its link could fail, and the progress of a
  torrent there could be forgotten.
- On a Mac, finished files can be moved to another drive or share that cannot itself promise not to write over a file, such as
  exFAT, FAT32 or a folder of another computer. Until now the copy was made and then the move failed at its last step.
- "Seed at once, check each piece on its first upload" (Settings → Advanced) has a second switch under it, off by default: **Check only a few pieces of each torrent**.
  When these are right, the rest are sent without being read whole first. With big pieces on hard disks and slow peers it saves most of the reading. The price: a piece damaged
  where nobody can see it may be sent, and the other side throws it away. A file whose size or time changed is checked again. The statistics show what was read for this check
  in a line of its own, no longer as "Read in vain".
- If `seeds.json` or another file of BoltTorrent's data folder is a symbolic link, saving writes the file it leads to, and the link stays. Until
  now the first save put an ordinary file in the place of the link, and the real one stayed old.

### Links and adding

- A slow disk no longer keeps you in the add dialog. If it has not answered in a quarter of a second, the dialog closes and the torrent stands in the
  list as "Adding…", with what it waits for. This also holds for several torrents at once and for the small window of a link from the browser. If the
  torrent cannot be added after all, BoltTorrent says why, and **Retry** brings the dialog back with the files, names and options you had chosen.
- If you quit while torrents are still being added, or while the files of a link are looked for, a notification says that they may be missing from the list.
- The add dialog has two more options, for one torrent or several: **Download in sequential order** and **Download first and last
  pieces first**. In Settings → Downloads you can turn them on for every new download, also for those from links, watch folders, RSS
  and the Web UI. Both are off unless you want them: a download in order can be slower and helps the other peers less.
- The folder menu in the add dialog also offers the folders your downloads are in already, the most used first. Until now, with a list
  brought over from qBittorrent or another computer and no folders set for categories, **Change…** opened only the system's folder picker
  until you had chosen a folder once.
- A magnet link that arrives with `%3F` in place of its question mark, as some browsers and Linux desktops pass it on, is understood, also when all
  of it is encoded that way.
- A magnet link that has the hash of another network beside its own (`urn:sha1:`, `urn:ed2k:`) is added. It used to be refused.
- A link to a site or an indexer such as Jackett that leads on to a magnet link is added as that magnet link, with the folder, the category and
  everything else you chose for it. This goes for the add dialog, RSS, the search and the Web UI. Until now such links were refused.
- With **Add these trackers to new downloads** on, BoltTorrent also asks those trackers for the files of a magnet link that names no tracker.
  Until now it turned to them only once the files were known, and without the DHT that was never. A link with its own trackers is still
  asked of them alone, because its torrent may be private. A torrent from a link without trackers no longer has an empty line among them.
- A search result or an RSS item with a very long download link, as Prowlarr and Jackett give them, is downloaded. Until now a link of more than 2048
  characters was refused as no web address. One that is still too long says so.
- **Pause after adding** set to **File list received** holds a .torrent file too, from every way of adding it, as qBittorrent does now. Until now
  only magnet links were paused, and a .torrent began to download at once.
- Watch folders: a .torrent that arrives slowly, from a share, a sync program or a browser, is added once it is whole. Until now half
  of it was taken for a broken file, and on Linux and the Mac the torrent was lost. A file that does not read is renamed to `.error` only
  when it has not changed for a minute, and an empty one is left alone.
- At its first start BoltTorrent downloads into the **Downloads** folder that the system names: on the other drive if you have moved it there
  in Windows, and under its own name on Linux. Where you have used BoltTorrent before, your folder stays as it is. The windows for saving a file open there too.

### The window

- **Open folder** says so when the folder is not there any more, or when a download has not made it yet, and opens the nearest one above it. Until now
  that one opened without a word.
- **Open folder** of a torrent that is a single file opens its folder with the file selected, in the list, the details, the tray and the notification.
- Windows: folders open in the file manager you have set for them, such as Directory Opus or Total Commander. Until now it was always Explorer.
- While the window is locked, **Quit** in the tray, in the menus and by the keys asks for the password whatever **Ask before quitting** says. The right
  password quits at once; **Don't quit** keeps BoltTorrent running. Signing out, updates and the installer never wait for it. On a Mac, **Quit** in the Dock's
  menu does not ask yet.
- Classic: with the details beside the list, the **Files** tab shows the names of the files. What is left, the
  priority and the play button give way to them there. The priority and **Play** are in the menu of a right click.
- Sorted by the date completed, by the time left, by category or by any other column, torrents that have nothing in it stand last in both directions.
- Names are sorted by the alphabet in every list: "ё" stands beside "е" and "č" beside "c", no longer after the last letter. The files of a torrent follow the same order.
- Peers sorted by address go by the numbers in it: 10.0.0.2 comes before 10.0.0.10.
- On a small or strongly scaled screen the window fits: its smallest size is no longer more than the screen has room for, and a window left bigger than its screen opens at the screen's size.
- On Windows, **Start with Windows** goes on working after BoltTorrent was moved to another folder, as a portable copy may be: at its next start it puts its new
  place into the entry. Until now the setting stayed on and Windows started nothing. An entry for another copy that is still there, or one you
  switched off in Task Manager, stays as it is.

### Network

- BoltTorrent tells trackers and other peers its own name: `BoltTorrent/` and its version, and a peer id that begins with `-Bo`.
  Until now it said `rqbit 9.1.0`, the name of the engine it is built on. If a private tracker had allowed that name, ask it to allow
  the new one. `peer_id_prefix` in config.toml changes the peer id, now for downloads as well as for seeding through a VPN.
- In the DHT, BoltTorrent no longer shows which program it is. Until now its number there began with the engine's letters, in
  anonymous mode too.
- Whether others can connect to you is told by peers from the internet now. Until now any connection counted, also one from the
  same computer or the home network, and a closed port on the router went unnoticed. This goes for **Incoming connections** in Settings → Network,
  for the hint at a download that stands, and for `connection_status` of the Web API. Behind a VPN, a proxy or in a container peers of the internet
  can look like local ones, so there all peers count as before.
- **Announce now** says so when a tracker allows it only later: its line in the Trackers tab reads **Waits, the tracker allows it in 8 min**, and BoltTorrent
  asks it then by itself. If all trackers of the torrent hold back, a short message says it right after the press. In the Web API `next_announce` and
  `min_announce` are the true times now.
- Peers can no longer be added by hand to a private torrent: its peers come from its trackers only, and a tracker may ban an account for others.
  **Add peers…** is grey there, and its hint says why. `torrents/addPeers` of the Web API refuses such a torrent, goes on with the others, and answers as qBittorrent
  does: how many peers each torrent took.
- The name of a peer's client is one line of plain text of up to 64 characters, whatever the peer sends. Line breaks and characters that turn the
  direction of the text used to spoil its row.
- **Find peers without a tracker** in Settings → Network turned off the DHT only, though it named PEX too: peers went on telling BoltTorrent of
  other peers. There are two switches now, **DHT** and **Peer exchange (PEX)**, and off means that nothing is told and nothing taken, in I2P too. If you had
  the old switch off, both are off after the update. The Web UI has both, and `pex` of the Web API is read and set.
- A web seed with a few damaged pieces gives all the others without a pause. A piece whose hash does not match is left for later and
  asked for less and less often. Until now BoltTorrent asked for the same one again and again and rested after each try, up to five
  minutes. A web seed that sends nothing but damaged pieces is still left alone for a while.
- Opening the port works with more routers: those that dial in themselves (PPPoE) and offer the service `WANPPPConnection`, and those that offer
  version 2 of `WANIPConnection` only. When a router has two connections, the port is opened on the one that is connected.
- In the router's list of forwarded ports BoltTorrent's entry is called **BoltTorrent**, with the protocol and the port. It used to be "rust UPnP".
- Downloads start on a Linux system where IPv6 is switched off in the kernel, as on some NAS boxes and in some containers. Until now
  BoltTorrent said "Could not find a free TCP and UDP port" again and again, and nothing was downloaded or seeded. When the system does
  not let it listen on any port for another reason, the message tells that reason.
- Downloads tied to one network adapter take incoming peers over IPv6 too, at the same port, when the adapter has an IPv6 address. Until now
  only IPv4 was listened on there, and behind some providers IPv6 is the only way in. Air listens as before.
- With a SOCKS5 proxy, downloads tied to an adapter without IPv6 no longer skip IPv6 peers: the proxy makes the connection, and it may well have IPv6.
- A SOCKS5 proxy that is given by its name is looked up in DNS once in five minutes, not again for every peer. When it does not answer, its
  other addresses are tried and the name is looked up anew; a DNS server that is silent for a moment no longer stops new connections.
- In anonymous mode HTTP trackers get an ordinary `User-Agent`, `curl/7.81.0`, the one libtorrent sends in that mode. Until now they got none, and
  some trackers refuse such a request. Peers, web seeds and other sites are still told no name.

### RSS

- An RSS feed that could not be reached, for example because the computer had just started and the network or the VPN was not up yet, is tried
  again after 1, 2, 5 and 10 minutes, not only after its whole interval. When the connection for downloads or for seeding comes up, such feeds
  are checked at once. A feed that its site does not have (404) still waits its interval.
- RSS feeds of one site are checked two at a time, with a pause of two seconds between them; those of other sites go on beside them. Until now
  all went out at once, and a site with many feeds in your list refused some of them. If a site says that it is busy (429 or 503), BoltTorrent waits
  as long as the site asks and tries those feeds again; an indexer of Jackett or Prowlarr that is busy holds up no other. **Check all feeds now** can take a few minutes for a site with many feeds. The pause is
  `rss_fetch_delay` in the Web API, in seconds.
- An RSS rule with **Each episode once** knows a day however it is written: `2026.12.11`, `2026-12-11`, `2026_12_11` and `2026 12 11` are one episode,
  also when the rule took it in an earlier version. Until now each of them was downloaded. Expressions you wrote yourself for the
  smart episode filter stay as they are.
- **Each episode once** in an RSS rule means more now: it counts whole seasons too. If the rule took `S01E01`, it no longer downloads `S01`, the whole
  season, beside it, and once it took the season, it skips its episodes. Until now it took both. If you want the season as well, make
  a rule for it without this tick. Titles that name neither a season nor an episode are taken as before.

### Web UI and Web API

- The sign-in page of the Web UI has a box, **Stay signed in**. With it you are still signed in after the browser was closed, for as long as the session timeout
  in the settings says, counted from your last visit. Without it the sign-in ends with the browser, as before. After a restart of BoltTorrent
  you sign in again either way.
- The Web UI works behind reverse proxies and in portals that change or hide `Origin` and `Referer`: when the browser itself says that the request
  comes from the Web UI's own page (`Sec-Fetch-Site`), that decides, as in qBittorrent. Requests from other sites are refused as before. Browser
  extensions that were given access to the address are let in too, and need a sign-in like any other client.
- The server starts also when the folder of the alternative Web UI is gone or its drive is not connected. Until now it ended with
  "Folder not found" and nothing was seeded. The log says that the page is missing, the setting stays, and the page is back with the folder.
- A link sent through the Web UI, from Sonarr or a browser extension that could not be added after all is no longer lost in silence: the
  journal has a line with its name and the reason, a notification comes, and the built-in page says it. For other programs the last ten are
  in `bolt_failed_links` of `sync/maindata`.
- The watched folders can be set over the Web API: `scan_dirs` of `app/setPreferences` is saved now, in qBittorrent's terms (`0` the folder itself,
  `1` the usual download folder, or a full path). Until now it was answered with 200 and forgotten. What a folder has besides, such as its
  category, stays. `app/preferences` shows all the folders that are watched, not only those with options of their own.
- In the Web API, `uploaded_session` and `downloaded_session` of a torrent are what it moved since BoltTorrent started. Until now they
  repeated the totals of all time, also right after a start. The same goes for both `…_session` fields of `torrents/properties`.
- `torrents/removeTrackers` of the Web API, and with it the built-in page, removes a tracker with `|` in its address too, sent as it is or
  percent-encoded. Until now the answer was "All urls were not found".
- A .torrent whose file name has `; name=` in it can be uploaded over the Web API. Until now it was refused with "Missing required parameter".
- `rss/renameRule` of the Web API with the name the rule has already answers 200 and changes nothing, instead of "A rule with this name already exists".

## 2.9.1 — 2026-12-27

![BoltTorrent 2.9.1: out of your way](docs/media/releases/2.9.1/cover.png)

**Out of your way.** [What is new, in films](docs/releases/2.9.1.md)

### Links and adding

- On Windows and Linux, a magnet link or a .torrent opened from the browser no longer brings the main window over it. The add dialog comes alone, in a
  small window on the screen with the pointer, also when BoltTorrent is minimized, behind the browser or on another monitor. If you switched the
  dialog off, no window comes up at all: a notification says at once that the files of the link are looked for, and another what was added. On
  Windows, closing the small window takes you back to the browser. On a Mac the system itself may still bring BoltTorrent to the front.
- With **Show notifications** off, BoltTorrent is silent about links opened from outside and about a failed "Pause all" from the tray, too.
- A torrent can be added with no file ticked, to choose the files later: untick **Start now** under the options of the add dialog. It stands in
  the list as "No files chosen", takes no room on the disk, and waits until you tick something on its **Files** tab and resume it.

### The window

- One press on **Update** in the title bar puts the new version in. Light gathers in the button while the files change, then bursts out of it
  through the whole window, and behind it is the new version. To see first what is new, right-click the button. Afterwards **What's new in …**
  stands in its place until you have looked. The gathering light is drawn by the version you update from, so you will see all of it from the
  update after this one on.
- On a Mac the window no longer goes away while an update goes in: the old one stays where it is until the new one stands in its place, as on
  Windows. You will see it from the update after this one on, because the version you update from has to know how.
- The same on Linux, for the AppImage: the new version opens right over the old window, on GNOME, KDE and X11 in the very same place. Where the
  desktop tiles its windows, one takes the other's place within a frame or two. This too begins with the update after this one.
- Speeds hold steady. Each is the average of the last five seconds, where it used to be of half a second and jumped with every piece. The
  peak beside the speed graph is never lower than the speed itself, and a steady transfer no longer has drops to zero in the graph.
- **Trackers** in the details can be selected as the peers can: click one, hold Ctrl or Shift for several, press Ctrl+A for all. Ctrl+C or the
  menu copies their addresses. The personal key in the address of a private tracker is not copied, and BoltTorrent says so.
- The peers you banned stand in the order of their addresses in Settings → Privacy, so you see which ranges they come from. **Copy all** takes the
  whole list, and **Save to a file…** writes an `ipfilter.dat` for BoltTorrent or another program. A long list is folded, and the box for a new
  ban takes several addresses at once, or the lines of such a file.
- **Ctrl+,** opens Settings in a Russian keyboard layout too, and in any other that has a letter on the comma's key. On Windows nothing
  happened there until now.
- BoltTorrent speaks French: the window, the notifications, the Web UI and the installer. If a phrase sounds wrong to you, tell us in an
  [issue](https://github.com/Piwqust/BoltTorrent/issues/new?template=translation.yml).

### Speed and disks

- A download to a hard disk stands still much less. Now and then BoltTorrent has the disk write everything out, so that a power cut costs little,
  and Windows lets nobody write to the file meanwhile. On a hard disk that happens more seldom now. In our test, with 50 MB coming in every
  second, the download stood still for 5 seconds of a minute, not 17. After a power cut up to half a minute of it is downloaded again.
- Fast transfers take less of the processor: about half as much as before in our test, where one copy downloaded from another on the same
  computer.
- When a hard disk has to wake up before a file on it can be opened, the numbers in the window no longer stand still until it is awake.

### Portable, and the data folder

- The portable zip for Windows is portable: the list, the settings and everything else of BoltTorrent's own are in the folder `bolttorrent-data`
  next to `bolttorrent.exe`. If you have used the zip until now, nothing changes by itself: BoltTorrent goes on with your list in
  `%APPDATA%\bolttorrent`, and Settings, General, says how to move it. Only if BoltTorrent is installed on the computer as well, the portable one
  begins with a list of its own.
- BoltTorrent's data folder can be moved, to another folder, drive or computer: the torrents in the list are found there. Until now each of them
  said "File not found", because the list remembered where the folder had been. If you moved it earlier, your torrents come back with this version.
- On Linux two copies of BoltTorrent may have data folders whose names differ in capital letters alone, such as `Data` and `data`. The second one
  took them for one folder: it did not open, and what you opened it with went to the first.

### Your files

- A file that is whole and has something more after its end keeps it. A start of BoltTorrent, a check or an add used to cut those bytes off without
  a word. Now they go when you choose **Cut off the extra** on the **Files** tab. BoltTorrent itself still gives the right length to a file that
  its check finds unfinished or damaged, and to a longer one you had left out and tick later: it takes that for another file and downloads it.
- When the check of a finished download finds other files under its names, nothing is done to them before you decide. In the second before the
  download stopped, such a file could be renamed, cut to another length or written over.

## 2.9.0 — 2026-12-26

![BoltTorrent 2.9.0: a thousand torrents in 44 MB](docs/media/releases/2.9.0/cover.png)

**A thousand torrents in 44 MB.** [What is new, in films](docs/releases/2.9.0.md)

### Memory and speed

- BoltTorrent takes much less memory, most of all with a long list: with a thousand torrents 44 MB, not 114, and in the tray, where it
  started, 20. What it used to keep ready for each torrent all day it keeps now
  only while that torrent has work: a torrent that is seeded and that nobody asks for costs next to nothing.
- In the tray BoltTorrent takes 4 to 10 MB with a short list. Half a minute after the window went there it is put away altogether, and the video card's
  driver with it. Open it again and everything is as you left it: the torrent, the filters, the place in the list, the word you were typing.
  Started in the tray, it makes no window until you ask for one. After a start the window comes up sooner.
- While a long list loads at a start, no download begins before the queue has a place for it. Some began for a second and were stopped again.
- After a start a long list reaches its trackers in seconds. A tracker that is down is found out once for all the torrents that have it and
  no longer keeps the others waiting: with a thousand torrents, each with three dead trackers and one that works, the one that works
  used to hear of the last of them after two minutes, and after much longer where the dead ones say nothing at all. Now it takes ten
  seconds. When a tracker comes back, all its torrents ask it again at once.
- Downloads ask their trackers before finished torrents do, and the ones where you press “Announce now” go before all others.
- On a slow or busy disk the window and the Web UI no longer stand still while a change is being saved.

### The list

- **Rows** are a table you read at a glance. Under a name stand its size and its labels, and beside it four columns with headings: the copies
  given away, or how much is here, over a thin bar; the last 24 hours; the total; and the speed, or when somebody took it last. Press a heading
  to sort by it, press it again to turn the order round.
- A row shows what is in the torrent: the icon of a program, a frame of a film, a photo, the cover of an album, taken from the file itself. A
  `.dmg` has none on Windows and borrows the icon of the same program for Windows if that is in the list. Where there is no picture stands
  the kind of the file, ISO or ZIP.
- Downloads and seeds in one list are told apart by their colour: a download is blue with an arrow down, a seed is white with your accent and
  an arrow up. What is paused or waits is paler.
- Pause, play and the folder come up under the pointer, and “⋯” is always there. The trees, the flags and the dots of the peers have left the
  rows. You find them in the details and in the hints.
- A torrent that was taken long ago says so (“over a week ago”). It used to say “nobody yet”.
- Sorted by speed, the torrents that stand go by when they were taken last.

### The window

- The signs of pause, play and fast forward are solid everywhere: the outlined pause was four thin lines.
- The marks of the milestones are alive: point at the sprout, the tree, the grove or the flag, and it sways as in a light wind that comes
  from the side of your pointer. The trees of a grove sway one after the other, and now and then a leaf comes down.
- Icons no longer jump one after another as the pointer goes over them. Only a few move, softly and each in its own way, when you stop on
  them: the needle of the speed gauge swings over, the gear turns, waves run out from the RSS sign, the telescope looks up, something
  falls into the tray of Downloads. With animations off nothing moves.
- On Windows an update no longer takes the window away. It stays where it is while the files change, and the new version takes its place:
  the same size, tab, torrent, filters, search and scroll, the same page of Settings. A window in the tray stays in the tray. You will see it
  from the update after this one.
- An update shows that it is in: a wave of lime light rises from the foot of the window, takes the old version with it and leaves the new
  one behind. It takes a second and a half and holds nothing up. With animations off the new window is simply there.
- On Windows a new version is unpacked as soon as it is downloaded. The update itself then begins at once, and one that waited for the
  next start goes in sooner.
- On Windows BoltTorrent takes 40 MB less on the disk. Its very first window, a second program nobody opens any more, came along with every
  version (`bolttorrent-classic.exe`). An update takes it away. The look “Classic” is another thing and stays.

### Details

- **Peers** can be selected: click one, hold Ctrl or Shift for several, press Ctrl+A for all, go on with the arrows. Ctrl+C copies their
  addresses, and the menu copies or bans all of them at once. The line under the pointer is lighter.
- In **Classic** you can drag the columns of **Trackers** too, as those of Peers and Files. A double click on the edge puts a column back.
- In the **Log** of Classic, Ctrl+A selects its lines. It used to select all torrents in the list above.

### VPN

- **Settings → VPN** is new. On top stands whether your address is hidden and which one others see, with one switch beside it. Under that: which
  VPN it is and how fast it answers, whether peers can get in, and what happens when it goes away. The block turns amber when the VPN is gone and
  your torrents wait, and red when others see your usual address.
- The switch turns on the VPN you used last. While that one connects the switch stands half-way, and you can cancel. With none to turn on it takes
  you to the list and says what is the matter.
- What goes through the VPN is a choice of two large cards: all torrents, or only your seeds. You can choose before you turn the VPN on.
- A strip shows the last 7 days: when the VPN was there, and when it was gone and your torrents waited. Point at a part to see when that was and
  for how long. BoltTorrent begins to remember this with this version and keeps the times alone, on your computer. While it is closed the strip
  stays empty.
- If your downloads and your seeds go through two VPNs, the page shows which address others see for each.
- When only your seeds go through a VPN and it is gone, **Settings → VPN** says that they wait for it. For a VPN whose name was never chosen by
  hand the page said that nothing goes through a VPN.

### Network

- Downloads tied to a network adapter can ask the system for the addresses of trackers: **Settings → Network → Ask the system for tracker
  addresses**. It is for a proxy program such as Mihomo in TUN mode that lets no DNS out through your Ethernet or Wi-Fi, so trackers were never
  found. Trackers and peers are still connected to through that adapter only. Off at first, never used with a VPN's adapter.

### Statistics and awards

- The card over the chart opens and shuts softly when a day has more or less to tell, instead of jumping to another height.
- Point at a trophy and you do not know what it will do: one that has more than one thing to show picks one of them, never the same twice
  in a row. That goes for the row in Statistics, the window of awards and the large one. Point at it again before it has come to rest
  and it starts anew, without a jump.
- The rocket of **Terabyte** has new scenes. It bursts out of a cloud. Under the pointer its nose opens like a lid and the pilot climbs out and
  throws parcels to everybody, or the engine dies and catches again at the last moment.
- The planet of **Ten terabytes** has new scenes. Its moon draws the ring. Under the pointer the storm on it opens and is an eye, or the moon
  jumps onto the ring and rides it like a roller coaster.
- The balloon of **A hundred gigabytes** has a second play: a gull sits down on top of it, and it sinks.
- The galaxy of **A hundred terabytes** has a second play: two jets of light shoot out of its core.
- The wolf of **Full moon** has a second play: it takes a bite out of the moon.
- The cup of **Fiftyfold** has a second play: a ray of light goes into its diamond and comes out as a rainbow.
- The winged cup of **Hundredfold** has a second play: somebody lives in its fire.
- The whale of **Whale** has a second play: its fountain brings up a rubber duck.
- The medal of **A hundred copies** has a second play: it makes copies of itself.
- The torch of **Marathon** has a second play: it is whirled and draws a wheel of fire.
- The gold cup of **Tenfold** has a second play: its coins pop like popcorn.
- The magnet of **Ten downloads** has a second play: its poles change, and the cubes cannot land on it.
- The labels of **Tidy** have a second play: their signs jump off and get muddled.

### Search

- Choose which source to search directly beside the category menu: only enabled sources, all plugins, the built-in Internet
  Archive, or a single Torznab indexer or plugin. Long lists scroll inside a menu with a visible scrollbar, which opens at the one you chose.
- The Search empty state stays clean with many sources installed (shows the first four names and how many more), keeps its
  icon from being squished, and drops the duplicate recent-searches list from the middle of the card (the clock icon in the
  search bar keeps your history).
- The search tab bar stays visible even with a single search open, so you can always see which query the results belong to
  and close it with `×`.

## 2.8.2 — 2026-12-25

![BoltTorrent 2.8.2: every torrent has a face](docs/media/releases/2.8.2/cover.png)

**Every torrent has a face.** [What is new, in films](docs/releases/2.8.2.md)

### The list

- The rows of the list say much more. Each torrent has a picture of what is in it, its size, what it gave, how much is left to the next
  step and who is connected now, as dots. Over its bar grow the last 24 hours, so you see at a glance whether anybody wanted it today, and
  at the end of the bar stands what it grows into next: a sprout, a tree, a grove.
- Where a dash stood, a row says how it was lately: “taken 3 h ago”, “15 GB this week”. A download says when it will be here, how much is
  left, which tracker it comes from and how the last half hour went.
- A long name in the rows is cut in the middle, so its end stays in sight.
- The list no longer lags under the pointer: a move of the mouse draws the row's light and buttons and leaves the list alone. The buttons
  come in softly and lie over the bar without a jump.

### The column beside the list

- The column beside the list, with no torrent selected, is worth a look now: what needs attention, what finishes next and at what time, what
  was downloaded lately (a press opens the folder), and the rules for new downloads, which you change right there: how many at a time,
  how long they seed, and the room on the disk.
- The log in the column is short. The lines of one torrent stand together, and what happened again and again is said once: “4 times since 11:43”.
  “Show all” opens the whole log.
- A line that does something on a press lights up softly under the pointer instead of jumping; the others stay still.

### Speed, menus and the window

- What you point at answers at once: a soft light under the pointer, deeper under a press, and an icon that makes one small move, as a
  folder that opens or an arrow that sets off. The light under Rows, Table and the other switches slides to what you chose. With
  animations off nothing moves.
- BoltTorrent opens where you left it and as big as you left it, also when it starts minimised or in the tray: until now such a start came up
  at a size Windows chose, and that size was kept. The first time it opens at 1430 × 766 in the middle of the screen, less where
  the screen is smaller.
- The card over a stretch chosen on the speed chart hangs over that stretch and points at it, however wide the window gets. It stays over its
  own tile, does not cover the label under the pointer, and goes when the stretch leaves the chart.
- “Queue”, “Copy” and “More” in a torrent's menu open beside their line, and the menu stays where it is. Move the pointer there
  straight, over the other lines: they do not take over while you are on the way. The lists in all other menus work the same
  way, in Search, RSS and Classic too. With the keys: → goes in, ← goes back.
- The speed menu in the title has sliders: one for the download, one for the upload, with your own speeds as notches and “no limit”
  at the end. The speed you have now lies on the same scale, and what a limit would take off it turns amber while you drag. The
  limit holds once you let go. The wheel and the arrow keys go by a notch, the number can be typed, and the limit there was
  comes back with one press or Ctrl+Z. Quiet mode is a switch there. “Show as a list” brings the old menu, and it is remembered.
- The right button opens a menu nearly everywhere: on every tile, on the network, the speed and Settings in the title, on each part of the
  status bar, the empty part of the list, a filter, the details with their folder, trackers and dates, a line of a log, a finished
  download, a day in Statistics, an award, a setting. What can be copied is copied there. The menu of a text box speaks your language.

### Statistics and awards

- Statistics: the chart answers the pointer smoothly. The card with the numbers glides from day to day, the day in light comes up and the
  others step back. Pull along the days to add them up; Esc or a press lets the sum go.
- Statistics: a day many times bigger than the others no longer flattens the chart. Its column is cut, and the scale says where
  and how far it really goes. A star marks the best day, a small cup the day you earned an award: press it to open the award.
- Statistics: beside each big number there is a small picture of how it came about: how the total grew against the period before, how the
  ratio went, which day had the record.
- Awards: every trophy plays something of its own when you point at it: the coin runs round the cup, the phoenix sneezes a ball of fire.
  Press the big one to see it once more. It works in the row on the Statistics page too.
- Awards: the window is new. The nearest awards stand on top. The steps of one thing, such as 10, 100 and 1000 copies, are one path with a line that
  fills up on the way to the next step. Secrets are a short list of hints. The big one tells which of your awards it was and what you sent
  that day, or when it comes if you go on like this. “Earned” goes by the day, “Ahead” by how near an award is.

### Classic

- The line with the filters, their crosses and “4 of 91” stands over the table with any filter on, a category or a tracker alone too.
- Drag the columns of Peers and the name in Files to the width you like; it is kept, and a double click on the edge puts it back.
  In Files each file says its percent, and the other columns stand beside the names, not at the far end of the window.
  A long host name is read in full: the columns that matter least make room for the address.

### Your VPN

- Settings have a page **VPN**. It finds the VPN on your computer by itself, whatever its protocol: by its network adapter, or by the
  proxy that Hiddify, v2rayN, Throne, NekoBox, Clash, Happ and others open. Press “Use”, and your torrents go through it.
- BoltTorrent connects WireGuard and AmneziaWG files by itself. Add the `.conf` file from your account at Proton, Mullvad,
  Surfshark, AirVPN and others, or drop it on the window. No other program, no driver and no administrator is needed, and the rest of your
  computer stays outside the VPN.
- The page shows the way your torrents take, the address other people see and how fast the VPN answers. It compares that address with your
  usual one and warns you if the VPN does not hide it.
- Programs like v2rayN can have a rule that lets torrents past the VPN. BoltTorrent learns it from the peers and tells you.
- Turning the VPN off asks first when your usual address would be seen. “Undo” goes back to the VPN you had a moment before, and brings
  back one you removed.
- When the VPN is gone, the torrents wait and go on by themselves when it is back. Nothing goes around it. The title, the list of
  what to mend, each torrent and a notification name the VPN they wait for.
- A VPN that gives a port when it is asked, as Proton does, is asked for it, and BoltTorrent listens there.
- The Web UI has the VPN in its settings too: what your torrents go through, which VPN to use, and adding a file.
- A copy of the settings carries the VPNs you added. Their keys go into it only together with the passwords.
- DHT and uTP work through a proxy chosen on this page, if the proxy carries UDP.
- Your seeds in Air can go through a file or a proxy too, and Air and the downloads can share one VPN.

### On a home server

- A server needs no second container for a VPN any more: put the WireGuard or AmneziaWG file into the `config` folder and set
  `BOLTTORRENT_VPN`. Every torrent goes through it from the first moment, and waits while it is down.

### Languages

- BoltTorrent speaks Polish: Settings → General → Language.

### Fixed

- On some computers with Windows the program crashed unseen each time it was closed, after everything was saved. It closes cleanly now.
- A router that refuses to forward the port with UPnP is asked again less and less often, at least once an hour, not every 30 seconds.
  The log says it once and names the reason the router gives.
- BoltTorrent quits as soon as everything is saved and the trackers know: before, it always waited a whole second. On a Mac its windows go at once.
- A .torrent file or a link that starts BoltTorrent gets the trackers of your list from the web too. The list is kept for the next start,
  and a download added before the first one came gets them when it comes.

## 2.8.1 — 2026-12-24

![BoltTorrent 2.8.1: right where it left off](docs/media/releases/2.8.1/cover.png)

**Right where it left off.** [What is new, in films](docs/releases/2.8.1.md)

### Seeding and limits

- With “Seed at once, check each piece on its first upload”, or after “Mark as complete”, BoltTorrent now remembers after a
  restart which pieces it has checked. While a file keeps its place, its size and its modification time, the checked pieces
  are not read again before they are sent, so a long list on hard disks no longer starts over after each restart or update.
  Pieces read by a full check or checked as they were downloaded count too. After a pause nothing is read twice either.
- Torrents brought over from qBittorrent follow their category and Settings where their limits there were "Default", now and
  when you change them later. Before, each of them got limits of its own, and a change in the category did nothing for it.
  Where qBittorrent's share limits differ from the ones here, the import names both and offers a tick that takes them into
  Settings.
- A category's options say how many of its torrents have share limits of their own: a change there does nothing for those. One
  button lets them all follow the category, for example the ones an earlier import from qBittorrent gave such limits, and
  "Undo" gives each its own back.
- "Category, tags, limits" for several torrents also sets what happens at the share limit, "As in the category" included.
- A torrent that stands stopped at its share limit starts again when what happens there becomes super seeding, in its own
  options, in its category or in Settings, and it keeps its limits. Until now only resuming it by hand helped, and that took its
  limits away.

### The Web UI

- The Web UI has its own choice of theme: light, dark or as on the device, and any of BoltTorrent's themes. Each browser keeps its
  own, so a phone and a computer can look different. "As in BoltTorrent" goes back to the themes of the window.
- The text of the Web UI can be smaller or larger, from 90 to 130 %, and in another font: Inter as before, the one of the device, or
  any font installed there. Rows, columns and windows grow with it.
- In the Web UI you can add trackers to a torrent, or to several at once, change the address of a tracker and remove one.
  A personal key in an address stays off the screen until you change that address.
- The Web UI's settings have the trackers that are added to every new download: a switch and the list, as in the window.

### Search

- Search plugins go in several at once (Search → **Where to search…** → **Add a site**): pick as many .py files as you like, drop them on
  that window, or paste a link on each line. One that doesn't go in stops none of the others; it is named with the reason, and its
  link stays in the box (#74).

### Languages and Linux

- BoltTorrent speaks Italian: Settings → General → Language.
- On Linux BoltTorrent also comes as a Flatpak bundle, for x86-64 and 64-bit ARM: one file to install on any distribution with Flatpak.
  It tells you about new versions, like the other packages.

### Faster and steadier

- Changing **Peers in total** no longer restarts anything: the peers that fit stay connected, and those over the new limit
  that gave and took least are let go (#69).
- The window no longer waits for the disk after you pick a torrent or move a window. BoltTorrent remembers both for the next start, and
  on a hard disk, or a busy one, writing that down could hold the window for a moment after each click.
- Encrypted connections, which most peers use, take less of the processor: their cipher works about 1.4 times as fast.

### Fixed

- When a setting does restart the downloads or Air, they come back on the port they had. BoltTorrent could take its own port,
  not closed yet, for another program's and switch to a random one that the router doesn't forward (#69).
- A change of the Web UI's password or address could also cut off a page that was opened right after it.
- On Windows the mark that a file came from the internet no longer changes the file's modification time. It stays the time
  the download was written.
- In a small window of Tablo the progress bars no longer leave only “fiel…” of long names, and the button “Add” is not cut off
  beside the details in a Mac's smallest window: it becomes a plus.

## 2.8.0 — 2026-12-23

![BoltTorrent 2.8: at home everywhere](docs/media/releases/2.8.0/cover.png)

**At home everywhere.** [What is new, in films](docs/releases/2.8.0.md)

### Linux

- BoltTorrent for Linux, for x86-64 and 64-bit ARM computers: an AppImage, which is one file to open and nothing to install, a
  .deb and an .rpm package, and an archive with an install script.
- On Linux the AppImage updates itself, as BoltTorrent does on Windows and on a Mac. If a new version does not start, the
  previous one comes back. A copy from a package tells you about a new version and how to get it.
- On Linux the window has a frame like the ones around it: its buttons stand where your desktop keeps them, the title bar
  moves the window, a double click on it maximises, the edges resize it. Where the desktop draws the frame itself
  (Hyprland, sway), there is no second one.
- On Linux BoltTorrent goes into the tray and comes back, can start there, and keeps its icon when the panel restarts.
  Where nothing shows tray icons (GNOME without its extension), the close button minimises the window, and Settings say
  why. A magnet link or a `.torrent` file opened while BoltTorrent runs brings its window to the front.
- Notifications on Linux have their buttons, a click on one opens BoltTorrent, and with the sound off they are silent.
  On a desktop that shows no notifications the window itself comes up before the computer goes to sleep.
- On Linux BoltTorrent can open when you sign in, and can open `.torrent` files and magnet links. Switched off, it hands them
  back to the program that had them. If you move the AppImage or download a newer one, all of this follows it.
- Seeding through a VPN works on Linux as it does on Windows and a Mac: Air uses the VPN's adapter only, stops when it goes and
  resumes when it is back. How to set up WireGuard, OpenVPN and NetworkManager for it:
  [Seeding through a VPN](docs/VPN.md#on-linux).
- On Linux names like `tun0` go to whichever VPN connects first. When another VPN has the name of Air's adapter, Air stops
  and asks whether it may use it. A new address from the same VPN is no question.
- On Linux the list of network adapters says which ones are VPNs, whatever they are called: `proton0` and `office` as well as
  `wg0`. The networks Docker makes for its containers stay out of it.
- On Linux, when only Air uses the VPN, one rule is needed so that the system's own answers to peers go through it too. **Air
  health** says when the rule is missing and has the command that adds it.
- On Linux BoltTorrent knows your other drives: while one is not connected, its torrents wait for it instead of saying
  that their files are gone. Deleted files go to the Trash of their own drive; where there is none, nothing is deleted
  and you are told.
- On Linux the computer does not fall asleep while something downloads, and downloads pause when a drive is nearly full,
  as on Windows and a Mac.
- On Linux your torrents come over from qBittorrent too, also from its Flatpak.
- On Linux BoltTorrent also opens on a computer without a graphics card, in a virtual machine and on a system without a single
  font. If it can't open its window, it says what is missing and which package to install.
- On Linux addresses, paths and the log are written in the monospace font your desktop uses.

### A home server

- BoltTorrent can run without a window on a computer that stays on, a home server for example. Start `bolttorrent-server`
  on Linux, or the app itself with `--server` on any system, and manage your downloads in the Web UI. It prints a password for
  the first sign-in. The server has a list and settings of its own, and its Web UI answers on that computer only until you
  open it to your network. [Step by step](docs/SERVER.md).
- An image for Docker for home servers, `ghcr.io/piwqust/bolttorrent`, for x86-64 and 64-bit ARM. It runs as an ordinary user,
  takes about 30 MB of memory with an empty list and 130 MB with 1000 torrents, and stops within Docker's ten seconds with your
  list saved. A second example puts all of it behind a VPN.
- The Web UI's built-in page can change its own user name and password, under Settings. On a new server a “Set a password”
  button takes you there, and the page speaks your browser's language.

### The Web UI

- The Web UI's page has a new look, that of the program itself. Classic, a table with the filters at the left and the
  details below, opens first; Tablo, with large numbers, is one button away. The colours are the theme you chose in
  BoltTorrent.
- The Web UI's page is made for a phone too: the list fits the screen, the main buttons are under the thumb, and holding
  a torrent selects several.
- In the Web UI's page a pause and a changed setting can be undone at once, a search and the keyboard work in the list,
  and thousands of torrents scroll smoothly.

### Downloading and peers

- A peer that gave you something or took something from you and then dropped off is called back by BoltTorrent itself:
  after about 10 seconds, a minute, 5 minutes, then more and more rarely for a day. No tracker has to name it again. It
  works while seeding too, and helps most when a torrent has few peers.
- After a pause or a restart of BoltTorrent a torrent calls the peers it had right away, before its trackers answer. Their
  addresses are kept on your computer, in a file of their own, for a week. In anonymous mode nothing is kept. When you
  switch a VPN on or off, or change the adapter or the proxy, they are forgotten: a peer that knew your old address does
  not learn the new one from such a call.
- Under “All” the Peers tab says “Reconnecting in 40 s” about a peer that is called back. Settings → Network → Peers has how
  many peers a torrent remembers: 50 unless you change it, 0 turns all of this off.
- A download that is slower than its share looks for more peers by itself. If the limit is 15 MB/s and five torrents are
  downloading, each has a share of 3 MB/s; without a limit the best speed of the last week counts. It tries the peers it
  knows and asks the DHT, and its trackers no sooner than they allow. If a search brings nothing, the next one waits
  longer, up to 15 minutes. The torrent's log says so, and Settings → Network turns it off.
- The folder of a torrent can hold only the files you chose. In **Settings → Downloads** name a folder for parts of
  unchosen files: what BoltTorrent has to download of them goes there, a few megabytes instead of files that look like
  whole ones. What such files have left in your folders moves there too. Choose a file later, and nothing of it is
  downloaded twice. If the folder is gone, you are told once for all torrents, and your files go on seeding.

### Adding torrents

- The category is the first line of the add dialog, always in sight, and the folder below it follows. It used to stand among
  the other options, below the folder it changes. The same goes for several torrents at once.
- Click a `.torrent` file or a magnet link while BoltTorrent is in the tray, and only a small window comes up, not the whole
  program: the torrent, its files and the folder, in the middle of the screen your pointer is on. After Download, Cancel or
  Esc BoltTorrent is still in the tray. More links you click meanwhile join the same window. It is as high as it needs to
  be, and you can drag it bigger for a long list of files. “Add torrent…” in the tray's menu opens it too.
- With the add dialog switched off, a link you click while BoltTorrent is in the tray is added without any window, and a
  notification says so. If something went wrong after the window had closed, a notification says that too.

### Classic

- The Trackers tab of Classic is a table: the seeds and the peers each tracker reports stand in columns of their own, and a
  click on a column's name sorts by it.
- A tracker that answers but doesn't say how many seeds and peers there are is marked “doesn't report”, with how many peers
  it sent. If a tracker gives these numbers only when asked for them separately, BoltTorrent does that right after the usual
  announce.
- The speed graph at the foot of Classic's sidebar has a half for each direction: download goes up, upload goes down. Each has
  a scale of its own, with its speed now and its peak beside it, so a fast upload no longer hides the download.
- That graph shows an average over about 5 seconds instead of jumping every second, and your speed limit as a dashed line.
  Point at it to read the time and both speeds. A right click switches it to 30 minutes or 24 hours, and its upper edge can be
  dragged. The Speed tab draws all torrents the same way.
- The ready-made speeds in the speed menu are yours to choose. “Edit speeds…” at its foot adds, changes and removes them, for
  download and for upload, and puts the usual ones back. The limits of one torrent have a list of their own. Type a speed with
  its unit, such as 750 KB/s or 40 MB/s, and the menu puts it in its place. The lists go along when you export your settings.
- “Other…” in the same menus sets a limit you type once, without adding it to the list. The speed boxes in “Category, tags,
  limits” have an arrow that opens the ready-made speeds.

### Faster and lighter

- After a start a long list is seeding again within a minute. Torrents had their short check three a second at most, and
  with 3000 of them the last one had to wait a quarter of an hour.
- Each drive opens its own torrents at a start. One that is busy or slow no longer holds up the torrents on the others, and
  the window does not stand still while the folders of the whole list are looked up.
- The start of a long list no longer waits for checks. While torrents of a drive are still being opened, a check that reads
  a whole torrent does not begin there, unless you ask for it.
- With thousands of torrents, what BoltTorrent works out every second for the whole list, the peers and their pieces above
  all, takes a small part of the processor time it took. A command of yours no longer waits for it.
- With thousands of torrents, every encrypted connection from another peer took up to half a second of the processor on
  Windows, and with many peers several cores were busy all the time. Now it takes next to nothing, however long the list.
- Thousands of torrents that seed and wait take a third of the processor time they took, and over a quarter less memory.
- In Tablo a list of thousands of torrents scrolls more lightly: it is sorted, filtered and counted when something in it
  changes, not again at every step of the wheel.
- On Windows BoltTorrent takes about a third of the processor time it took while nothing happens, and next to none while
  it is in the tray. A long list that only waits for others to come costs less too, on every system.
- Checking files on Windows takes noticeably less processor time, and on a fast drive a check is over sooner.
- A piece that is checked is read a megabyte at a time instead of in small parts. That spares a hard disk that others read from
  too, most of all when pieces are checked right before they are uploaded.
- The installer for Windows is a quarter smaller, and so is what it puts on the disk.

### Fixed

- A download no longer crawls while your other torrents upload a lot. Downloaded data waited for the disk in one line with
  everything read for uploads. With “Seed at once, check each piece on its first upload”, or after “Mark as complete”, a
  download from dozens of seeds could stay under 1 MB/s. Now it is written without waiting for the uploads, and torrents you
  add meanwhile open right away.
- The line that says why a download is slow names the disk only when downloaded data waits to be written. Uploads that wait for
  the disk are no reason for it.
- A file you did not choose can be missing or cut short, and the rest of the torrent is not checked for it any more: only
  the pieces it shares with your files are in doubt. The torrent counts as complete and seeds without them. When somebody
  has those pieces they are downloaded, and nothing is written over your files. When you check the files and nothing can
  tell whether your part of such a piece is right, the torrent's log says so, and the piece is downloaded again.
- Torrents moved over from qBittorrent use what it keeps in its `.unwanted` folders: those pieces are not downloaded
  again, and nothing in the folders is moved or deleted. The torrents you moved over earlier are looked through once, at
  the next start. A second copy that BoltTorrent had made is deleted when `.unwanted` has all of it.
- “Mark as complete” helps a torrent stuck at 99 % because of a file you did not choose and no longer have. It also keeps
  the pieces your files share with files you did not choose. 2.7 forgot them and downloaded them again, although they were
  on the disk.
- A piece that your file shares with a file you did not choose is looked for on the disk before anybody is asked for it. A
  torrent that has stood at 99 % since “Mark as complete” in 2.7 becomes complete without a download. BoltTorrent reads
  only such pieces, one at a time, after the whole list is loaded.
- “Add trackers from a list on the web” can be turned on before its address is typed. It used to refuse, and the box took
  no text until it was on.
- The “?” at “Reserve disk space for whole files” says why a big download can pause at the start on a hard disk.
- When the search in Settings finds nothing, it suggests a few things to type. In Portuguese, Hungarian and Chinese it did
  not understand its own examples; now it does.
- Through a VPN, or a line that takes smaller packets than usual, a connection over uTP broke off after its first
  packets. Now it carries on.
- Choosing a VPN for seeding for the first time no longer says that the adapter came back, and gives no award for it.
- A file downloading from a link could end up cut short if you took it off the list and put it back at once, and one you
  deleted could leave a piece of itself in the folder. Now neither happens.

## 2.7.0 — 2026-12-23

![BoltTorrent 2.7: ask away](docs/media/releases/2.7.0/cover.png)

**Ask away.** [What is new, in films](docs/releases/2.7.0.md)

### Updates

- Every new version has a window of its own: a cover, the main things with pictures and short films, and below them all
  the changes and what came in the versions you skipped.
- When a new version is ready, an “Update” button lights up in the title bar. A click opens what's new and restarts
  nothing by itself. The pop-up notes about versions are gone.
- A new version installs by itself when it is not in your way: as you quit, as you start, or while the window is
  hidden. BoltTorrent opens where it was.
- On a Mac BoltTorrent now updates itself as it does on Windows. If a new version does not start, the previous one
  comes back.
- On a Mac, BoltTorrent opened from the disk image or from Downloads moves itself to Applications if you agree.

### Adding and sharing

- A link to a file that is not a torrent downloads too: paste `https://…/file.zip`, choose the folder, and it stands in
  the list beside the torrents. Several download at once and the rest wait their turn. A paused one goes on where it
  stopped if the server allows it, and after a broken connection it goes on by itself. These downloads use the same VPN
  adapter, proxy and speed limit as your torrents.
- The add dialog says less at once: the torrent's name and size, the folder, one line with the other options, and the
  files. Enter starts the download. A long file name keeps its end, so the episode number stays in sight.
- Several torrents are added in one window. Files dropped together, pasted links and anything that comes while it is
  open stand in one list with one folder and one “Download” button, which does not wait for the links to be looked up.
- The folder opens a menu of your last ten folders and the folders of your categories, with the free space on each
  drive. A category's folder files the download there too.
- Before the download starts, the add dialog says how much space the ticked files lack, whether the drive is connected
  and whether the folder can be written to.
- A season is ticked with one click: when a torrent has many files, its folders start closed. Ctrl+F finds files by a
  part of the name, *.mkv or /regex/, and “Only these” ticks what it found.
- A torrent that is already in the list is shown there, and its new trackers are added to it with one button.
- Share a folder or a file with a friend by link: drop it on the window or press “Share a folder or file…” (it was
  “Create .torrent”), then Enter, and copy the link. The form for a tracker is next to it.
- A link to a web page no longer passes for a torrent: the add dialog says what it is and opens the page.

### Search and RSS

- Search works from the first minute. With no source of your own it looks in the Internet Archive for old films,
  music, books and programs, without Python or Jackett.
- “Where to search” is one window for every source: the Internet Archive, the sites you added, your Jackett or
  Prowlarr. Each has a switch. It replaces the plugins window.
- A slow source no longer holds back the others: results come as each one answers. A result you already have says so,
  for example “In the list” or “Downloading · 42 %”.
- “Download new episodes” on an episode in RSS or on a search result makes the next ones download by themselves. The
  series, the first episode and the quality are filled in for you.
- RSS rules read as words and have a switch each. While you change a rule, you see what fits it. A feed that moved keeps
  its items and rules: “Change the address…” is in its menu.
- Search and RSS work from the keyboard: arrows, Enter to download, Ctrl+Enter to download without questions. The add
  dialog opens over them and gives them back.

### The list

- Why is it slow? The details of a slow or waiting download name the reason in one sentence: its place in the queue, a
  speed limit, no seeds, silent trackers, a full or slow disk, nobody able to connect to you. Where something helps,
  its button is there. A torrent in error has a “Fix” button in its row.
- Drag a download to its place in the queue, or move it with Alt+↑ and Alt+↓. Several picked ones move together, and
  every waiting download says its place, such as “2nd in line”.
- “Resume all” starts only what “Pause all” stopped. A torrent you had paused yourself before that waits on.
- A torrent removed by mistake can be brought back within ten minutes: “Bring back” in the note or Ctrl+Z. It keeps its
  category, limits and place, and is not checked again. A removal with the files cannot be undone.
- Pick several torrents in Tablo, and the panel on the right speaks of all of them and acts on all of them.
- One bar shows how much is downloaded and, after that, how much you gave back on the way to the limit or the next
  milestone. The words under the name say the same: “sent 140 MB of 3.4 GB”.
- Rows keep their places while the pointer moves over the list, also when it is sorted by speed.
- Type the beginning of a name to go to that torrent. PageUp and PageDown move by a screen and select with Shift. When
  nothing in the list has the name, a button in Tablo looks for it on the web.
- One line over Tablo's list instead of two: “Rows” or “Table” and the filters on the left; order, search, RSS and “Add”
  on the right.

### Details

- Tablo's details begin with what you open them for: the time left, the speed, the folder and the files. Pieces and
  technical facts come last. In a narrow window the tabs stay words.
- Options save by themselves: a choice at once, a box on Enter or when you leave it. Esc puts back what was there. If a
  new category would move the files, BoltTorrent asks first.
- Check only the files you choose: “Check file” is in the menu of the Files tab, and Ctrl or Shift pick several. One film
  of a huge torrent is checked quickly, and a paused torrent stays paused. BoltTorrent offers to cut off what is extra at
  the end of a file. The Web API has it as `torrents/recheckFiles`.
- The speed chart covers the time before you opened it: the last half hour, day, week or month.
- In Tablo a peer shows its program, its whole address and how much came from it, and the Trackers page begins with
  whether they answer.

### Classic

- The percentage stands beside its bar and is easy to read in every theme. “Compact” fits 20 torrents where 13 stood.
- A line over the table names the filters that are on and removes each with a click.
- The View menu holds the columns, row height, groups and the double click. “Fit all the columns” is in the header's
  right-click menu.
- The Speed tab shows the torrent you picked, over half an hour, a day, a week or a month.
- Downloads can be dragged in the queue, and rows stand still under the pointer, as in Tablo.
- Alt or F10 opens the menu bar for the arrows, F2 renames, and Shift+Del asks whether to remove the torrent with its
  files.

### The window and Settings

- `.torrent` files have an icon of their own, on Windows and on a Mac: a dark sheet split by a glowing lightning. They no
  longer look like BoltTorrent itself.
- BoltTorrent can speak any language. A language is one file that anybody can translate and send: the window, the
  notifications, the Web UI and the installer all use it. Settings → General → “How to translate” tells how.
- Portuguese (Brazil), Hungarian and Simplified Chinese are in it from the start. A word that sounds wrong to you
  can be corrected the same way.
- You can try a translation of your own without building anything: put the file into BoltTorrent's folder, choose it in
  the list of languages, and see the new words each time you save it.
- A new BoltTorrent starts in the language of your system, if it speaks it well enough.
- Free up space: click the free space at the bottom to see what you have downloaded, biggest first or longest without
  uploads. Tick what is in the way and you see how much it frees; delete it or move it to another disk.
- The tiles answer at a glance when the queue will be done, how the upload goes and what each of the last seven days
  brought. In a low window they fold into one line, and Ctrl+H does it by hand.
- The search in Settings and Ctrl+P understand “at night”, “don't seed” or “port closed”, forgive a wrong letter and
  find a word typed in the other keyboard layout.
- Settings → Network says whether others connect to you. If nobody does, it tells which port to open on the router, or
  asks the router for you.
- Settings have clearer places: “Queue and seeding”, “Remote access”, all about peers in “Network”. When something is
  wrong, the button that helps stands beside it. New there: “Don't seed” and notifications without a sound.
- “When downloads finish” is in Settings → Downloads too: quit BoltTorrent, sleep or shut down once the whole queue is
  downloaded.
- F1 or ? shows the keyboard shortcuts that work where you are.
- Notes at the bottom join into one (“Torrents added: 5”), wait while the pointer is over them and close with Esc.
- In Statistics the awards stand right under the chart. The new trophies come alive, the latest one is large, and the
  next ones show how much is left: the less it is, the more colour a trophy has.
- Statistics begin with how much, on which days and which torrents give the most. The month in review can be shared as
  a picture, with the torrent's name on it only if you tick it.
- The log is sorted by days and shows one kind of event or one torrent. “Copy for a report” copies it for GitHub
  without names of torrents, addresses and folders.
- On a new install, the files of deleted torrents go to the Recycle Bin. If you already use BoltTorrent, nothing
  changes: the choice is in Settings → Downloads.

### Fixed

- A torrent that was complete is no longer downloaded again unless you say so. When its files are not found, it stands,
  says where it looked, and offers to point at the folder, check again or “Download again”.
- Torrents added before 2.5.0 whose names were read wrongly find their files again at the next start. So do files that
  qBittorrent saved with “_” in place of letters it could not read. Nothing on the disk is renamed.
- Pause, start and check answer at once, also while a big list loads or the disk is busy: the row says “Pausing…”,
  “Starting…” or “Will be checked”. A pause stops the traffic right away, and you can still take back what has not begun.
  The Web API no longer keeps a program waiting for minutes: it says that the command is accepted, and
  `bolttorrent_asked` in `torrents/info` tells what is still to be done.
- Opening a .torrent or a magnet link while BoltTorrent is open reaches its window again. On some computers it waited half
  a minute and ended with an error. If it still cannot be handed over, the message names what was not taken and how to
  add it.
- “Use existing folder…” accepts the folder the torrent already has when the files in it have other names.
- “Move up in queue” and “Move down in queue” move a download by one place again, also when some downloads have
  finished.
- “Delete with files” no longer asks for another folder when a second torrent uses the same files: it says so and
  keeps them.
- Enter no longer presses “Delete” where the files can't be brought back. And when a new share limit would at once take
  torrents together with their files, BoltTorrent asks first.
- If the VPN goes away, seeding through it stops at once, even while BoltTorrent is busy with a long command.
- The Mac disk image shows its picture with the arrow and its icons again.
- macOS no longer asks about folders and the local network again after every version. The first start of this one asks
  for the last time.
- The mini window shows uploads too. It can also pause everything and open the main window.
- An RSS rule without words can no longer be saved by accident for every feed.
- Classic no longer slows down with thousands of torrents as the pointer moves over the table.
## 2.6.0 — 2026-12-22

![BoltTorrent 2.6: a window on your server](docs/media/releases/2.6.0/cover.png)

**A window on your server.** [What is new, in pictures](docs/releases/2.6.0.md)

### Remote qBittorrent

- A qBittorrent on another computer, such as a server, a NAS or a seedbox, now has a page in BoltTorrent. Enter the
  address of its Web UI, the user name and password (or an API key), and see its torrents with progress and speeds,
  their files, trackers and peers. Add magnet links and .torrent files, start, stop, check and remove torrents, set
  limits, categories and tags. Open it from File → Remote qBittorrent…, Settings → Access or the command palette.
  Your own torrents stay on their page, and no action there touches them. Saved passwords are encrypted, and a
  self-signed certificate is accepted only after you have seen it and agreed.
- On the page of a qBittorrent on another computer, a torrent that reached its share limit says Limit reached, and the
  hint shows the numbers. qBittorrent does not say what stopped the others, and the hint tells you so. If BoltTorrent
  runs there, you see the exact cause.

### Adding and files

- Rename files and folders in the add dialog before the download starts: use the pencil beside a name, “Rename…” in
  its right-click menu, or F2. The files are saved under the new names from the start, and the arrow beside a changed
  name puts the torrent's own name back.
- The add dialog shows which files are already in the chosen folder. Those of another size are marked, because the
  download will overwrite them.
- When you rename a file in a torrent's Files tab, only the name before the extension is selected, so typing keeps
  the extension.
- You can delete some files of a torrent from the disk and keep seeding the rest. Right-click a file or a folder in
  the torrent's file list and choose “Delete from disk…”, or untick files and press the button that appears beside
  Apply. BoltTorrent asks first and says how much space this frees. The files go to the Recycle Bin (the Trash on a
  Mac) if Settings send removed files there. Pieces that a deleted file shares with the files you keep stay in a small
  hidden folder, so the rest of the torrent remains complete. Tick a deleted file to download it again.
  The Web API has it as `torrents/deleteFiles`.
- You can choose the ending of unfinished files: `.!qB` as before, or your own, such as `.part` or `.!bt`
  (Settings → Downloads, under “An ending on unfinished files”). The files you are downloading now are renamed too.
  The Web API has the ending as `bolttorrent_incomplete_files_ext`; `incomplete_files_ext` still turns it on and off.
- “Remember last download folder” is on by default. You can turn it off beside the folder in Add Torrent or Add Links,
  or in Settings → Downloads.

### Categories

- A category can have its own share limits (ratio, seeding time, inactive seeding time), the action at them, a folder
  for unfinished files, speed limits and tags. Open them with the gear beside the category in Settings → Downloads,
  or with “Options…” in Classic's sidebar. A torrent's own setting still wins over its category's.
- A category can take new torrents by their name or their files, such as “podcast” or *.mkv. When several categories
  match, the one higher in the list wins; the arrow beside a category moves it up.
- The add dialog picks the category whose name rules the torrent matches. You can still choose another one or none.
- A torrent's Options say when a share limit or the action at it comes from its category.

### Starting and checking

- A download with some of its files on the disk, and others missing or cut short, gets the missing pieces at once.
  Its files on the disk are checked in their turn while it goes on. Until then nothing is written over them, no peer
  is offered them, and the download does not count as finished. At a start, unfinished downloads go on the same way,
  without waiting for a check.
- Tablo and Classic say in the list and the details how much of a download still waits for its check, such as
  “1.9 GB waiting for check”, or how far that check is. “Check first” works for it too.
- A download with none of its files on the disk yet starts at once instead of waiting for a check.
  When only some files are there, the check reads only those. Files on a drive that is not connected,
  or in a folder BoltTorrent cannot open, are never taken as missing.
- Shorter background checks go first within each priority group, so more torrents can start seeding sooner.
  Checks you request still take priority.
- New option in Settings → Advanced → Checking files: “Seed at once, check each piece on its first upload”. Downloads
  with saved check data start seeding without reading their files, and each piece is checked before it is first sent.
  A damaged piece is never sent, and its torrent is checked again in full. Off by default; also in the Web API.
- “Mark as complete…” under More in the torrent menu, in Tablo and Classic, and in the command palette: a download
  whose files you copied in yourself starts seeding without a full check, keeping its category, tags and statistics.
  It asks first, and refuses when a chosen file is missing or has another size, naming the file. Each piece is then
  checked before it is first sent. The Web API has it as `torrents/setComplete`.

### Seeding

- “Read cache” in Settings → Advanced → Reading for upload is for seeding from a hard disk to many peers. BoltTorrent
  can read together the blocks a peer has already asked for, read ahead, or read the rest of a piece at once, and keeps
  what it read in memory (64 MB unless you change it). In our test with 32 peers a hard disk read the same data in 3 to
  6 seconds instead of 18; an SSD gained nothing you would notice, so it is off by default. Statistics shows how much
  was answered from memory. In the Web API, qBittorrent's `disk_cache` turns it on and sets the memory.
- “Rarest downloads first” in Settings → Connections decides who seeds when you keep more finished downloads than
  “Seed at once” allows. The places go to the downloads with the fewest seeds per downloading peer. BoltTorrent compares
  them again every 15 minutes, lets each one seed for at least 30, and gives away the place of one that uploaded nothing
  for half an hour. It asks the trackers for the numbers, so waiting downloads show their seeds and peers in the list
  too. Forced torrents keep running, and seeding through the VPN is not affected. Off by default. In the Web API:
  `bolttorrent_seed_rotation`, `bolttorrent_seed_rotation_interval` and `bolttorrent_seed_rotation_min_active`.
- Resuming a torrent that is past its share limit asks first, because it would stop again at once. You can seed it
  without a limit, change the limit or leave it stopped. Several selected torrents get one question, and the ones below
  their limits start without waiting for the answer. Force start asks the same way.

### The list and the log

- The list says why a torrent is stopped, in the same words in Tablo, Classic, the details and the web page: Paused,
  All paused, Session paused, Low disk space, Not all files or Limit reached. Point at it to read more. For a limit,
  the hint gives its numbers and the category it comes from, such as “ratio 3.00 of 3.00 (category “Series”)”.
- “Completed” now means one thing: the download is complete. Only the filters use the word, also in Tablo, where the
  filter was called “Done”. Classic's “Paused” filter is now “Stopped”, because it also holds torrents that reached
  their limit.
- The Journal tab of a torrent is now called Log and has two views. Highlights is what the tab showed before.
  Full log lists everything since BoltTorrent started: what the trackers and the DHT answered, which peers connected
  and why they left, refused bans, damaged pieces, checks and moved files. You can show only problems or errors,
  and copy the lines you pick or all of them. The list stays where you scrolled it while new lines arrive.
- A peer has a log of its own: choose “Log of this peer” in its menu on the Peers tab, or click its address in the
  full log. “Any port” adds its other connections, and the “Full log” button leads back.
- “Search DHT now” under More in the torrent menu, and in the command palette, asks the DHT for a download's peers
  without waiting for the next search, then says how many it found and how many are new. A torrent can be searched
  for again after 20 seconds. The command is not offered for private torrents and those in Air.
- Statistics shows how the DHT is doing: its state, nodes, buckets, searches and traffic, for downloads and Air apart.
- Classic and Tablo's table can show a Tracker status column: Working, Updating…, Not working, Not contacted yet or
  No trackers, with how many trackers work, such as “Working 1/3”. Sort by it to bring the torrents no tracker answers
  to the top. Its hint shows what each tracker said, the seeds and peers it counted and when it is asked next.
  In Tablo's rows, a running torrent says when no tracker works, and the tracker filter has “No tracker works”.
- The Trackers tab says “updating…” while BoltTorrent is waiting for a tracker's answer, and the Web API reports
  the torrent's tracker status as `updating` then.
- “Replace tracker address…” in the torrent menu changes the start of the tracker addresses of all selected
  torrents at once, for example from `http://` to `https://`, and keeps each torrent's own key. The list is saved once.
  The Web API has the same call, `torrents/replaceTrackers`.

### Settings and the app

- “Export settings…” in Settings → General puts your settings, categories, tags, RSS feeds and rules, the speed
  schedule, the Web UI options and the saved servers of Remote qBittorrent into one file. Tick Torrents for a full
  backup with the list and its .torrent files. Passwords stay out unless you tick them; they are written as plain
  text.
- “Import settings…” shows what a file would change before it changes anything. You choose which parts to take and say
  where folders of the other computer are on this one. Your present settings are saved to a file first. New torrents come
  in stopped, and those you have are not touched.
- “Quit BoltTorrent” closes the app when downloads finish and leaves the computer on. You have a minute to cancel.
  It applies once, in both Tablo and Classic.
- Mac downloads are smaller. Choose Apple silicon or Intel to get just the version for your Mac.

### Moving from qBittorrent

- The qBittorrent import brings over each category's share limits, the action at them, its folder for unfinished
  files, and automatic management. Torrents whose limits were “Default” there follow their category. A category that
  removed torrents at its limits stops them instead, and the import summary says so.
- Importing from qBittorrent keeps the pieces qBittorrent already had of an unfinished torrent, so they are not
  downloaded again. They are saved at once, even before downloading starts, and a restart does not lose them. A
  sample of them is checked first, and the whole torrent if one does not match or a file is missing.
- Importing from qBittorrent now recognises complete torrents with a packed piece map, including the last partial byte.
  Those torrents can use the shorter sample check when their files are in place.

### Web API

- The Web API's torrent list has `stop_reason` beside qBittorrent's `state`: one word for why a torrent is stopped, such
  as `limit`, `user` or `low_disk`.
- The Web API now reports the status, working count and message for each torrent's trackers in the torrent list.
- The Web API's torrent list says how many bytes of a running download are on the disk and not checked yet
  (`bolttorrent_unchecked`) and how far their check is (`bolttorrent_unchecked_progress`, from 0 to 1, or null while
  it waits). The built-in web page shows both beside the state.
- In the Web API, `log/main` takes `hash` and `peer` and answers with the log of that torrent, or of that peer:
  trackers, the DHT, connections and why they ended, bans, damaged pieces, checks and moved files. The log keeps
  tracker names only, never their keys. Without the two parameters the call answers as before.
- The Web API has `torrents/searchDht`: it asks the DHT for the peers of public downloads at once, without announcing
  to their trackers, and the torrent's log then says how many peers it found. Private torrents and those in Air are
  refused with the reason. The web page has a “Search DHT” button, and `transfer/info` and `sync/maindata` describe the
  DHT in `bolt_dht`.
- The Web API's createCategory and editCategory take qBittorrent's fields for a category's share limits, the action
  at them and its folder for unfinished files. torrents/categories and sync/maindata return them.
- The Web API exports and imports the settings with `app/exportSettings` and `app/importSettings`, with a preview too.
- The Web API's `torrents/trackers` gives full tracker addresses, as qBittorrent does, so a script can send them
  back to `editTracker` and `removeTrackers`. The window, the logs and the built-in web page still hide the keys.
- The Web API accepts full tracker addresses for edits and removals. When two trackers share a masked address,
  it asks for the full address before making a change.

### Fixed

- Labels, numbers and buttons no longer lose their ends or lie over each other in a small window with large text.
  This was wrong in the tiles, a torrent's details, its peers, Statistics, awards, Classic's file list and the add dialogs.
  A line that has no room now wraps or gives way to a shorter one. On a Mac the smallest window grows with the text size.
- Number fields in Settings now grow to fit longer units, leaving room for the value and the cursor.
- Classic and the Web API leave torrents that are still opening or checking out of Completed.
  Unknown progress at startup appears as a dash. The Russian labels distinguish opening the list from downloading.
- You can drag the scrollbar in Classic and Tablo, even in lists with thousands of torrents.
  Click above or below the thumb to move one page.
- Before reading a block queued for upload, BoltTorrent checks that the piece is still marked as available.
- In Classic, “Add an HTTP source…” under a torrent's trackers now opens the HTTP sources tab.
- With less motion on, the arrow keys work in the list again after you close a question or another dialog.
- On a narrow screen the Web UI keeps each number in the status bar beside its unit, and a wide table of files
  scrolls by itself instead of stretching the page.
- On a Mac, a torrent of a few hundred files, or a long list of them, no longer fails with "Too many open files":
  BoltTorrent now asks macOS for room for as many open files as it allows, instead of the 256 an app starts with.
- On macOS, the Dock icon now shows a bright yellow bolt against the dark background in Dark Mode.

## 2.5.0 — 2026-12-21

### New

- A torrent's file list can be ordered by name, progress, priority, size or what is left: click a column's name in
  Classic (again to reverse), or choose it above the list in Tablo with ↑↓ beside it. Folders come first with their
  totals, the files of each folder are ordered among themselves, and the order is remembered. Lines whose progress
  changes do not jump under the pointer. Classic's file list gets a **Left** column, and its header stays in view
  while the list scrolls.
- A torrent's comment in its details can be selected and copied, and its web links open in the browser with a
  click. Its right-click menu copies the whole comment, or opens or copies the link under the pointer. Classic
  shows the comment in full under the facts instead of one cut line, and a very long comment shows its start with
  **Show all**.
- Add Torrent and Add Links remember the last download folder you chose, even after a restart. Category folders and automatic management still take priority.
- Clear one entry or the whole journal in Events or on a torrent’s Journal tab. When searching Events, you can clear just the matches. Cleared entries only leave the list: the charts, Health, What to fix and Awards still count them, and Undo in the note brings them back. The bin of an entry shows when the pointer is over it.
- New in Settings → Downloads: "Move finished files to their folder one by one". With a folder for unfinished
  downloads set, each file goes to the download's folder as soon as it is complete and checked, and the rest keeps
  downloading. With a folder for completed downloads set, the files go straight there. Off by default. When the
  download's folder or category changes, the moved files go along. If another program keeps a file's old copy open,
  BoltTorrent says so in the download's details and in the events, with the path, and deletes it once it can
  ("Check again" tries at once); the other files keep moving meanwhile. If you remove the download from the list
  meanwhile, the old copy still goes once it can, also after a restart, when the moved file is in its place or was
  deleted with the download; when the old copy is all that is left of the file, it goes the way the download's
  files go (into the Recycle Bin if that is your choice). If it has to stay, the events say where it is.
- Files you pick later in a download that is already in its folder download in the folder for unfinished downloads,
  when one is set, and join the others once the download is complete. The files it already has stay where they
  are: nothing is copied back.
- A long start says what it is doing and how far it got: the title bar (with a bar), Classic's status bar and the tray icon say "Opening the network", then "Loading torrents 1250 / 3163 · 39%", then "Checking torrents 12 / 40", also once downloads already seed. Their tooltip tells the time left, the torrent it is at, and how many torrents wait to load, wait for their check, are being checked, are ready and are seeding. Where Classic's status bar is short of room, its other parts step aside first, then the words of the start (the numbers "1250 / 3163" stay, the words go to the tooltip), and the free space stays in view at its right edge. The Web API gives the same as `bolt_startup` in `transfer/info` and `sync/maindata`, and the built-in Web UI shows it in its status bar.
- While a big list loads at a start, a download not loaded yet says "Waiting to load" instead of "Waiting for network" with nothing done: its progress and its pause stay as they were, and its row in Tablo reads "waiting to load · 378 MB of 922 MB", and Classic's Time left column and its details show a dash, not the ∞ of a download that stands for want of speed (so does one waiting for the network). The Web API shows it as `checkingResumeData`, like qBittorrent, and `bolttorrent_waits` tells it (`"load"`) from one waiting for its check (`"check"`).
- Checks wait their turn in a line you can see: a torrent waiting for its check says "Waiting for check" (`checkingResumeData` in the Web API), the ones you add, recheck or start are checked first, then the ones you seed through the VPN, then the downloads with saved check data, and "Check first" in a torrent's menu, in the command palette or `torrents/checkFirst` in the Web API moves one up. How many are checked at once is a setting (Settings → Advanced → Checking files, 1 to 4, and `max_active_checking_torrents` in the Web API, which now says the real number). It counts downloads and seeding through the VPN together, rechecks of several torrents included: with 1, the torrents are checked one by one, which spares hard disks. A folder you point a torrent at with **Use existing folder…** is read at once, and the other checks wait for it.
- "Check every download again when it completes" no longer skips a download whose files are being moved at that
  moment: the check runs once they are in their folder.
- While a torrent's files are checked, its file list shows where the check is, in both looks: the file being read
  has a **checking** mark and how much of it was read, the files the check has not come to say **waiting**, and
  those it went past show what it found (all here, a part with its percent, or **unreadable**).
  A folder says **checking** while the check reads one of its files and **waiting** till it comes to them, and
  shows its percent once the check went past them all.
  The details name the file being read and how far into it, "Checking · Episode 3.mkv, 1.2 GB of 4.0 GB"; a quick
  check of the progress saved last time says "quick check" and counts the pieces it reads. A download waiting for
  its turn says "waiting for check · in the line of checks", with an icon of its own (a magnifier over a list, not the
  clock of a queued download) and a dash instead of a percent, of what
  it has and of the time left, in the list and the details; every file says **waiting** (its check reads them all)
  and the piece map waits for the check instead of showing none. One whose check you paused says "check paused ·
  starts over when resumed" (in Classic's Status column too), with dashes as well, and its files keep what the
  check had found; the progress on the taskbar button (on the Dock icon on a Mac) leaves it out. A state cut
  short in Classic's narrow Status column shows in full under the pointer. That column is a little wider by default,
  so "Waiting for check" and "Waiting to load" read whole in it.
- The add dialog asks for the name of the download's folder, in both looks: **Folder name** under the folder, filled
  in with the torrent's name, and under it the path the files will go to. Give it another name and the download gets
  its folder under that name and keeps it when it is moved by hand, by its category or into the folder for completed
  downloads; removed with its files, that folder goes too once it is empty. Files already there under that name are
  not downloaded again. A name Windows would not take (a dot at the end, `\ / : * ? " < > |`, CON, NUL, COM1…) turns
  the box red with the reason, and **Download** waits; the same rules hold on a Mac, so the folder can go to a
  Windows drive later. For a magnet link the box shows once its file list has arrived. Where the files go straight
  into the chosen folder (a single file with the layout **Original**, or **Don't create subfolder**), there is no box.
- New in Settings → Privacy: **Use the system proxy (HTTP_PROXY, HTTPS_PROXY)**, off by default. Turned on, trackers,
  .torrent links, RSS, search, search plugins and updates go through the proxy those variables set for all
  programs; links to this computer still go straight. A SOCKS5 proxy in the settings comes first for trackers and
  links, and seeding through the VPN never uses it. In the Web API it is `bolttorrent_use_system_proxy` of
  `app/preferences`.
- **Use existing folder…** points a torrent at a folder that already holds its files, maybe under another name, for
  instance after you moved them by hand. It is in a torrent's menu (under **More** for a download), in Classic's
  **Torrent** menu, in the command palette, in the details under **Options → Where the files are** and on the "files
  are missing" card. The files stay where they are: BoltTorrent reads them there and checks every piece against the
  torrent, writes nothing in that folder and leaves the old one alone. Before it asks, it tells how many files are
  there with their names and sizes; after the check, how many were checked by their hashes, only in part, could not
  be read or are missing. All of them found, the torrent goes on from there (a complete download seeds). A part
  found, a download waits on pause with **Download the rest here**. Nothing found, nothing changes. A folder chosen
  this way is not moved by the folder for completed downloads, by a category or by automatic management;
  **Move files…** still moves the files.
- Torrents brought over from qBittorrent without their files are listed under **Moving from qBittorrent**, each
  with **Use existing folder…**. When exactly one folder beside theirs holds all their files under the same names
  and sizes (renamed by hand, say), it is offered as **Use "…"…**: it is taken only once you agree and every piece
  there has been read and checked. Such a torrent is no longer taken as checked on qBittorrent's word.
- Web API: `torrents/setContentPath` (`hash`, `path`) points a torrent at a folder that already holds its files,
  maybe under another name. Nothing is moved: the files there are checked against the torrent by reading only, and
  the answer says what was found (`files`, `found`, `verified`, `missing` and so on, with a `summary`). Nothing of
  it found, it is refused and stays where it was. A download that found only a part of its files waits for
  `torrents/downloadRest` to download the rest there. `torrents/setLocation` still moves the files.

### Fixed

- A torrent whose names are in an old encoding with their UTF-8 copy beside them (`name.utf-8`, `path.utf-8`,
  which uTorrent, Tixati and libtorrent write) shows its real names and downloads into a folder of its real name:
  "… - ТВ3", not "… - าย3". Its comment and the program that made it come from their UTF-8 copies too. Torrents
  already in the list keep the names their files have on disk: nothing is renamed.
- The path a program run when a download is added or finished gets (`%F`, `%R`) names a download's own folder once:
  it was "…\Name\Name" before.
- The Web API gives a download's save path, content path, root path and file names by the folder it is really in,
  as qBittorrent does: one put straight into a folder that happens to have the torrent's name has no folder of its
  own there, and a single file in a subfolder is "Subfolder/File".
- A download brought over from qBittorrent whose folder was renamed there keeps that folder as its own: moved by
  hand, by its category or when it completes, its files stay together in a folder of that name instead of landing
  loose in the new place, and removed with its files, the folder goes too once it is empty.
- Air's "Set location…" (now **Use existing folder…**) names the new folder only once every piece of the files there
  has been read and checked, and nothing in that folder is written; with a file broken or missing there, Air keeps
  seeding from the old folder. Before, the new folder was written first and checked after.
- A big list of downloads loads faster at a start, several times faster for downloads of many files: each folder of a download is read once, instead of asking the disk about every file three or four times.
- While a big list of downloads loads, the window and the Web API no longer freeze on the first second of the start, and seeding through the VPN starts first instead of waiting for every download.
- With a big list of downloads, the downloads' network, the Web UI and seeding start within seconds of a start, not after the whole list is loaded: the list goes in a few dozen at a time, the ones that can seed at once first, and the window and every command answer in between. Starting, force starting, rechecking or "Check first" on a download not loaded yet loads it at once; a pause or a removal is kept and the load follows it.
- After a network setting changes (port, adapter, proxy, encryption, DHT and so on), or seeding through the VPN reconnects, torrents already checked since BoltTorrent started seed again at once: they are no longer read from the disk again or put behind the downloads that need a full check. A recheck still reads every piece.
- A Web API client that changes several network settings at once (port, DHT, encryption, proxy and so on) restarts the download session once, not once for each of them: every restart loads the whole list again.
- A check of the files that is paused and started again counts from the start: its percent no longer jumps ahead
  and stands at 100 % long before the check ends.
- While the files are checked, a torrent's file list no longer shows every file as complete (or as empty) before
  the check has read it: a file shows what the check has found of it so far.
- While the files are checked, the Web API says how far the check has read: `progress`, `completed` and
  `amount_left` of `torrents/info` no longer show a downloaded torrent as complete (or the others as empty) before
  the check has read it, and one waiting for its check has 0 there. In `torrents/files` a file's `progress` is what
  the check has found whole of it so far, and `bolttorrent_check` says where the check is with it: `waiting`,
  `checking`, `checked` or `unreadable`. A download whose check was paused midway has 0 there too and is
  `stoppedDL` (its check reads every file again when it is resumed), with `bolttorrent_check_paused` set.
- The built-in Web UI says "Waiting for check" with a dash instead of a percent for a download waiting for its
  check, and "Check paused" with a dash for one whose check was paused midway, draws the bar of a check in amber,
  shows no time left while the files are checked, has a **Checking** filter, and in a download's files shows where
  the check is with each: **waiting**, **checking**, **unreadable**.
- A link from an RSS feed or a search result that hides letters which show nothing or turn the text round, or
  that is longer than 2,048 characters, is no longer opened in the browser: it could look like another address.
- Saving the list of downloads, the settings or BoltTorrent's other files no longer fails now and then with "Access is
  denied" while another program reads the file, such as the antivirus checking the copy saved a moment before. A
  command given right after another one (stop, start, from the window or the Web API) could fail with it.
- A .torrent link of an indexer on this computer (Jackett, Prowlarr) is fetched directly also when a proxy for all
  programs is set in the HTTP_PROXY variable: through that proxy the download could break off or never reach the
  indexer.
- BoltTorrent no longer goes through a proxy that the HTTP_PROXY or HTTPS_PROXY variable sets for all programs:
  trackers, .torrent links, RSS, search, search plugins and updates go straight out, the same way as the peers of
  the download, as in qBittorrent. Before, they went through that proxy while the peers went around it. A SOCKS5
  proxy in BoltTorrent's settings works as before, and **Use the system proxy** in Settings → Privacy brings the old
  way back.
- Creating a torrent no longer fails now and then with "Access is denied" while another program looks at the new
  .torrent file, such as the antivirus or a Web API client waiting for it.
- The percent on a progress bar in Classic's list reads at every share, in the light and the dark theme: where the
  end of the bar's colour runs under the digits, the digits on the colour turn dark or white to suit it (dark on the
  yellow of a check) and those on the empty part keep the colour of the text. It was white with a thin rim and hard
  to read.
- In Tablo's narrow details panel the words "After download, seed up to" no longer break in the middle of a word or
  stand one word to a line: where they do not fit beside the 1× 2× 3× ∞ buttons, they stand on a line above them.
- The state under a torrent's name in Tablo's details panel is no longer cut short in a narrow panel ("Waiting for
  check · in the line of ch…"): where one line is too short, what follows the state's word goes to a second line
  under it.
- In Tablo's narrow details panel the names in a torrent's file list are no longer cut to a letter or two ("01.
  S…"): a file's or a folder's name has the whole width of its line, and its size and how far it is (under the
  pointer, its priority and Play) stand on a line under it. The file the check reads keeps its **checking** mark
  and percent there, the files it has not come to say **waiting**.

### Licence

- BoltTorrent is now under the GNU GPL, version 3 or later. You can still use, change and share it; a changed version shared with others has to stay open, with its source code, and carry its own name. Versions up to 2.4.1 stay under Apache 2.0.

## 2.4.1 — 2026-12-19

![BoltTorrent 2.4.1: fresh parts](docs/media/releases/2.4.1/cover.png)

**Fresh parts.** [What is new, in pictures](docs/releases/2.4.1.md)

### Fixed

- On Windows uTP no longer stops until the next start when one peer goes away or sends too large a packet.
- Libraries with published security problems are replaced with fixed versions: `serde_json` 1.0.157, `url`
  2.5.9 and `ringbuf` 0.5.2. Withdrawn versions of `serde` and `pin-project-lite` are gone too.

## 2.4.0 — 2026-12-19

![BoltTorrent 2.4: torrents that grow](docs/media/releases/2.4.0/cover.png)

**Torrents that grow.** [What is new, in pictures](docs/releases/2.4.0.md)

### New

- Statistics can show only what you sent or only what you received: one switch changes the whole page and
  the CSV. There is a new Today by the hour, and a running total beside the period before.
- The speed chart can show 30 minutes, 3 or 12 hours, a day, a week or a month: press the time on the tile.
  The history survives a restart. A torrent's details show its upload over a week and a month.
- The table is new: torrents grouped by state with totals, progress and copies as bars, a chart of the last
  24 hours, and columns you can choose, move and resize.
- Copy milestones no longer end at 50×. A torrent grows from Sprout to Tree, Grove, Forest and Taiga, and
  its details show what comes next and roughly when.
- 24 new awards, 14 of them secret, each with its own animated trophy. Secrets now give a hint. The awards
  window and the trophies are much larger, and a trophy no longer blinks when its animation ends.
- Refreshed the artwork and animations for all 64 awards. Medals, cups and magnets are easier to tell apart by tier.
- What is wrong can be hidden: each line of "What to fix" has "Hide", and hidden ones can be brought back.

### Easier

- Settings take nearly the whole window and are easier to read: larger text and more room between the groups.
  "On this page" on the right shows where you are and takes you to a group. In Appearance the preview stands
  there.
- Tabs of the title bar can be dragged into another order again.
- Nothing you pick gets a frame round it any more: it lies on a stronger ground.
- The menu of a torrent is shorter: queue, copying and rare commands are one press further. If the details
  are open already, it offers them in a window of their own.
- The Pause button shows the speed it stops. The rocket opens speed limits and tells in amber what holds the
  speed.
- A magnet link can be downloaded without waiting for its file list.
- Ctrl+P finds settings and opens them in place.
- "Create .torrent" asks only for what is needed, and a torrent without trackers is no longer private by
  default. The add dialog also leads to sharing your own files.
- The details and the rows no longer repeat themselves, and the status bar shows the free space on the disk.

### On a Mac

- On a Mac the window has the system's own font and sizes, with one bar on top instead of two.

## 2.3.0 — 2026-12-17

BoltTorrent is an ordinary torrent client first: seeding through a VPN is now an extra for those who
publish torrents of their own. Please update from 2.2.0: it kept the processor busy all the time.

- BoltTorrent no longer takes about two processor cores while it seeds or waits, as 2.2.0 did.
- BoltTorrent runs on a Mac too: macOS 13 or later, Apple silicon and Intel, with the menu bar, the Dock
  and shortcuts with ⌘.
- Downloads and seeds stand in one list. Two tabs, as before, are a choice in **Settings → Layout** while
  seeding through a VPN is on.
- Seeding through a VPN (Air) is turned on in **Settings → Network**. Until then nothing in the window
  speaks of it. If you have used it, it stays on with everything as it was.
- "Intake" is no more: its tab is called "Downloads", and its network is simply the regular one. Your
  torrents, folders and settings stay.
- A torrent you have just created can be seeded at once on the regular network, from where its files are.
- Without seeding through a VPN, Statistics show what was sent and received, without a split by network.
- Classic is rebuilt. Torrents can be shown in groups: by status, category, tracker, folder or day added,
  and a group folds with a click.
- Classic has many more columns, and the table can scroll sideways instead of hiding them. The sorting,
  the columns and the groups are kept.
- In Classic, categories and tags are made, renamed and removed right in the sidebar; drag torrents onto
  one to file them. The sidebar also filters by tag, by folder, and by active or stalled torrents.
- The search understands conditions in both looks: `size:>1gb`, `ratio:<1`, `added:<7d`, `tag:linux`, and
  a minus before a word to exclude it. In Classic the button in the search box lists them.
- Select several torrents in Classic, and the panel below sums them up, with buttons for all of them.
- The buttons of Classic's toolbar are yours to choose: right-click the toolbar. What a double click does
  is a choice too, for downloads and for finished torrents apart.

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
