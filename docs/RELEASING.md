# Releasing BoltTorrent

For maintainers. A release is a tag; GitHub Actions builds it, signs it and leaves a draft; pressing
**Publish release** sends it to everyone who has BoltTorrent installed.

## A new version, step by step

1. Write what changes for the user under a new heading, `## 2.2.0 — 2027-01-15`, at the top of
   [CHANGELOG.md](../CHANGELOG.md) and [CHANGELOG.ru.md](../CHANGELOG.ru.md). Plain words, one change per
   `- ` item: the app shows this list before it installs the version.
2. `tools\release.ps1 -Version 2.2.0` sets the version, refreshes `Cargo.lock` and the third-party
   notices, runs the tests and commits.
3. Send the version with its tag. `release.ps1` says which of the two ways is yours:

   - a checkout with `tools\publish.ps1` (the maintainer's working repository, whose own history stays
     private): `tools\publish.ps1`, look at the commit it made, then `tools\publish.ps1 -Push`.
     **Never tag or push the working branch itself**: a tag takes its whole history along, and that
     cannot be taken back;
   - any other checkout, such as a fork:

     ```powershell
     git tag v2.2.0
     git push origin main v2.2.0
     ```

4. The [Release workflow](../.github/workflows/release.yml) checks that the tag, the crates and the
   changelogs agree, runs the tests on Windows and on a Mac, builds and packs both, signs, checks the signature with the keys
   built into the app, and makes a **draft** release. If a job fails for a reason outside the code,
   press **Re-run failed jobs**: what is built already stays.
5. Open the draft, try `bolttorrent-setup.exe` from it (and the `.dmg` on a Mac), press **Publish release**. Keep **Set as the latest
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

## The Mac app

The job `mac` runs `tools/mac/build.sh --universal --dmg --sign -`: one app for Apple silicon and Intel in
`bolttorrent-<version>-macos-universal.dmg`. It does not update itself: like a portable copy it reads the same
signed file and says that a version is out.

The window of the disk image is drawn by `tools/mac/dmg/draw.py` (run it after a change; the pictures are in the
repository) and laid out by `tools/mac/dmg/make.py`; both take the places from `layout.py`. A release has the English
words with the line about **Open Anyway**; `--lang ru` takes the Russian ones.

The app is signed ad hoc, so macOS stops its first start until the user presses **Open Anyway**. To end
that takes an Apple Developer ID: give its name to `--sign` (the hardened runtime and
`tools/mac/BoltTorrent.entitlements` are then switched on by the script), send the disk image through
`xcrun notarytool submit --wait` and fix the ticket to it with `xcrun stapler staple`.

## The signing key

The private key is **not in the repository**. The workflow takes it from the secret
`BOLTTORRENT_UPDATE_KEY`. Only its job `sign` gets the key, and that job runs nothing that was built or
downloaded: openssl signs what `bolttorrent-sign prepare` wrote in another job. Keep it that way when you
change the workflow, and pin every action to a commit.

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
- Settings → Environments → **release** (the first release makes it; or add it yourself): tick
  **Required reviewers** with yourself, so no signature is made without your click, and put
  `BOLTTORRENT_UPDATE_KEY` into the environment's own secrets. A secret of the whole repository (Settings →
  Secrets and variables → Actions) works too, but any workflow in it can read that one.
