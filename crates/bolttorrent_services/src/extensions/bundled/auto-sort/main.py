"""Auto Sort: files a finished download under a category by what its name says.

Copy this folder into `<data>/extensions/auto-sort/` and switch it on in Settings →
Extensions. A starting point for writing an extension: read a line, answer the host's
request with its id, call back with an id of your own.
"""

import json
import sys

RULES = {
    "Linux": ("ubuntu", "debian", "archlinux", "linux"),
    "Films": (".mkv", ".mp4", ".mov"),
    "Books": (".epub", ".pdf", ".mobi"),
}

deeper = 1000  # the ids of calls this extension makes itself


def send(message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


def call(method, params):
    global deeper
    deeper += 1
    send({"jsonrpc": "2.0", "id": deeper, "method": method, "params": params})


def category_for(name):
    lowered = name.lower()
    for category, keys in RULES.items():
        if any(key in lowered for key in keys):
            return category
    return None


for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    message = json.loads(line)
    method = message.get("method")
    params = message.get("params") or {}

    if method == "initialize":
        send({"jsonrpc": "2.0", "id": message["id"], "result": {"ok": True}})
    elif method == "event":
        if params.get("type") == "torrent.completed":
            torrent = params.get("torrent") or {}
            category = category_for(torrent.get("name", ""))
            if category:
                call("torrent.set_category", {"hash": torrent["hash"], "category": category})
                call("notify", {"title": "Auto Sort", "body": f"{torrent['name']} → {category}"})
    elif method == "shutdown":
        break
    # A reply to one of our own calls has an id and no method; nothing to do about it here.
