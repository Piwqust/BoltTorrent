//! `VpnApi` over the services.

use super::*;

impl VpnApi for LiveCalls {
    fn view(&self) -> Call<VpnView> {
        self.call(async move |s| Ok(s.vpns()))
    }

    fn look(&self) -> Call<()> {
        self.call(async move |s| {
            s.look_for_vpns().await;
            Ok(())
        })
    }

    fn add_file(&self, path: PathBuf) -> Call<String> {
        self.call(async move |s| s.add_vpn_file(&path))
    }

    fn add_proxy(&self, typed: String) -> Call<String> {
        self.call(async move |s| s.add_vpn_proxy(&typed).await)
    }

    fn use_vpn(&self, way: String, scope: VpnScope) -> Call<()> {
        self.call(async move |s| s.use_vpn(&way, scope).await)
    }

    fn leave(&self) -> Call<()> {
        self.call(async move |s| s.leave_vpn().await)
    }

    fn undo(&self) -> Call<()> {
        self.call(async move |s| s.undo_vpn().await)
    }

    fn give_up(&self) -> Call<()> {
        self.call(async move |s| {
            s.give_up_vpn();
            Ok(())
        })
    }

    fn rename(&self, way: String, name: String) -> Call<()> {
        self.call(async move |s| s.rename_vpn(&way, &name))
    }

    fn remove(&self, way: String) -> Call<()> {
        self.call(async move |s| s.remove_vpn(&way))
    }

    fn allow_air_vpn(&self, vpn: KnownVpn) -> Call<()> {
        self.call(async move |s| s.allow_air_vpn(vpn).await)
    }
}
