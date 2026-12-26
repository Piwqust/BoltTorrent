//! The VPNs of this computer and those kept here.

use std::path::PathBuf;

use super::{Call, KnownVpn, VpnScope, VpnView};

pub trait VpnApi: Send + Sync + 'static {
    /// The VPNs of this computer and those kept here, from what is known already.
    fn view(&self) -> Call<VpnView>;
    /// Looks for the VPN programs and asks what address others see: a few seconds.
    fn look(&self) -> Call<()>;
    /// Keeps a WireGuard or AmneziaWG file; the answer is the way's id.
    fn add_file(&self, path: PathBuf) -> Call<String>;
    /// Keeps a proxy as it was typed (`127.0.0.1:1080`, `name:password@host:1080`), if one answers.
    fn add_proxy(&self, typed: String) -> Call<String>;
    /// Lets the torrents through a VPN once it answers. If it does not, nothing changes.
    fn use_vpn(&self, way: String, scope: VpnScope) -> Call<()>;
    /// Back to what was chosen before.
    fn leave(&self) -> Call<()>;
    /// Takes back the last of `use_vpn`, `leave` and `remove`.
    fn undo(&self) -> Call<()>;
    /// A `use_vpn` that waits for an answer waits no longer: it fails, and nothing has changed.
    fn give_up(&self) -> Call<()>;
    fn rename(&self, way: String, name: String) -> Call<()>;
    fn remove(&self, way: String) -> Call<()>;
    /// "Yes, this is my VPN": the answer to `Snapshot::air_question`.
    fn allow_air_vpn(&self, vpn: KnownVpn) -> Call<()>;
}
