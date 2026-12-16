## What changes for the user

<!-- One or two sentences. Link the issue: Fixes #123 -->

## How it was checked

- [ ] `cargo test -p bolttorrent-core -p bolttorrent-services -p bolttorrent-desktop -p bolttorrent-setup -p bolttorrent-winint`
- [ ] `cargo clippy --release --all-targets -- -D warnings`
- [ ] If the window changed: before/after pictures from `tools\gpui-shots.ps1` (both looks, light and dark)

## Network

- [ ] Nothing new goes over the network
- [ ] New traffic is Intake's only
- [ ] New traffic on Air, and it is bound to the adapter (explain how)

## Texts

- [ ] New texts are in `L("English", "Русский")` (or English in both, to be translated)
