//! bolttorrent: seed through the configured adapter and download on the regular network.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod cli;
mod demo;
mod fmt;
mod headless;
#[path = "../../recover_list.rs"]
mod recover_list;
mod sys;
mod ui;

use std::sync::Arc;

use bolttorrent_core::{AdapterInfo, AdapterProbe, Config, Engine, SystemProbe};

/// The placeholder adapter of `--demo`.
struct NoAdapter;

impl AdapterProbe for NoAdapter {
    fn probe(&self) -> Result<AdapterInfo, String> {
        Err("Demo mode".to_owned())
    }

    fn look_at(&self, _name: &str) {}
}

fn main() {
    if let Err(e) = real_main() {
        let text = format!("{e:#}");
        sys::attach_console();
        eprintln!("{text}");
        sys::fatal(&text);
        std::process::exit(1);
    }
}

fn real_main() -> anyhow::Result<()> {
    let args =
        cli::parse(std::env::args_os()).map_err(|e| anyhow::anyhow!("{e}\n\n{}", cli::HELP))?;
    if args.help {
        sys::attach_console();
        println!("{}", cli::HELP);
        return Ok(());
    }
    if args.headless {
        sys::attach_console();
    }

    // `--demo` never touches the real settings, list or network: it uses a throw-away data
    // folder and an adapter that never exists.
    let demo = args.demo.is_some();
    let cfg = if demo {
        Config {
            interface: "demo".to_owned(),
            data_dir: Some(
                std::env::temp_dir().join(format!("bolttorrent-demo-{}", std::process::id())),
            ),
            ..Default::default()
        }
    } else {
        let config_path = args
            .config
            .clone()
            .unwrap_or_else(|| Config::default_dir().join("config.toml"));
        Config::load_or_create(&config_path)?
    };
    if !demo && !sys::single_instance(&cfg.data_dir().to_string_lossy()) {
        anyhow::bail!(
            "BoltTorrent is already running with these settings (data folder: {})",
            cfg.data_dir().display()
        );
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .thread_name("bolttorrent-rt")
        .build()?;
    let probe: Arc<dyn AdapterProbe> = if demo {
        Arc::new(NoAdapter)
    } else {
        Arc::new(SystemProbe::new(cfg.interface.clone()))
    };
    let engine = if demo {
        Engine::start_offline(cfg, probe, rt.handle().clone())?
    } else {
        let Some(engine) = recover_list::start(cfg, probe, rt.handle().clone(), !args.headless, None)? else { return Ok(()) };
        engine
    };

    if args.headless {
        return rt.block_on(headless::run(engine, args));
    }

    for (torrent, folder) in args.add.clone() {
        let fut = engine.add(torrent, folder);
        rt.spawn(async move {
            let _ = fut.await;
        });
    }
    let for_quit = engine.clone();
    let handle = rt.handle().clone();
    let theme = args
        .theme
        .as_deref()
        .and_then(ui::ThemePref::parse)
        .unwrap_or(ui::ThemePref::Auto);
    ui::run(
        engine,
        args.demo.clone(),
        args.offscreen,
        theme,
        move || {
            // Close the session cleanly: this also stops announcing.
            handle.block_on(for_quit.shutdown());
        },
    );
    Ok(())
}
