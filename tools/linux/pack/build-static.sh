#!/bin/bash
# Compiles the static server inside Alpine (static.Containerfile) and puts it into $CARGO_TARGET_DIR/stage. Started by
# tools/linux/build-packages.sh; PROFILE says how.
set -euo pipefail
cd "$(dirname "$0")/../../.."
profile=${PROFILE:-release}
target=$(uname -m)-unknown-linux-musl

# Rust does this for musl by itself today; it is said here, so that it stays.
export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
# With the target named, the flags above are for the program and not for what runs while it is compiled.
cargo build --locked --profile "$profile" --target "$target" -p bolttorrent-services --bin bolttorrent-server

rm -rf "$CARGO_TARGET_DIR/stage"
mkdir -p "$CARGO_TARGET_DIR/stage"
# The names of its functions stay in it whatever the profile says: a quarter of the file, and a router has little room.
strip -o "$CARGO_TARGET_DIR/stage/bolttorrent-server" "$CARGO_TARGET_DIR/$target/$profile/bolttorrent-server"
