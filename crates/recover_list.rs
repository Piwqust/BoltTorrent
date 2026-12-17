//! The startup question about a damaged list, shared by both windows. Always default to leaving
//! files alone.
use bolttorrent_core::{AdapterProbe, Config, Engine, store::recovery::Recovery};
use std::sync::Arc;

pub fn start(
    cfg: Config,
    probe: Arc<dyn AdapterProbe>,
    handle: tokio::runtime::Handle,
    interactive: bool,
    russian: Option<bool>,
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
    let ru = russian.unwrap_or_else(|| {
        std::fs::read(root.join("window.json"))
            .ok()
            .and_then(|s| serde_json::from_slice::<serde_json::Value>(&s).ok())
            .is_some_and(|s| s["lang"] == "ru")
    });
    if !confirm(&offer.message(ru), ru) {
        return Ok(None);
    }
    offer.restore()?;
    Engine::start(cfg, probe, handle).map(Some)
}

#[cfg(windows)]
fn confirm(message: &str, ru: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MessageBoxW,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide(if ru {
        "BoltTorrent — Восстановление списка"
    } else {
        "BoltTorrent — Recover torrent list"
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
fn confirm(message: &str, ru: bool) -> bool {
    use bolttorrent_services::mac::{Alert, alert};
    let (title, leave, go) = if ru {
        ("Восстановить список раздач?", "Не трогать", "Восстановить")
    } else {
        ("Recover the torrent list?", "Leave it", "Recover")
    };
    alert(Alert::Caution, title, message, leave, Some(go))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn confirm(_: &str, _: bool) -> bool {
    false
}
