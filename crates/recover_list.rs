//! The startup question about a damaged list, shared by both windows. Always default to leaving
//! files alone.
use bolttorrent_core::{AdapterProbe, Config, Engine, store::recovery::Recovery};
use std::sync::Arc;

pub fn start(
    cfg: Config,
    probe: Arc<dyn AdapterProbe>,
    handle: tokio::runtime::Handle,
    interactive: bool,
    lang: Option<&str>,
) -> anyhow::Result<Option<Engine>> {
    let error = match Engine::start(cfg.clone(), probe.clone(), handle.clone()) {
        Ok(engine) => return Ok(Some(engine)),
        Err(e) if !interactive || !cfg!(any(windows, target_os = "macos")) => return Err(e),
        Err(e) => e,
    };
    let root = cfg.data_dir();
    let Some(offer) = Recovery::inspect(&root).map_err(|e| anyhow::anyhow!("{error:#}\n{e:#}"))?
    else {
        return Err(error);
    };
    let saved = std::fs::read(root.join("window.json"))
        .ok()
        .and_then(|s| serde_json::from_slice::<serde_json::Value>(&s).ok())
        .and_then(|s| s["lang"].as_str().map(str::to_owned));
    let lang = lang.or(saved.as_deref()).unwrap_or("en");
    if !confirm(&offer.message_for(lang), lang) {
        return Ok(None);
    }
    offer.restore()?;
    Engine::start(cfg, probe, handle).map(Some)
}

#[cfg(windows)]
fn confirm(message: &str, lang: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MessageBoxW,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide(match lang {
        "ru" => "BoltTorrent — Восстановление списка",
        "pt-BR" | "pt-br" | "pt_BR" | "pt_br" | "pt" => "BoltTorrent — Recuperar lista de torrents",
        _ => "BoltTorrent — Recover torrent list",
    });
    let body = wide(message);
    // SAFETY: the two strings stay nul-terminated and live until the modal call returns.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
    }
}

#[cfg(target_os = "macos")]
fn confirm(message: &str, lang: &str) -> bool {
    use bolttorrent_services::mac::{Alert, alert};
    let (title, leave, go) = match lang {
        "ru" => ("Восстановить список раздач?", "Не трогать", "Восстановить"),
        "pt-BR" | "pt-br" | "pt_BR" | "pt_br" | "pt" => (
            "Recuperar a lista de torrents?",
            "Manter como está",
            "Recuperar",
        ),
        _ => ("Recover the torrent list?", "Leave it", "Recover"),
    };
    alert(Alert::Caution, title, message, leave, Some(go))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn confirm(_: &str, _: &str) -> bool {
    false
}
