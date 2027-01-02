//! "Use a new link" (issue #226): a link that expired half way gets a fresh one. The new one is
//! looked at first. Only when it is the same file, as far as a server says so, does the download go
//! on with what is on the disk; anything else waits for a yes to start over.

use super::*;
use crate::direct::{Fits, NewLink};

impl Engine {
    /// What `link` would give for the direct download `id`. Changes nothing.
    pub fn look_at_new_link(&self, id: &str, link: impl Into<SignedLink>) -> Answer<NewLink> {
        let (id, link) = (id.to_owned(), link.into());
        self.run(|sh| async move {
            let (d, looked) = sh.offer_link(&id, &link).await?;
            Ok(NewLink {
                host: direct::host(&looked.url),
                total: looked.said.total,
                had: d.total,
                here: d.here(),
                fits: Fits::of(&d, &looked.said),
            })
        })
    }

    /// The download goes on from `link`, and begins at once. `seen`: what the look said that was agreed to;
    /// when it is worse by now, it is refused. `start_over`: with nothing of what it has; without it, a link
    /// to another file is refused.
    pub fn use_new_link(&self, id: &str, link: impl Into<SignedLink>, seen: Fits, start_over: bool) -> Answer<()> {
        let (id, link) = (id.to_owned(), link.into());
        self.run(|sh| async move { sh.use_new_link(&id, &link, seen, start_over).await })
    }
}

impl Shared {
    /// The download as it is, unless it has no use for this link.
    fn takes_link(&self, id: &str, link: &str) -> anyhow::Result<Direct> {
        let list = self.directs.list.lock();
        let d = list.iter().find(|d| d.id == id).context("Torrent not found in the list")?;
        ensure!(d.finished_unix.is_none(), "The file is downloaded already");
        ensure!(d.video.is_none(), "This is a video from a page. Add the page again instead");
        ensure!(!list.iter().any(|d| d.id != id && d.is_from(link)), "This download is already in the list");
        Ok(d.clone())
    }

    async fn offer_link(&self, id: &str, link: &SignedLink) -> anyhow::Result<(Direct, Looked)> {
        let (link, sign_in) = (link.url.trim(), &link.sign_in);
        let is_http = link_scheme(link).is_ok_and(|s| s == LinkScheme::Http);
        ensure!(is_http, "Paste a link that starts with http:// or https://");
        let d = self.takes_link(id, link)?;
        let session = self.require_session(Kind::Intake)?;
        let token = session.cancellation_token().clone();
        let said = tokio::select! {
            biased;
            _ = token.cancelled() => bail!(network_unavailable(Kind::Intake)),
            said = tokio::time::timeout(SILENCE, self.ask_for_the_rest(&session, link, sign_in, &d)) =>
                said.context("The server did not answer within 60 seconds")??,
        };
        let looked = Looked { url: link.to_owned(), signed: self.directs.mark_of(sign_in), said, at: Instant::now() };
        *self.directs.offered.lock() = Some((id.to_owned(), looked.clone()));
        Ok((d, looked))
    }

    /// Asked for what is missing, as the download will ask: only that shows whether a server gives it.
    async fn ask_for_the_rest(&self, session: &Session, link: &str, sign_in: &SignIn, d: &Direct) -> anyhow::Result<Said> {
        // Of one that is whole nothing is missing: its last byte shows the size as well.
        let have = if d.total == Some(d.have) { d.have.saturating_sub(1) } else { d.have };
        for ranged in [true, false] {
            let mut headers = plain_headers();
            if ranged {
                headers.insert(header::RANGE, HeaderValue::from_str(&format!("bytes={have}-")).expect("digits"));
            }
            let mut answer = self.open_link(session, link, headers, sign_in).await
                .map_err(|e| anyhow!("Could not open the link: {}", sanitize(&format!("{e:#}"))))?;
            let starts = direct::range_of(&answer.headers).map(|(from, _)| from);
            let from = match answer.status {
                206 if ranged && starts == Some(have) => have,
                200 => 0,
                // Shorter than what is here, or not the part that was asked for.
                206 | 416 if ranged => continue,
                status => bail!("{}", direct::refusal(status).0),
            };
            let mut said = Said::of(answer.status, &answer.headers, &answer.url);
            if from == 0 {
                let start = answer.chunk().await?.unwrap_or_default();
                said.page |= direct::looks_like_page(&start);
            }
            ensure!(!said.page, direct::PAGE_NOW);
            if answer.status == 200 && d.here() > 0 {
                said.resumes = false;
            }
            return Ok(said);
        }
        bail!("The server did not send the part of the file that was asked for")
    }

    async fn use_new_link(self: &Arc<Self>, id: &str, given: &SignedLink, seen: Fits, start_over: bool) -> anyhow::Result<()> {
        let (link, sign_in) = (given.url.trim(), &given.sign_in);
        self.takes_link(id, link)?;
        // A link that works once was used for the look.
        let offered = self.directs.offered.lock().take();
        let signed = self.directs.mark_of(sign_in);
        let known = offered.filter(|(of, l)| of == id && l.url == link && l.signed == signed && l.at.elapsed() < FETCHED_URL_LIFE);
        let said = match known {
            Some((_, looked)) => looked.said,
            None => self.offer_link(id, given).await?.1.said,
        };
        let held = self.directs.hold(id);
        self.stop_direct(id).await;
        let done = {
            let mut list = self.directs.list.lock();
            let taken = list.iter().any(|d| d.id != id && d.is_from(link));
            let d = list.iter_mut().find(|d| d.id == id).context("Torrent not found in the list")?;
            // It may have become whole, or longer, while the person read what the link gives.
            let fits = Fits::of(d, &said);
            if d.finished_unix.is_some() {
                Err(anyhow!("The file is downloaded already"))
            } else if taken {
                Err(anyhow!("This download is already in the list"))
            } else if !start_over && !fits.goes_on() {
                Err(anyhow!("The new link gives another file"))
            } else if !start_over && !fits.is_as_good_as(seen) {
                Err(anyhow!("The server says something else about the file now. Paste the link once more"))
            } else {
                if start_over || fits == Fits::Fresh {
                    d.start_over();
                } else {
                    // From here on the rest is asked for by what this server calls the file.
                    (d.etag, d.modified) = (said.etag, said.modified);
                    if said.total.is_none() {
                        d.parts.clear();
                    }
                }
                // Of a whole one the size is known, whatever this server says.
                let whole = d.total.filter(|t| *t > 0 && *t == d.have);
                (d.url, d.total, d.resumes) = (link.to_owned(), said.total.or(whole), said.resumes);
                (d.paused, d.paused_with_all, d.error) = (None, false, None);
                // A plain link takes the place of one with a sign-in, too.
                d.signed = sign_in.is_secret();
                self.directs.keep_sign_in(id, sign_in);
                Ok(())
            }
        };
        drop(held);
        // Also after a refusal: it was stopped for the question and goes on.
        self.directs_changed(true);
        done
    }
}
