//! Extensions: event-driven programs of someone else's, run next to BoltTorrent.
//!
//! An extension is a folder in the data directory (`extensions/<id>/`) with an
//! `extension.json` manifest and whatever the manifest's `entry` names. Each one runs as its
//! own process: the host writes newline-delimited JSON-RPC 2.0 on its stdin and reads it from
//! its stdout (stderr goes to the log). A crash, a hang or a panic ends nothing but that one
//! extension, and the extension can be written in any language.
//!
//! This crate holds no network, no window and no settings: the manifest (`manifest.rs`), the
//! protocol's shapes (`protocol.rs`), the permission table (`api.rs`), the host side of a
//! session (`host.rs`) and starting the process (`process.rs`). `bolttorrent-services` wires
//! it to the engine's events, the settings and the data directory.

pub mod api;
pub mod host;
pub mod manifest;
pub mod process;
pub mod protocol;

pub use api::Backend;
pub use host::Session;
pub use manifest::{Command, Manifest};
pub use protocol::{API_VERSION, EventPayload, Permission, RpcError, TorrentInfo};
