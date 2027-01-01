# Libraries with changes of our own

Five libraries stand here instead of coming from crates.io. `[patch.crates-io]` in the root `Cargo.toml` puts them in their
places, also for the libraries that use them. The head of each `Cargo.toml` says what was changed and why, and
`git log -- vendor/<name>` shows every change by itself. The newest versions named here are the ones of 26 December 2026.

| Library | Based on | What is ours | Offered to its authors | It can go when |
| --- | --- | --- | --- | --- |
| [schannel](https://github.com/steffengy/schannel-rs) | 0.1.30 (0.1.31 is out) | Windows never downloads a missing certificate of an issuer: it asked over the regular network, and a tracker could learn the address that VPN seeding hides | No. It is a choice for this program, and would need a switch in the library | the library, or `native-tls`, has such a switch |
| [librqbit-utp](https://github.com/ikatson/librqbit-utp) | 0.7.0 with upstream's commit `06e1c53` (nothing newer is on crates.io) | uTP keeps the bytes of a packet that was too large for the link; a socket of a network inside the program | No. The first is a mistake there too, and worth sending | a release after 0.7.0 has the first, and takes sockets that are not the system's |
| [gpui_platform_windows](https://crates.io/crates/gpui_platform_windows) | 0.3.0 (the newest) | A window on which nothing moves lets the processor rest; fonts, the icon and the video card are asked for when they are needed; what is in the window is told that the pointer left it | No | GPUI does the same |
| [gpui_renderer_d3d11](https://crates.io/crates/gpui_renderer_d3d11) | 0.3.0 (the newest) | The video card's driver starts no threads for the window; the first frames do not wait for the driver | No | GPUI does the same |
| [gpui_renderer_wgpu](https://crates.io/crates/gpui_renderer_wgpu) | 0.3.0 (the newest) | A window on Linux gives a picture of what it shows and can be there before anybody sees it, for the program that takes its place after an update | No | GPUI gives one outside its tests |

Before one is brought up to a new version: read its head, take the new sources as they are in a commit of their own, then put each
change on top in its own commit. `crates/librqbit` and its neighbours are another matter: a fork that lives in this tree, with its
changes listed in [NOTICE](../NOTICE).
