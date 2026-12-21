//! Running without a window: used for checks and for starting the client in the background.

use std::{sync::Arc, time::Duration};

use bolttorrent_core::{Engine, Link, SeedState, Snapshot};
use serde_json::json;

use crate::cli::Args;

pub fn state_name(s: &SeedState) -> &'static str {
    match s {
        SeedState::WaitingAdapter => "waiting_adapter",
        SeedState::WaitingNetwork => "waiting_network",
        SeedState::Checking { .. } => "checking",
        SeedState::CheckWaiting => "check_waiting",
        SeedState::LoadWaiting => "load_waiting",
        SeedState::Moving { .. } => "moving",
        SeedState::Seeding => "seeding",
        SeedState::Downloading => "downloading",
        SeedState::Queued => "queued",
        SeedState::Done => "done",
        SeedState::Paused => "paused",
        SeedState::Error => "error",
    }
}

pub fn snapshot_json(s: &Snapshot) -> serde_json::Value {
    let link = match &s.link {
        Link::Up { adapter, listen } => json!({
            "state": "up",
            "adapter": adapter.name,
            "addresses": adapter.addresses(),
            "listen": listen.map(|l| l.to_string()),
        }),
        Link::Starting { reason } | Link::Waiting { reason } => {
            json!({ "state": "waiting", "reason": reason })
        }
    };
    json!({
        "link": link,
        "intake_link": s.intake_link,
        "up_speed_bps": s.total_up_speed_bps,
        "torrents": s.torrents.iter().map(|t| json!({
            "name": t.name,
            "info_hash": t.info_hash,
            "state": state_name(&t.state),
            "total_bytes": t.total_bytes,
            "uploaded_bytes": t.uploaded_bytes,
            "seeders": t.seeders,
            "leechers": t.leechers,
            "peers_connected": t.peers_connected,
            "folder": t.folder,
            "error": t.error,
            "trackers": t.trackers.iter().map(|k| json!({
                "host": k.host, "seeders": k.seeders, "leechers": k.leechers,
                "last_ok_secs": k.last_ok_secs, "error": k.error, "contacted": k.contacted,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

pub async fn run(engine: Engine, args: Args) -> anyhow::Result<()> {
    for (torrent, folder) in args.add {
        match engine.add(torrent.clone(), folder).await {
            Ok(a) => println!(
                "Added: {} ({} {})",
                a.name,
                a.files_total,
                crate::fmt::plural(a.files_total as u64, "file", "files")
            ),
            Err(e) => eprintln!("Could not add {}: {e:#}", torrent.display()),
        }
    }
    let started = std::time::Instant::now();
    let engine = Arc::new(engine);
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            _ = tick.tick() => {}
        }
        let snap = engine.snapshot();
        if let Some(path) = &args.status_file {
            let text = serde_json::to_string_pretty(&snapshot_json(&snap))?;
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, text)?;
            std::fs::rename(&tmp, path)?;
        }
        if let Some(limit) = args.run_for
            && started.elapsed() >= Duration::from_secs(limit)
        {
            break;
        }
    }
    engine.shutdown().await;
    Ok(())
}
