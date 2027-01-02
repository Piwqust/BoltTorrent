//! BoltTorrent's own call for "Delete from disk" of chosen files (issue #34); qBittorrent has
//! none: its `torrents/filePrio` with priority 0 leaves the files where they are.
//!
//! `POST torrents/deleteFiles` with `hash` and `id` (`|` between them, as `filePrio` takes them):
//! the files leave the disk, for good or into the Recycle Bin as `torrents/delete` does it, they
//! are not downloaded any more, and the torrent seeds the rest; without a chosen file left it stays in the list and
//! stands (issue #201). The answer says how many went
//! (`deleted`), how many were not on the disk any more and are only noted as deleted (`were_gone`, issue #191),
//! and which stayed, with the reason (`kept`). Refused (409, and nothing is deleted):
//! a torrent of Air, a file another torrent has too, one a program has
//! open, one that is not the torrent's, and files that may only be away: with `mayBeAway=true` the client says that
//! they are gone (issue #216). In `torrents/files` such a file has `bolttorrent_deleted`;
//! `filePrio` with a priority above 0 downloads it again.

use serde_json::json;

use super::{
    api::{ApiResult, Ctx, bad, conflict},
    form::pipe_list,
    http::Reply,
};

pub async fn delete(ctx: &Ctx<'_>) -> ApiResult {
    let ids: Result<Vec<usize>, _> =
        pipe_list(ctx.need("id")?).iter().map(|i| i.parse::<usize>()).collect();
    let ids = ids.map_err(|_| bad("File IDs must be integers"))?;
    let t = ctx.torrent()?;
    let files = ctx.state.engine.files(&t.info_hash)?;
    if ids.is_empty() || ids.iter().any(|i| !files.iter().any(|f| f.index == *i)) {
        return Err(conflict("File IDs are not valid"));
    }
    // Nobody may be at this computer to answer a question of Windows.
    let may_be_away = ctx.p.bool("mayBeAway").unwrap_or(false);
    let done = ctx.state.engine.delete_files_or_note(&t.info_hash, ids, false, may_be_away).await?;
    Ok(Reply::json(&json!({ "deleted": done.deleted, "were_gone": done.were_gone, "kept": done.kept })))
}
