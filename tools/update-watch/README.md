# What one sees of an update on Windows

`watch.py` runs a real BoltTorrent, with torrents that really send, updates it in a sandbox and writes down every change as it
comes: windows (place, size, minimised, gone), processes with their exit codes, the three signs of a handover (`crates/bolttorrent_winint/src/handover.rs`),
what the tracker hears and every block a peer gets. It ends with two numbers: how long there was no window, and how long nothing was sent.

Nothing of it reaches the screen: the programs live on a desktop of their own (`CreateDesktop`), where windows are drawn and can be
photographed all the same. The registry and the shortcuts are the sandbox's, all traffic stays on 127.0.0.1. Two things a start of
BoltTorrent writes for the whole user, the icon of its notifications and the tasks of its button in the taskbar, are put back at the end:
let a run end by itself (one that was killed leaves them until the installed BoltTorrent starts again). The windows of
that desktop never get the keyboard, so whether the focus stays where it was cannot be seen here.

`<out>\timeline.jsonl` has all of it, `<out>\says.txt` what the programs wrote. It takes the two packages that `tools\update-test.ps1` leaves in its `-Work` folder (run that first, `-Reuse` later):

```
py -3.12 tools\update-watch\watch.py button --work <that folder> --out <a folder of its own>
```

| way | what happens |
| --- | --- |
| `button` | the pill in the title, then "Update and restart" |
| `quit` | quit, and the update goes in on the way out |
| `start` | started with a version waiting |
| `swap` | the handover alone, as `tools\deploy.ps1` asks for it, with the same files |

`--state maximized`, `minimized` or `tray` puts the window there first (a maximized one with `swap` or `start`), `--film` leaves a picture of each window every 50 ms and a sheet of them,
`--torrents 40` makes a longer list. Measure on a quiet computer, and the old and the new version in turns: on a busy one every number doubles.
