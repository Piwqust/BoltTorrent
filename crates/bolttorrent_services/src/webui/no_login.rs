//! The networks a server was started with that need no password (`--webui-no-login`, issue #223). They hold for the run
//! and are kept nowhere: neither `webui.json` nor a copy of the settings ever has them, so a start without the option asks
//! for the password again, also after `server.json` was lost or an older version took over the folder.

use anyhow::{bail, ensure};

use super::{
    auth::{Subnet, split_list},
    settings::WebUiSettings,
};

/// Everybody, as the list of networks says it.
const EVERYBODY: [&str; 2] = ["0.0.0.0/0", "::/0"];

pub struct NoLogin {
    /// As the whitelist has them.
    networks: Vec<String>,
    /// The names, in small letters, that the page may be opened under without a password besides those `auth::bypass_allows`
    /// knows. Any other may be a foreign page's whose name was pointed here.
    names: Vec<String>,
    /// The switch and the list as they were saved.
    saved: (bool, String),
}

fn is_name(text: &str) -> bool {
    text.contains('.')
        && text.chars().any(char::is_alphabetic)
        && text.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

impl NoLogin {
    /// `text`: addresses and networks, or `*`, and names with a dot, separated by commas. `saved`: the settings as they are
    /// without it.
    pub fn new(text: &str, saved: &WebUiSettings) -> anyhow::Result<Self> {
        let (mut networks, mut names): (Vec<String>, Vec<String>) = Default::default();
        for item in split_list(text) {
            if item == "*" {
                networks.extend(EVERYBODY.map(str::to_owned));
            } else if Subnet::parse(item).is_some() {
                networks.push(item.to_owned());
            } else if is_name(item) {
                names.push(item.trim_end_matches('.').to_lowercase());
            } else {
                bail!(
                    "\"{item}\" is neither a network such as 192.168.1.0/24, nor * for everybody, nor a name such \
                     as torrents.example.org"
                );
            }
        }
        ensure!(
            !networks.is_empty(),
            "name the network that needs no password, such as 192.168.1.0/24, or * for everybody"
        );
        Ok(Self { networks, names, saved: (saved.bypass_whitelist_enabled, saved.bypass_whitelist.clone()) })
    }

    /// The saved settings let somebody in by themselves.
    pub fn has_saved(&self) -> bool {
        !self.own().is_empty()
    }

    /// The networks that `saved` lets in by itself.
    fn own(&self) -> Vec<&str> {
        let (on, list) = &self.saved;
        split_list(list).filter(|_| *on).collect()
    }

    /// Lets the networks in, beside those of `settings`.
    pub fn lay_over(&self, settings: &mut WebUiSettings) {
        let own = split_list(&settings.bypass_whitelist).filter(|_| settings.bypass_whitelist_enabled);
        let mut all: Vec<&str> = own.collect();
        for n in &self.networks {
            if !all.contains(&n.as_str()) {
                all.push(n);
            }
        }
        settings.bypass_whitelist = all.join(", ");
        settings.bypass_whitelist_enabled = true;
    }

    /// Takes them out of `settings`, which are about to be written. What a client changed in the list meanwhile stays.
    pub fn take_out(&self, settings: &mut WebUiSettings) {
        let own = self.own();
        let of_ours = |item: &str| {
            let net = Subnet::parse(item);
            net.is_some() && !own.contains(&item) && self.networks.iter().any(|n| Subnet::parse(n) == net)
        };
        let rest: Vec<&str> = split_list(&settings.bypass_whitelist).filter(|i| !of_ours(i)).collect();
        if settings.bypass_whitelist_enabled && rest == own {
            (settings.bypass_whitelist_enabled, settings.bypass_whitelist) = self.saved.clone();
        } else {
            let (on, list) = (settings.bypass_whitelist_enabled && !rest.is_empty(), rest.join(", "));
            (settings.bypass_whitelist_enabled, settings.bypass_whitelist) = (on, list);
        }
    }

    /// One of the names given with the networks.
    pub fn knows(&self, host: Option<&str>) -> bool {
        let Some((name, _)) = host.and_then(super::auth::split_host) else { return false };
        self.names.iter().any(|n| n == name.trim_end_matches('.'))
    }
}

/// The list has all addresses of a kind, as somebody writes who means everybody.
pub fn opens_to_all(list: &str) -> bool {
    split_list(list).filter_map(Subnet::parse).any(|n| n.is_all())
}

/// The list lets in whoever comes.
pub fn is_everybody(list: &str) -> bool {
    EVERYBODY.iter().all(|e| split_list(list).any(|n| Subnet::parse(n) == Subnet::parse(e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(on: bool, list: &str) -> WebUiSettings {
        WebUiSettings { bypass_whitelist_enabled: on, bypass_whitelist: list.into(), ..Default::default() }
    }

    fn of(s: &WebUiSettings) -> (bool, &str) {
        (s.bypass_whitelist_enabled, &s.bypass_whitelist)
    }

    #[test]
    fn what_may_be_written() {
        let s = WebUiSettings::default();
        for good in ["192.168.1.0/24", "*", "192.168.1.7, fd00::/8", "*, torrents.example.org", "10.0.0.0/8; Nas.Example.org."] {
            assert!(NoLogin::new(good, &s).is_ok(), "{good}");
        }
        for bad in [
            "", " , ", "true", "1", "yes", "192.168.1", "192.168.1.0/33", "192.168.1.*", "torrents.example.org", "*.example.org",
            "*, *.example.org", "*, https://torrents.example.org", "*, torrents.example.org:8080", "*, nas",
        ] {
            assert!(NoLogin::new(bad, &s).is_err(), "{bad}");
        }
        let n = NoLogin::new("*, Torrents.Example.org", &s).unwrap();
        for (host, known) in [
            ("torrents.example.org", true), ("TORRENTS.example.org.:8080", true), ("x.torrents.example.org", false), ("evil.example", false),
        ] {
            assert_eq!(n.knows(Some(host)), known, "{host}");
        }
        assert!(!n.knows(None));
    }

    #[test]
    fn the_saved_settings_never_have_them() {
        for before in [saved(false, ""), saved(false, "10.0.0.0/8"), saved(true, "10.0.0.0/8"), saved(true, "10.0.0.0/8\n::1")] {
            let n = NoLogin::new("192.168.1.0/24, 10.0.0.0/8", &before).unwrap();
            let mut now = before.clone();
            n.lay_over(&mut now);
            assert!(now.bypass_whitelist_enabled && super::super::auth::in_list(&now.bypass_whitelist, "192.168.1.9".parse().unwrap()));
            n.take_out(&mut now);
            assert_eq!(of(&now), of(&before));
        }
        // A client changes the list while they hold: its own part is kept, in whatever way it writes the rest.
        let n = NoLogin::new("*", &saved(true, "10.0.0.0/8")).unwrap();
        let kept = |on: bool, list: &str| {
            let mut s = saved(on, list);
            n.take_out(&mut s);
            (s.bypass_whitelist_enabled, s.bypass_whitelist)
        };
        assert_eq!(kept(true, "10.0.0.0/8\n0.0.0.0/0\n::/0\n172.16.0.0/12"), (true, "10.0.0.0/8, 172.16.0.0/12".into()));
        assert_eq!(kept(true, "0.0.0.0/0, ::/0"), (false, String::new()));
        assert_eq!(kept(false, "10.0.0.0/8, 0.0.0.0/0, ::/0"), (false, "10.0.0.0/8".into()));
    }

    #[test]
    fn everybody_is_both_kinds_of_address() {
        for (list, all) in [("0.0.0.0/0, ::/0", true), ("10.0.0.0/8\n::/0\n0.0.0.0/0", true), ("0.0.0.0/0", false), ("", false)] {
            assert_eq!(is_everybody(list), all, "{list}");
        }
        assert!(opens_to_all("10.0.0.0/8, 0.0.0.0/0") && opens_to_all("::/0") && !opens_to_all("10.0.0.0/8"));
    }
}
