//! The network the engine works in: speed limits, ports, adapters, encryption, I2P, the extras of Intake and
//! the Web UI's server.

use super::{
    AdapterInfo, Call, Encryption, I2pSettings, I2pView, Kind, NetExtras, NetExtrasView,
    NetworkSettings, PeerRules, SpeedMode, WebUiSettings, WebUiView,
};

pub trait NetworkApi: Send + Sync + 'static {
    fn set_speed_mode(&self, mode: SpeedMode) -> Call<()>;
    /// KiB/s; None = no cap.
    fn set_limits(&self, upload_kib: Option<u32>, download_kib: Option<u32>) -> Call<()>;
    /// The caps outside the schedule's hours; while those are on, they wait for their end.
    fn set_normal_limits(&self, upload_kib: Option<u32>, download_kib: Option<u32>) -> Call<()>;
    /// The Quiet mode's upload and download limits, KiB/s; None = as before.
    fn set_alt_limits(&self, up_kib: Option<u32>, down_kib: Option<u32>) -> Call<()>;
    /// Rate-limit rules, upload slots, outgoing connections of seeds and requests per peer.
    fn set_peer_rules(&self, rules: PeerRules) -> Call<()>;
    /// LSD and UPnP exist only for Intake; Air refuses them.
    fn set_network(&self, kind: Kind, net: NetworkSettings) -> Call<()>;
    /// Restarts that tab's session.
    fn set_encryption(&self, kind: Kind, mode: Encryption) -> Call<()>;
    /// A number fixes the port; None picks a new free one and keeps it.
    fn set_ports(&self, air: Option<u16>, intake: Option<u16>) -> Call<()>;
    fn adapters(&self) -> Call<Vec<AdapterInfo>>;
    /// Binds Air to this adapter (None: the one config.toml names); Air restarts on it.
    fn set_air_adapter(&self, name: Option<String>) -> Call<()>;
    /// None = follow Windows routing.
    fn set_intake_adapter(&self, name: Option<String>) -> Call<()>;
    /// Demo only: drop or bring back the adapter (Ctrl+Shift+L). The live engine ignores it.
    fn toggle_adapter(&self) {}
    /// Trackers added to new downloads, anonymous mode, the embedded tracker, tracker
    /// behaviour, and what NAT-PMP and the embedded tracker are doing.
    fn net_extras(&self) -> Call<NetExtrasView>;
    fn set_net_extras(&self, settings: NetExtras) -> Call<()>;
    /// I2P settings and what the SAM session is doing.
    fn i2p(&self) -> Call<I2pView>;
    /// Saves them; Intake's session restarts with them.
    fn set_i2p(&self, settings: I2pSettings) -> Call<()>;
    /// The Web UI: its settings (never the password), what it is doing and the addresses it can use.
    fn webui(&self) -> Call<WebUiView>;
    /// Saves its settings; `password`: a new one (kept only as a hash), None keeps the old.
    fn set_webui(&self, settings: WebUiSettings, password: Option<String>) -> Call<()>;
}
