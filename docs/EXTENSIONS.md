# Extensions

Extensions are small programs of your own or someone else's that BoltTorrent starts next to
itself. An extension hears what happens to the torrents — one was added, finished, removed —
and can answer through a small checked API: add a torrent, file it under a category, add
tags, notify the desktop.

They are separate from the **search plugins** of Settings → Search (qBittorrent's Python
engines). Those look for torrents; an extension reacts to them.

## What an extension is

A folder in the data folder, under `extensions/<id>/`:

```
extensions/
  auto-sort/
    extension.json
    main.py
```

`extension.json` says what it is and what it may do:

```json
{
  "id": "auto-sort",
  "name": "Auto Sort",
  "version": "0.1.0",
  "api": 1,
  "entry": ["python", "main.py"],
  "events": ["torrent.completed"],
  "commands": [{ "id": "sort-now", "title": "Auto Sort Now" }],
  "permissions": ["torrent.read", "torrent.modify", "notify"]
}
```

| Field | Meaning |
| --- | --- |
| `id` | The folder's name: lowercase letters, digits, `-` and `_`. |
| `entry` | The program and its arguments, started in the extension's folder. Any language. |
| `events` | The events it is sent. Ones it doesn't list are never sent. |
| `commands` | Actions for a torrent's menu; choosing one sends `command` (the menu entries are reserved for the next step and not drawn yet). |
| `permissions` | What it may ask the host for. Refused if not listed here. |

`api` is the protocol version (`1`). BoltTorrent refuses a manifest it doesn't understand.

Extensions are **off until switched on** and are never downloaded by BoltTorrent itself. Open
**Settings → Plugins** — the plugin marketplace — to search them, install one from a card, a
folder or a link, switch it on or off, or remove it.

## The protocol

Newline-delimited [JSON-RPC 2.0](https://www.jsonrpc.org/specification) on the extension's
stdin and stdout. Its stderr goes to BoltTorrent's log, prefixed with the extension's id.

The host starts with a request the extension must answer:

```json
→ {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"api":1,"config":{}}}
← {"jsonrpc":"2.0","id":1,"result":{"ok":true}}
```

Then the host sends notifications — no answer is expected:

```json
→ {"jsonrpc":"2.0","method":"event","params":{"type":"torrent.completed","at_unix":1767000000,
    "hash":"…","torrent":{"hash":"…","name":"ubuntu.iso","category":"","tags":[],"save_path":"…",
    "content_path":"…","size":4351463424,"progress":1.0,"ratio":0.0,"added_unix":1766990000}}}
```

`torrent` is there when the torrent is still in the list; `hash` is always there for a
torrent's event. Events:

| Name | When |
| --- | --- |
| `app.started` | The extension just started. |
| `app.stopping` | BoltTorrent is closing. |
| `torrent.added` | A torrent joined the list. |
| `torrent.completed` | A download finished. |
| `torrent.removed` | A torrent left the list. |
| `torrent.check.done` | A check of the files ended. |
| `torrent.ratio.reached` | A torrent reached its ratio limit. |
| `torrent.error` | A torrent reported an error. |

And the other direction, methods the extension may call on the host:

| Method | Permission | Parameters → result |
| --- | --- | --- |
| `torrent.list` | `torrent.read` | `{}` → array of torrents |
| `torrent.get` | `torrent.read` | `{"hash"}` → one torrent |
| `torrent.add` | `torrent.modify` | `{"source","save_path"?,"category"?,"tags"?,"start_paused"?}` → `{"hash"}` |
| `torrent.remove` | `torrent.modify` | `{"hash","delete_files"?}` |
| `torrent.pause` / `torrent.resume` | `torrent.modify` | `{"hash"}` |
| `torrent.set_category` | `torrent.modify` | `{"hash","category"}` |
| `torrent.add_tags` | `torrent.modify` | `{"hash","tags":[…]}` |
| `notify` | `notify` | `{"title","body"}` |
| `log` | none | `{"level","message"}` |
| `storage.get` / `storage.set` | none | `{"key"[,"value"]}` — kept in the extension's folder |

A call to a method whose permission the manifest doesn't list is answered with error
`-32001` and never reaches BoltTorrent. A method the host has not answers `-32601`.

## Limits

- One request may take 10 seconds; after that it is answered as failed and the call is
  forgotten.
- An extension that crashes or hangs ends nothing but itself. It is not restarted while it
  keeps failing; switch it off and on to try again.
- Events arrive in order, one after another. An extension that is slow lets its own queue
  grow (each event is a short line); the rest are not held up by it.

## Trust

An extension is a program running with your rights — the same as any program you download.
The permission list is enforced on BoltTorrent's API only: the extension can still reach the
network and your files directly, so install only what you trust. That is the same trust
model as the search plugins under Settings → Search.

## Installing

**Settings → Plugins** is the marketplace page:

- A search box filters the cards by name, what it does, author, events and permissions.
- Each card shows the extension's name, version, what it does, the events it listens to and
  the permissions it asks for. **Install plugin** adds it to `<data>/extensions/<id>/`,
  **Uninstall** switches it off, ends its process and deletes its folder, and the switch
  beside them starts or stops it.
- The catalogue built into BoltTorrent holds **Auto Sort** and **Notify on complete**; both
  install without a network. Extensions installed by hand get a card of their own.
- **Install your own** below the cards takes a folder holding `extension.json`, or an https
  link to a `.zip` with one inside (at the root, or in the archive's one top-level folder, as
  GitHub packs a repository). Stored and deflated files only; no encryption, no zip64; at
  most 32 MB packed and 64 MB unpacked.

Putting a folder into `<data>/extensions/` by hand works as well: it shows up on the page as
a card; the data folder is the one Settings → Advanced shows.
