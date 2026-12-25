#!/usr/bin/env python3
"""Reads what the window's `heap-profile` build wrote (crates/bolttorrent_desktop/src/heap.rs): who holds the memory.

    cargo build --profile local --config 'profile.local.debug="line-tables-only"' --config profile.local.strip=false \\
        -p bolttorrent-desktop --features heap-profile
    BOLTTORRENT_HEAP=<file>,<from s>,<to s> bolttorrent.exe --offscreen --config <a test profile>
    py -3.12 -I -X utf8 tools/heap.py <file>                       by the place in the code that asked
    py -3.12 -I -X utf8 tools/heap.py <file> --by crate            by crate
    py -3.12 -I -X utf8 tools/heap.py <file> --tree 0.5            the calls as a tree, branches over 0.5 MB
    py -3.12 -I -X utf8 tools/heap.py <file> --grep gpui           only what went through a call like this
    py -3.12 -I -X utf8 tools/heap.py <file> --churn               what was asked for between <from> and <to>, not what is held
"""
import argparse
import collections
import re

# The machinery between a place in the code and the allocator: never the answer to "who".
DULL = re.compile(
    r"^(alloc::|core::|std::|<alloc::|<core::|<std::|hashbrown::|<hashbrown::|__rust|__rdl|bolttorrent::heap|<bolttorrent::heap|\? 0x|RtlUser|BaseThread|"
    r"<\w+ as (core|alloc|std)::|<(T|I|F|S|K|V|R|A|&|\[|\(|Option|Vec|Result|alloc|core)[^>]* as |parking_lot|lock_api|once_cell|<dyn |dyn |"
    r"smallvec::|<smallvec::|bytes::|<bytes::|indexmap::|<indexmap::|dashmap::|<dashmap::|serde|<serde|serde_json|<serde_json|enum\$)"
)
CRATE = re.compile(r"^<*(?:impl\$\d+::)?(?:&?(?:mut )?)?([A-Za-z_][A-Za-z0-9_]*)::")


def frames(text):
    out = []
    for f in text.rstrip(";\n").split(";"):
        name, _, at = f.rpartition(" @")
        out.append((name, at))
    return out


def short(at):
    at = re.sub(r"^.*/registry/src/[^/]+/", "", at)
    at = re.sub(r"^.*/(crates|vendor)/", r"\1/", at)
    return re.sub(r"^/rustc/[0-9a-f]+/", "rust/", at)


def crate_of(name, at):
    s = short(at)
    if s.startswith(("crates/", "vendor/")):
        return s.split("/")[1]
    if s and not s.startswith("rust/"):
        return re.sub(r"-\d[^/]*$", "", s.split("/")[0])
    m = CRATE.match(name)
    return m.group(1) if m else "?"


def who(fr):
    """The innermost call that is not machinery."""
    for name, at in reversed(fr):
        if not DULL.match(name) and not short(at).startswith("rust/"):
            return name, at
    return fr[-1]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("file")
    p.add_argument("--by", choices=["site", "fn", "crate", "ours"], default="site")
    p.add_argument("--top", type=int, default=45)
    p.add_argument("--tree", type=float)
    p.add_argument("--grep")
    p.add_argument("--without")
    p.add_argument("--churn", action="store_true")
    p.add_argument("--stacks", type=int, default=0, help="print so many whole stacks, the biggest first")
    a = p.parse_args()
    rows = []
    for line in open(a.file, encoding="utf-8", errors="replace"):
        live, blocks, asked, times, stack = line.split("\t", 4)
        if a.grep and not re.search(a.grep, stack) or a.without and re.search(a.without, stack):
            continue
        size, n = (int(asked), int(times)) if a.churn else (int(live), int(blocks))
        if n:
            rows.append((size, n, frames(stack)))
    total, blocks = sum(r[0] for r in rows), sum(r[1] for r in rows)
    print(f"{'asked for' if a.churn else 'held'}: {total / 2**20:.2f} MB in {blocks} blocks, {len(rows)} places")
    if a.stacks:
        for size, n, fr in sorted(rows, key=lambda r: -r[0])[: a.stacks]:
            print(f"\n{size / 2**10:9.1f} KB {n:7}")
            for name, at in fr:
                if not short(at).startswith("rust/"):
                    print(f"      {name[:150]}  {short(at)}")
        return
    if a.tree is not None:
        root = [0, 0, {}]
        for size, n, fr in rows:
            node = root
            for name, at in fr:
                if short(at).startswith("rust/") or DULL.match(name):
                    continue
                key = f"{re.sub(r'<.*', '<…', name) if len(name) > 110 else name}  {short(at)}"
                node = node[2].setdefault(key, [0, 0, {}])
                node[0] += size
                node[1] += n

        def show(node, depth):
            for key, sub in sorted(node[2].items(), key=lambda x: -x[1][0]):
                if sub[0] < a.tree * 2**20:
                    continue
                # a chain with one child and the same bytes is one line
                kids = [s for s in sub[2].values() if s[0] >= a.tree * 2**20]
                print(f"{sub[0] / 2**20:8.2f} {sub[1]:8} {'  ' * depth}{key}")
                show(sub, depth + (len(kids) > 1 or sub[0] - sum(k[0] for k in kids) > a.tree * 2**20))

        show(root, 0)
        return
    table = collections.defaultdict(lambda: [0, 0])
    for size, n, fr in rows:
        if a.by == "ours":
            name, at = next(((x, y) for x, y in reversed(fr) if short(y).startswith("crates/")), who(fr))
            key = f"{name[:120]}  {short(at)}"
        else:
            name, at = who(fr)
            key = {"site": f"{name[:120]}  {short(at)}", "fn": name[:150], "crate": crate_of(name, at)}[a.by]
        table[key][0] += size
        table[key][1] += n
    for key, (size, n) in sorted(table.items(), key=lambda x: -x[1][0])[: a.top]:
        print(f"{size / 2**10:10.1f} KB {n:8}  {key}")


if __name__ == "__main__":
    main()
