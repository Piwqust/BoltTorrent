"""Notify on complete: a desktop notification when a download finishes, whatever its name."""

import json
import sys


def send(message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    message = json.loads(line)
    method = message.get("method")
    params = message.get("params") or {}
    if method == "initialize":
        send({"jsonrpc": "2.0", "id": message["id"], "result": {"ok": True}})
    elif method == "event" and params.get("type") == "torrent.completed":
        torrent = params.get("torrent") or {}
        send({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "notify",
            "params": {"title": "Download finished", "body": torrent.get("name", "")},
        })
    elif method == "shutdown":
        break
