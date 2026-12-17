#!/bin/bash
# Makes a code-signing certificate of this Mac's own, once, for builds that stay on it.
#
# macOS remembers what a program may do (the keychain, folders, notifications) by its signature. A
# build signed ad hoc is a stranger after every change; one signed with the same certificate stays
# the same program. The certificate is self-signed: it is worth nothing on another Mac, and nothing
# is added to the list of certificates this Mac trusts.
#
# It lives in a keychain of its own, ~/Library/Keychains/bolttorrent-sign.keychain-db, with a random
# password in ~/.bolttorrent-sign (only you can read it), so a build over ssh can use it while the
# login keychain is locked. To remove it: security delete-keychain bolttorrent-sign.keychain-db and
# delete ~/.bolttorrent-sign.
set -euo pipefail
umask 077

dir=$HOME/.bolttorrent-sign
keychain=$HOME/Library/Keychains/bolttorrent-sign.keychain-db
if [ -f "$dir/identity" ] && [ -f "$keychain" ]; then
    echo "== the certificate is there already: $(cat "$dir/identity")"
    exit 0
fi
[ ! -e "$keychain" ] || { echo "identity.sh: $keychain is there without $dir/identity; remove it first" >&2; exit 1; }

mkdir -p "$dir"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
openssl=/usr/bin/openssl
$openssl rand -hex 24 > "$dir/password"
password=$(cat "$dir/password")

cat > "$work/req.cnf" <<'END'
[req]
distinguished_name = name
x509_extensions = signing
prompt = no
[name]
CN = BoltTorrent local build
[signing]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
END
$openssl req -x509 -newkey rsa:2048 -sha256 -nodes -days 7300 -config "$work/req.cnf" \
    -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
$openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -name "BoltTorrent local build" \
    -out "$work/both.p12" -passout "pass:$password"

security create-keychain -p "$password" "$keychain"
security set-keychain-settings "$keychain"    # does not lock by itself
security unlock-keychain -p "$password" "$keychain"
security import "$work/both.p12" -k "$keychain" -P "$password" -T /usr/bin/codesign >/dev/null
# codesign may use the key without a question
security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
hash=$($openssl x509 -in "$work/cert.pem" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g')

# does it sign?
cp /usr/bin/true "$work/probe"
codesign --force --keychain "$keychain" --sign "$hash" "$work/probe"
codesign --verify "$work/probe"
echo "$hash" > "$dir/identity"
echo "== a certificate for the builds of this Mac: $hash"
