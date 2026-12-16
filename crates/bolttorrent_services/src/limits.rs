//! Share limits, queue extras, rate-limit rules and the Quiet mode's own limits, passed to the
//! engine (`bolttorrent_core::share`, `bolttorrent_core::speed_rules`).

use anyhow::Result;
use bolttorrent_core::{PeerRules, SeedLimits, ShareSettings};

use crate::Services;

impl Services {
    pub async fn set_share_settings(&self, share: ShareSettings) -> Result<()> {
        self.state.engine.set_share_settings(share).await
    }

    pub async fn set_peer_rules(&self, rules: PeerRules) -> Result<()> {
        self.state.engine.set_peer_rules(rules).await
    }

    pub async fn set_alt_limits(&self, up_kib: Option<u32>, down_kib: Option<u32>) -> Result<()> {
        self.state.engine.set_alt_limits(up_kib, down_kib).await
    }

    pub async fn set_share_limits(&self, hash: &str, limits: SeedLimits) -> Result<()> {
        self.state.engine.set_share_limits(hash, limits).await
    }
}
