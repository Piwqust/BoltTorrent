//! `NetworkApi` of the demo.

use super::*;

impl NetworkApi for DemoCalls {
    fn set_speed_mode(&self, mode: SpeedMode) -> Call<()> {
        self.now(|s| {
            s.settings.speed_mode = mode;
            s.emit();
            Ok(())
        })
    }

    fn set_limits(&self, upload_kib: Option<u32>, download_kib: Option<u32>) -> Call<()> {
        self.now(|s| {
            s.settings.upload_limit_kib = upload_kib;
            s.settings.download_limit_kib = download_kib;
            s.emit();
            Ok(())
        })
    }

    fn set_normal_limits(&self, upload_kib: Option<u32>, download_kib: Option<u32>) -> Call<()> {
        self.now(|s| {
            s.settings.set_normal_limits(upload_kib, download_kib);
            s.emit();
            Ok(())
        })
    }

    fn set_alt_limits(&self, up_kib: Option<u32>, down_kib: Option<u32>) -> Call<()> {
        self.demo_alt_limits(up_kib, down_kib)
    }

    fn set_peer_rules(&self, rules: PeerRules) -> Call<()> {
        self.demo_peer_rules(rules)
    }

    fn set_network(&self, kind: Kind, net: NetworkSettings) -> Call<()> {
        self.now(|s| s.set_network(kind, net))
    }

    fn set_encryption(&self, kind: Kind, mode: Encryption) -> Call<()> {
        self.now(|s| {
            match kind {
                Kind::Air => s.settings.air_encryption = mode,
                Kind::Intake => s.settings.intake_encryption = mode,
            }
            let word = match mode {
                Encryption::Prefer => "prefer",
                Encryption::Require => "require",
                Encryption::Allow => "allow",
                Encryption::Off => "off",
            };
            let tab = if kind == Kind::Air { "Air" } else { "Download" };
            s.add_log(
                LogLevel::Info,
                "bolttorrent_core::engine",
                format!("{tab} session restarted: encryption {word}"),
            );
            s.emit();
            Ok(())
        })
    }

    fn set_ports(&self, air: Option<u16>, intake: Option<u16>) -> Call<()> {
        self.now(|s| {
            if [air, intake].into_iter().flatten().any(|p| p < 1024) {
                bail!("A port is a number from 1024 to 65535");
            }
            let mut pick = || 49152 + s.r.below(16000.0) as u16;
            let air = air.unwrap_or_else(&mut pick);
            let intake = intake.unwrap_or_else(&mut pick);
            if s.settings.air_port != Some(air) {
                s.settings.air_port_lost = None;
            }
            if s.settings.intake_port != Some(intake) {
                s.settings.intake_port_lost = None;
            }
            s.settings.air_port = Some(air);
            s.settings.intake_port = Some(intake);
            if let Link::Up { listen_port, .. } = &mut s.link {
                *listen_port = Some(air);
            }
            s.intake_link = IntakeLink::Up {
                listen_port: Some(intake),
            };
            s.emit();
            Ok(())
        })
    }

    fn adapters(&self) -> Call<Vec<AdapterInfo>> {
        self.now(|s| {
            let air = s.link.adapter().to_owned();
            // While Air waits for it, the computer has no such adapter.
            let there = s.link.is_up() || air != DEMO_ADAPTER;
            Ok(demo_adapters()
                .into_iter()
                .filter(|a| there || a.name != DEMO_ADAPTER)
                .map(|a| AdapterInfo {
                    air: a.name == air,
                    ..a
                })
                .collect())
        })
    }

    fn set_air_adapter(&self, name: Option<String>) -> Call<()> {
        self.now(|s| {
            let wanted = name.clone().unwrap_or_else(|| DEMO_ADAPTER.into());
            s.settings.air_adapter = name;
            let found = demo_adapters().into_iter().find(|a| a.name == wanted);
            s.link = match found.and_then(|a| a.ipv4) {
                Some(address) => Link::Up {
                    adapter: wanted,
                    address,
                    listen_port: s.settings.air_port,
                },
                None => Link::Waiting {
                    reason: format!("Adapter \"{wanted}\" is down"),
                    adapter: wanted,
                },
            };
            s.emit();
            Ok(())
        })
    }

    fn set_intake_adapter(&self, name: Option<String>) -> Call<()> {
        self.now(|s| {
            let on = name.clone().unwrap_or_else(|| "Windows routing".into());
            s.settings.intake_adapter = name;
            s.add_log(
                LogLevel::Info,
                "bolttorrent_core::engine",
                format!("Download session restarted on {on}"),
            );
            s.emit();
            Ok(())
        })
    }

    fn toggle_adapter(&self) {
        self.state.lock().toggle_adapter();
    }

    fn net_extras(&self) -> Call<NetExtrasView> {
        ready(Ok(self.net.lock().clone()))
    }

    fn set_net_extras(&self, settings: NetExtras) -> Call<()> {
        let net = self.net.clone();
        let mut settings = settings;
        settings.add_trackers_url = settings.add_trackers_url.trim().to_owned();
        settings.announce_ip = settings.announce_ip.trim().to_owned();
        let checked = settings.validate();
        ready(checked.map(|()| {
            let mut view = net.lock();
            view.status = demo_net_status(&settings, view.status.clone());
            view.settings = settings;
        }))
    }

    fn i2p(&self) -> Call<I2pView> {
        ready(Ok(i2p::view()))
    }

    fn set_i2p(&self, settings: I2pSettings) -> Call<()> {
        ready(i2p::set(settings))
    }

    fn webui(&self) -> Call<WebUiView> {
        ready(Ok(self.web.lock().clone()))
    }

    fn set_webui(&self, settings: WebUiSettings, password: Option<String>) -> Call<()> {
        let settings = settings.normalized();
        let checked = settings.validate().and_then(|()| match &password {
            Some(p) if p.chars().count() < 6 => {
                bail!("The password must be at least 6 characters long")
            }
            _ => Ok(()),
        });
        let web = self.web.clone();
        ready(checked.map(|()| {
            let mut v = web.lock();
            let has_password = v.has_password || password.is_some();
            let has_dyndns_password = v.has_dyndns_password || !settings.dyndns_password.is_empty();
            let mut status = v.status.clone();
            status.listening = if settings.enabled {
                vec![std::net::SocketAddr::from(([0, 0, 0, 0], settings.port))]
            } else {
                Vec::new()
            };
            *v = WebUiView::new(settings, status, v.addresses.clone());
            v.has_password = has_password;
            v.has_dyndns_password = has_dyndns_password;
        }))
    }
}
