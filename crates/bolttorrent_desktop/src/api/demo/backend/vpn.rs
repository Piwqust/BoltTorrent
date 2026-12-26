//! `VpnApi` of the demo.

use super::*;
use crate::api::demo::vpn;

impl VpnApi for DemoCalls {
    fn view(&self) -> Call<VpnView> {
        self.now(|s| Ok(vpn::view(s)))
    }

    fn look(&self) -> Call<()> {
        self.later(500, |s| {
            s.vpn.looked = true;
            Ok(())
        })
    }

    fn add_file(&self, path: PathBuf) -> Call<String> {
        self.now(move |s| vpn::add_file(s, &path))
    }

    fn add_proxy(&self, typed: String) -> Call<String> {
        self.later(300, move |s| vpn::add_proxy(s, &typed))
    }

    fn use_vpn(&self, way: String, scope: VpnScope) -> Call<()> {
        drop(self.now::<()>(|s| {
            s.vpn.given_up = false;
            Ok(())
        }));
        self.later(900, move |s| vpn::take(s, &way, scope))
    }

    fn leave(&self) -> Call<()> {
        self.now(|s| {
            vpn::leave(s);
            Ok(())
        })
    }

    fn undo(&self) -> Call<()> {
        self.now(vpn::undo)
    }

    fn give_up(&self) -> Call<()> {
        self.now(|s| {
            s.vpn.given_up = true;
            Ok(())
        })
    }

    fn rename(&self, way: String, name: String) -> Call<()> {
        self.now(move |s| vpn::rename(s, &way, &name))
    }

    fn remove(&self, way: String) -> Call<()> {
        self.now(move |s| vpn::remove(s, &way))
    }

    fn allow_air_vpn(&self, vpn: crate::api::KnownVpn) -> Call<()> {
        self.now(|s| {
            s.air_question = None;
            s.link = Link::Up {
                address: vpn.says(),
                adapter: vpn.name,
                listen_port: s.settings.air_port,
            };
            s.emit();
            Ok(())
        })
    }
}
