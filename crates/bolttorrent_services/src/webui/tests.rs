//! The Web UI end to end: a real listener on 127.0.0.1 over an engine without network (so
//! nothing leaves the computer), driven with plain HTTP like a qBittorrent client.

use std::{sync::Arc, time::Duration};

use reqwest::header::{HeaderMap, HeaderValue};
use bolttorrent_core::{Config, Engine, SystemProbe};
use serde_json::Value;

use super::{bencode::Value as B, password, settings::WebUiSettings};
use crate::{logs::Logging, state::AppState};

const PASS: &str = "testpass1";

struct T {
    state: Arc<AppState>,
    base: String,
    port: u16,
    http: reqwest::Client,
    sid: Option<String>,
    dir: tempfile::TempDir,
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

async fn start(edit: impl FnOnce(&mut WebUiSettings)) -> T {
    let dir = tempfile::tempdir().unwrap();
    let config = Config {
        data_dir: Some(dir.path().join("data")),
        ..Config::default()
    };
    let rt = tokio::runtime::Handle::current();
    let probe = Arc::new(SystemProbe::new(config.interface.clone()));
    let engine = Arc::new(Engine::start_offline(config, probe, rt.clone()).unwrap());
    let state = Arc::new(AppState::new(
        engine,
        rt,
        &dir.path().join("config.toml"),
        true,
        Logging::install("info"),
    ));
    let downloads = dir.path().join("downloads");
    std::fs::create_dir_all(&downloads).unwrap();
    state.settings.lock().download_dir = downloads.display().to_string();
    let port = free_port();
    let mut s = WebUiSettings {
        enabled: true,
        address: "127.0.0.1".into(),
        port,
        password_hash: password::hash(PASS),
        ..Default::default()
    };
    edit(&mut s);
    let port = s.port;
    state.webui.store_settings(s).unwrap();
    super::sync(&state).await;
    assert!(
        state.webui.status.lock().error.is_none(),
        "{:?}",
        state.webui.status.lock().error
    );
    T {
        state,
        base: format!("http://127.0.0.1:{port}"),
        port,
        http: reqwest::Client::builder().no_proxy().build().unwrap(),
        sid: None,
        dir,
    }
}

fn form(pairs: &[(&str, &str)]) -> String {
    let mut s = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        s.append_pair(k, v);
    }
    s.finish()
}

impl T {
    fn headers(&self, extra: &[(&str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        if let Some(sid) = &self.sid {
            h.insert(
                "cookie",
                HeaderValue::from_str(&format!("SID={sid}")).unwrap(),
            );
        }
        for (k, v) in extra {
            h.insert(
                reqwest::header::HeaderName::from_bytes(k.as_bytes()).unwrap(),
                HeaderValue::from_str(v).unwrap(),
            );
        }
        h
    }

    async fn post_with(
        &self,
        path: &str,
        pairs: &[(&str, &str)],
        extra: &[(&str, &str)],
    ) -> (u16, String, HeaderMap) {
        let r = self
            .http
            .post(format!("{}/api/v2/{path}", self.base))
            .headers(self.headers(extra))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form(pairs))
            .send()
            .await
            .unwrap();
        let status = r.status().as_u16();
        let headers = r.headers().clone();
        (status, r.text().await.unwrap(), headers)
    }

    async fn post(&self, path: &str, pairs: &[(&str, &str)]) -> (u16, String) {
        let (s, b, _) = self.post_with(path, pairs, &[]).await;
        (s, b)
    }

    async fn get(&self, path_and_query: &str) -> (u16, String) {
        let r = self
            .http
            .get(format!("{}/api/v2/{path_and_query}", self.base))
            .headers(self.headers(&[]))
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.text().await.unwrap())
    }

    async fn get_with(&self, path_and_query: &str, extra: &[(&str, &str)]) -> (u16, String) {
        let r = self
            .http
            .get(format!("{}/api/v2/{path_and_query}", self.base))
            .headers(self.headers(extra))
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.text().await.unwrap())
    }

    async fn json(&self, path_and_query: &str) -> Value {
        let (s, b) = self.get(path_and_query).await;
        assert_eq!(s, 200, "{path_and_query}: {b}");
        serde_json::from_str(&b).unwrap()
    }

    async fn login(&mut self) {
        let (status, body, headers) = self
            .post_with(
                "auth/login",
                &[("username", "admin"), ("password", PASS)],
                &[],
            )
            .await;
        assert_eq!((status, body.as_str()), (200, "Ok."));
        let cookie = headers
            .get("set-cookie")
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
        let sid = cookie
            .split(';')
            .next()
            .unwrap()
            .strip_prefix("SID=")
            .unwrap()
            .to_owned();
        self.sid = Some(sid);
    }

    /// Sends .torrent files as a multipart body, like the qBittorrent Web UI.
    async fn add_files(&self, files: &[(&str, Vec<u8>)], fields: &[(&str, &str)]) -> (u16, String) {
        let boundary = "----bolttorrenttestboundary";
        let mut body = Vec::new();
        for (k, v) in fields {
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n"
                )
                .as_bytes(),
            );
        }
        for (name, data) in files {
            body.extend_from_slice(
                format!("--{boundary}\r\nContent-Disposition: form-data; name=\"torrents\"; filename=\"{name}\"\r\nContent-Type: application/x-bittorrent\r\n\r\n").as_bytes(),
            );
            body.extend_from_slice(data);
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        let r = self
            .http
            .post(format!("{}/api/v2/torrents/add", self.base))
            .headers(self.headers(&[]))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(body)
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.text().await.unwrap())
    }
}

/// A single-file .torrent for `content` (right piece hashes) and its info hash.
fn make_torrent(name: &str, content: &[u8], tracker: &str) -> (Vec<u8>, String) {
    let piece_len = 16 * 1024;
    let mut pieces = Vec::new();
    for chunk in content.chunks(piece_len) {
        pieces.extend_from_slice(
            aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA1_FOR_LEGACY_USE_ONLY, chunk).as_ref(),
        );
    }
    let info = B::Dict(vec![
        (b"length".to_vec(), B::Int(content.len() as i64)),
        (b"name".to_vec(), B::Bytes(name.as_bytes().to_vec())),
        (b"piece length".to_vec(), B::Int(piece_len as i64)),
        (b"pieces".to_vec(), B::Bytes(pieces)),
    ]);
    let mut info_bytes = Vec::new();
    info.encode(&mut info_bytes);
    let hash: String =
        aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA1_FOR_LEGACY_USE_ONLY, &info_bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
    let root = B::Dict(vec![
        (b"announce".to_vec(), B::Bytes(tracker.as_bytes().to_vec())),
        (b"info".to_vec(), info),
    ]);
    let mut bytes = Vec::new();
    root.encode(&mut bytes);
    (bytes, hash)
}

#[tokio::test(flavor = "multi_thread")]
async fn sign_in_sessions_and_bans() {
    let mut t = start(|s| {
        s.max_auth_fail = 3;
        s.session_timeout_secs = 2;
    })
    .await;
    // nothing without signing in
    assert_eq!(t.get("app/version").await.0, 403);
    // wrong password: 401 "Fails."
    assert_eq!(
        t.post("auth/login", &[("username", "admin"), ("password", "nope")])
            .await,
        (401, "Fails.".to_owned())
    );
    t.login().await;
    assert_eq!(t.get("app/version").await, (200, "v5.3.1".to_owned()));
    assert_eq!(t.get("app/webapiVersion").await.1, "2.16.2");
    // a changing call refuses GET
    assert_eq!(t.get("torrents/stop?hashes=all").await.0, 405);
    for setter in [
        "transfer/setSpeedLimitsMode?mode=1",
        "torrents/setSequentialDownload?hashes=all&value=true",
        "torrents/setFirstLastPiecePrio?hashes=all&value=true",
    ] {
        assert_eq!(t.get(setter).await.0, 405, "{setter}");
    }
    assert_eq!(t.get("transfer/speedLimitsMode").await.0, 200);
    // the session expires after its timeout
    tokio::time::sleep(Duration::from_millis(2300)).await;
    assert_eq!(t.get("app/version").await.0, 403);
    t.login().await;
    assert_eq!(t.post("auth/logout", &[]).await.0, 200);
    assert_eq!(t.get("app/version").await.0, 403);
    // three failures ban the address; then even the right password is refused
    for _ in 0..2 {
        assert_eq!(
            t.post("auth/login", &[("username", "admin"), ("password", "x")])
                .await
                .0,
            401
        );
    }
    assert_eq!(
        t.post("auth/login", &[("username", "admin"), ("password", "x")])
            .await
            .0,
        403
    );
    let (status, _) = t
        .post("auth/login", &[("username", "admin"), ("password", PASS)])
        .await;
    assert_eq!(status, 403);
    assert_eq!(t.get("app/version").await.0, 403);
    // the password is never in the settings file
    let file = std::fs::read_to_string(t.dir.path().join("data").join("webui.json")).unwrap();
    assert!(!file.contains(PASS));
}

#[tokio::test(flavor = "multi_thread")]
async fn cross_site_requests_and_host_header_are_refused() {
    let mut t = start(|s| s.domains = "bolttorrent.example".into()).await;
    t.login().await;
    let host = format!("127.0.0.1:{}", t.port);
    let same = format!("http://{host}");
    let ok = t
        .post_with("app/version", &[], &[("origin", &same), ("referer", &same)])
        .await;
    assert_eq!(ok.0, 200);
    let evil = t
        .post_with("app/version", &[], &[("origin", "http://evil.example")])
        .await;
    assert_eq!(evil.0, 401);
    let evil = t
        .post_with(
            "app/version",
            &[],
            &[("referer", "http://evil.example/page")],
        )
        .await;
    assert_eq!(evil.0, 401);
    let evil = t
        .post_with("app/version", &[], &[("sec-fetch-site", "cross-site")])
        .await;
    assert_eq!(evil.0, 401);
    // Host header: our address and the listed domain only, matched whole
    let bad_host = t
        .post_with("app/version", &[], &[("host", "evil.example")])
        .await;
    assert_eq!(bad_host.0, 401);
    let longer = t
        .post_with("app/version", &[], &[("host", "bolttorrent.example.evil.com")])
        .await;
    assert_eq!(longer.0, 401);
    let listed = t
        .post_with("app/version", &[], &[("host", "bolttorrent.example")])
        .await;
    assert_eq!(listed.0, 200);
    // the built-in page has the security headers
    let r = t.http.get(format!("{}/", t.base)).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["x-frame-options"], "SAMEORIGIN");
    assert!(
        r.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("frame-ancestors 'self'")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn forwarded_for_is_trusted_only_from_listed_proxies() {
    // the whitelist would let 10.9.9.x in without a password
    let t = start(|s| {
        s.bypass_whitelist_enabled = true;
        s.bypass_whitelist = "10.9.9.0/24".into();
    })
    .await;
    let spoof = [("x-forwarded-for", "10.9.9.5")];
    assert_eq!(t.post_with("app/version", &[], &spoof).await.0, 403);
    // reverse proxy support on, but 127.0.0.1 is not a trusted proxy: still ignored
    let mut s = t.state.webui.settings.lock().clone();
    s.reverse_proxy = true;
    s.trusted_proxies = "192.0.2.1".into();
    t.state.webui.store_settings(s.clone()).unwrap();
    assert_eq!(t.post_with("app/version", &[], &spoof).await.0, 403);
    // from a trusted proxy the forwarded address counts
    s.trusted_proxies = "127.0.0.1".into();
    t.state.webui.store_settings(s).unwrap();
    assert_eq!(t.post_with("app/version", &[], &spoof).await.0, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forged_bypass_cookie_is_no_session() {
    // 10.9.9.x needs no password; the test reaches it through a trusted proxy on 127.0.0.1
    let t = start(|s| {
        s.bypass_whitelist_enabled = true;
        s.bypass_whitelist = "10.9.9.0/24".into();
        s.reverse_proxy = true;
        s.trusted_proxies = "127.0.0.1".into();
    })
    .await;
    let bypassed = [("x-forwarded-for", "10.9.9.5")];
    assert_eq!(t.post_with("app/version", &[], &bypassed).await.0, 200);
    assert_eq!(t.get_with("sync/maindata?rid=0", &bypassed).await.0, 200);
    // another client names the bypassed one's entry in its cookie: nothing
    for forged in ["bypass:10.9.9.5", "10.9.9.5", "bypass:127.0.0.1"] {
        let cookie = format!("SID={forged}");
        let other = [("x-forwarded-for", "203.0.113.7"), ("cookie", cookie.as_str())];
        assert_eq!(t.post_with("app/version", &[], &other).await.0, 403, "{forged}");
        assert_eq!(t.get_with("sync/maindata?rid=0", &other).await.0, 403, "{forged}");
    }
}

#[test]
fn an_old_dyndns_password_survives_when_dpapi_fails() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("webui.json");
    std::fs::write(
        &file,
        r#"{"settings": {"dyndns_username": "me", "dyndns_password": "old secret"}, "tags": ["a"]}"#,
    )
    .unwrap();
    super::settings::tests_dpapi::FAILS.set(true);
    let web = super::WebUi::load(dir.path());
    // not rewritten without it, and still usable
    assert!(std::fs::read_to_string(&file).unwrap().contains("old secret"));
    assert_eq!(
        web.settings.lock().dyndns_password_plain().unwrap(),
        "old secret"
    );
    // other settings saved while DPAPI still fails: the password is written back as it was
    let mut next = web.settings.lock().clone();
    next.dyndns_password.clear();
    next.dyndns_domain = "me.example".into();
    web.store_settings(next).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("old secret") && text.contains("me.example"), "{text}");
    web.save_tags();
    assert!(std::fs::read_to_string(&file).unwrap().contains("old secret"));
    // DPAPI works again: the next save encrypts it and the plain text leaves the file
    super::settings::tests_dpapi::FAILS.set(false);
    let next = web.settings.lock().clone();
    web.store_settings(next).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("old secret"), "{text}");
    let s = web.settings.lock().clone();
    assert!(!s.dyndns_password_dpapi.is_empty());
    assert_eq!(s.dyndns_password_plain().unwrap(), "old secret");
    // and a later load reads the encrypted one
    let again = super::WebUi::load(dir.path());
    assert_eq!(
        again.settings.lock().dyndns_password_plain().unwrap(),
        "old secret"
    );
}

#[test]
fn air_adapter_list_is_read_again_after_a_second_or_a_link_change() {
    use std::{net::Ipv4Addr, time::Instant};

    use super::{AirLinkCache, AirLinkKey};
    let key = AirLinkKey {
        interface: "TorrentVPN".into(),
        up: Some(("TorrentVPN".into(), 7, Some(Ipv4Addr::new(10, 8, 0, 6)), None)),
    };
    let t0 = Instant::now();
    let c = AirLinkCache {
        at: t0,
        key: key.clone(),
        addrs: None,
    };
    assert!(c.fresh(&key, t0 + Duration::from_millis(500)));
    assert!(!c.fresh(&key, t0 + Duration::from_millis(1001)));
    // the link moved to another address, went down, or another adapter was picked: at once
    let mut moved = key.clone();
    moved.up = Some(("TorrentVPN".into(), 7, Some(Ipv4Addr::new(10, 8, 0, 7)), None));
    assert!(!c.fresh(&moved, t0));
    let down = AirLinkKey {
        up: None,
        ..key.clone()
    };
    assert!(!c.fresh(&down, t0));
    let other = AirLinkKey {
        interface: "Wi-Fi".into(),
        ..key
    };
    assert!(!c.fresh(&other, t0));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_whitelisted_subnet_uses_local_names_and_empty_sign_ins_never_ban() {
    // 10.9.9.x needs no password; the test reaches it through a trusted proxy on 127.0.0.1
    let t = start(|s| {
        s.bypass_whitelist_enabled = true;
        s.bypass_whitelist = "10.9.9.0/24".into();
        s.reverse_proxy = true;
        s.trusted_proxies = "127.0.0.1".into();
        s.max_auth_fail = 2;
    })
    .await;
    let port = t.port;
    for host in ["nas", "sonarr", "nas.local", "pc.lan", "host.docker.internal", "10.0.0.2"] {
        let h = format!("{host}:{port}");
        let from = [("x-forwarded-for", "10.9.9.5"), ("host", h.as_str())];
        assert_eq!(t.post_with("app/version", &[], &from).await.0, 200, "{host}");
    }
    // a public name pointed here gets no bypass
    let rebound = format!("evil.example:{port}");
    let from = [("x-forwarded-for", "10.9.9.5"), ("host", rebound.as_str())];
    assert_eq!(t.post_with("app/version", &[], &from).await.0, 403);
    // a *arr app signing in with empty credentials: "Ok." every time, never a ban
    for host in ["sonarr", "evil.example"] {
        let h = format!("{host}:{port}");
        let from = [("x-forwarded-for", "10.9.9.5"), ("host", h.as_str())];
        for _ in 0..4 {
            let (status, body, _) = t
                .post_with("auth/login", &[("username", ""), ("password", "")], &from)
                .await;
            assert_eq!((status, body.as_str()), (200, "Ok."), "{host}");
        }
        // even with credentials that are wrong, a bypassed client is never counted
        if host == "sonarr" {
            for _ in 0..4 {
                let (status, body, _) = t
                    .post_with("auth/login", &[("username", "admin"), ("password", "old")], &from)
                    .await;
                assert_eq!((status, body.as_str()), (200, "Ok."));
            }
        }
    }
    assert!(!t.state.webui.auth.is_banned("10.9.9.5".parse().unwrap()));
    let h = format!("sonarr:{port}");
    let from = [("x-forwarded-for", "10.9.9.5"), ("host", h.as_str())];
    assert_eq!(t.post_with("app/version", &[], &from).await.0, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_localhost_bypass_refuses_a_rebound_name() {
    // the default server domains ("*") let any Host in for a signed-in client
    let t = start(|s| s.bypass_local_auth = true).await;
    let own = format!("127.0.0.1:{}", t.port);
    assert_eq!(t.post_with("app/version", &[], &[("host", &own)]).await.0, 200);
    let local = format!("localhost:{}", t.port);
    assert_eq!(t.post_with("app/version", &[], &[("host", &local)]).await.0, 200);
    // this computer's own names
    for name in super::auth::own_host_names() {
        let own = format!("{name}:{}", t.port);
        assert_eq!(t.post_with("app/version", &[], &[("host", &own)]).await.0, 200, "{name}");
    }
    // the localhost bypass stays strict: a LAN-style name is not this computer
    let lan = format!("printer.lan:{}", t.port);
    assert_eq!(t.post_with("app/version", &[], &[("host", &lan)]).await.0, 403);
    // a page on evil.example whose name now points at 127.0.0.1 (DNS rebinding)
    let rebound = format!("evil.example:{}", t.port);
    assert_eq!(t.post_with("app/version", &[], &[("host", &rebound)]).await.0, 403);
    // a real sign-in still works under any listed name, as in qBittorrent
    let (status, _, headers) = t
        .post_with(
            "auth/login",
            &[("username", "admin"), ("password", PASS)],
            &[("host", &rebound)],
        )
        .await;
    assert_eq!(status, 200);
    let cookie = headers["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
    let signed_in = [("host", rebound.as_str()), ("cookie", cookie.as_str())];
    assert_eq!(t.post_with("app/version", &[], &signed_in).await.0, 200);
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
async fn the_dyndns_password_is_write_only_and_encrypted() {
    let mut t = start(|_| {}).await;
    t.login().await;
    let secret = "dyn-secret-7731";
    let (status, body) = t
        .post(
            "app/setPreferences",
            &[("json", &format!(r#"{{"dyndns_username": "me", "dyndns_password": "{secret}"}}"#))],
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let p = t.json("app/preferences").await;
    assert_eq!(p["dyndns_username"], "me");
    assert_eq!(p["dyndns_password"], "");
    let file = std::fs::read_to_string(t.dir.path().join("data").join("webui.json")).unwrap();
    assert!(!file.contains(secret));
    let s = t.state.webui.settings.lock().clone();
    assert_eq!(s.dyndns_password_plain().unwrap(), secret);
    // sending the blank value back (as clients do) keeps it
    let (status, _) = t
        .post("app/setPreferences", &[("json", r#"{"dyndns_password": ""}"#)])
        .await;
    assert_eq!(status, 200);
    let s = t.state.webui.settings.lock().clone();
    assert_eq!(s.dyndns_password_plain().unwrap(), secret);
    // an older file with the password in plain text is encrypted when it is read
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("webui.json"),
        format!(r#"{{"settings": {{"dyndns_password": "{secret}"}}}}"#),
    )
    .unwrap();
    let web = super::WebUi::load(dir.path());
    assert_eq!(web.settings.lock().dyndns_password_plain().unwrap(), secret);
    let file = std::fs::read_to_string(dir.path().join("webui.json")).unwrap();
    assert!(!file.contains(secret), "{file}");
}

#[tokio::test(flavor = "multi_thread")]
async fn no_body_is_read_before_signing_in() {
    let t = start(|_| {}).await;
    // a large body to a call that needs a session: refused without reading it
    let big = vec![b'a'; 2 * 1024 * 1024];
    let r = t
        .http
        .post(format!("{}/api/v2/torrents/add", t.base))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(big.clone())
        .send()
        .await;
    if let Ok(r) = r {
        assert_eq!(r.status().as_u16(), 403);
    }
    // the sign-in itself takes only a small body
    let r = t
        .http
        .post(format!("{}/api/v2/auth/login", t.base))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(big)
        .send()
        .await;
    if let Ok(r) = r {
        assert_eq!(r.status().as_u16(), 413);
    }
    // and a normal sign-in still works
    let (status, body) = t
        .post("auth/login", &[("username", "admin"), ("password", PASS)])
        .await;
    assert_eq!((status, body.as_str()), (200, "Ok."));
}

#[tokio::test(flavor = "multi_thread")]
async fn add_list_filter_sync_and_change_torrents() {
    let mut t = start(|_| {}).await;
    t.login().await;
    // maindata starts with a full update
    let first = t.json("sync/maindata?rid=0").await;
    assert_eq!(first["full_update"], true);
    assert_eq!(first["rid"], 1);
    assert!(first["torrents"].as_object().unwrap().is_empty());
    assert!(first["server_state"]["dl_info_speed"].is_number());

    let save = t.dir.path().join("downloads").display().to_string();
    let (a, hash_a) = make_torrent(
        "alpha.bin",
        &[1u8; 40_000],
        "http://tracker.example/announce",
    );
    let (b, hash_b) = make_torrent(
        "beta.bin",
        &[2u8; 20_000],
        "http://tracker.example/announce",
    );
    assert_eq!(
        t.post(
            "torrents/createCategory",
            &[("category", "films"), ("savePath", "")]
        )
        .await
        .0,
        200
    );
    let (status, body) = t
        .add_files(
            &[("a.torrent", a)],
            &[("savepath", &save), ("category", "films"), ("tags", "x,y")],
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let added: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(added["success_count"], 1);
    assert_eq!(added["added_torrent_ids"][0], hash_a);
    let (status, body) = t
        .add_files(
            &[("b.torrent", b)],
            &[("savepath", &save), ("stopped", "true")],
        )
        .await;
    assert_eq!(status, 200, "{body}");
    // a broken file is refused as qBittorrent does
    assert_eq!(
        t.add_files(&[("bad.torrent", b"not a torrent".to_vec())], &[])
            .await
            .0,
        415
    );

    // delta: only what changed since rid 1
    let second = t.json("sync/maindata?rid=1").await;
    assert!(second.get("full_update").is_none());
    assert_eq!(second["rid"], 2);
    let torrents = second["torrents"].as_object().unwrap();
    assert!(torrents.contains_key(&hash_a) && torrents.contains_key(&hash_b));
    assert_eq!(second["categories"]["films"]["name"], "films");
    let third = t.json("sync/maindata?rid=2").await;
    assert!(third.get("categories").is_none(), "{third}");
    assert!(third.get("torrents_removed").is_none());
    // an unknown rid gets everything again
    let again = t.json("sync/maindata?rid=77").await;
    assert_eq!(again["full_update"], true);

    // the list and its filters
    let all = t.json("torrents/info").await;
    assert_eq!(all.as_array().unwrap().len(), 2);
    let a_row = all
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["hash"] == hash_a)
        .unwrap();
    assert_eq!(a_row["name"], "alpha.bin");
    assert_eq!(a_row["category"], "films");
    assert_eq!(a_row["tags"], "x, y");
    assert_eq!(a_row["total_size"], 40_000);
    assert_eq!(a_row["save_path"], save);
    let stopped = t.json("torrents/info?filter=stopped").await;
    assert_eq!(stopped.as_array().unwrap().len(), 1);
    assert_eq!(stopped[0]["hash"], hash_b);
    assert_eq!(stopped[0]["state"], "stoppedDL");
    let running = t.json("torrents/info?filter=running").await;
    assert_eq!(running.as_array().unwrap().len(), 1);
    assert_eq!(running[0]["hash"], hash_a);
    assert_eq!(
        t.json("torrents/info?category=films")
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        t.json("torrents/info?category=")
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(t.json("torrents/info?tag=y").await[0]["hash"], hash_a);
    let sorted = t.json("torrents/info?sort=name&reverse=true").await;
    assert_eq!(sorted[0]["name"], "beta.bin");
    let page = t.json("torrents/info?sort=name&limit=1&offset=1").await;
    assert_eq!(page.as_array().unwrap().len(), 1);
    assert_eq!(page[0]["name"], "beta.bin");
    let by_hash = t.json(&format!("torrents/info?hashes={hash_b}")).await;
    assert_eq!(by_hash.as_array().unwrap().len(), 1);

    // setters, each through the engine
    assert_eq!(
        t.post("torrents/rename", &[("hash", &hash_a), ("name", "Alpha")])
            .await
            .0,
        200
    );
    assert_eq!(
        t.post(
            "torrents/setCategory",
            &[("hashes", &hash_b), ("category", "nope")]
        )
        .await
        .0,
        409
    );
    assert_eq!(
        t.post(
            "torrents/setCategory",
            &[("hashes", &hash_b), ("category", "films")]
        )
        .await
        .0,
        200
    );
    assert_eq!(
        t.post("torrents/removeTags", &[("hashes", &hash_a), ("tags", "x")])
            .await
            .0,
        200
    );
    assert_eq!(
        t.post(
            "torrents/setDownloadLimit",
            &[("hashes", &hash_a), ("limit", "102400")]
        )
        .await
        .0,
        200
    );
    assert_eq!(
        t.post("torrents/toggleSequentialDownload", &[("hashes", &hash_a)])
            .await
            .0,
        200
    );
    assert_eq!(
        t.post(
            "torrents/setShareLimits",
            &[
                ("hashes", &hash_a),
                ("ratioLimit", "1.5"),
                ("seedingTimeLimit", "-1"),
                ("inactiveSeedingTimeLimit", "-2"),
                ("shareLimitAction", "Stop"),
            ]
        )
        .await
        .0,
        200
    );
    let a = t.json(&format!("torrents/info?hashes={hash_a}")).await;
    let a = &a[0];
    assert_eq!(a["name"], "Alpha");
    assert_eq!(a["tags"], "y");
    assert_eq!(a["dl_limit"], 102_400);
    assert_eq!(a["seq_dl"], true);
    assert_eq!(a["ratio_limit"], 1.5);
    assert_eq!(a["seeding_time_limit"], -1);
    assert_eq!(a["inactive_seeding_time_limit"], -2);
    assert_eq!(a["share_limit_action"], "Stop");
    assert_eq!(
        t.json(&format!("torrents/info?hashes={hash_b}")).await[0]["category"],
        "films"
    );
    // details
    let props = t.json(&format!("torrents/properties?hash={hash_a}")).await;
    assert_eq!(props["pieces_num"], 3);
    assert_eq!(props["piece_size"], 16384);
    let files = t.json(&format!("torrents/files?hash={hash_a}")).await;
    assert_eq!(files[0]["name"], "alpha.bin");
    assert_eq!(files[0]["piece_range"], serde_json::json!([0, 2]));
    let hashes = t.json(&format!("torrents/pieceHashes?hash={hash_a}")).await;
    assert_eq!(hashes.as_array().unwrap().len(), 3);
    let trackers = t.json(&format!("torrents/trackers?hash={hash_a}")).await;
    assert_eq!(trackers[3]["url"], "http://tracker.example/announce");
    assert_eq!(t.get("torrents/properties?hash=00").await.0, 404);
    let tags = t.json("torrents/tags").await;
    assert!(tags.as_array().unwrap().contains(&serde_json::json!("x")));
    // preferences come from the real settings; unknown keys are fine
    let prefs = t.json("app/preferences").await;
    assert_eq!(prefs["web_ui_port"], t.port);
    assert!(prefs.get("web_ui_password").is_none());
    assert_eq!(
        t.post(
            "app/setPreferences",
            &[(
                "json",
                r#"{"max_active_downloads": 7, "no_such_key": 1, "dl_limit": 2048000}"#
            )]
        )
        .await
        .0,
        200
    );
    let s = t.state.engine.snapshot().settings.clone();
    assert_eq!(s.max_active_downloads, 7);
    assert_eq!(s.download_limit_kib, Some(2000));
    assert_eq!(t.get("transfer/downloadLimit").await.1, "2048000");

    // removed torrents show up as removed in the next delta
    let before = t.json("sync/maindata?rid=0").await["rid"].as_u64().unwrap();
    assert_eq!(
        t.post(
            "torrents/delete",
            &[("hashes", &hash_b), ("deleteFiles", "false")]
        )
        .await
        .0,
        200
    );
    let delta = t.json(&format!("sync/maindata?rid={before}")).await;
    assert_eq!(delta["torrents_removed"], serde_json::json!([hash_b]));
}

#[tokio::test(flavor = "multi_thread")]
async fn air_refusals_keep_their_status_and_words() {
    let mut t = start(|_| {}).await;
    t.login().await;
    let content = vec![7u8; 30_000];
    let folder = t.dir.path().join("mine");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("own.bin"), &content).unwrap();
    let (torrent, hash) = make_torrent("own.bin", &content, "http://tracker.example/announce");
    let file = t.dir.path().join("own.torrent");
    std::fs::write(&file, torrent).unwrap();
    t.state.engine.add(&file, &folder).await.unwrap();
    let list = t.json("torrents/info").await;
    assert_eq!(list[0]["hash"], hash);
    assert_eq!(list[0]["bolttorrent_kind"], "air");
    // Air never deletes, renames or moves the owner's files
    let (status, body) = t
        .post(
            "torrents/delete",
            &[("hashes", &hash), ("deleteFiles", "true")],
        )
        .await;
    assert_eq!(status, 409);
    assert!(body.contains("Air"), "{body}");
    let (status, body) = t
        .post(
            "torrents/renameFile",
            &[
                ("hash", &hash),
                ("oldPath", "own.bin"),
                ("newPath", "other.bin"),
            ],
        )
        .await;
    assert_eq!(status, 409);
    assert!(body.contains("Air"), "{body}");
    assert!(folder.join("own.bin").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn search_over_torznab_and_plugins() {
    let mut t = start(|_| {}).await;
    t.login().await;
    // nothing to search with yet
    assert_eq!(t.json("search/plugins").await, serde_json::json!([]));
    let (status, body) = t.post("search/start", &[("pattern", "ubuntu")]).await;
    assert_eq!(status, 409, "{body}");
    // one Torznab indexer on this computer
    let answer = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:torznab="http://torznab.com/schemas/2015/feed"><channel>
<item><title>Ubuntu ISO</title><link>http://127.0.0.1/dl/1</link><size>100</size>
<torznab:attr name="seeders" value="7"/><torznab:attr name="peers" value="9"/></item>
<item><title>Ubuntu server</title><link>http://127.0.0.1/dl/2</link>
<torznab:attr name="magneturl" value="magnet:?xt=urn:btih:ee"/>
<torznab:attr name="seeders" value="50"/></item>
</channel></rss>"#;
    let base = crate::testserver::serve(move |_| crate::testserver::Reply::ok(answer)).await;
    t.state
        .indexers
        .set(vec![crate::search::Indexer {
            name: "local".into(),
            url: format!("{base}/api"),
            api_key: "k".into(),
            enabled: true,
        }])
        .unwrap();
    let plugins = t.json("search/plugins").await;
    assert_eq!(plugins[0]["name"], "torznab:local");
    assert_eq!(plugins[0]["enabled"], true);
    assert_eq!(plugins[0]["supportedCategories"][0]["id"], "all");
    // a plugin that isn't installed is refused
    let (status, _) = t
        .post("search/start", &[("pattern", "ubuntu"), ("plugins", "nope")])
        .await;
    assert_eq!(status, 409);
    let (status, body) = t
        .post(
            "search/start",
            &[
                ("pattern", "ubuntu"),
                ("plugins", "torznab:local"),
                ("category", "all"),
            ],
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let id = serde_json::from_str::<Value>(&body).unwrap()["id"]
        .as_u64()
        .unwrap();
    let mut results = Value::Null;
    for _ in 0..100 {
        results = t.json(&format!("search/results?id={id}")).await;
        if results["status"] == "Stopped" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(results["status"], "Stopped");
    assert_eq!(results["total"], 2, "{results}");
    let names: Vec<&str> = results["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["fileName"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"Ubuntu ISO") && names.contains(&"Ubuntu server"));
    assert_eq!(results["results"][0]["engineName"], "local");
    let one = t.json(&format!("search/results?id={id}&limit=1&offset=1")).await;
    assert_eq!(one["results"].as_array().unwrap().len(), 1);
    let status_list = t.json("search/status").await;
    assert_eq!(status_list[0]["id"], id);
    assert_eq!(status_list[0]["total"], 2);
    assert_eq!(status_list[0]["plugins"], "torznab:local");
    // indexers are set in Settings, not through the plugin endpoints
    let (status, _) = t
        .post(
            "search/enablePlugin",
            &[("names", "torznab:local"), ("enable", "false")],
        )
        .await;
    assert_eq!(status, 409);
    let (status, _) = t.post("search/delete", &[("id", &id.to_string())]).await;
    assert_eq!(status, 200);
    let (status, _) = t.get(&format!("search/results?id={id}")).await;
    assert_eq!(status, 404);
}

/// The Python plugins through `search/*` (skipped with a note when this computer has no
/// Python, like the plugins' own tests).
#[tokio::test(flavor = "multi_thread")]
async fn search_plugins_install_search_and_uninstall() {
    if !matches!(
        crate::plugins::python::detect(""),
        crate::plugins::python::Detected::Ok(_)
    ) {
        eprintln!("No usable Python on this computer: the plugin search is skipped");
        return;
    }
    let mut t = start(|_| {}).await;
    t.login().await;
    let file = t.dir.path().join("webfake.py");
    std::fs::write(
        &file,
        r#"#VERSION: 1.0
from novaprinter import prettyPrinter

class webfake(object):
    url = 'https://fake.example'
    name = 'Web Fake'
    supported_categories = {'all': '', 'movies': '6'}

    def search(self, what, cat='all'):
        prettyPrinter({'link': 'magnet:?xt=urn:btih:aa', 'name': 'found ' + what, 'size': '1 GB',
                       'seeds': 5, 'leech': 1, 'engine_url': self.url,
                       'desc_link': self.url + '/x'})
"#,
    )
    .unwrap();
    let (status, body) = t
        .post(
            "search/installPlugin",
            &[("sources", &file.display().to_string())],
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let plugins = t.json("search/plugins").await;
    assert_eq!(plugins[0]["name"], "webfake");
    assert_eq!(plugins[0]["fullName"], "Web Fake");
    assert_eq!(plugins[0]["version"], "1.0");
    assert_eq!(plugins[0]["supportedCategories"][1]["id"], "movies");
    let (status, body) = t
        .post(
            "search/start",
            &[("pattern", "sintel"), ("plugins", "enabled"), ("category", "movies")],
        )
        .await;
    assert_eq!(status, 200, "{body}");
    let id = serde_json::from_str::<Value>(&body).unwrap()["id"]
        .as_u64()
        .unwrap();
    let mut results = Value::Null;
    for _ in 0..600 {
        results = t.json(&format!("search/results?id={id}")).await;
        if results["status"] == "Stopped" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(results["total"], 1, "{results}");
    let r = &results["results"][0];
    assert_eq!(r["fileName"], "found sintel");
    assert_eq!(r["engineName"], "Web Fake");
    assert_eq!(r["siteUrl"], "https://fake.example");
    assert_eq!(r["nbSeeders"], 5);
    // switched off, then removed
    let (status, _) = t
        .post(
            "search/enablePlugin",
            &[("names", "webfake"), ("enable", "false")],
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(t.json("search/plugins").await[0]["enabled"], false);
    let (status, _) = t
        .post("search/uninstallPlugin", &[("names", "webfake")])
        .await;
    assert_eq!(status, 200);
    assert_eq!(t.json("search/plugins").await, serde_json::json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn rss_folders_feeds_and_rules() {
    let mut t = start(|_| {}).await;
    t.login().await;
    let ok = |r: (u16, String)| assert_eq!(r.0, 200, "{}", r.1);
    ok(t.post("rss/addFolder", &[("path", "TV")]).await);
    ok(t.post("rss/addFolder", &[("path", "TV\\Shows")]).await);
    ok(t.post(
        "rss/addFeed",
        &[("url", "https://feeds.example/a.xml"), ("path", "TV\\Shows\\Alpha")],
    )
    .await);
    ok(t.post("rss/addFeed", &[("url", "https://feeds.example/b.xml"), ("path", "Beta")])
        .await);
    // a feed in a folder that isn't there
    let (status, _) = t
        .post(
            "rss/addFeed",
            &[("url", "https://feeds.example/c.xml"), ("path", "Nope\\Gamma")],
        )
        .await;
    assert_eq!(status, 409);
    let items = t.json("rss/items").await;
    assert_eq!(items["TV"]["Shows"]["Alpha"]["url"], "https://feeds.example/a.xml");
    assert_eq!(items["Beta"]["url"], "https://feeds.example/b.xml");
    let alpha_uid = items["TV"]["Shows"]["Alpha"]["uid"].as_str().unwrap().to_owned();
    // rename and move a feed, rename a folder
    ok(t.post(
        "rss/moveItem",
        &[("itemPath", "Beta"), ("destPath", "TV\\Bravo")],
    )
    .await);
    ok(t.post(
        "rss/moveItem",
        &[("itemPath", "TV\\Shows"), ("destPath", "TV\\Series")],
    )
    .await);
    let items = t.json("rss/items?withData=true").await;
    assert_eq!(items["TV"]["Bravo"]["url"], "https://feeds.example/b.xml");
    assert_eq!(items["TV"]["Series"]["Alpha"]["articles"], serde_json::json!([]));
    ok(t.post("rss/markAsRead", &[("itemPath", "TV")]).await);
    // a rule with qBittorrent 5's fields, kept through the round trip
    let def = serde_json::json!({
        "enabled": true,
        "mustContain": "alpha",
        "mustNotContain": "cam|ts",
        "useRegex": false,
        "episodeFilter": "1x2;8-15;",
        "smartFilter": true,
        "ignoreDays": 3,
        "affectedFeeds": ["https://feeds.example/a.xml"],
        "torrentParams": {
            "category": "",
            "tags": ["tv", "hd"],
            "content_layout": "Subfolder",
            "stopped": true,
        },
    });
    ok(t.post(
        "rss/setRule",
        &[("ruleName", "Alpha rule"), ("ruleDef", &def.to_string())],
    )
    .await);
    let rules = t.json("rss/rules").await;
    let r = &rules["Alpha rule"];
    assert_eq!(r["episodeFilter"], "1x2;8-15;", "{rules}");
    assert_eq!(r["smartFilter"], true);
    assert_eq!(r["ignoreDays"], 3);
    assert_eq!(r["mustNotContain"], "cam|ts");
    assert_eq!(r["affectedFeeds"], serde_json::json!(["https://feeds.example/a.xml"]));
    assert_eq!(r["torrentParams"]["tags"], serde_json::json!(["tv", "hd"]));
    assert_eq!(r["torrentParams"]["content_layout"], "Subfolder");
    // a new address for the feed keeps the rule pointing at it
    ok(t.post(
        "rss/setFeedURL",
        &[("path", "TV\\Series\\Alpha"), ("url", "https://feeds.example/a2.xml")],
    )
    .await);
    let items = t.json("rss/items").await;
    assert_eq!(items["TV"]["Series"]["Alpha"]["url"], "https://feeds.example/a2.xml");
    assert_ne!(items["TV"]["Series"]["Alpha"]["uid"], alpha_uid.as_str());
    let rules = t.json("rss/rules").await;
    assert_eq!(
        rules["Alpha rule"]["affectedFeeds"],
        serde_json::json!(["https://feeds.example/a2.xml"])
    );
    let (status, _) = t
        .post(
            "rss/setFeedRefreshInterval",
            &[("path", "TV\\Bravo"), ("refreshInterval", "600")],
        )
        .await;
    assert_eq!(status, 409);
    // a folder goes with what is in it
    ok(t.post("rss/removeItem", &[("path", "TV")]).await);
    assert_eq!(t.json("rss/items").await, serde_json::json!({}));
}

#[tokio::test(flavor = "multi_thread")]
async fn mail_and_rss_preferences() {
    let mut t = start(|_| {}).await;
    t.login().await;
    let prefs = serde_json::json!({
        "mail_notification_enabled": true,
        "mail_notification_sender": "bolttorrent@example.org",
        "mail_notification_email": "me@example.org",
        "mail_notification_smtp": "127.0.0.1:1",
        "mail_notification_ssl_enabled": false,
        "mail_notification_auth_enabled": false,
        "autorun_on_torrent_added_enabled": true,
        "autorun_on_torrent_added_program": "notepad.exe \"%F\"",
        "rss_processing_enabled": false,
        "rss_max_articles_per_feed": 120,
        "rss_download_repack_proper_episodes": false,
        "rss_smart_episode_filters": "s(\\d+)e(\\d+)\n(\\d+)x(\\d+)",
    });
    let (status, body) = t
        .post("app/setPreferences", &[("json", &prefs.to_string())])
        .await;
    assert_eq!(status, 200, "{body}");
    let p = t.json("app/preferences").await;
    assert_eq!(p["mail_notification_enabled"], true);
    assert_eq!(p["mail_notification_email"], "me@example.org");
    assert_eq!(p["mail_notification_smtp"], "127.0.0.1:1");
    assert_eq!(p["mail_notification_password"], "");
    assert_eq!(p["autorun_on_torrent_added_enabled"], true);
    assert_eq!(p["autorun_on_torrent_added_program"], "notepad.exe \"%F\"");
    assert_eq!(p["rss_processing_enabled"], false);
    assert_eq!(p["rss_max_articles_per_feed"], 120);
    assert_eq!(p["rss_download_repack_proper_episodes"], false);
    assert_eq!(
        p["rss_smart_episode_filters"],
        "s(\\d+)e(\\d+)\n(\\d+)x(\\d+)"
    );
    // nothing listens on port 1: the test message fails with the mailer's words
    let (status, body) = t.post("app/sendTestEmail", &[]).await;
    assert_eq!(status, 409, "{body}");
    assert!(!body.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn creator_makes_hybrid_and_v2_and_the_session_pauses() {
    let mut t = start(|_| {}).await;
    t.login().await;
    let folder = t.dir.path().join("made");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.bin"), vec![5u8; 50_000]).unwrap();
    std::fs::write(folder.join(".hidden"), b"x").unwrap();
    let make = |format: &'static str| {
        let folder = folder.display().to_string();
        (format, folder)
    };
    for (format, folder) in [make("v2"), make("hybrid")] {
        let (status, body) = t
            .post(
                "torrentcreator/addTask",
                &[
                    ("sourcePath", &folder),
                    ("format", format),
                    ("trackers", "http://a.example/announce||http://b.example/announce"),
                    ("urlSeeds", "http://ws.example/files/"),
                    ("source", "TRACKERX"),
                    ("private", "true"),
                ],
            )
            .await;
        assert_eq!(status, 200, "{body}");
        let id = serde_json::from_str::<Value>(&body).unwrap()["taskID"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut st = Value::Null;
        for _ in 0..200 {
            st = t.json(&format!("torrentcreator/status?taskID={id}")).await;
            if st[0]["status"] == "Finished" || st[0]["status"] == "Failed" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(st[0]["status"], "Finished", "{st}");
        assert_eq!(st[0]["format"], format);
        assert_eq!(st[0]["source"], "TRACKERX");
        assert_eq!(st[0]["urlSeeds"], serde_json::json!(["http://ws.example/files/"]));
        assert_eq!(st[0]["ignoreDotfiles"], true);
        let r = t
            .http
            .get(format!("{}/api/v2/torrentcreator/torrentFile?taskID={id}", t.base))
            .headers(t.headers(&[]))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status().as_u16(), 200);
        let bytes = r.bytes().await.unwrap();
        let root = super::bencode::parse(&bytes).unwrap();
        let info = root.get("info").unwrap();
        assert!(matches!(info.get("meta version"), Some(B::Int(2))));
        assert_eq!(info.get("pieces").is_some(), format == "hybrid");
        assert!(matches!(info.get("source"), Some(B::Bytes(s)) if s == b"TRACKERX"));
        assert!(matches!(info.get("private"), Some(B::Int(1))));
        assert!(root.get("url-list").is_some());
        // two tiers
        assert!(matches!(root.get("announce-list"), Some(B::List(l)) if l.len() == 2));
    }
    // the Web UI never adds to Air: seeding the new torrent is refused, nothing is made
    let src = folder.display().to_string();
    let (status, body) = t
        .post("torrentcreator/addTask", &[("sourcePath", &src), ("startSeeding", "true")])
        .await;
    assert_eq!(status, 409, "{body}");
    assert!(body.contains("Air"), "{body}");
    assert!(t.state.engine.snapshot().torrents.is_empty());
    // an existing file is never overwritten
    let taken = t.dir.path().join("taken.torrent");
    std::fs::write(&taken, b"keep me").unwrap();
    let taken_s = taken.display().to_string();
    let (status, body) = t
        .post(
            "torrentcreator/addTask",
            &[("sourcePath", &src), ("torrentFilePath", &taken_s)],
        )
        .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(std::fs::read(&taken).unwrap(), b"keep me");
    let (status, _) = t
        .post(
            "torrentcreator/addTask",
            &[("sourcePath", &src), ("torrentFilePath", "relative.torrent")],
        )
        .await;
    assert_eq!(status, 400);
    // a new name is written
    let fresh = t.dir.path().join("out").join("fresh.torrent");
    let fresh_s = fresh.display().to_string();
    let (status, body) = t
        .post(
            "torrentcreator/addTask",
            &[("sourcePath", &src), ("torrentFilePath", &fresh_s)],
        )
        .await;
    assert_eq!(status, 200, "{body}");
    for _ in 0..200 {
        if std::fs::metadata(&fresh).is_ok_and(|m| m.len() > 0) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(super::bencode::parse(&std::fs::read(&fresh).unwrap()).is_some());
    // the whole session, as qBittorrent 5.3
    let (status, _) = t.post("transfer/pauseSession", &[]).await;
    assert_eq!(status, 204);
    let main = t.json("sync/maindata?rid=0").await;
    assert!(main["server_state"]["session_state"].is_boolean());
    let (status, _) = t.post("transfer/resumeSession", &[]).await;
    assert_eq!(status, 204);
    let (status, _) = t.get("transfer/pauseSession").await;
    assert_eq!(status, 405);
}

#[tokio::test(flavor = "multi_thread")]
async fn web_seeds_and_availability() {
    let mut t = start(|_| {}).await;
    t.login().await;
    let (torrent, hash) = make_torrent(
        "ws.bin",
        &[3u8; 40_000],
        "http://tracker.example/announce",
    );
    let save = t.dir.path().join("downloads").display().to_string();
    let (status, body) = t
        .add_files(&[("ws.torrent", torrent)], &[("savepath", &save), ("stopped", "true")])
        .await;
    assert_eq!(status, 200, "{body}");
    let seeds = |v: Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s["url"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(seeds(t.json(&format!("torrents/webseeds?hash={hash}")).await).is_empty());
    let (status, body) = t
        .post(
            "torrents/addWebSeeds",
            &[
                ("hash", &hash),
                ("urls", "http://ws.example/a/|http://ws.example/b/"),
            ],
        )
        .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        seeds(t.json(&format!("torrents/webseeds?hash={hash}")).await),
        ["http://ws.example/a/", "http://ws.example/b/"]
    );
    let (status, _) = t
        .post(
            "torrents/editWebSeed",
            &[
                ("hash", &hash),
                ("origUrl", "http://ws.example/a/"),
                ("newUrl", "https://ws.example/c/"),
            ],
        )
        .await;
    assert_eq!(status, 200);
    let (status, _) = t
        .post(
            "torrents/removeWebSeeds",
            &[("hash", &hash), ("urls", "http://ws.example/b/")],
        )
        .await;
    assert_eq!(status, 200);
    assert_eq!(
        seeds(t.json(&format!("torrents/webseeds?hash={hash}")).await),
        ["https://ws.example/c/"]
    );
    // a bad address is 400, a missing one 409, as in qBittorrent
    let (status, _) = t
        .post(
            "torrents/addWebSeeds",
            &[("hash", &hash), ("urls", "ftp://ws.example/")],
        )
        .await;
    assert_eq!(status, 400);
    let (status, _) = t
        .post(
            "torrents/editWebSeed",
            &[
                ("hash", &hash),
                ("origUrl", "http://nowhere/"),
                ("newUrl", "http://ws.example/d/"),
            ],
        )
        .await;
    assert_eq!(status, 409);
    // a stopped torrent has no availability: -1, as qBittorrent shows it
    let info = t.json(&format!("torrents/info?hashes={hash}")).await;
    assert_eq!(info[0]["availability"], -1.0);
    let files = t.json(&format!("torrents/files?hash={hash}")).await;
    assert_eq!(files[0]["availability"], -1.0);
    // peers come with qBittorrent's fields even when there are none
    let peers = t.json(&format!("sync/torrentPeers?hash={hash}&rid=0")).await;
    assert_eq!(peers["show_flags"], true);
}

/// Not a test: keeps a Web UI with two downloads on 127.0.0.1:18080 for a look in a browser
/// (`cargo test -p bolttorrent-services --lib keep_running -- --ignored`).
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn keep_running_for_a_manual_look() {
    let port = 18080;
    let mut t = start(|s| s.port = port).await;
    t.login().await;
    let save = t.dir.path().join("downloads").display().to_string();
    let (a, _) = make_torrent("Debian netinst.iso", &[1u8; 70_000], "http://tracker.example/announce");
    let (b, _) = make_torrent("Пример фильма.mkv", &[2u8; 20_000], "udp://tracker.example:1337/announce");
    t.post("torrents/createCategory", &[("category", "films"), ("savePath", "")])
        .await;
    t.add_files(&[("a.torrent", a)], &[("savepath", &save), ("tags", "linux")])
        .await;
    t.add_files(
        &[("b.torrent", b)],
        &[("savepath", &save), ("category", "films"), ("stopped", "true")],
    )
    .await;
    eprintln!("Web UI on http://127.0.0.1:{port}/ (admin / {PASS})");
    tokio::time::sleep(Duration::from_secs(20 * 60)).await;
}
