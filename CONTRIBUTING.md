# Contributing to BoltTorrent

Thanks for taking the time. Bug reports, small fixes and translations are the easiest way in;
for anything larger, open an issue first so we can agree on the shape before you write code.

## Reporting a bug

Use the **Bug report** form. The most useful reports say:

- the BoltTorrent version (**Settings → General → Updates**, or the first line of the log) and the version
  of Windows or macOS;
- which look (Tablo or Classic) and which network (Air or Intake);
- what you did, what you expected and what happened;
- the log around the moment (**Ctrl+L**; the files in `%APPDATA%\bolttorrent\logs\` are there only if you
  switched on **Settings → Advanced → Log file**). Personal tracker keys are masked in the log, but
  check what you paste anyway.

Security problems go through [SECURITY.md](SECURITY.md), not public issues.

## Building

You need Rust (MSVC toolchain), Visual Studio 2022 Build Tools with the Windows SDK (`rc.exe` puts
the icon into the exe) and CMake on `PATH`.

```powershell
cargo build --release -p bolttorrent-desktop        # target\release\bolttorrent.exe
target\release\bolttorrent.exe --demo               # the window on a demo engine, no network
```

If the linker fails with `LNK1104`, the path to `target` is too long:
`$env:CARGO_TARGET_DIR = "C:\sb-target"`.

If PowerShell says that running scripts is disabled on this system (the default of Windows), allow the
`tools\*.ps1` in the window you work in: `Set-ExecutionPolicy -Scope Process Bypass`.

On a Mac: Xcode 26 or later and Rust, then `tools/mac/build.sh` makes `dist/mac/BoltTorrent.app`. The crates
`bolttorrent`, `bolttorrent-setup` and `bolttorrent-winint` are for Windows alone.

## Before you open a pull request

```powershell
cargo test -p bolttorrent-core -p bolttorrent-services -p bolttorrent-desktop -p bolttorrent-setup -p bolttorrent-winint
cargo clippy --release --all-targets -- -D warnings
```

Both must pass; CI runs the same on Windows, and on a Mac without the three crates of Windows alone. Code for
one system stands behind `cfg` (`sys/mac.rs`, `shell/mac.rs`, `chrome.rs`); shortcuts are written as on Windows
and become the Mac's in `keys.rs`, words that differ there stand in `mac_texts.rs`. Tests never open a window on screen and never
touch your clipboard: the window's tests run on GPUI's headless test platform.

If you change what the window shows, look at it off screen and attach before/after pictures:

```powershell
tools\gpui-shots.ps1 -Exe target\release\bolttorrent.exe -Only air,intake,settings
tools\gpui-film.ps1 -Exe target\release\bolttorrent.exe -Name menu -Act "800 menu 400,420; 1600 key escape"
```

## What happens to your pull request

The maintainer marks it within a few days and reviews it, sometimes with a few commits on top of yours.
BoltTorrent's history on GitHub is one commit per release, made from the maintainer's working repository, so a
pull request is closed rather than merged when its version ships. Your commits keep your name there, the
release commit lists you as `Co-authored-by`, and the pull request gets a note with the version.

Issues go the same way. The status at the top of an issue shows where it stands: Backlog until someone picks it
up, In progress while it is being worked on, In review when it is done in the code, Done once the version with it
is out.

## How the code is written

- **Two networks, never mixed.** Anything that sends traffic must say which network it uses. Air's
  traffic goes only through the adapter; a new feature that cannot do that stays Intake-only.
- **Texts in both languages**: `L("English", "Русский")`. If you do not write Russian, put the English
  text in both places and say so in the pull request; a maintainer will translate it.
- **Sizes and colours from the theme**: `theme::fs(..)` for text, `theme::r(..)` for radii, palette
  colours, so a change works in both looks, light and dark, and at 125 % text.
- **Calm motion**: short animations for menus, dialogs and hover only; no animation on live data,
  loops, tab or filter switches.
- Keep each commit about one thing, with a message that says what changes for the user.

## What changed for the user

A change people will notice gets a `- ` item under the next version in [CHANGELOG.md](CHANGELOG.md) and
[CHANGELOG.ru.md](CHANGELOG.ru.md): BoltTorrent shows that list before it updates itself. Releases are made by
maintainers, [docs/RELEASING.md](docs/RELEASING.md) says how. If you change how updates work, run
`tools\update-test.ps1`: it takes one version to the next in a sandbox, off screen. (It signs with the
project's key; with your own, put its public half into `PUBLIC_KEYS` for the test.)

## README pictures

Everything under `docs/media` is rendered from the demo engine:

```powershell
tools\readme-media.ps1 -Exe target\release\bolttorrent.exe            # docs\media
tools\readme-media.ps1 -Exe target\release\bolttorrent.exe -Lang ru   # docs\media\ru
```

It needs Python 3.12 with Pillow and ffmpeg on `PATH`. Regenerate after visible changes rather
than editing the pictures by hand.

## Licence

BoltTorrent is GPL-3.0-or-later. By contributing you agree that your contribution is licensed under
the same terms. The engine crates that come from rqbit (listed in [NOTICE](NOTICE)), `crates/i2p_sam` and
`vendor/librqbit-utp` stay Apache-2.0, and a contribution to them is Apache-2.0 too (its section 5). If
you add a dependency, run `tools/third_party.py` (see its header) to update
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md); its licence must be compatible with GPL-3.0, so
GPL-2.0-only and proprietary licences cannot be accepted.
