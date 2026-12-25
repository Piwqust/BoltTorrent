"""A small world for a BoltTorrent under test, all on 127.0.0.1: an HTTP tracker that writes down each
announce, a SOCKS5 proxy through which Intake reaches it (with a proxy it opens no port: no firewall
question), and a peer that takes pieces for ever, so that the torrents really send."""
import asyncio
import hashlib
import os
import random
import struct
import threading
import time
import urllib.parse


def benc(v):
    if isinstance(v, int):
        return b"i%de" % v
    if isinstance(v, str):
        v = v.encode()
    if isinstance(v, bytes):
        return b"%d:%s" % (len(v), v)
    if isinstance(v, list):
        return b"l" + b"".join(map(benc, v)) + b"e"
    return b"d" + b"".join(benc(k) + benc(v[k]) for k in sorted(v)) + b"e"


def make_torrent(folder, name, size, announce, piece=1 << 18):
    """A file of `size` bytes in `folder` and its .torrent: (info hash, the bytes of the .torrent)."""
    rnd = random.Random(name)
    path = os.path.join(folder, name)
    pieces = []
    with open(path, "wb") as f:
        left = size
        while left:
            n = min(piece, left)
            data = rnd.randbytes(n)
            f.write(data)
            pieces.append(hashlib.sha1(data).digest())
            left -= n
    info = {"length": size, "name": name, "piece length": piece, "pieces": b"".join(pieces)}
    raw = benc({"announce": announce, "info": info})
    return hashlib.sha1(benc(info)).hexdigest(), raw, len(pieces), piece


class World:
    def __init__(self, on_event, rate=3_000_000):
        self.on = on_event
        self.rate = rate
        self.sizes = {}  # info hash (hex) -> size, pieces, a piece's length
        self.ports = {}
        self.loop = asyncio.new_event_loop()
        ready = threading.Event()

        def run():
            asyncio.set_event_loop(self.loop)
            self.loop.run_until_complete(self._start())
            ready.set()
            self.loop.run_forever()

        threading.Thread(target=run, daemon=True).start()
        ready.wait()

    async def _start(self):
        for name, f in (("tracker", self._tracker), ("socks", self._socks), ("peer", self._peer)):
            s = await asyncio.start_server(f, "127.0.0.1", 0)
            self.ports[name] = s.sockets[0].getsockname()[1]

    async def _tracker(self, r, w):
        try:
            head = await r.readuntil(b"\r\n\r\n")
            line = head.split(b"\r\n")[0].decode()
            q = line.split(" ")[1].partition("?")[2]
            got = {}
            for part in q.split("&"):
                k, _, v = part.partition("=")
                got[k] = v
            ih = urllib.parse.unquote_to_bytes(got.get("info_hash", "")).hex()
            pid = urllib.parse.unquote_to_bytes(got.get("peer_id", "")).hex()
            self.on("announce", hash=ih, event=got.get("event", ""), uploaded=int(got.get("uploaded", 0)), port=got.get("port"), peer=pid[-8:])
            me = bytes([127, 0, 0, 1]) + struct.pack(">H", self.ports["peer"])
            body = benc({"interval": 1800, "complete": 1, "incomplete": 1, "peers": me if got.get("event") != "stopped" else b""})
            w.write(b"HTTP/1.1 200 OK\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % len(body) + body)
            await w.drain()
        except Exception:
            pass
        finally:
            w.close()

    async def _socks(self, r, w):
        try:
            _, n = await r.readexactly(2)
            await r.readexactly(n)
            w.write(b"\x05\x00")
            ver, cmd, _, at = await r.readexactly(4)
            if at == 1:
                host = ".".join(map(str, await r.readexactly(4)))
            elif at == 3:
                host = (await r.readexactly((await r.readexactly(1))[0])).decode()
            else:
                await r.readexactly(16)
                host = ""
            port = struct.unpack(">H", await r.readexactly(2))[0]
            if cmd != 1 or host != "127.0.0.1":
                w.write(b"\x05\x02\x00\x01\0\0\0\0\0\0")
                await w.drain()
                return
            r2, w2 = await asyncio.open_connection(host, port)
            w.write(b"\x05\x00\x00\x01\0\0\0\0\0\0")

            async def pipe(a, b):
                try:
                    while data := await a.read(1 << 16):
                        b.write(data)
                        await b.drain()
                except Exception:
                    pass
                finally:
                    b.close()

            await asyncio.gather(pipe(r, w2), pipe(r2, w))
        except Exception:
            pass
        finally:
            w.close()

    async def _peer(self, r, w):
        ih = None
        try:
            hs = await r.readexactly(68)
            if hs[:20] != b"\x13BitTorrent protocol":
                w.close()
                return
            ih = hs[28:48].hex()
            w.write(b"\x13BitTorrent protocol" + bytes(8) + hs[28:48] + b"-XX0001-" + os.urandom(12))
            w.write(struct.pack(">IB", 1, 2))
            await w.drain()
            size, npieces, plen = self.sizes[ih]
            nxt, out, unchoked = 0, 0, False
            total = (size + 16383) // 16384
            t0, got = time.perf_counter(), 0
            while True:
                n = struct.unpack(">I", await r.readexactly(4))[0]
                msg = await r.readexactly(n) if n else b""
                if msg:
                    if msg[0] == 1:
                        unchoked = True
                    elif msg[0] == 0:
                        unchoked, out = False, 0
                    elif msg[0] == 7:
                        out -= 1
                        got += len(msg) - 9
                        self.on("block", hash=ih, bytes=len(msg) - 9)
                        ahead = got / self.rate - (time.perf_counter() - t0)
                        if ahead > 0:
                            await asyncio.sleep(ahead)
                while unchoked and out < 8:
                    b = nxt % total
                    begin = b * 16384
                    ln = min(16384, size - begin)
                    w.write(struct.pack(">IBIII", 13, 6, begin // plen, begin % plen, ln))
                    nxt += 1
                    out += 1
                await w.drain()
        except Exception:
            pass
        finally:
            if ih:
                self.on("peer-gone", hash=ih)
            w.close()
