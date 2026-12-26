//! `NetworkApi` over the services.

use super::*;

impl NetworkApi for LiveCalls {
    fn set_speed_mode(&self, mode: SpeedMode) -> Call<()> {
        self.call(async move |s| s.set_speed_mode(mode.into()).await)
    }

    fn set_limits(&self, upload_kib: Option<u32>, download_kib: Option<u32>) -> Call<()> {
        self.call(async move |s| s.set_limits(upload_kib, download_kib).await)
    }

    fn set_normal_limits(&self, upload_kib: Option<u32>, download_kib: Option<u32>) -> Call<()> {
        self.call(async move |s| s.set_normal_limits(upload_kib, download_kib).await)
    }

    fn set_alt_limits(&self, up_kib: Option<u32>, down_kib: Option<u32>) -> Call<()> {
        self.call(async move |s| s.set_alt_limits(up_kib, down_kib).await)
    }

    fn set_peer_rules(&self, rules: PeerRules) -> Call<()> {
        self.call(async move |s| s.set_peer_rules(rules).await)
    }

    fn set_network(&self, kind: Kind, net: NetworkSettings) -> Call<()> {
        self.call(async move |s| {
            s.set_network(kind.into(), net.dht, net.utp, net.lsd, net.upnp)
                .await
        })
    }

    fn set_encryption(&self, kind: Kind, mode: Encryption) -> Call<()> {
        self.call(async move |s| s.set_encryption(kind.into(), mode.into()).await)
    }

    fn set_ports(&self, air: Option<u16>, intake: Option<u16>) -> Call<()> {
        self.call(async move |s| s.set_ports(air.map(i64::from), intake.map(i64::from)).await)
    }

    fn adapters(&self) -> Call<Vec<AdapterInfo>> {
        self.call(async move |s| Ok(s.adapters()?.into_iter().map(Into::into).collect()))
    }

    fn set_air_adapter(&self, name: Option<String>) -> Call<()> {
        self.call(async move |s| s.set_air_adapter(name).await)
    }

    fn set_intake_adapter(&self, name: Option<String>) -> Call<()> {
        self.call(async move |s| s.set_intake_adapter(name).await)
    }

    fn net_extras(&self) -> Call<NetExtrasView> {
        self.call(async move |s| Ok(s.net_extras()))
    }

    fn set_net_extras(&self, settings: NetExtras) -> Call<()> {
        self.call(async move |s| s.set_net_extras(settings).await)
    }

    fn i2p(&self) -> Call<I2pView> {
        self.call(async move |s| Ok(s.i2p()))
    }

    fn set_i2p(&self, settings: I2pSettings) -> Call<()> {
        self.call(async move |s| s.set_i2p(settings).await)
    }

    fn webui(&self) -> Call<WebUiView> {
        self.call(async move |s| Ok(s.webui()))
    }

    fn set_webui(&self, settings: WebUiSettings, password: Option<String>) -> Call<()> {
        self.call(async move |s| s.set_webui(settings, password).await)
    }
}
