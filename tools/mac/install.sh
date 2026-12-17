#!/bin/bash
# Puts dist/mac/BoltTorrent.app into /Applications of this Mac and starts it.
#
#   tools/mac/install.sh               # quit the open BoltTorrent, replace it, start the new one
#   tools/mac/install.sh --no-start    # leave it closed if it was closed
#   tools/mac/install.sh <app>         # another copy of BoltTorrent.app
#
# The copy in dist/mac is gone afterwards: macOS would count it as a second BoltTorrent.
# The open BoltTorrent is asked to quit as its menu does: it saves its list and stops announcing. While
# it is still moving files nothing is replaced. The old copy comes back if anything fails. The list and
# the settings live in ~/Library/Application Support/BoltTorrent and are never touched.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
new=$root/dist/mac/BoltTorrent.app
start=1
while [ $# -gt 0 ]; do
    case $1 in
        --no-start) start= ;;
        *) new=$1 ;;
    esac
    shift
done
to=/Applications/BoltTorrent.app
exe=$to/Contents/MacOS/bolttorrent

say() { echo "== $*"; }
[ -x "$new/Contents/MacOS/bolttorrent" ] || { echo "install.sh: no app at $new (tools/mac/build.sh makes it)" >&2; exit 1; }
codesign --verify --strict --deep "$new"

# the processes of the installed app, by its path
running() { ps -axo pid=,comm= | awk -v e="$exe" '{ p = $1; $1 = ""; sub(/^ /, ""); if ($0 == e) print p }'; }

was=$(running)
if [ -n "$was" ]; then
    say "asking the open BoltTorrent to quit (PID $(echo $was))"
    "$exe" --do quit >/dev/null 2>&1 || true
    for _ in $(seq 1 120); do
        [ -n "$(running)" ] || break
        sleep 0.5
    done
    if [ -n "$(running)" ]; then
        echo "install.sh: BoltTorrent is still closing. Nothing was replaced: let it finish its file moves and try again" >&2
        exit 1
    fi
fi

stage=/Applications/.BoltTorrent.app.new
old=/Applications/.BoltTorrent.app.old
rm -rf "$stage" "$old"
ditto "$new" "$stage"
codesign --verify --strict --deep "$stage"
if [ -d "$to" ]; then mv "$to" "$old"; fi
if ! mv "$stage" "$to"; then
    if [ -d "$old" ]; then mv "$old" "$to"; fi
    echo "install.sh: the new copy could not take its place, the old one stays" >&2
    exit 1
fi
rm -rf "$old"

# macOS learns what it opens: .torrent files and magnet links
lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
if [ -x "$lsregister" ]; then
    # One BoltTorrent on this Mac: with a second copy around, a link could open that one.
    if [ "$new" = "$root/dist/mac/BoltTorrent.app" ]; then
        "$lsregister" -u "$new" >/dev/null 2>&1 || true
        rm -rf "$new"
    fi
    "$lsregister" -f "$to" || true
fi
version=$(plutil -extract CFBundleShortVersionString raw "$to/Contents/Info.plist")
commit=$(plutil -extract BoltTorrentCommit raw "$to/Contents/Info.plist" 2>/dev/null || true)
say "installed: $to  $version ($commit)"

if [ -n "$start" ] || [ -n "$was" ]; then
    open "$to"
    for _ in $(seq 1 40); do
        [ -z "$(running)" ] || break
        sleep 0.25
    done
    sleep 3
    pid=$(running)
    [ -n "$pid" ] || { echo "install.sh: BoltTorrent did not start, or ended at once" >&2; exit 1; }
    say "started (PID $(echo $pid))"
fi
