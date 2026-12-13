//! A local, one-shot privilege, never a rule to send every pending row.
use super::{Bridge, Error, Immediate, Key, Library, Proposal, Result, Session, State, checked};
use miru_core::{Action, Entry, Event, MediaKind};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

pub(super) const SCHEMA: &str = "
    CREATE TABLE anime_consent(
        library TEXT PRIMARY KEY, account INTEGER NOT NULL CHECK(account>0),
        media INTEGER NOT NULL CHECK(media>0), simkl_id INTEGER NOT NULL CHECK(simkl_id>0),
        episode INTEGER NOT NULL CHECK(episode>0), identity BLOB NOT NULL CHECK(length(identity)=32),
        nonce BLOB NOT NULL CHECK(length(nonce)=16), event INTEGER CHECK(event>0)
    ) STRICT;
    PRAGMA user_version=2;";

struct Consent {
    simkl_id: i64,
    episode: u32,
    identity: [u8; 32],
    nonce: [u8; 16],
    event: Option<i64>,
}

fn identity(item: &Entry) -> [u8; 32] {
    Sha256::digest(
        serde_json::json!([
            item.id,
            item.title,
            item.kind,
            item.year,
            item.season,
            item.episode,
            item.episode_end
        ])
        .to_string(),
    )
    .into()
}

fn scope(account: i64, media_id: i64) -> Result<()> {
    if account <= 0 || media_id <= 0 {
        return Err(Error::InvalidId);
    }
    Ok(())
}

fn eligible(library: &Library, media_id: i64, episode: u32) -> Result<Entry> {
    if library.paused()? || library.is_title_ignored(media_id)? {
        return Err(Error::Private);
    }
    let item = library.get(media_id)?;
    if item.kind != MediaKind::Anime
        || !matches!(item.season, None | Some(1))
        || item.episode_end.is_some()
        || episode == 0
        || item.episode != Some(episode)
    {
        return Err(Error::Unresolved);
    }
    Ok(item)
}

fn proof(result: miru_core::Error) -> Error {
    match result {
        miru_core::Error::StaleReview => Error::Stale,
        other => Error::Library(other),
    }
}

impl Consent {
    fn read(db: &Connection, library: &str, account: i64, media_id: i64) -> Result<Self> {
        scope(account, media_id)?;
        db.query_row(
            "SELECT simkl_id,episode,identity,nonce,event FROM anime_consent
            WHERE library=? AND account=? AND media=?",
            (library, account, media_id),
            |r| {
                Ok(Self {
                    simkl_id: r.get(0)?,
                    episode: r.get(1)?,
                    identity: r.get(2)?,
                    nonce: r.get(3)?,
                    event: r.get(4)?,
                })
            },
        )
        .optional()?
        .ok_or(Error::NotPending)
    }

    fn completion(&self, library: &Library, media_id: i64) -> Result<Option<Event>> {
        if identity(&eligible(library, media_id, self.episode)?) != self.identity {
            return Err(Error::Conflict);
        }
        library
            .live_anime_completion(media_id, &self.nonce)
            .map_err(proof)
    }

    fn check(&self, library: &Library, proposal: &Proposal) -> Result<()> {
        if proposal.kind() != MediaKind::Anime
            || proposal.event.action != Action::Watched
            || proposal.simkl_id != self.simkl_id
            || proposal.episode != Some((1, self.episode))
            || self.completion(library, proposal.event.media_id)?.as_ref() != Some(&proposal.event)
        {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}

impl Bridge<'_> {
    /// Arm exactly one reviewed native anime ID + episode, on one account.
    /// The caller must verify the catalog and obtain affirmative consent first.
    /// A fresh explicit confirmation may replace a lost pre-playback handle;
    /// it cannot overwrite another mapping or adopt an already completed event.
    pub fn enable_anime(
        &mut self,
        account: i64,
        media_id: i64,
        simkl_id: i64,
        episode: u32,
    ) -> Result<()> {
        scope(account, media_id)?;
        if simkl_id <= 0 {
            return Err(Error::InvalidId);
        }
        let item = eligible(self.library, media_id, episode)?;
        let digest = identity(&item);
        let tx = self.db.transaction_with_behavior(Immediate)?;
        if tx.query_row("SELECT EXISTS(SELECT 1 FROM anime_consent WHERE library=? AND
            (account<>? OR media<>? OR simkl_id<>? OR episode<>? OR identity<>? OR event IS NOT NULL))",
            params![self.library_id, account, media_id, simkl_id, episode, digest], |r| r.get::<_, bool>(0))? {
            return Err(Error::Conflict);
        }
        let nonce = self.library.arm_live_anime(&item).map_err(proof)?;
        let saved = tx
            .execute(
                "INSERT INTO anime_consent(library,account,media,simkl_id,episode,identity,nonce)
            VALUES (?,?,?,?,?,?,?) ON CONFLICT(library) DO UPDATE SET nonce=excluded.nonce",
                params![
                    self.library_id,
                    account,
                    media_id,
                    simkl_id,
                    episode,
                    digest,
                    nonce
                ],
            )
            .and_then(|_| tx.commit());
        if let Err(error) = saved {
            // Sidecar failure must not leave a scoped local observer armed.
            self.library.disarm_live_anime(&nonce)?;
            return Err(Error::Storage(error));
        }
        Ok(())
    }

    /// Wait for the matching scoped live completion. The sidecar insert and
    /// claim are atomic. A pre-existing manual row, even an identical one, is
    /// never promoted. Lost live proof means review the durable row manually.
    pub fn stage_anime(&mut self, account: i64, media_id: i64) -> Result<Option<Proposal>> {
        let rule = Consent::read(&self.db, &self.library_id, account, media_id)?;
        let Some(event) = rule.completion(self.library, media_id)? else {
            return Ok(None);
        };
        let proposal = self.preview(event.id, rule.simkl_id)?;
        let key = (&self.library_id, account, event.id);
        let tx = self.db.transaction_with_behavior(Immediate)?;
        let current = Consent::read(&tx, &self.library_id, account, media_id)?;
        if current.nonce != rule.nonce {
            return Err(Error::Conflict);
        }
        current.check(self.library, &proposal)?;
        match current.event {
            None => {
                if tx.execute(
                    "INSERT INTO delivery(library,account,event,simkl_id,fingerprint,state)
                    VALUES(?,?,?,?,?,0) ON CONFLICT(library,account,event) DO NOTHING",
                    params![key.0, key.1, key.2, rule.simkl_id, proposal.fingerprint],
                )? != 1
                {
                    return Err(Error::Conflict);
                }
                tx.execute(
                    "UPDATE anime_consent SET event=? WHERE library=?",
                    (event.id, &self.library_id),
                )?;
            }
            Some(id) if id == event.id => {
                if checked(&tx, key, &proposal)? != State::Pending {
                    return Err(Error::NotPending);
                }
            }
            Some(_) => return Err(Error::Conflict),
        }
        tx.commit()?;
        Ok(Some(proposal))
    }

    /// Consent is checked again in the same transaction that reserves the
    /// account and marks the attempt Unknown. An uncertain delivery is final
    /// for this pass. Even a clean rejection is never automatically retried.
    pub fn send_anime(
        &mut self,
        session: &Session,
        account: i64,
        proposal: &Proposal,
    ) -> Result<State> {
        if session.account_id() != account || !session.can_write() {
            return Err(Error::Account);
        }
        self.deliver_scoped(account, proposal, true, |current| session.write(current))
    }

    /// Cancel only this consent's unsent pending event. Never erase an
    /// acknowledgement, uncertain result, retry deadline or manual match.
    pub fn disable_anime(&mut self, account: i64, media_id: i64) -> Result<()> {
        self.close_anime(account, media_id, true)
    }

    /// Release an ended or abandoned pass. The durable delivery is retained
    /// exactly as it stands and can only be reviewed or sent manually.
    pub fn finish_anime(&mut self, account: i64, media_id: i64) -> Result<()> {
        self.close_anime(account, media_id, false)
    }

    fn close_anime(&mut self, account: i64, media_id: i64, cancel: bool) -> Result<()> {
        let tx = self.db.transaction_with_behavior(Immediate)?;
        let rule = Consent::read(&tx, &self.library_id, account, media_id)?;
        if cancel && let Some(event) = rule.event {
            tx.execute(
                "UPDATE delivery SET state=6 WHERE library=? AND account=? AND event=?
                 AND simkl_id=? AND state=0 AND attempts=0",
                params![self.library_id, account, event, rule.simkl_id],
            )?;
        }
        tx.execute(
            "DELETE FROM anime_consent WHERE library=?",
            [&self.library_id],
        )?;
        tx.commit()?;
        self.library.disarm_live_anime(&rule.nonce)?;
        Ok(())
    }
}

pub(super) fn authorize(
    db: &Connection,
    library: &Library,
    key: Key<'_>,
    proposal: &Proposal,
) -> Result<()> {
    let consent = Consent::read(db, key.0, key.1, proposal.event.media_id)?;
    if consent.event != Some(key.2)
        || !db.query_row(
            "SELECT state=0 AND attempts=0 FROM delivery WHERE library=? AND account=? AND event=?",
            key,
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(Error::NotPending);
    }
    consent.check(library, proposal)
}

#[cfg(test)]
mod tests;
