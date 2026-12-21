#!/bin/bash
# Builds BoltTorrent.app on a Mac, and with --dmg the disk image people download.
#
#   tools/mac/build.sh                 # dist/mac/BoltTorrent.app for this Mac's processor
#   tools/mac/build.sh --universal     # for Apple silicon and Intel in one app
#   tools/mac/build.sh --dmg           # and dist/mac/bolttorrent-<version>-macos-<arch>.dmg
#   tools/mac/build.sh --dmg --lang ru # with Russian words in its window (tools/mac/dmg)
#   tools/mac/build.sh --no-build      # packs the program that is already built
#   tools/mac/build.sh --sign <name>   # a certificate of the keychain; "-" signs ad hoc
#
# Needs Xcode 26 or later (the icon) and Rust. Without --sign it takes this Mac's own certificate
# if there is one (tools/mac/identity.sh makes it), else it signs ad hoc: macOS then asks again for
# the keychain and the folders after every new build, since nothing says it is the same program.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
here=$root/tools/mac
out=$root/dist/mac
universal= dmg= build=1 sign= lang=en
while [ $# -gt 0 ]; do
    case $1 in
        --universal) universal=1 ;;
        --dmg) dmg=1 ;;
        --no-build) build= ;;
        --sign) sign=$2; shift ;;
        --lang) lang=$2; shift ;;
        --out) out=$2; shift ;;
        *) echo "build.sh: what is $1?" >&2; exit 2 ;;
    esac
    shift
done

say() { echo "== $*"; }
[ "$(uname)" = Darwin ] || { echo "build.sh runs on a Mac" >&2; exit 1; }
command -v cargo >/dev/null || PATH=$HOME/.cargo/bin:$PATH
command -v cargo >/dev/null || { echo "Rust is not installed: https://rustup.rs" >&2; exit 1; }

# SMAppService («Open at login») is of macOS 13.
export MACOSX_DEPLOYMENT_TARGET=13.0
target=${CARGO_TARGET_DIR:-$root/target}
version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$root/crates/bolttorrent_desktop/Cargo.toml" | head -1)
commit=$(cat "$root/.commit" 2>/dev/null || git -C "$root" rev-parse --short HEAD 2>/dev/null || true)

# ---- the program ---------------------------------------------------------------------------------
if [ -n "$universal" ]; then
    arch=universal
    triples="aarch64-apple-darwin x86_64-apple-darwin"
else
    arch=$(uname -m)
    triples=
fi
if [ -n "$build" ]; then
    say "bolttorrent $version ($arch)"
    cd "$root"
    if [ -n "$universal" ]; then
        for t in $triples; do
            if command -v rustup >/dev/null; then rustup target add "$t" >/dev/null 2>&1 || true; fi
            cargo build --locked --release --target "$t" -p bolttorrent-desktop
        done
    else
        cargo build --locked --release -p bolttorrent-desktop
    fi
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app=$work/BoltTorrent.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
if [ -n "$universal" ]; then
    set --
    for t in $triples; do set -- "$@" "$target/$t/release/bolttorrent"; done
    lipo -create "$@" -output "$app/Contents/MacOS/bolttorrent"
else
    cp "$target/release/bolttorrent" "$app/Contents/MacOS/bolttorrent"
fi

# ---- the bundle ----------------------------------------------------------------------------------
say "BoltTorrent.app"
# macOS wants numbers: the commit's date tells two builds of one version apart
number=$(date -u +%Y%m%d.%H%M)
sed -e "s/@VERSION@/$version/" -e "s/@BUILD@/$number/" -e "s/@COMMIT@/${commit:-unknown}/" \
    "$here/Info.plist" > "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"
for l in en ru pt-BR; do
    mkdir -p "$app/Contents/Resources/$l.lproj"
    plutil -convert binary1 -o "$app/Contents/Resources/$l.lproj/InfoPlist.strings" "$here/$l.lproj/InfoPlist.strings"
done
cp "$root/LICENSE" "$root/NOTICE" "$root/THIRD-PARTY-NOTICES.md" \
    "$root/crates/bolttorrent_setup/assets/LICENSE-with-icons.txt" "$app/Contents/Resources/"
# Assets.car for macOS 26 and later (light, dark, tinted), AppIcon.icns for those before
xcrun actool "$here/AppIcon.icon" --compile "$app/Contents/Resources" --app-icon AppIcon \
    --platform macosx --minimum-deployment-target "$MACOSX_DEPLOYMENT_TARGET" \
    --output-partial-info-plist "$work/icon.plist" --errors --warnings > "$work/actool.txt" \
    || { cat "$work/actool.txt" >&2; exit 1; }
[ -f "$app/Contents/Resources/AppIcon.icns" ] && [ -f "$app/Contents/Resources/Assets.car" ] \
    || { cat "$work/actool.txt" >&2; echo "actool made no icon (Xcode 26 or later is needed)" >&2; exit 1; }
plutil -lint -s "$app/Contents/Info.plist"

# ---- the signature -------------------------------------------------------------------------------
set -- --force
own=$HOME/.bolttorrent-sign/identity
if [ -z "$sign" ] && [ -f "$own" ]; then
    sign=$(cat "$own")
    keychain=$HOME/Library/Keychains/bolttorrent-sign.keychain-db
    security unlock-keychain -p "$(cat "$HOME/.bolttorrent-sign/password")" "$keychain"
    set -- "$@" --keychain "$keychain"
fi
sign=${sign:--}
case $sign in
    "Developer ID"*) set -- "$@" --options runtime --timestamp --entitlements "$here/BoltTorrent.entitlements" ;;
esac
say "signing ($([ "$sign" = - ] && echo "ad hoc" || echo "certificate $sign"))"
codesign "$@" --sign "$sign" "$app"
codesign --verify --strict --deep "$app"

mkdir -p "$out"
rm -rf "$out/BoltTorrent.app"
ditto "$app" "$out/BoltTorrent.app"
say "$out/BoltTorrent.app  $(du -sh "$out/BoltTorrent.app" | cut -f1)"

# ---- the disk image ------------------------------------------------------------------------------
if [ -n "$dmg" ]; then
    image=$out/bolttorrent-$version-macos-$arch.dmg
    tools=$target/dmg-tools
    # A cache of target/ (GitHub's) keeps the links of this folder and loses its files: python is there,
    # but it is the system's, which takes no packages. Such a folder is made anew.
    "$tools/bin/python" -c 'import sys; sys.exit(sys.prefix == sys.base_prefix)' 2>/dev/null \
        || { rm -rf "$tools"; python3 -m venv "$tools"; }
    "$tools/bin/python" -m pip install --quiet --disable-pip-version-check --only-binary :all: --require-hashes \
        -r "$here/dmg/requirements.txt"
    "$tools/bin/python" "$here/dmg/make.py" "$app" "$image" --lang "$lang"
    if [ "$sign" != - ]; then codesign "$@" --sign "$sign" "$image" 2>/dev/null || true; fi
    hdiutil verify -quiet "$image"
    # the file gets the volume's icon too (only here: a download does not carry it)
    osascript -l JavaScript -e 'function run(a) { ObjC.import("AppKit"); $.NSWorkspace.sharedWorkspace.setIconForFileOptions(
        $.NSImage.alloc.initWithContentsOfFile(a[0]), a[1], 0) }' "$here/dmg/volume.png" "$image" >/dev/null 2>&1 || true
    say "$image  $(du -h "$image" | cut -f1)"
fi
