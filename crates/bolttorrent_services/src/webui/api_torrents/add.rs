//! `torrents/add`: files, links and magnets with the options sent beside them.

use super::*;

/// What `torrents/add` asks besides the sources.
#[derive(Clone)]
struct AddParams {
    folder: PathBuf,
    category: Option<String>,
    tags: Vec<String>,
    paused: bool,
    skip_check: bool,
    layout: Option<ContentLayout>,
    rename: Option<String>,
    up: Option<u32>,
    down: Option<u32>,
    share: Option<SeedLimits>,
    auto_tmm: Option<bool>,
    sequential: Option<bool>,
    first_last: Option<bool>,
    top: Option<bool>,
    stop_condition: Option<StopCondition>,
    forced: bool,
    /// A link that gives a file and no torrent is a direct download (issue #226). Only when it was asked for: to
    /// Sonarr and the like such a link is one that failed.
    takes_files: bool,
}

fn layout_from(ctx: &Ctx) -> Option<ContentLayout> {
    if let Some(l) = ctx.p.text("contentLayout") {
        return match l {
            "Subfolder" | "Create subfolder" => Some(ContentLayout::Subfolder),
            "NoSubfolder" | "Don't create subfolder" => Some(ContentLayout::NoSubfolder),
            _ => Some(ContentLayout::Original),
        };
    }
    match ctx.p.bool("root_folder") {
        Some(true) => Some(ContentLayout::Subfolder),
        Some(false) => Some(ContentLayout::NoSubfolder),
        None => None,
    }
}

fn limit_choice_f(v: Option<f64>) -> LimitChoice<f32> {
    match v {
        None => LimitChoice::Global,
        Some(v) if v <= -2.0 => LimitChoice::Global,
        Some(v) if v < 0.0 => LimitChoice::Unlimited,
        Some(v) => LimitChoice::Own(v as f32),
    }
}

fn limit_choice_u(v: Option<i64>) -> LimitChoice<u32> {
    match v {
        None => LimitChoice::Global,
        Some(v) if v <= -2 => LimitChoice::Global,
        Some(v) if v < 0 => LimitChoice::Unlimited,
        Some(v) => LimitChoice::Own(u32::try_from(v).unwrap_or(u32::MAX)),
    }
}

pub(super) fn share_limits(ctx: &Ctx) -> Result<SeedLimits, ApiError> {
    let ratio = ctx.p.f64("ratioLimit");
    let time = ctx.p.i64("seedingTimeLimit");
    if ratio.is_none() && time.is_none() {
        return Err(bad("Missing required parameter: 'ratioLimit'"));
    }
    let action = match ctx.p.get("shareLimitAction") {
        None => None,
        Some(a) => qb::action_from(a).ok_or_else(|| bad("Invalid shareLimitAction"))?,
    };
    Ok(SeedLimits {
        ratio: limit_choice_f(ratio),
        seed_time_mins: limit_choice_u(time),
        inactive_mins: limit_choice_u(ctx.p.i64("inactiveSeedingTimeLimit")),
        action,
    })
}

/// Adds one source to Intake and applies the options the engine takes after adding.
async fn add_one(state: Arc<AppState>, source: Source, p: AddParams) -> anyhow::Result<String> {
    let settings = state.engine.torrents_snapshot().settings.clone();
    // A torrent in automatic mode goes to its category's folder by itself, a file is told to.
    let auto = p.auto_tmm.unwrap_or(settings.adding.auto_tmm);
    let folder = match &p.category {
        Some(c) if p.takes_files && auto => {
            category_folder(&settings.categories, c, settings.adding.save_path.as_deref()).unwrap_or(p.folder)
        }
        _ => p.folder,
    };
    let request = AddRequest {
        source,
        kind: Kind::Intake,
        folder,
        only_files: None,
        start_paused: p.paused,
        ratio_limit: settings.default_ratio_limit,
        opts: AddOptions {
            layout: p.layout,
            auto_tmm: p.auto_tmm,
            category: p.category.clone(),
            stop_condition: p.stop_condition,
            add_to_top: p.top,
            sequential: p.sequential,
            first_last_pieces: p.first_last,
            skip_check: p.skip_check,
            ..AddOptions::default()
        },
    };
    let hash = match p.takes_files {
        true => state.engine.add_any(request).await?,
        false => state.engine.add_request(request).await?,
    };
    let is_file = |t: &&TorrentRow| t.info_hash == hash && t.direct.is_some();
    let file = state.engine.snapshot().torrents.iter().find(is_file).cloned();
    let (is_torrent, t) = match file {
        Some(file) => (false, file),
        None => (true, row(&state, &hash)?),
    };
    let mut tags = t.tags.clone();
    for g in &p.tags {
        if !tags.contains(g) {
            tags.push(g.clone());
        }
    }
    if p.rename.is_some() || tags != t.tags || p.category != t.category {
        state
            .engine
            .set_torrent_meta(
                &hash,
                p.rename.clone().or(t.display_name.clone()),
                p.category.clone().or(t.category.clone()),
                tags,
            )
            .await?;
    }
    if is_torrent && (p.up.is_some() || p.down.is_some()) {
        state
            .engine
            .set_torrent_limits(&hash, p.up, p.down, t.peer_limit)
            .await?;
    }
    if let Some(share) = p.share.filter(|_| is_torrent) {
        state.engine.set_share_limits(&hash, share).await?;
    }
    if p.forced {
        state.engine.set_forced(&hash, true).await?;
    }
    Ok(hash)
}

/// The options sent beside what is added.
async fn params(ctx: &Ctx<'_>) -> Result<AddParams, ApiError> {
    let p = &ctx.p;
    let category = match p.text("category") {
        Some(c) => Some(ensure_category(ctx.state, c).await?),
        None => None,
    };
    let save = p.text("savepath").or_else(|| p.text("savePath"));
    let folder = match save {
        Some(s) => {
            let f = PathBuf::from(s);
            if !f.is_absolute() {
                return Err(bad(FULL_PATH));
            }
            f
        }
        None => PathBuf::from(ctx.state.settings.lock().download_dir.clone()),
    };
    let share = if p.has("ratioLimit") || p.has("seedingTimeLimit") {
        Some(SeedLimits {
            ratio: limit_choice_f(p.f64("ratioLimit")),
            seed_time_mins: limit_choice_u(p.i64("seedingTimeLimit")),
            inactive_mins: limit_choice_u(p.i64("inactiveSeedingTimeLimit")),
            action: p
                .get("shareLimitAction")
                .and_then(qb::action_from)
                .flatten(),
        })
    } else {
        None
    };
    let settings = ctx.state.engine.torrents_snapshot().settings.clone();
    Ok(AddParams {
        folder,
        category,
        tags: tag_list(p.get("tags").unwrap_or("")),
        paused: p
            .bool("stopped")
            .or_else(|| p.bool("paused"))
            .unwrap_or(settings.adding.start_paused),
        skip_check: p
            .bool("skip_checking")
            .or_else(|| p.bool("seedMode"))
            .unwrap_or(false),
        layout: layout_from(ctx),
        rename: p.text("rename").map(str::to_owned),
        up: p.i64("upLimit").and_then(to_kib),
        down: p.i64("dlLimit").and_then(to_kib),
        share,
        // an explicit folder means manual mode, as in qBittorrent
        auto_tmm: p.bool("autoTMM").or(save.map(|_| false)),
        sequential: p.bool("sequentialDownload"),
        first_last: p.bool("firstLastPiecePrio"),
        top: p.bool("addToTopOfQueue"),
        stop_condition: match p.text("stopCondition") {
            Some("MetadataReceived") => Some(StopCondition::MetadataReceived),
            Some("FilesChecked") => Some(StopCondition::FilesChecked),
            Some("None") => Some(StopCondition::None),
            _ => None,
        },
        forced: p.bool("forced").unwrap_or(false),
        takes_files: p.bool("bolttorrent_files").unwrap_or(false),
    })
}

/// Adds one link with the options sent beside it, whatever it gives, and waits for that (`direct/add`).
pub(in crate::webui) async fn add_link(ctx: &Ctx<'_>, link: SignedLink) -> Result<String, ApiError> {
    let params = AddParams { takes_files: true, ..params(ctx).await? };
    remember_tags(ctx.state, &params.tags);
    Ok(add_one(ctx.state.clone(), Source::Signed(link), params).await?)
}

pub(super) async fn add(ctx: &mut Ctx<'_>) -> ApiResult {
    let p = &ctx.p;
    // Read line by line its sign-in would come back in the answer about what is no link.
    if copied_request(p.get("urls").unwrap_or("")).is_some() {
        return Err(bad("A request copied from a browser goes to direct/add, as \"link\""));
    }
    let urls: Vec<String> = p
        .get("urls")
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_owned)
        .collect();
    let uploads: Vec<Upload> = p.files.get("torrents").cloned().unwrap_or_default();
    if urls.is_empty() && uploads.is_empty() {
        return Err(bad("Missing required parameter: 'urls' or 'torrents'"));
    }
    let params = params(ctx).await?;
    remember_tags(ctx.state, &params.tags);

    let (mut success, mut failure, mut pending) = (0u32, 0u32, 0u32);
    let mut added = Vec::new();
    let mut last_error = None;
    // .torrent files are added at once
    let dir = ctx.state.engine.data_dir().join("webui-upload");
    for up in uploads {
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join(format!(
            "{}-{}.torrent",
            std::process::id(),
            super::super::auth::random_token()
        ));
        if let Err(e) = std::fs::write(&file, &up.data) {
            failure += 1;
            last_error = Some(format!("{e}"));
            continue;
        }
        let r = add_one(
            ctx.state.clone(),
            Source::File(file.clone()),
            params.clone(),
        )
        .await;
        let _ = std::fs::remove_file(&file);
        match r {
            Ok(h) => {
                success += 1;
                added.push(h);
            }
            Err(e) => {
                tracing::warn!("Web UI: could not add {}: {e:#}", up.filename);
                if format!("{e:#}").contains("Invalid .torrent") {
                    return Err(ApiError(
                        StatusCode::UNSUPPORTED_MEDIA_TYPE,
                        "Torrent file is not valid".into(),
                    ));
                }
                last_error = Some(format!("{e:#}"));
                failure += 1;
            }
        }
    }
    // links are fetched in the background (a magnet's file list can take minutes)
    for url in urls {
        let source = if url.starts_with("magnet:") {
            Source::Magnet(url.clone())
        } else if url.starts_with("http://") || url.starts_with("https://") {
            Source::Url(url.clone())
        } else if let Some(path) = url.strip_prefix("file:///") {
            Source::File(PathBuf::from(path))
        } else if url.len() == 40 && url.chars().all(|c| c.is_ascii_hexdigit()) {
            Source::Magnet(format!("magnet:?xt=urn:btih:{url}"))
        } else if PathBuf::from(&url).is_absolute() {
            Source::File(PathBuf::from(&url))
        } else {
            failure += 1;
            // Without the line itself: it may be a piece of a copied request, with somebody's sign-in.
            last_error = Some("Not a link BoltTorrent can add".to_owned());
            continue;
        };
        pending += 1;
        let (state, params) = (ctx.state.clone(), params.clone());
        ctx.state.rt.spawn(async move {
            if let Err(e) = add_one(state.clone(), source, params).await {
                crate::webui::failed::tell(&state, &url, &e);
            }
        });
    }
    let body = json!({
        "success_count": success,
        "pending_count": pending,
        "failure_count": failure,
        "added_torrent_ids": added,
    });
    if success == 0 && pending == 0 {
        return Err(conflict(
            last_error.unwrap_or_else(|| "No torrents were added".into()),
        ));
    }
    let mut r = Reply::json(&body);
    if pending > 0 {
        r.status = StatusCode::ACCEPTED;
    }
    Ok(r)
}
