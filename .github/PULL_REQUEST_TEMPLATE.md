## What changes for the user

<!-- One or two sentences, in the words of someone using BoltTorrent. If it closes an issue, keep the line below. -->

Fixes #

## How it was checked

- [ ] `cargo test -p bolttorrent-core -p bolttorrent-services -p bolttorrent-desktop -p bolttorrent-setup -p bolttorrent-winint`
- [ ] `cargo clippy --release --all-targets -- -D warnings`
- [ ] If the window changed: before/after pictures from `tools\gpui-shots.ps1` (both looks, light and dark)

## Network

- [ ] Nothing new goes over the network
- [ ] New traffic is Intake's only
- [ ] New traffic on Air, and it is bound to the adapter (explain how)

## Texts and changelog

- [ ] New texts are in `L("English", "Русский")` (or English in both, to be translated)
- [ ] What the user notices has a `- ` line under `## Next` in CHANGELOG.md and under `## Дальше` in CHANGELOG.ru.md (English in both is fine)

## Licence

- [ ] My contribution is licensed under GPL-3.0-or-later, or Apache-2.0 in the engine crates that come from rqbit ([CONTRIBUTING.md](../blob/main/CONTRIBUTING.md#licence))

<!-- What happens next: the maintainer marks this pull request and reviews it, usually within a week. BoltTorrent's
history on GitHub is one commit per release, so when your change ships this pull request is closed rather than
merged. Your commits keep your name, and the release commit lists you as a co-author. -->
