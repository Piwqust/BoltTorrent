# Releasing BoltTorrent

For maintainers. A release is a tag; GitHub Actions builds it, signs it and leaves a draft; pressing
**Publish release** sends it to everyone who has BoltTorrent installed.

## A new version, step by step

1. Write what changes for the user under a new heading, `## 2.2.0 — 2027-01-15`, at the top of
   [CHANGELOG.md](../CHANGELOG.md) and [CHANGELOG.ru.md](../CHANGELOG.ru.md). Plain words, one change per
   `- ` item: the app shows this list before it installs the version.
2. `tools\release.ps1 -Version 2.2.0` sets the version, refreshes `Cargo.lock` and the third-party
   notices, runs the tests and commits.
3. Tag the commit and push it:

   ```powershell
   git tag v2.2.0
   git push origin main v2.2.0
   ```

4. The [Release workflow](../.github/workflows/release.yml) checks that the tag, the crates and the
   changelogs agree, builds, packs and signs, and makes a **draft** release.
5. Open the draft, try `bolttorrent-setup.exe` from it, press **Publish release**. Keep **Set as the latest
   release** on: installed copies look only at the latest one.

Published files never change. If something is wrong with a version, release the next one: an app
never goes back to a lower version by itself.

## How the app updates itself

- BoltTorrent reads `releases/latest/download/bolttorrent-update.json` 40 seconds after it starts and then
  every 12 hours, over the regular network. Nothing is sent but the request itself.
- That file holds the version, the installer's size and SHA-256 and the list of changes, with an
  **Ed25519 signature** over them. The public key is built into the app
  (`PUBLIC_KEYS` in `crates/bolttorrent_services/src/update/manifest.rs`). A file without a right
  signature, for another product or with a version that is not newer is refused.
- It downloads `bolttorrent-setup.exe` of exactly that version into `%APPDATA%\bolttorrent\updates`,
  checks its size and SHA-256, and checks them again right before running it.
- `bolttorrent-setup.exe --update` waits for BoltTorrent to close, replaces the files (the old ones come
  back if anything fails), writes its result and starts BoltTorrent again. The list and the settings
  are not touched.
- What happens without a click is the user's choice in **Settings → General → Updates**: install, only
  tell, or never check. A portable copy only tells.

## The signing key

The private key is **not in the repository**. The workflow takes it from the repository secret
`BOLTTORRENT_UPDATE_KEY` (Settings → Secrets and variables → Actions).

```powershell
cargo run --release -p bolttorrent-services --bin bolttorrent-sign -- keygen C:\keys\update-signing.key
gh secret set BOLTTORRENT_UPDATE_KEY < C:\keys\update-signing.key     # in cmd or bash
```

Keep a copy somewhere safe and offline:

- **Lost**: installed copies cannot be updated any more; their users have to install a version with a
  new key by hand.
- **Leaked**: whoever has it and can also publish on the release page can send any program to every
  user. Release a version with a new key at once.

To change the key, add the new public key to `PUBLIC_KEYS` beside the old one and release that version
signed with the **old** key; sign the following ones with the new key, and remove the old one later.

## Trying an update without GitHub

`BOLTTORRENT_UPDATE_BASE=http://127.0.0.1:<port>` makes the app take updates from a folder on this
computer, laid out like GitHub's (`/releases/latest/download/bolttorrent-update.json`,
`/releases/download/v2.2.0/bolttorrent-setup.exe`). Only `127.0.0.1` is accepted, and the signature is
checked all the same. `tools\update-test.ps1` does the whole round in a folder of its own, off screen:
installs one version, serves a higher one and watches the first become the second.

## After the repository is created

- Settings → General: description, website, topics; upload the social preview
  (`docs/media/social-preview.png`, made by `tools\readme-media.ps1 -Only social`).
- Settings → Code security: switch on private vulnerability reporting ([SECURITY.md](../SECURITY.md)
  sends people there).
- Settings → Secrets and variables → Actions: `BOLTTORRENT_UPDATE_KEY`.
