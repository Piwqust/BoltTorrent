#!/bin/bash
# Pictures of BoltTorrent's window on a Mac, taken off screen: the window is never shown, the
# renderer draws it (a build with `--features pictures`, see app::picture) on the demo engine,
# so nothing of the owner's (data, window, Dock) is touched.
#
#   tools/mac/shots.sh <bolttorrent> <out dir> <views file> [WxH] [lang]
#
# The views file has one picture a line: `name  --flag value --flag value…` (the flags of
# `bolttorrent --help`); empty lines and lines starting with # are skipped. Every run is waited
# for and stopped by its own PID if it hangs.
set -uo pipefail

bin=$1 out=$2 views=$3 size=${4:-1007x640} lang=${5:-en}
mkdir -p "$out"
failed=()
while IFS= read -r line || [ -n "$line" ]; do
    case $line in "" | \#*) continue ;; esac
    name=${line%% *}
    flags=${line#"$name"}
    png="$out/$name.png"
    rm -f "$png"
    # shellcheck disable=SC2086 # the flags are words on purpose; appearance JSON has no spaces
    "$bin" --demo --offscreen --shot "$png" --shot-delay-ms 1500 --size "$size" --lang "$lang" \
        --layout default $flags >/dev/null 2>"$out/$name.err" &
    pid=$!
    for _ in $(seq 1 80); do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.5
    done
    if kill -0 "$pid" 2>/dev/null; then
        kill "$pid"
        echo "FAIL $name (no picture in 40 s; stopped $pid)"
        failed+=("$name")
        continue
    fi
    wait "$pid"
    code=$?
    if [ $code -eq 0 ] && [ -s "$png" ]; then
        echo "ok   $name"
        rm -f "$out/$name.err"
    else
        echo "FAIL $name (exit $code): $(head -c 300 "$out/$name.err")"
        failed+=("$name")
    fi
done <"$views"
[ ${#failed[@]} -eq 0 ] || { echo "failed: ${failed[*]}"; exit 1; }
