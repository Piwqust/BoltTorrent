//! `direct/*`: files from http(s) links (issue #226). BoltTorrent's own calls, in a group of their own: Sonarr,
//! Radarr, VueTorrent and the like take every row of `torrents/info` and `sync/maindata` for a torrent, and there are
//! none of these there (`Engine::torrents_snapshot`).
//!
//! Of a link only the host is told, as in the window: the rest can hold a key. Everything but the list is a POST, a
//! look at a link too: it makes this computer ask an address, and the address has no place in a log of requests.
//!
//! A link may be a request copied in a browser with "Copy as cURL", with somebody's sign-in in it. That goes to the
//! engine and nowhere else: no answer and no error has a word of it.

use serde_json::{Value, json};

use bolttorrent_core::{DirectRow, Fits, SeedState, SignedLink, TorrentRow, copied_request, status::sanitize};

use super::{
    api::{ApiError, ApiResult, Ctx, bad, not_found},
    api_torrents::add_link,
    form::pipe_list,
    http::Reply,
    qb,
};
use crate::state::AppState;

pub async fn call(ctx: &mut Ctx<'_>, name: &str) -> ApiResult {
    let engine = ctx.state.engine.clone();
    match name {
        "list" => Ok(Reply::json(&list(ctx.state))),
        "add" => {
            let link = link(ctx)?;
            let id = add_link(ctx, link).await?;
            // What the link gives shows only when it is asked: a .torrent and a magnet link are torrents.
            let is_file = all(ctx.state).iter().any(|t| t.info_hash == id);
            Ok(Reply::json(&json!({ "id": id, "torrent": !is_file })))
        }
        "pause" | "resume" => {
            let (ids, all) = ids(ctx)?;
            let paused = name == "pause";
            if ids.is_empty() {
                return Ok(Reply::ok());
            }
            Ctx::accepted(all, engine.set_paused_many(ids, paused)).await
        }
        "remove" => {
            let (ids, all) = ids(ctx)?;
            let files = ctx.p.bool("deleteFiles").unwrap_or(false);
            // Nobody may be at this computer to answer a question of Windows.
            Ctx::answer(all, engine.remove_many(ids, files, false).await?)
        }
        "checkLink" => {
            let look = engine.look_at_new_link(&one(ctx)?, link(ctx)?).await?;
            Ok(Reply::json(&json!({
                "host": look.host,
                "size": look.total,
                "had": look.had,
                "here": look.here,
                "fits": word(look.fits),
                "goes_on": look.fits.goes_on(),
                "sure": look.fits.is_sure(),
            })))
        }
        "useLink" => {
            let over = ctx.p.bool("startOver").unwrap_or(false);
            let seen = match ctx.p.text("seen") {
                // Nobody looked: it goes on only when nothing speaks against it.
                None => Fits::Same,
                Some(w) => FITS.into_iter().find(|f| word(*f) == w).ok_or_else(|| bad("\"seen\" is the word \"fits\" had"))?,
            };
            engine.use_new_link(&one(ctx)?, link(ctx)?, seen, over).await?;
            Ok(Reply::ok())
        }
        _ => Err(not_found("Endpoint does not exist")),
    }
}

/// The link sent as `link`, or the one in a copied request.
fn link(ctx: &Ctx) -> Result<SignedLink, ApiError> {
    let text = ctx.need("link")?.trim();
    if let Some(read) = copied_request(text) {
        return read.map_err(|e| bad(e.to_string()));
    }
    let is_web = ["http://", "https://"].iter().any(|s| text.get(..s.len()).is_some_and(|t| t.eq_ignore_ascii_case(s)));
    if !is_web || text.contains(char::is_whitespace) {
        return Err(bad("\"link\" must be one link that starts with http:// or https://"));
    }
    Ok(text.into())
}

const FITS: [Fits; 7] =
    [Fits::Fresh, Fits::Same, Fits::Unknown, Fits::OtherDate, Fits::OtherVersion, Fits::OtherSize, Fits::OnlyWhole];

fn word(fits: Fits) -> &'static str {
    match fits {
        Fits::Fresh => "fresh",
        Fits::Same => "same",
        Fits::Unknown => "unknown",
        Fits::OtherDate => "other_date",
        Fits::OtherVersion => "other_version",
        Fits::OtherSize => "other_size",
        Fits::OnlyWhole => "only_whole",
    }
}

/// The rows that are no torrents.
fn all(state: &AppState) -> Vec<TorrentRow> {
    state.engine.snapshot().torrents.iter().filter(|t| t.direct.is_some()).cloned().collect()
}

/// `ids`: `a|b|c` or `all`. A torrent among them is left out: these calls are not for it.
fn ids(ctx: &Ctx) -> Result<(Vec<String>, bool), ApiError> {
    let raw = ctx.need("ids")?.trim().to_ascii_lowercase();
    let wanted = pipe_list(&raw);
    let is_all = raw == "all";
    let ids = all(ctx.state).into_iter().map(|t| t.info_hash.clone()).filter(|id| is_all || wanted.iter().any(|w| w == id));
    Ok((ids.collect(), is_all))
}

fn one(ctx: &Ctx) -> Result<String, ApiError> {
    let id = ctx.need("id")?.trim().to_ascii_lowercase();
    match all(ctx.state).iter().any(|t| t.info_hash == id) {
        true => Ok(id),
        false => Err(not_found("There is no such download")),
    }
}

fn list(state: &AppState) -> Value {
    all(state).iter().filter_map(|t| Some(told(t, t.direct.as_ref()?))).collect()
}

fn told(t: &TorrentRow, d: &DirectRow) -> Value {
    let size = d.size_known.then_some(t.total_bytes);
    let state = match t.state {
        SeedState::Done => "done",
        SeedState::Error => "error",
        SeedState::Paused => "paused",
        SeedState::Queued => "queued",
        SeedState::WaitingNetwork => "waiting_network",
        _ if d.retry.is_some() => "retrying",
        _ => "downloading",
    };
    let retry = d.retry.as_ref().map(|r| json!({ "in": r.in_secs, "tries": r.tries, "reason": sanitize(&r.why) }));
    json!({
        "id": t.info_hash,
        "name": t.name,
        "host": d.host,
        "folder": t.folder.display().to_string(),
        "category": t.category,
        "tags": t.tags,
        "state": state,
        "stop_reason": qb::stop_reason(t),
        "error": t.error.as_deref().map(sanitize),
        "retry": retry,
        "size": size,
        "downloaded": t.progress_bytes,
        "progress": if t.finished { Some(1.) } else { size.filter(|s| *s > 0).map(|s| t.progress_bytes as f64 / s as f64) },
        "speed": t.down_speed_bps,
        "eta": t.eta_secs,
        "connections": d.connections,
        "resumes": d.resumes,
        "needs_sign_in": d.needs_sign_in,
        "added_on": t.added_unix,
        "completion_on": t.finished_unix,
    })
}
