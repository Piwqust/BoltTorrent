# 1. The list stays one JSON file

Decided 2026-12-26, for [#87](https://github.com/Piwqust/BoltTorrent/issues/87).

`seeds.json` holds the torrents, their counters and the settings. Each save writes all of it: a new file, flushed to the
drive, takes the place of the old one, and the old one stays as `seeds.json.bak`. The question was whether a long list
should move to SQLite, which writes only what changed.

## What it costs now

A made-up list, about 1 KB a torrent, on an NVMe drive under Windows. Five runs of nine saves each: the median, and the
longest in brackets. The benchmark is `store::tests::large_library_writes`.

| Torrents | Size | A command holds the list | The same before #87 | On the disk after |
| ---: | ---: | ---: | ---: | ---: |
| 1 000 | 1.0 MB | 0.7 ms (1.5) | 9.6 ms (18) | 9 ms (11) |
| 5 000 | 4.8 MB | 3.8 ms (5.5) | 23 ms (28) | 19 ms (39) |
| 20 000 | 19.4 MB | 17 ms (26) | 61 ms (117) | 65 ms (86) |

While a command holds the list, the window and the Web API wait. Before #87 that included the drive, so a slow one held
them for as long as it took. Now it is the time to make the text, and the drive no longer matters.

How often it is written:

* A command saves its change at once, and what the queue made of it right after: up to two writes.
* The counters are saved every half minute for a list under 100 torrents, less often as it grows, and every five minutes
  from 900 on. That is 288 writes a day: 0.3 GB for 1 000 torrents, 1.4 GB for 5 000, 5.6 GB for 20 000.
* Texts that come while the drive is busy become one write. In memory there are the one being written and at most one
  that waits.

## What SQLite would change

It would write less. A command on one torrent would write a few pages, and the counters only the torrents that moved
something. That is not measured here. A command must be on the disk when it answers, so WAL mode would need
`synchronous=FULL`, and each command would still wait for a flush. For a short list most of the 9 ms is the drive, so
little would change there. A list of 20 000 would gain the most.

It would cost:

* **Another file format, and a way there.** Every list has to be moved once without losing one. An older version could not
  read the new file, and going back to one works today.
* **The rule of the copy.** The last good list is one file that can be opened, read, copied and put back by hand. A
  database in WAL mode is up to three files that belong together, and its copy has to be made through SQLite.
* **The rule for a damaged list.** Today the program does not start over a list that does not read whole: it asks what to
  do, and such a file never becomes the copy. That would have to be built again for damaged pages, and tested against
  power cuts.
* **Data folders on a network drive.** WAL mode does not work there, and the data folder can be anywhere.
* **A C library** in the builds for Windows, macOS and Linux, with its own updates to follow.

## Decision

Keep the JSON file. After #87 a long list costs writes, not waiting, and a drive takes that many easily: 5.6 GB a day at
20 000 torrents is about 2 TB a year.

Look at it again when one of these is measured on somebody's real list:

* a command holds the list for more than 50 ms (by these numbers, about 60 000 torrents of 1 KB);
* a command takes more than half a second to answer because of the list's size, on a drive that flushes a small file in
  under 50 ms;
* the counters alone write more than 10 GB a day.

Before SQLite, try the cheaper step: keep the counters in a file of their own, so that the big one is written only when
somebody changes something. It keeps the format, the copy and the rules, and takes away most of the writes.
