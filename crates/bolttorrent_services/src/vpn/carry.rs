//! The VPNs kept here in a copy of the settings (`crate::backup`): the list without keys, and the keys and
//! passwords apart, which go only where the user lets passwords go. Bringing them in adds what is not here;
//! which one the torrents go through is chosen by hand.

use std::collections::BTreeMap;

use super::{Conf, Kept, KeptKind, Result, Vpns, host_port};
use anyhow::Context;
use serde::{Deserialize, Serialize};

/// One in a copy: what can be shown of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CarriedVpn {
    id: String,
    name: String,
    kind: KeptKind,
    place: String,
    /// It is of no use without its key or password.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    locked: bool,
}

/// By the id in the copy: the text of a WireGuard file, or the name and the password of a proxy as JSON.
pub(crate) type VpnKeys = BTreeMap<String, String>;

/// What bringing them in would do.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct VpnsCarried {
    pub new: Vec<String>,
    /// Left out: their keys are not there.
    pub without_key: usize,
}

impl Vpns {
    pub(crate) fn carry_out(&self) -> Vec<CarriedVpn> {
        let ways = self.saved.lock().ways.clone();
        ways.into_iter()
            .map(|k| CarriedVpn { id: k.id, name: k.name, kind: k.kind, place: k.place, locked: !k.sealed.is_empty() })
            .collect()
    }

    pub(crate) fn keys_out(&self) -> VpnKeys {
        let ways = self.saved.lock().ways.clone();
        let locked = ways.into_iter().filter(|k| !k.sealed.is_empty());
        locked
            .filter_map(|k| {
                let key = self.safe.unprotect(&k.sealed);
                let key = key.inspect_err(|e| tracing::warn!("Settings copy: the key of a VPN cannot be read: {e:#}"));
                Some((k.id, key.ok()?))
            })
            .collect()
    }

    pub(crate) fn carry_look(&self, list: &[CarriedVpn], keys: &VpnKeys) -> VpnsCarried {
        let mut told = VpnsCarried::default();
        for one in list.iter().filter(|one| !self.has(one, keys.get(&one.id))) {
            if one.locked && !keys.contains_key(&one.id) {
                told.without_key += 1;
            } else {
                told.new.push(one.name.clone());
            }
        }
        told
    }

    /// Whether it is here: the same place, and the same key if that can be told.
    fn has(&self, one: &CarriedVpn, key: Option<&String>) -> bool {
        self.saved.lock().ways.iter().filter(|k| k.kind == one.kind && k.place == one.place).any(|k| {
            key.is_none_or(|key| self.safe.unprotect(&k.sealed).is_ok_and(|have| have == *key))
        })
    }

    pub(crate) fn carry_in(&self, list: &[CarriedVpn], keys: &VpnKeys) -> Result<()> {
        for one in list {
            let key = keys.get(&one.id);
            if self.has(one, key) || one.locked && key.is_none() {
                continue;
            }
            // A copy is somebody's file: nothing of it is taken unread.
            let disguised = match one.kind {
                KeptKind::WireGuard => Conf::parse(key.map(String::as_str).unwrap_or_default())?.disguise.is_some(),
                KeptKind::Proxy => {
                    host_port(&one.place).context("The address of this proxy is damaged")?;
                    if let Some(key) = key {
                        serde_json::from_str::<(String, String)>(key).context("The address of this proxy is damaged")?;
                    }
                    false
                }
            };
            let sealed = key.map(|k| self.safe.protect(k)).transpose().context("The key of this VPN could not be saved")?;
            self.change(|s| {
                let name: String = one.name.chars().filter(|c| !c.is_control()).take(40).collect();
                let name = if name.trim().is_empty() { one.place.clone() } else { name.trim().to_owned() };
                s.ways.push(Kept {
                    id: crate::files::new_id(&name),
                    name: Self::free_name(s, &name),
                    kind: one.kind,
                    place: one.place.clone(),
                    disguised,
                    sealed: sealed.unwrap_or_default(),
                });
            })?;
        }
        Ok(())
    }
}
