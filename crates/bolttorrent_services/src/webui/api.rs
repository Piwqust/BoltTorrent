//! WebAPI v2: dispatch, `auth/*`, `sync/*`, `transfer/*` and `log/*`. The other groups live in
//! `api_app`, `api_torrents` and `api_extra`.

use std::{collections::HashSet, future::Future, sync::Arc};

use hyper::{Method, StatusCode, header};
use serde_json::{Map, Value, json};

use bolttorrent_core::{SpeedMode, TorrentRow};

use super::{
    api_app, api_extra, api_torrents, auth,
    form::{Params, pipe_list},
    http::{Caller, Conn, Reply},
    qb,
    settings::WebUiSettings,
};
use crate::state::AppState;

/// An error reply: qBittorrent's status code and a short text.
#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);

pub type ApiResult = Result<Reply, ApiError>;

pub fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

pub fn not_found(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::NOT_FOUND, msg.into())
}

pub fn conflict(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::CONFLICT, msg.into())
}

/// The engine refused (Air's rules, a missing file...): 409 with its own words.
impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        conflict(bolttorrent_core::status::sanitize(&format!("{e:#}")))
    }
}

/// One call's context.
pub struct Ctx<'a> {
    pub state: &'a Arc<AppState>,
    pub settings: &'a WebUiSettings,
    pub caller: &'a Caller,
    pub conn: &'a Conn,
    pub p: Params,
}

impl Ctx<'_> {
    pub fn services(&self) -> crate::Services {
        crate::Services {
            state: self.state.clone(),
        }
    }

    /// A required parameter.
    pub fn need(&self, key: &str) -> Result<&str, ApiError> {
        self.p
            .get(key)
            .ok_or_else(|| bad(format!("Missing required parameter: '{key}'")))
    }

    /// The torrent named by `hash` (or `id` in 5.x calls), or 404.
    pub fn torrent(&self) -> Result<TorrentRow, ApiError> {
        let hash = self
            .p
            .text("hash")
            .or_else(|| self.p.text("id"))
            .ok_or_else(|| bad("Missing required parameter: 'hash'"))?
            .to_ascii_lowercase();
        self.state
            .engine
            .snapshot()
            .torrents
            .iter()
            .find(|t| t.info_hash.eq_ignore_ascii_case(&hash))
            .cloned()
            .ok_or_else(|| not_found("Torrent hash was not found"))
    }

    /// `hashes` (or `hash`, or `ids`): `a|b|c` or `all`. Unknown ones are left out.
    pub fn hashes(&self) -> Result<(Vec<String>, bool), ApiError> {
        let raw = self
            .p
            .get("hashes")
            .or_else(|| self.p.get("hash"))
            .or_else(|| self.p.get("ids"))
            .ok_or_else(|| bad("Missing required parameter: 'hashes'"))?;
        let snap = self.state.engine.snapshot();
        if raw.trim().eq_ignore_ascii_case("all") || raw.trim() == "*" {
            return Ok((
                snap.torrents.iter().map(|t| t.info_hash.clone()).collect(),
                true,
            ));
        }
        let wanted: HashSet<String> = pipe_list(raw)
            .into_iter()
            .map(|h| h.to_ascii_lowercase())
            .collect();
        Ok((
            snap.torrents
                .iter()
                .filter(|t| wanted.contains(&t.info_hash.to_ascii_lowercase()))
                .map(|t| t.info_hash.clone())
                .collect(),
            false,
        ))
    }

    /// Runs `f` for each torrent of `hashes`. With `all`, a torrent that refuses is skipped;
    /// with named torrents the first refusal is the answer (409 with the engine's words).
    pub async fn each<F, Fut>(&self, f: F) -> ApiResult
    where
        F: Fn(String) -> Fut,
        Fut: Future<Output = anyhow::Result<()>>,
    {
        let (hashes, all) = self.hashes()?;
        let mut first_err = None;
        for h in hashes {
            if let Err(e) = f(h).await
                && first_err.is_none()
            {
                first_err = Some(e);
            }
        }
        match first_err {
            Some(e) if !all => Err(e.into()),
            _ => Ok(Reply::ok()),
        }
    }
}

/// Calls that change something accept only POST (qBittorrent answers 405 otherwise).
const POST_ONLY: &[&str] = &[
    "auth/login",
    "auth/logout",
    "app/shutdown",
    "app/setPreferences",
    "app/setCookies",
    "app/sendTestEmail",
    "transfer/toggleSpeedLimitsMode",
    "transfer/setDownloadLimit",
    "transfer/setUploadLimit",
    "transfer/setSpeedLimits",
    "transfer/banPeers",
    "transfer/pauseSession",
    "transfer/resumeSession",
    "torrents/stop",
    "torrents/start",
    "torrents/pause",
    "torrents/resume",
    "torrents/delete",
    "torrents/recheck",
    "torrents/reannounce",
    "torrents/add",
    "torrents/addTrackers",
    "torrents/editTracker",
    "torrents/removeTrackers",
    "torrents/addPeers",
    "torrents/increasePrio",
    "torrents/decreasePrio",
    "torrents/topPrio",
    "torrents/bottomPrio",
    "torrents/filePrio",
    "torrents/setDownloadLimit",
    "torrents/setShareLimits",
    "torrents/setUploadLimit",
    "torrents/setLocation",
    "torrents/setSavePath",
    "torrents/setDownloadPath",
    "torrents/rename",
    "torrents/setCategory",
    "torrents/createCategory",
    "torrents/editCategory",
    "torrents/removeCategories",
    "torrents/addTags",
    "torrents/removeTags",
    "torrents/setTags",
    "torrents/createTags",
    "torrents/deleteTags",
    "torrents/setAutoManagement",
    "torrents/toggleSequentialDownload",
    "torrents/toggleFirstLastPiecePrio",
    "torrents/setForceStart",
    "torrents/setSuperSeeding",
    "torrents/renameFile",
    "torrents/renameFolder",
    "torrents/setComment",
    "torrents/addWebSeeds",
    "torrents/editWebSeed",
    "torrents/removeWebSeeds",
    "rss/addFolder",
    "rss/addFeed",
    "rss/removeItem",
    "rss/moveItem",
    "rss/markAsRead",
    "rss/refreshItem",
    "rss/setRule",
    "rss/renameRule",
    "rss/removeRule",
    "rss/cloneRule",
    "rss/setFeedURL",
    "rss/setFeedRefreshInterval",
    "search/start",
    "search/stop",
    "search/delete",
    "search/installPlugin",
    "search/uninstallPlugin",
    "search/enablePlugin",
    "search/updatePlugins",
    "search/downloadTorrent",
    "torrentcreator/addTask",
    "torrentcreator/deleteTask",
    "transfer/setSpeedLimitsMode",
    "torrents/setSequentialDownload",
    "torrents/setFirstLastPiecePrio",
];

/// A call that changes something: on the list, or named like a setter (so a call added later
/// cannot be reached by GET by mistake, from an `<img src>` on another site for example).
fn post_only(rest: &str) -> bool {
    const VERBS: &[&str] = &[
        "set", "add", "remove", "delete", "create", "edit", "rename", "toggle", "ban",
        "install", "uninstall", "enable", "update", "mark", "refresh", "move", "clone",
        "increase", "decrease", "pause", "resume", "shutdown", "send",
    ];
    if POST_ONLY.contains(&rest) {
        return true;
    }
    let name = rest.rsplit('/').next().unwrap_or(rest);
    VERBS.iter().any(|v| {
        name.strip_prefix(v)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with(|c: char| c.is_ascii_uppercase()))
    })
}

pub async fn dispatch(
    conn: &Conn,
    settings: &WebUiSettings,
    caller: &Caller,
    method: &Method,
    rest: &str,
    params: Params,
) -> Reply {
    let rest = rest.trim_end_matches('/');
    let Some((group, name)) = rest.split_once('/') else {
        return Reply::text(StatusCode::NOT_FOUND, "Endpoint does not exist");
    };
    if *method != Method::GET && *method != Method::POST {
        return Reply::text(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed");
    }
    if *method != Method::POST && post_only(rest) {
        return Reply::text(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed");
    }
    let open = group == "auth" && name == "login";
    if !open && caller.session.is_none() {
        return Reply::text(StatusCode::FORBIDDEN, "Forbidden");
    }
    let mut ctx = Ctx {
        state: &conn.state,
        settings,
        caller,
        conn,
        p: params,
    };
    let result = match group {
        "auth" => auth_call(&mut ctx, name).await,
        "app" => api_app::call(&mut ctx, name).await,
        "torrents" => api_torrents::call(&mut ctx, name).await,
        "sync" => sync_call(&ctx, name),
        "transfer" => transfer_call(&ctx, name).await,
        "log" => log_call(&ctx, name),
        "rss" | "search" | "torrentcreator" => api_extra::call(&mut ctx, group, name).await,
        _ => Err(not_found("Endpoint does not exist")),
    };
    match result {
        Ok(r) => r,
        Err(ApiError(status, msg)) => Reply::text(status, msg),
    }
}

// ---- auth -------------------------------------------------------------------------------------

fn session_cookie(sid: &str, ctx: &Ctx) -> String {
    let secure = if ctx.conn.https && ctx.settings.secure_cookie {
        "; Secure"
    } else {
        ""
    };
    format!(
        "{}={sid}; HttpOnly; SameSite=Strict; path=/{secure}",
        auth::COOKIE
    )
}

async fn auth_call(ctx: &mut Ctx<'_>, name: &str) -> ApiResult {
    let web = &ctx.state.webui;
    match name {
        "login" => {
            let user = ctx.p.get("username").unwrap_or("").to_owned();
            let pass = ctx.p.get("password").unwrap_or("").to_owned();
            if auth::bypassed(ctx.caller.ip, ctx.settings) {
                if matches!(ctx.caller.session, Some(auth::SessionKey::Client(_))) {
                    // let in without a password: whatever it sent is never checked or counted
                    return Ok(Reply::text(StatusCode::OK, "Ok."));
                }
                if user.is_empty() && pass.is_empty() {
                    // a bypassed address whose Host did not pass the bypass check, with no
                    // credentials (a *arr app left them empty): no session, nothing counted
                    tracing::warn!(
                        "Web UI: {} signed in without credentials, but its Host header keeps it from the bypass",
                        ctx.caller.ip
                    );
                    return Ok(Reply::text(StatusCode::OK, "Ok."));
                }
            }
            match web
                .auth
                .login(ctx.caller.ip, ctx.settings, &user, &pass)
                .await
            {
                Ok(sid) => {
                    let mut r = Reply::text(StatusCode::OK, "Ok.");
                    r.headers
                        .push((header::SET_COOKIE, session_cookie(&sid, ctx)));
                    Ok(r)
                }
                Err(auth::LoginError::Banned) => Err(ApiError(
                    StatusCode::FORBIDDEN,
                    "Your IP address has been banned after too many failed authentication attempts."
                        .into(),
                )),
                Err(auth::LoginError::Wrong) => {
                    tracing::warn!("Web UI: failed sign-in from {}", ctx.caller.ip);
                    Err(ApiError(StatusCode::UNAUTHORIZED, "Fails.".into()))
                }
            }
        }
        "logout" => {
            if let Some(auth::SessionKey::Sid(sid)) = &ctx.caller.session {
                web.auth.logout(sid);
            }
            let mut r = Reply::ok();
            r.headers.push((
                header::SET_COOKIE,
                format!(
                    "{}=; Max-Age=0; HttpOnly; SameSite=Strict; path=/",
                    auth::COOKIE
                ),
            ));
            Ok(r)
        }
        _ => Err(not_found("Endpoint does not exist")),
    }
}

// ---- sync -------------------------------------------------------------------------------------

/// The categories as qBittorrent lists them.
pub fn categories_json(state: &AppState) -> Map<String, Value> {
    state
        .engine
        .snapshot()
        .settings
        .categories
        .iter()
        .map(|c| {
            (
                c.name.clone(),
                json!({
                    "name": c.name,
                    "savePath": c.folder.as_ref().map(|f| f.display().to_string()).unwrap_or_default(),
                    "downloadPath": Value::Null,
                }),
            )
        })
        .collect()
}

/// Every tag: those created through the WebAPI and those in use.
pub fn all_tags(state: &AppState) -> Vec<String> {
    let mut tags = state.webui.tags.lock().clone();
    for t in &state.engine.snapshot().torrents {
        for tag in &t.tags {
            if !tags.iter().any(|x| x == tag) {
                tags.push(tag.clone());
            }
        }
    }
    tags.sort_by_key(|t| t.to_lowercase());
    tags
}

/// (upload, download) limits in effect, bytes per second; 0 = none.
pub fn global_limits(state: &AppState) -> (u64, u64, bool) {
    let snap = state.engine.snapshot();
    let s = &snap.settings;
    let quiet = s.speed_mode == SpeedMode::Quiet;
    let up_kib = if quiet {
        Some(match s.alt.up_kib {
            Some(k) => k,
            None => {
                let q = state.engine.config().quiet_upload_kib;
                s.upload_limit_kib
                    .filter(|&k| k > 0)
                    .map_or(q, |f| f.min(q))
            }
        })
    } else {
        s.upload_limit_kib
    };
    let down_kib = match (quiet, s.alt.down_kib) {
        (true, Some(k)) => Some(k),
        _ => s.download_limit_kib,
    };
    let b = |k: Option<u32>| k.filter(|&k| k > 0).map_or(0, |k| u64::from(k) * 1024);
    (b(up_kib), b(down_kib), quiet)
}

/// The status bar data (`transfer/info`, `server_state`).
pub fn server_state(state: &AppState) -> Map<String, Value> {
    let snap = state.engine.snapshot();
    let stats = state.engine.session_stats();
    let (up_limit, down_limit, quiet) = global_limits(state);
    let (days, archive) = state.engine.daily();
    let (mut all_up, mut all_down) = (archive.up, archive.down);
    for (_, d) in &days {
        all_up = all_up.saturating_add(d.up);
        all_down = all_down.saturating_add(d.down);
    }
    let ratio = if all_down == 0 {
        0.0
    } else {
        all_up as f64 / all_down as f64
    };
    let dir = state.settings.lock().download_dir.clone();
    let free = crate::sys::free_space(std::path::Path::new(&dir)).unwrap_or(0);
    let connection = if !snap.intake_link.is_up() && !snap.link.is_up() {
        "disconnected"
    } else if stats.incoming > 0 {
        "connected"
    } else {
        "firewalled"
    };
    let external = state
        .engine
        .net_extras()
        .status
        .natpmp_external_ip
        .unwrap_or_default();
    let v = json!({
        "alltime_dl": all_down,
        "alltime_ul": all_up,
        "average_time_queue": 0,
        "connection_status": connection,
        "dht_nodes": stats.dht.map_or(0, |d| d.nodes),
        "dl_info_data": stats.downloaded_bytes,
        "dl_info_speed": snap.total_down_speed_bps,
        "dl_rate_limit": down_limit,
        "free_space_on_disk": free,
        "global_ratio": format!("{ratio:.2}"),
        "last_external_address_v4": external,
        "last_external_address_v6": "",
        "queued_io_jobs": 0,
        "queueing": true,
        "read_cache_hits": "0",
        "read_cache_overload": "0",
        "refresh_interval": 1500,
        "total_buffers_size": 0,
        "total_peer_connections": stats.peers_live,
        "total_queued_size": 0,
        "total_wasted_session": 0,
        "up_info_data": stats.uploaded_bytes,
        "up_info_speed": snap.total_up_speed_bps,
        "up_rate_limit": up_limit,
        "use_alt_speed_limits": quiet,
        // qBittorrent 5.3: true while the session is paused
        "session_state": state.engine.session_paused(None),
        "write_cache_overload": "0",
    });
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// Every torrent as qBittorrent shows it, by hash; also updates `last_activity`.
pub fn torrents_map(state: &AppState) -> Map<String, Value> {
    let snap = state.engine.snapshot();
    let now = qb::unix_now();
    let ranks = qb::queue_ranks(&snap.torrents);
    let mut activity = state.webui.activity.lock();
    activity.retain(|h, _| snap.torrents.iter().any(|t| &t.info_hash == h));
    let mut out = Map::new();
    for t in &snap.torrents {
        let last = activity.entry(t.info_hash.clone()).or_insert(t.added_unix);
        if t.up_speed_bps > 0 || t.down_speed_bps > 0 {
            *last = now;
        }
        let info = qb::static_info(state, &t.info_hash);
        let prio = ranks.get(&t.info_hash).copied().unwrap_or(0);
        out.insert(
            t.info_hash.clone(),
            Value::Object(qb::torrent_json(t, &info, prio, *last, now)),
        );
    }
    out
}

/// Tracker URL → hashes of the torrents that use it (`maindata.trackers`).
fn trackers_map(state: &AppState) -> Map<String, Value> {
    let mut out: Map<String, Value> = Map::new();
    for t in &state.engine.snapshot().torrents {
        for url in qb::static_info(state, &t.info_hash).trackers {
            let entry = out.entry(url).or_insert_with(|| json!([]));
            if let Value::Array(a) = entry {
                a.push(json!(t.info_hash));
            }
        }
    }
    out
}

fn main_data(state: &AppState) -> Value {
    json!({
        "torrents": torrents_map(state),
        "categories": categories_json(state),
        "tags": all_tags(state),
        "server_state": server_state(state),
        "trackers": trackers_map(state),
    })
}

/// The fields of `new` that differ from `old`.
fn changed_fields(old: &Map<String, Value>, new: &Map<String, Value>) -> Map<String, Value> {
    new.iter()
        .filter(|(k, v)| old.get(*k) != Some(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// An object of objects (torrents, categories, peers): new or changed entries (each with
/// only its changed fields when `partial`), and the keys that went away.
fn diff_objects(
    old: Option<&Value>,
    new: Option<&Value>,
    partial: bool,
) -> (Map<String, Value>, Vec<Value>) {
    let empty = Map::new();
    let old = old.and_then(Value::as_object).unwrap_or(&empty);
    let new = new.and_then(Value::as_object).unwrap_or(&empty);
    let mut changed = Map::new();
    for (k, v) in new {
        match (old.get(k), v) {
            (Some(Value::Object(o)), Value::Object(n)) if partial => {
                let c = changed_fields(o, n);
                if !c.is_empty() {
                    changed.insert(k.clone(), Value::Object(c));
                }
            }
            (Some(o), n) if o == n => {}
            _ => {
                changed.insert(k.clone(), v.clone());
            }
        }
    }
    let removed = old
        .keys()
        .filter(|k| !new.contains_key(*k))
        .map(|k| json!(k))
        .collect();
    (changed, removed)
}

fn diff_lists(old: Option<&Value>, new: Option<&Value>) -> (Vec<Value>, Vec<Value>) {
    let empty = Vec::new();
    let old = old.and_then(Value::as_array).unwrap_or(&empty);
    let new = new.and_then(Value::as_array).unwrap_or(&empty);
    (
        new.iter().filter(|v| !old.contains(v)).cloned().collect(),
        old.iter().filter(|v| !new.contains(v)).cloned().collect(),
    )
}

/// `sync/maindata` between two states.
pub fn main_delta(old: &Value, new: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let (torrents, removed) = diff_objects(old.get("torrents"), new.get("torrents"), true);
    if !torrents.is_empty() {
        out.insert("torrents".into(), Value::Object(torrents));
    }
    if !removed.is_empty() {
        out.insert("torrents_removed".into(), Value::Array(removed));
    }
    let (cats, cats_removed) = diff_objects(old.get("categories"), new.get("categories"), false);
    if !cats.is_empty() {
        out.insert("categories".into(), Value::Object(cats));
    }
    if !cats_removed.is_empty() {
        out.insert("categories_removed".into(), Value::Array(cats_removed));
    }
    let (tags, tags_removed) = diff_lists(old.get("tags"), new.get("tags"));
    if !tags.is_empty() {
        out.insert("tags".into(), Value::Array(tags));
    }
    if !tags_removed.is_empty() {
        out.insert("tags_removed".into(), Value::Array(tags_removed));
    }
    let (trackers, trackers_removed) =
        diff_objects(old.get("trackers"), new.get("trackers"), false);
    if !trackers.is_empty() {
        out.insert("trackers".into(), Value::Object(trackers));
    }
    if !trackers_removed.is_empty() {
        out.insert("trackers_removed".into(), Value::Array(trackers_removed));
    }
    if let (Some(Value::Object(o)), Some(Value::Object(n))) =
        (old.get("server_state"), new.get("server_state"))
    {
        let c = changed_fields(o, n);
        if !c.is_empty() {
            out.insert("server_state".into(), Value::Object(c));
        }
    }
    out
}

/// Answers a sync call from the session's memory: the full data when the client's `rid` is
/// not the last one sent to it, else only what changed.
fn sync_reply(
    ctx: &Ctx,
    key: &str,
    data: Value,
    delta: impl FnOnce(&Value, &Value) -> Map<String, Value>,
) -> Reply {
    let rid = ctx.p.i64("rid").unwrap_or(0);
    let who = ctx.caller.session.as_ref();
    let out = ctx.state.webui.auth.with_memory(who, key, |mem| {
        let full = rid <= 0 || rid as u64 != mem.rid || mem.data.is_null();
        let mut out = if full {
            match data.clone() {
                Value::Object(m) => m,
                _ => Map::new(),
            }
        } else {
            delta(&mem.data, &data)
        };
        mem.rid = mem.rid.wrapping_add(1).max(1);
        mem.data = data;
        out.insert("rid".into(), json!(mem.rid));
        if full {
            out.insert("full_update".into(), json!(true));
        }
        out
    });
    Reply::json(&Value::Object(out))
}

/// qBittorrent's words for each peer flag (`flags_desc`).
fn flag_desc(flag: &str) -> Option<&'static str> {
    Some(match flag {
        "D" => "D = Currently downloading (interested and not choked)",
        "d" => "d = Our client is interested, but peer is choking",
        "U" => "U = Currently uploading (interested and not choked)",
        "u" => "u = Peer is interested, but we are choking",
        "K" => "K = Peer is unchoking us, but we're not interested",
        "?" => "? = We unchoked peer, but peer is not interested",
        "I" => "I = Incoming connection",
        "E" => "E = Encrypted traffic",
        "H" => "H = Peer from DHT",
        "X" => "X = Peer from PEX",
        "L" => "L = Peer from LSD",
        "P" => "P = μTP",
        _ => return None,
    })
}

fn peers_data(state: &Arc<AppState>, t: &TorrentRow) -> Value {
    let mut peers = Map::new();
    // With the country and host name when Settings ask for them, as the window shows them.
    let services = crate::Services {
        state: state.clone(),
    };
    for p in services.peers(&t.info_hash).unwrap_or_default() {
        if p.state != "live" {
            continue;
        }
        let (ip, port) = match p.addr.parse::<std::net::SocketAddr>() {
            Ok(a) => (a.ip().to_string(), a.port()),
            Err(_) => (p.addr.clone(), 0),
        };
        let desc: Vec<&str> = p.flags.split_whitespace().filter_map(flag_desc).collect();
        let code = p.country.clone().unwrap_or_default();
        peers.insert(
            p.addr.clone(),
            json!({
                "client": p.client.clone().unwrap_or_default(),
                "connection": if p.conn_kind.as_deref() == Some("utp") { "μTP" } else { "BT" },
                // BoltTorrent knows the code only; the code stands in for the name.
                "country": code.to_ascii_uppercase(),
                "country_code": code.to_ascii_lowercase(),
                "dl_speed": p.down_bps,
                "downloaded": p.downloaded_bytes,
                "files": p.files.join("\n"),
                "flags": p.flags,
                "flags_desc": desc.join("\n"),
                "host_name": p.host.clone().unwrap_or_default(),
                "ip": ip,
                "port": port,
                "peer_id_client": "",
                "progress": p.progress.unwrap_or(0.0),
                "relevance": p.relevance.unwrap_or(0.0),
                "contribution": p.contribution,
                "up_speed": p.up_bps,
                "uploaded": p.uploaded_bytes,
            }),
        );
    }
    json!({ "peers": peers, "show_flags": true })
}

fn peers_delta(old: &Value, new: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let (peers, removed) = diff_objects(old.get("peers"), new.get("peers"), true);
    if !peers.is_empty() {
        out.insert("peers".into(), Value::Object(peers));
    }
    if !removed.is_empty() {
        out.insert("peers_removed".into(), Value::Array(removed));
    }
    out.insert("show_flags".into(), json!(true));
    out
}

fn sync_call(ctx: &Ctx, name: &str) -> ApiResult {
    match name {
        "maindata" => Ok(sync_reply(ctx, "main", main_data(ctx.state), main_delta)),
        "torrentPeers" => {
            let t = ctx.torrent()?;
            let key = format!("peers:{}", t.info_hash);
            Ok(sync_reply(
                ctx,
                &key,
                peers_data(ctx.state, &t),
                peers_delta,
            ))
        }
        _ => Err(not_found("Endpoint does not exist")),
    }
}

// ---- transfer ---------------------------------------------------------------------------------

/// bytes/s → KiB/s for the engine; 0 or less = none.
pub fn to_kib(bytes: i64) -> Option<u32> {
    (bytes > 0).then(|| u32::try_from(((bytes as u64) / 1024).max(1)).unwrap_or(u32::MAX))
}

async fn transfer_call(ctx: &Ctx<'_>, name: &str) -> ApiResult {
    let engine = &ctx.state.engine;
    let snap = engine.snapshot();
    let s = &snap.settings;
    let quiet = s.speed_mode == SpeedMode::Quiet;
    match name {
        "info" => {
            let all = server_state(ctx.state);
            let keep = [
                "dl_info_speed",
                "dl_info_data",
                "up_info_speed",
                "up_info_data",
                "dl_rate_limit",
                "up_rate_limit",
                "dht_nodes",
                "connection_status",
                "last_external_address_v4",
                "last_external_address_v6",
            ];
            let out: Map<String, Value> = all
                .into_iter()
                .filter(|(k, _)| keep.contains(&k.as_str()))
                .collect();
            Ok(Reply::json(&out))
        }
        "speedLimitsMode" => Ok(Reply::text(StatusCode::OK, if quiet { "1" } else { "0" })),
        "toggleSpeedLimitsMode" => {
            engine
                .set_speed_mode(if quiet {
                    SpeedMode::Full
                } else {
                    SpeedMode::Quiet
                })
                .await?;
            Ok(Reply::ok())
        }
        "setSpeedLimitsMode" => {
            let on = ctx
                .p
                .bool("mode")
                .ok_or_else(|| bad("Missing required parameter: 'mode'"))?;
            engine
                .set_speed_mode(if on {
                    SpeedMode::Quiet
                } else {
                    SpeedMode::Full
                })
                .await?;
            Ok(Reply::ok())
        }
        "downloadLimit" => Ok(Reply::text(
            StatusCode::OK,
            global_limits(ctx.state).1.to_string(),
        )),
        "uploadLimit" => Ok(Reply::text(
            StatusCode::OK,
            global_limits(ctx.state).0.to_string(),
        )),
        "setDownloadLimit" | "setUploadLimit" => {
            let limit = ctx
                .p
                .i64("limit")
                .ok_or_else(|| bad("Missing required parameter: 'limit'"))?;
            let down = name == "setDownloadLimit";
            if quiet {
                let (mut up, mut dn) = (s.alt.up_kib, s.alt.down_kib);
                if down {
                    dn = to_kib(limit);
                } else {
                    up = to_kib(limit);
                }
                engine.set_alt_limits(up, dn).await?;
            } else {
                let (mut up, mut dn) = (s.upload_limit_kib, s.download_limit_kib);
                if down {
                    dn = to_kib(limit);
                } else {
                    up = to_kib(limit);
                }
                engine.set_limits(up, dn).await?;
            }
            Ok(Reply::ok())
        }
        "getSpeedLimits" => {
            let b = |k: Option<u32>| k.map_or(0, |k| u64::from(k) * 1024);
            Ok(Reply::json(&json!({
                "up_limit": b(s.upload_limit_kib),
                "dl_limit": b(s.download_limit_kib),
                "alt_up_limit": b(s.alt.up_kib),
                "alt_dl_limit": b(s.alt.down_kib),
            })))
        }
        "setSpeedLimits" => {
            let pick = |key: &str, cur: Option<u32>| match ctx.p.i64(key) {
                Some(v) => to_kib(v),
                None => cur,
            };
            let up = pick("up_limit", s.upload_limit_kib);
            let dn = pick("dl_limit", s.download_limit_kib);
            let alt_up = pick("alt_up_limit", s.alt.up_kib);
            let alt_dn = pick("alt_dl_limit", s.alt.down_kib);
            engine.set_limits(up, dn).await?;
            engine.set_alt_limits(alt_up, alt_dn).await?;
            Ok(Reply::ok())
        }
        "banPeers" => {
            let peers = pipe_list(ctx.need("peers")?);
            for p in peers {
                engine.ban_peer(&p).await?;
            }
            Ok(Reply::ok())
        }
        // qBittorrent 5.3: the whole session (Air and Intake); resuming starts exactly what the
        // pause stopped. 204 whether anything changed or not, as in qBittorrent.
        "pauseSession" | "resumeSession" => {
            ctx.services()
                .pause_session(None, name == "pauseSession")
                .await?;
            Ok(Reply::new(StatusCode::NO_CONTENT, "text/plain", ""))
        }
        _ => Err(not_found("Endpoint does not exist")),
    }
}

// ---- log --------------------------------------------------------------------------------------

fn log_call(ctx: &Ctx, name: &str) -> ApiResult {
    let last = ctx.p.i64("last_known_id").unwrap_or(-1);
    match name {
        "main" => {
            let on = |k: &str| ctx.p.bool(k).unwrap_or(true);
            let (normal, info, warning, critical) =
                (on("normal"), on("info"), on("warning"), on("critical"));
            let out: Vec<Value> = ctx
                .state
                .logging
                .buffer
                .numbered()
                .into_iter()
                .filter(|(id, _)| *id as i64 > last)
                .filter_map(|(id, l)| {
                    let kind = match l.level {
                        "ERROR" | "error" => 8,
                        "WARN" | "warn" => 4,
                        "INFO" | "info" => 1,
                        _ => 2,
                    };
                    let shown = match kind {
                        8 => critical,
                        4 => warning,
                        1 => normal,
                        _ => info,
                    };
                    shown.then(|| {
                        json!({
                            "id": id,
                            "message": l.text,
                            "timestamp": l.at_ms / 1000,
                            "type": kind,
                        })
                    })
                })
                .collect();
            Ok(Reply::json(&out))
        }
        // BoltTorrent keeps no list of blocked peers by connection
        "peers" => Ok(Reply::json(&json!([]))),
        _ => Err(not_found("Endpoint does not exist")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maindata_delta_sends_only_changes() {
        let old = json!({
            "torrents": {"a": {"name": "A", "progress": 0.5}, "b": {"name": "B"}},
            "categories": {"x": {"name": "x", "savePath": ""}},
            "tags": ["t1"],
            "server_state": {"dl_info_speed": 1, "up_info_speed": 2},
            "trackers": {},
        });
        let new = json!({
            "torrents": {"a": {"name": "A", "progress": 0.75}, "c": {"name": "C"}},
            "categories": {"x": {"name": "x", "savePath": ""}, "y": {"name": "y", "savePath": "D:\\y"}},
            "tags": ["t2"],
            "server_state": {"dl_info_speed": 1, "up_info_speed": 3},
            "trackers": {},
        });
        let d = main_delta(&old, &new);
        assert_eq!(d["torrents"]["a"], json!({"progress": 0.75}));
        assert_eq!(d["torrents"]["c"], json!({"name": "C"}));
        assert_eq!(d["torrents_removed"], json!(["b"]));
        assert_eq!(
            d["categories"],
            json!({"y": {"name": "y", "savePath": "D:\\y"}})
        );
        assert!(d.get("categories_removed").is_none());
        assert_eq!(d["tags"], json!(["t2"]));
        assert_eq!(d["tags_removed"], json!(["t1"]));
        assert_eq!(d["server_state"], json!({"up_info_speed": 3}));
        assert!(d.get("trackers").is_none());
        assert!(main_delta(&new, &new).is_empty());
    }

    #[test]
    fn limits_in_kib() {
        assert_eq!(to_kib(0), None);
        assert_eq!(to_kib(-1), None);
        assert_eq!(to_kib(100), Some(1));
        assert_eq!(to_kib(1_048_576), Some(1024));
    }
}
