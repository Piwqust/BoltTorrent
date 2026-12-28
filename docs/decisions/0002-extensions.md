# 2. Extensions run as separate processes, speaking JSON-RPC

Decided 2026-12-28.

BoltTorrent already has extension points of its own: search plugins in qBittorrent's Python
format (`plugins/`), "Run external program" on added and finished (`programs.rs`), RSS rules
and the qBittorrent-compatible Web API. None of them is a general way to react to what
happens to the torrents and answer back through a checked API. This is that system.

## What was chosen

An extension is a folder in `<data>/extensions/<id>/` with an `extension.json` manifest and
a program any language can be: `entry` is started as its own process. The host speaks
newline-delimited JSON-RPC 2.0 on its stdin and stdout; stderr goes to the log.

The manifest lists the events wanted and the permissions asked for. The host checks every
method an extension calls against that list before it reaches the engine.

## What was not chosen

- **WASM (wasmtime).** A real sandbox, but a large dependency, a slower build and a second
  toolchain for anyone writing an extension. This repository keeps its binary and build lean,
  and the trust model of the search plugins is already the user's own programs.
- **In-process trait objects or a dynamic library.** Rust has no stable ABI; a panic or a
  crash of one extension would end BoltTorrent itself.
- **HTTP webhooks only.** The simplest of all, but an extension could not read the list or
  change a torrent's category. It could later be added as one kind of extension atop this.

## What it costs

- An extension is not sandboxed: the permission list guards BoltTorrent's API, not the
  network or the disk. The documentation and the Settings page say so plainly.
- One more crate (`bolttorrent-extensions`) with no new third-party dependencies: `tokio`,
  `serde`, `serde_json`, `anyhow` are already in the build.
- Events are delivered at most once while the extension runs; an event that came before it
  started (or while it was off) is not replayed.
